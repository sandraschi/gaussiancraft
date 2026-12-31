//! Opening and saving: the system's file dialogs, files dropped on the window,
//! and the sample scene.

use std::path::{Path, PathBuf};

use eframe::egui;
use gaussiancraft_core::stage::model as stage_model;
use serde_json::json;
use splat_view::{LiveScene, View};

use super::work::{has_extension, is_splat};
use super::{Section, SplatApp};

/// Splat formats that need the separate program splat-transform.
const CONVERT_FIRST: &[&str] = &["sog", "ksplat", "glb"];
const VIDEOS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v"];
const PHOTOS: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// What a path field is for, which decides the dialog behind its button.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    OpenSplat,
    OpenVideo,
    OpenPhoto,
    Folder,
    SaveSplat,
    SavePng,
    OpenModel,
    OpenSound,
    OpenStage,
    SaveStage,
    SaveFilm,
}

fn text(p: PathBuf) -> String {
    p.to_string_lossy().into_owned()
}

pub(super) fn dialog(kind: Pick, near: &str) -> Option<String> {
    let d = rfd::FileDialog::new();
    let here = Path::new(near);
    let d = match here.parent().filter(|p| p.is_dir()) {
        Some(dir) => d.set_directory(dir),
        None => d,
    };
    let stem = here
        .file_stem()
        .map_or_else(|| "splat".into(), |s| s.to_string_lossy().into_owned());
    match kind {
        Pick::OpenSplat => d
            .add_filter("Splats", &["ply", "spz", "splat"])
            .add_filter("Splats that need splat-transform", CONVERT_FIRST)
            .pick_file(),
        Pick::OpenVideo => d.add_filter("Video", VIDEOS).pick_file(),
        Pick::OpenPhoto => d.add_filter("Photo", PHOTOS).pick_file(),
        Pick::Folder => d.pick_folder(),
        Pick::SaveSplat => d
            .add_filter("PLY (keeps everything)", &["ply"])
            .add_filter("SPZ (small, slightly lossy)", &["spz"])
            .add_filter("SPLAT (web viewers, no view-dependent colour)", &["splat"])
            .set_file_name(format!("{stem}-copy.ply"))
            .save_file(),
        Pick::SavePng => d
            .add_filter("PNG picture", &["png"])
            .set_file_name(format!("{stem}.png"))
            .save_file(),
        Pick::OpenModel => d.add_filter("Model", &["glb"]).pick_file(),
        Pick::OpenSound => d
            .add_filter("Sound", stage_model::SOUNDS)
            .add_filter("Sound of a video", VIDEOS)
            .pick_file(),
        Pick::OpenStage => d.add_filter("Stage", &["json"]).pick_file(),
        Pick::SaveStage => d
            .add_filter("Stage", &["json"])
            .set_file_name(format!("{stem}-stage.json"))
            .save_file(),
        Pick::SaveFilm => d
            .add_filter("MP4 film", &["mp4"])
            .set_file_name(format!("{stem}.mp4"))
            .save_file(),
    }
    .map(text)
}

/// A labelled path field with a "Choose..." button. True when a file was chosen
/// in the dialog (which has already asked before replacing one).
pub(super) fn path_row(ui: &mut egui::Ui, label: &str, path: &mut String, kind: Pick) -> bool {
    let name = ui.label(label);
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 100.0).max(80.0);
        ui.add(egui::TextEdit::singleline(path).desired_width(width))
            .labelled_by(name.id);
        let chosen = ui
            .button("Choose...")
            .clicked()
            .then(|| dialog(kind, path))
            .flatten();
        let any = chosen.is_some();
        if let Some(p) = chosen {
            *path = p;
        }
        any
    })
    .inner
}

impl SplatApp {
    /// File > Open.
    pub(super) fn open_dialog(&mut self) {
        if let Some(p) = dialog(Pick::OpenSplat, &self.path) {
            self.open_path(p);
        }
    }

    /// Open a file by its path, whatever way it came in.
    pub(super) fn open_path(&mut self, path: String) {
        self.push_undo("open");
        self.path = path;
        if has_extension(&self.path, CONVERT_FIRST) {
            self.viewport_note =
                "This format is not drawn directly. File > Save Copy As makes a .ply of it, with the separate program splat-transform."
                    .to_string();
            self.status_text = format!("{} has to be converted first", self.path);
        } else {
            self.pending_open = true;
        }
    }

    /// Files dropped on the window: one is opened, several go to the merge list.
    pub(super) fn take_drop(&mut self, ctx: &egui::Context) {
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| text(f.path().to_path_buf()))
                .collect()
        });
        match dropped.as_slice() {
            [] => {}
            [one] if is_splat(one) || has_extension(one, CONVERT_FIRST) => {
                self.open_path(one.clone());
            }
            [one] if has_extension(one, VIDEOS) => {
                self.train_video = one.clone();
                self.show_training("The video is in the Training jobs panel");
            }
            [one] => {
                self.status_text =
                    format!("{one} is not a splat file (.ply, .spz, .splat) or a video");
            }
            many => {
                let splats: Vec<String> = many.iter().filter(|p| is_splat(p)).cloned().collect();
                self.add_to_merge(&splats);
            }
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop_hint"));
            let painter = ctx.layer_painter(layer);
            let screen = ctx.content_rect();
            let palette = self.skin.palette();
            painter.rect_filled(screen, 0.0, palette.canvas.gamma_multiply(0.85));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop to open",
                egui::FontId::proportional(32.0),
                palette.text_primary,
            );
        }
    }

    pub(super) fn show_training(&mut self, status: &str) {
        self.show_inspector = true;
        self.show_train = true;
        self.train_action = "plan".to_string();
        self.status_text = status.to_string();
    }

    pub(super) fn add_to_merge(&mut self, files: &[String]) {
        if files.is_empty() {
            self.status_text = "None of these are splat files (.ply, .spz, .splat)".to_string();
            return;
        }
        for f in files {
            if !self.merge_inputs.is_empty() && !self.merge_inputs.ends_with('\n') {
                self.merge_inputs.push('\n');
            }
            self.merge_inputs.push_str(f);
            self.merge_inputs.push('\n');
        }
        self.show_toolbox = true;
        self.open_section = Some(Section::Merge);
        self.status_text = format!("{} files are in the merge list", files.len());
    }

    /// Insert > Add Splats to Merge.
    pub(super) fn merge_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Splats", &["ply", "spz", "splat"])
            .pick_files();
        if let Some(files) = picked {
            self.add_to_merge(&files.into_iter().map(text).collect::<Vec<_>>());
        }
    }

    pub(super) fn footage_dialog(&mut self, folder: bool) {
        let kind = if folder {
            Pick::Folder
        } else {
            Pick::OpenVideo
        };
        let Some(p) = dialog(kind, "") else {
            return;
        };
        (self.train_video, self.train_images) = if folder {
            (String::new(), p)
        } else {
            (p, String::new())
        };
        self.train_dataset.clear();
        self.show_training(
            "The footage is in the Training jobs panel; choose an output and run the plan",
        );
    }

    /// Ask where to write, unless the output field already says it. The dialog
    /// asks before it replaces a file, so a chosen name may be overwritten.
    pub(super) fn output_or_ask(&mut self, kind: Pick) -> Option<(String, bool)> {
        let field = if kind == Pick::SavePng {
            &self.render_output
        } else {
            &self.output
        };
        if !field.trim().is_empty() {
            return Some((field.clone(), self.overwrite));
        }
        dialog(kind, &self.path).map(|p| (p, true))
    }

    /// File > Save Copy As.
    pub(super) fn save_as(&mut self) {
        if self.path.trim().is_empty() {
            self.status_text = "Open a splat first, then save a copy of it".to_string();
            return;
        }
        if let Some(out) = dialog(Pick::SaveSplat, &self.path) {
            self.convert_to(out, true);
        }
    }

    pub(super) fn convert_to(&mut self, output: String, overwrite: bool) {
        self.push_undo("save copy");
        self.run_op(
            "convert",
            json!({"input": self.path, "output": output, "overwrite": overwrite}),
        );
    }

    /// Open the sample scene. It is made by GaussianCraft itself the first time.
    pub(super) fn open_sample(&mut self) {
        match gaussiancraft_core::datadir::data_dir() {
            Ok(dir) => {
                let p = dir.join("samples").join(super::SAMPLE_FILE);
                if p.is_file() {
                    self.open_path(text(p));
                } else {
                    let args = json!({"path": text(p), "scene": "lighthouse"});
                    self.run_op("synth", args);
                }
            }
            Err(e) => self.set_error("sample", e),
        }
    }

    pub(super) fn close_scene(&mut self, frame: &eframe::Frame) {
        if let Some(rs) = frame.wgpu_render_state() {
            rs.renderer.write().callback_resources.remove::<LiveScene>();
        }
        self.stage.close();
        self.loading = None;
        self.loaded = None;
        self.last_inspect = None;
        self.path.clear();
        self.scene_path.clear();
        self.viewport_note.clear();
        self.view = View::default();
        self.status_text = "Scene closed".to_string();
    }
}
