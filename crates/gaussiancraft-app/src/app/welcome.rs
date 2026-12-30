//! The welcome screen, on the craft 3-3-1 pattern: one line that says what
//! GaussianCraft is, three cards that each do one thing, three pills that report
//! what was found just now. Help > Welcome Screen brings it back.

use std::sync::mpsc::{self, Receiver};

use craft_biz_ui::skins::SkinPalette;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use gaussiancraft_core::dispatch;
use serde_json::{json, Value};

use super::{ActiveDialog, SplatApp};

const WIDTH: f32 = 780.0;
/// Below this the three cards stand under each other.
const NARROW: f32 = 600.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Sample,
    Open,
    Make,
    Help,
    Close,
}

#[derive(Default)]
pub(super) struct Welcome {
    pub(super) open: bool,
    /// The program search, done once each time the screen opens.
    engines: Option<Value>,
    search: Option<Receiver<Value>>,
    data: Pill,
    on_startup: bool,
}

/// Shown at start until its checkbox is cleared.
pub(super) fn wanted() -> bool {
    gaussiancraft_core::settings::load().show_welcome != Some(false)
}

/// What a pill says, and whether the thing is there.
type Pill = (String, bool);

fn graphics(gpu: Option<&str>) -> Pill {
    match gpu {
        Some(g) => (format!("Graphics: {g}"), true),
        None => (
            "Graphics: no adapter found, splats cannot be drawn".to_string(),
            false,
        ),
    }
}

fn training(engines: Option<&Value>) -> Pill {
    let Some(list) = engines.and_then(|v| v["engines"].as_array()) else {
        return ("Training programs: looking...".to_string(), true);
    };
    let missing: Vec<&str> = [
        ("brush", "Brush"),
        ("colmap", "COLMAP"),
        ("ffmpeg", "FFmpeg"),
    ]
    .into_iter()
    .filter(|(id, _)| {
        !list
            .iter()
            .any(|e| e["engine"] == *id && e["status"] == "up")
    })
    .map(|(_, name)| name)
    .collect();
    if missing.is_empty() {
        ("Training programs: found".to_string(), true)
    } else {
        (
            format!("Training needs {}; the rest works", missing.join(", ")),
            false,
        )
    }
}

fn data_folder() -> Pill {
    let written = gaussiancraft_core::datadir::data_dir()
        .map_err(|e| e.to_string())
        .and_then(|dir| {
            // Its own name: another window (or test) may check at the same moment.
            let me = (std::process::id(), std::thread::current().id());
            let probe = dir.join(format!(".write-test-{me:?}"));
            std::fs::create_dir_all(&dir)
                .and_then(|()| std::fs::write(&probe, "gaussiancraft"))
                .and_then(|()| std::fs::remove_file(&probe))
                .map_err(|e| format!("cannot write to {}: {e}", dir.display()))
        });
    match written {
        Ok(()) => ("Data folder: ready".to_string(), true),
        Err(e) => (format!("Data folder: {e}"), false),
    }
}

impl Welcome {
    pub(super) fn start(&mut self) {
        self.open = true;
        self.on_startup = wanted();
        self.data = data_folder();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            // Looks for files only; starts nothing and asks no server.
            let _ = tx.send(dispatch("engine_status", &json!({})).unwrap_or(Value::Null));
        });
        self.search = Some(rx);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.search {
            match rx.try_recv() {
                Ok(v) => {
                    self.engines = Some(v);
                    self.search = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => self.search = None,
            }
        }
    }
}

impl SplatApp {
    pub(super) fn welcome_screen(&mut self, ctx: &egui::Context) {
        if !self.welcome.open {
            return;
        }
        self.welcome.poll(ctx);
        let skin = self.skin.palette();
        let pills = [
            graphics(self.gpu_info.as_deref()),
            training(self.welcome.engines.as_ref()),
            self.welcome.data.clone(),
        ];
        let mut picked = None;
        let mut on_startup = self.welcome.on_startup;
        let screen = ctx.content_rect();
        let width = WIDTH.min(screen.width() - 80.0);
        let room = screen.height() - 90.0;
        let shade = if skin.is_light { 110 } else { 170 };
        let modal = egui::Modal::new(egui::Id::unique("welcome"))
            .backdrop_color(Color32::from_black_alpha(shade))
            .frame(
                egui::Frame::new()
                    .corner_radius(10.0)
                    .fill(skin.canvas)
                    .stroke(Stroke::new(1.2, skin.accent_a))
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| {
                        identity(ui, &skin);
                        ui.add_space(16.0);
                        cards(ui, &skin, width, &mut picked);
                        ui.add_space(16.0);
                        ui.horizontal_wrapped(|ui| {
                            for (text, there) in &pills {
                                pill(ui, &skin, text, *there);
                            }
                        });
                        ui.add_space(12.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut on_startup, "Show this welcome screen on startup");
                            ui.add_space(12.0);
                            if ui.button("Help").clicked() {
                                picked = Some(Action::Help);
                            }
                            let enter = RichText::new("Enter GaussianCraft").strong();
                            if ui.button(enter).clicked() {
                                picked = Some(Action::Close);
                            }
                        });
                    });
            });
        if modal.should_close() {
            picked = picked.or(Some(Action::Close));
        }
        if on_startup != self.welcome.on_startup {
            self.welcome.on_startup = on_startup;
            let args = json!({"action": "set", "show_welcome": on_startup});
            if let Err(e) = dispatch("settings", &args) {
                self.set_error("settings", e);
            }
        }
        if let Some(action) = picked {
            self.welcome.open = false;
            match action {
                Action::Close => {}
                Action::Help => self.help.open_at("getting-started"),
                Action::Sample => self.open_sample(),
                Action::Open => self.open_dialog(),
                Action::Make => self.active_dialog = Some(ActiveDialog::NewSplat),
            }
        }
    }
}

fn identity(ui: &mut egui::Ui, skin: &SkinPalette) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::from_texture(icon_texture(ui.ctx()))
                .fit_to_exact_size(Vec2::splat(64.0))
                .alt_text("GaussianCraft icon"),
        );
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(format!("GaussianCraft {}", gaussiancraft_core::VERSION))
                    .size(26.0)
                    .color(skin.text_primary),
            );
            ui.label(
                RichText::new(
                    "View, edit and convert Gaussian splats: 3D scenes made of soft coloured dots, usually captured from photos or video.",
                )
                .size(15.0)
                .color(skin.text_secondary),
            );
        });
    });
}

/// The app icon as a texture, made once per window.
fn icon_texture(ctx: &egui::Context) -> egui::load::SizedTexture {
    let id = egui::Id::unique("gaussiancraft_icon");
    let known: Option<egui::TextureHandle> = ctx.data(|d| d.get_temp(id));
    let texture = known.unwrap_or_else(|| {
        let icon = crate::icon();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let t = ctx.load_texture("icon", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    egui::load::SizedTexture::from_handle(&texture)
}

fn cards(ui: &mut egui::Ui, skin: &SkinPalette, width: f32, picked: &mut Option<Action>) {
    let cards = [
        (
            "Look at a sample",
            "A lighthouse on a small island, made of more than 60,000 splats. Drag to turn it, use the wheel to move closer.",
            "Open the sample",
            Action::Sample,
        ),
        (
            "Open your own splat",
            "A .ply, .spz or .splat file. You can also drop it on the window at any time.",
            "Choose a file...",
            Action::Open,
        ),
        (
            "Make a new splat",
            "From a video, photos or text. This needs separate programs on this computer, or a paid World Labs account.",
            "See the ways",
            Action::Make,
        ),
    ];
    let mut draw = |ui: &mut egui::Ui, (title, text, button, action)| {
        egui::Frame::group(ui.style())
            .fill(skin.card_fill)
            .stroke(Stroke::new(1.0, skin.card_border))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.set_min_width(ui.available_width());
                    if width >= NARROW {
                        ui.set_min_height(165.0);
                    }
                    ui.label(
                        RichText::new(title)
                            .size(18.0)
                            .strong()
                            .color(skin.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(text).size(14.0).color(skin.text_primary));
                    ui.add_space(8.0);
                    if ui.button(RichText::new(button).size(15.0)).clicked() {
                        *picked = Some(action);
                    }
                });
            });
    };
    if width >= NARROW {
        ui.columns(3, |cols| {
            for (col, card) in cols.iter_mut().zip(cards) {
                draw(col, card);
            }
        });
    } else {
        for card in cards {
            draw(ui, card);
            ui.add_space(6.0);
        }
    }
}

fn pill(ui: &mut egui::Ui, skin: &SkinPalette, text: &str, there: bool) {
    let edge = if there {
        skin.accent_ok
    } else {
        skin.accent_warn
    };
    egui::Frame::new()
        .fill(skin.card_fill)
        .stroke(Stroke::new(1.5, edge))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(13.0).color(skin.text_primary));
        });
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::super::tests::harness;
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn it_says_what_is_missing_and_opens_the_sample() {
        let mut h = harness(1000.0, 760.0);
        h.state_mut().welcome.start();
        h.run_steps(3);
        h.get_by_label("Graphics: no adapter found, splats cannot be drawn");
        h.get_by_label("Open the sample").click();
        h.run_steps(2);
        assert!(!h.state().welcome.open);
        for _ in 0..200 {
            if !h.state().viewport_note.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            h.run_steps(1);
        }
        assert!(super::super::is_sample(&h.state().path));
        assert!(std::path::Path::new(&h.state().path).is_file());
        assert!(
            h.state().viewport_note.contains("no graphics adapter"),
            "the file was read, there is only nothing to draw with: {}",
            h.state().viewport_note
        );
    }

    #[test]
    fn the_data_folder_was_really_written_to() {
        let mut h = harness(1000.0, 760.0);
        h.state_mut().welcome.start();
        h.run_steps(2);
        h.get_by_label("Data folder: ready");
    }

    #[test]
    fn missing_programs_are_named() {
        let none = json!({"engines": [{"engine": "ffmpeg", "status": "up"}]});
        let (text, there) = training(Some(&none));
        assert!(!there && text.contains("Brush") && text.contains("COLMAP"));
        assert!(!text.contains("FFmpeg"));
        let all = json!({"engines": [{"engine": "ffmpeg", "status": "up"},
            {"engine": "brush", "status": "up"}, {"engine": "colmap", "status": "up"}]});
        assert!(training(Some(&all)).1);
    }

    #[test]
    fn escape_closes_it_and_the_checkbox_is_remembered() {
        let mut h = harness(1000.0, 760.0);
        h.state_mut().welcome.start();
        h.run_steps(3);
        assert!(wanted(), "shown until it is switched off");
        h.get_by_label("Show this welcome screen on startup")
            .click();
        h.run_steps(2);
        assert!(h.state().welcome.open, "the checkbox does not close it");
        assert!(!wanted());
        h.get_by_label("Show this welcome screen on startup")
            .click();
        h.run_steps(2);
        assert!(wanted());
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(!h.state().welcome.open);
    }

    #[test]
    fn every_button_can_be_reached_in_a_small_window() {
        let mut h = harness(500.0, 360.0);
        h.state_mut().welcome.start();
        // The longest text, there before scrolling: a late answer moves the button.
        h.state_mut().welcome.search = None;
        h.state_mut().welcome.engines = Some(json!({"engines": []}));
        h.run_steps(3);
        h.get_by_label("Enter GaussianCraft").scroll_to_me();
        h.run_steps(10);
        let button = h.get_by_label("Enter GaussianCraft").rect();
        assert!(h.ctx.content_rect().contains_rect(button), "{button:?}");
        h.get_by_label("Enter GaussianCraft").click();
        h.run_steps(2);
        assert!(!h.state().welcome.open);
    }
}
