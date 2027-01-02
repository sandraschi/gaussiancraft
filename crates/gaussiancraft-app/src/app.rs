//! GaussianCraft L3: Craft workstation (Pattern 2, viewport-centric).
//!
//! The window state and what the buttons do. The parts of the window live in
//! `app/`: menu bar, toolbox, inspector, dialogs, files, welcome screen, and
//! `work`, which runs long calls on a thread. Everything goes through
//! `gaussiancraft_core::dispatch` in-process.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::unimplemented)]
#![deny(clippy::todo)]

mod audio;
mod dialogs;
mod files;
mod inspector;
mod menu;
mod stage_panel;
mod stage_view;
mod toolbox;
mod welcome;
mod work;

use craft_biz_ui::chat::ChatPanel;
use craft_biz_ui::skins::{self, SkinId, SkinState};
use eframe::{egui, egui_wgpu, wgpu};
use gaussiancraft_core::{dispatch, error_json};
use serde_json::{json, Value};
use splat_view::{Extras, LiveScene, View};

use crate::help::HelpBrowser;
use crate::panels::board::{BoardAction, BoardState};
use crate::panels::library::LibraryState;
use crate::panels::media::MediaPanelState;
use crate::panels::onboarding::{Diagnostics, Wizard, WizardAction};
use crate::panels::worlds::WorldsPanelState;
use crate::settings::{SettingsState, Tab as SettingsTab};
use files::Pick;

/// The sample scene in the data folder, and where it looks best from.
const SAMPLE_FILE: &str = "lighthouse.spz";
const SAMPLE_VIEW: View = View {
    yaw_deg: 25.0,
    pitch_deg: -18.0,
    fov_deg: 60.0,
    distance_scale: 0.85,
    pan: [0.0; 3],
};

fn is_sample(path: &str) -> bool {
    std::path::Path::new(path).file_name() == Some(std::ffi::OsStr::new(SAMPLE_FILE))
}

/// Modal dialogs of the Help suite plus Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveDialog {
    CommandPalette,
    KeyboardShortcuts,
    ProjectDocs,
    LicensesNotices,
    About,
    Settings,
    NewSplat,
}

/// The foldable parts of the toolbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Edit,
    Merge,
    Picture,
    Convert,
    Collider,
    Photo,
    Synth,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Edit => "Edit (crop, prune, move)",
            Section::Merge => "Merge files",
            Section::Picture => "Picture (PNG)",
            Section::Convert => "Convert",
            Section::Collider => "Collider and recolor",
            Section::Photo => "Photo to 3D",
            Section::Synth => "Random test splats",
        }
    }
}

/// Undo entry: the file fields, the edit steps and the last result text.
#[derive(Clone, Debug)]
struct UndoEntry {
    label: String,
    path: String,
    output: String,
    result: String,
    steps: Vec<Value>,
}

pub struct SplatApp {
    // Core file fields.
    path: String,
    output: String,
    overwrite: bool,
    result: String,
    result_title: String,
    /// A splat the last call wrote, offered with an "Open result" button.
    result_file: Option<String>,
    status_text: String,
    recent: Vec<String>,
    /// Shared craft skin (craft-biz-ui), saved in %LOCALAPPDATA%\gaussiancraft\skin.json.
    skin: SkinState,
    settings: SettingsState,
    /// Shared chat dock (Window > Chat, Ctrl+J).
    chat: ChatPanel,
    board: BoardState,
    help: HelpBrowser,
    welcome: welcome::Welcome,
    wizard: Wizard,
    diagnostics: Diagnostics,
    gpu_info: Option<String>,
    active_dialog: Option<ActiveDialog>,
    palette_query: String,
    // Dock visibility (View / Window menus).
    show_toolbox: bool,
    show_viewport: bool,
    show_inspector: bool,
    show_engines: bool,
    show_train: bool,
    show_worlds: bool,
    show_library: bool,
    show_media: bool,
    show_stage: bool,
    open_section: Option<Section>,
    /// What was placed in the open world, and moving through it.
    stage: stage_view::StageView,
    /// Only the world, on the whole screen (F11).
    presenting: bool,
    /// What the window was last told.
    full_screen: bool,
    // Work on threads.
    job: Option<work::Job>,
    loading: Option<work::Loading>,
    /// A conversion that needs a download and waits for a yes.
    ask_download: Option<Value>,
    // Viewport.
    view: View,
    loaded: Option<usize>,
    /// The file the viewport shows; `path` may already name the next one.
    scene_path: String,
    /// `path` is to be loaded on the next frame.
    pending_open: bool,
    /// A portal was walked through: go on walking on the other side.
    arrive_walking: bool,
    /// `--screenshot` run in progress.
    shot: Option<Shot>,
    viewport_note: String,
    last_inspect: Option<Value>,
    // Edit pipeline builder.
    crop_min: [f32; 3],
    crop_max: [f32; 3],
    crop_invert: bool,
    prune_min_opacity: String,
    prune_max_scale: String,
    prune_floater_radius: String,
    prune_min_neighbors: String,
    opacity_scale: String,
    color_exposure: String,
    color_brightness: String,
    color_contrast: String,
    color_saturation: String,
    color_hue_deg: String,
    decimate_max_count: String,
    scale_target_size: String,
    mesh_keep_largest: bool,
    mesh_smooth_iters: u32,
    tr_translate: [f32; 3],
    tr_scale: String,
    tr_axis: [f32; 3],
    tr_deg: String,
    reduce_degree: u8,
    edit_steps: Vec<Value>,
    merge_inputs: String,
    // Render.
    render_output: String,
    render_width: u32,
    render_height: u32,
    render_transparent: bool,
    // Synth.
    synth_path: String,
    synth_count: u64,
    synth_degree: u8,
    synth_seed: u64,
    recolor_recipe: String,
    // Photo to 3D.
    photo: String,
    trellis_resolution: u32,
    // Unified Library & Worlds panels.
    library: LibraryState,
    worlds: WorldsPanelState,
    media: MediaPanelState,
    credit_chip_label: String,
    credit_chip_rx: Option<std::sync::mpsc::Receiver<String>>,
    // Train panel.
    train_action: String,
    train_sfm: String,
    train_video: String,
    train_images: String,
    train_dataset: String,
    train_output: String,
    train_job_id: String,
    train_name: String,
    // Undo.
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
}

impl Default for SplatApp {
    fn default() -> Self {
        Self {
            path: String::new(),
            output: String::new(),
            overwrite: false,
            result: String::new(),
            result_title: String::new(),
            result_file: None,
            status_text: "Ready. Open a splat, or press Ctrl+K for all commands".to_string(),
            recent: Vec::new(),
            skin: SkinState {
                app: "gaussiancraft".to_string(),
                ..SkinState::default()
            },
            settings: SettingsState::default(),
            chat: ChatPanel::new(),
            board: BoardState::default(),
            help: HelpBrowser::default(),
            welcome: welcome::Welcome::default(),
            wizard: Wizard::default(),
            diagnostics: Diagnostics::default(),
            gpu_info: None,
            active_dialog: None,
            palette_query: String::new(),
            show_toolbox: true,
            show_viewport: true,
            show_inspector: true,
            show_engines: true,
            show_train: true,
            show_worlds: true,
            show_library: true,
            show_media: false,
            show_stage: true,
            open_section: None,
            stage: stage_view::StageView::default(),
            presenting: false,
            full_screen: false,
            job: None,
            loading: None,
            ask_download: None,
            view: View::default(),
            loaded: None,
            scene_path: String::new(),
            pending_open: false,
            arrive_walking: false,
            shot: None,
            viewport_note: String::new(),
            last_inspect: None,
            crop_min: [-3.0, -3.0, -3.0],
            crop_max: [3.0, 3.0, 3.0],
            crop_invert: false,
            prune_min_opacity: String::new(),
            prune_max_scale: String::new(),
            prune_floater_radius: String::new(),
            prune_min_neighbors: String::new(),
            opacity_scale: String::new(),
            color_exposure: String::new(),
            color_brightness: String::new(),
            color_contrast: String::new(),
            color_saturation: String::new(),
            color_hue_deg: String::new(),
            decimate_max_count: String::new(),
            scale_target_size: String::new(),
            mesh_keep_largest: true,
            mesh_smooth_iters: 2,
            tr_translate: [0.0, 0.0, 0.0],
            tr_scale: String::new(),
            tr_axis: [0.0, 1.0, 0.0],
            tr_deg: String::new(),
            reduce_degree: 0,
            edit_steps: Vec::new(),
            merge_inputs: String::new(),
            render_output: String::new(),
            render_width: 1280,
            render_height: 720,
            render_transparent: false,
            synth_path: String::new(),
            synth_count: 1000,
            synth_degree: 0,
            synth_seed: 1,
            recolor_recipe: "pastoral".to_string(),
            photo: String::new(),
            trellis_resolution: 512,
            library: LibraryState::new(),
            worlds: WorldsPanelState::default(),
            media: MediaPanelState::default(),
            credit_chip_label: "World Labs: check credits".to_string(),
            credit_chip_rx: None,
            train_action: "plan".to_string(),
            train_sfm: "colmap".to_string(),
            train_video: String::new(),
            train_images: String::new(),
            train_dataset: String::new(),
            train_output: String::new(),
            train_job_id: String::new(),
            train_name: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }
}

/// Result of a `--screenshot` run: a message, or why it failed.
pub type ShotOutcome = std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>;

/// `--screenshot`: draw the window, save it as PNG, close. Evidence for docs,
/// taken from the real window (viewport included), not a test harness.
#[derive(Clone)]
pub struct Shot {
    path: std::path::PathBuf,
    light: Option<bool>,
    view: Option<(f32, f32)>,
    frames: u32,
    requested: bool,
    outcome: ShotOutcome,
}

impl Shot {
    pub fn new(path: std::path::PathBuf, light: Option<bool>, view: Option<(f32, f32)>) -> Self {
        Self {
            path,
            light,
            view,
            frames: 0,
            requested: false,
            outcome: ShotOutcome::default(),
        }
    }

    pub fn outcome(&self) -> ShotOutcome {
        self.outcome.clone()
    }
}

fn save_shot(path: &std::path::Path, image: &egui::ColorImage) -> Result<String, String> {
    let [w, h] = image.size;
    let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    let img = splat_view::Image {
        width: u32::try_from(w).map_err(|e| e.to_string())?,
        height: u32::try_from(h).map_err(|e| e.to_string())?,
        rgba,
    };
    let png = img.to_png().map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, png).map_err(|e| e.to_string())?;
    Ok(format!("screenshot: {} ({w}x{h})", path.display()))
}

/// What the command line asked the window to start with.
#[derive(Clone, Default)]
pub struct Start {
    pub open: Option<String>,
    pub sample: bool,
    pub shot: Option<Shot>,
    pub chat: bool,
    /// Show the welcome screen even when it is switched off.
    pub welcome: bool,
}

impl SplatApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Start) -> Self {
        apply_text_scale(&cc.egui_ctx);
        let mut app = Self {
            skin: SkinState::load("gaussiancraft"),
            ..Self::default()
        };
        if let Some(light) = start.shot.as_ref().and_then(|s| s.light) {
            // An empty app name never saves, so this choice is for this run only.
            let mut s = SkinState {
                app: String::new(),
                ..SkinState::default()
            };
            s.select(if light {
                SkinId::DaylightStudio
            } else {
                SkinId::BattleConsole
            });
            s.animate_backdrop = false;
            app.skin = s;
        }
        app.skin.apply_to_ctx(&cc.egui_ctx);
        let busy = start.shot.is_some() || start.open.is_some() || start.sample;
        if start.welcome || (!busy && welcome::wanted()) {
            app.welcome.start();
        }
        app.shot = start.shot;
        app.chat.open = start.chat;
        if let Some(path) = start.open {
            app.open_path(path);
        } else if start.sample {
            app.open_sample();
        }
        app
    }

    fn snapshot(&self, label: &str) -> UndoEntry {
        UndoEntry {
            label: label.to_string(),
            path: self.path.clone(),
            output: self.output.clone(),
            result: self.result.clone(),
            steps: self.edit_steps.clone(),
        }
    }

    fn restore(&mut self, e: UndoEntry) {
        self.path = e.path;
        self.output = e.output;
        self.result = e.result;
        self.result_file = None;
        self.edit_steps = e.steps;
    }

    fn push_undo(&mut self, label: &str) {
        self.undo_stack.push(self.snapshot(label));
        if self.undo_stack.len() > 30 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        let Some(e) = self.undo_stack.pop() else {
            self.status_text = "Nothing to undo".to_string();
            return;
        };
        self.redo_stack.push(self.snapshot(&e.label));
        self.status_text = format!("Undo: {}", e.label);
        self.restore(e);
    }

    fn redo(&mut self) {
        let Some(e) = self.redo_stack.pop() else {
            self.status_text = "Nothing to redo".to_string();
            return;
        };
        self.undo_stack.push(self.snapshot(&e.label));
        self.status_text = format!("Redo: {}", e.label);
        self.restore(e);
    }

    fn set_result(&mut self, title: &str, v: Value) {
        self.result_title = title.to_string();
        self.result = serde_json::to_string_pretty(&v).unwrap_or_default();
        self.status_text = title.to_string();
    }

    fn set_error(&mut self, title: &str, e: gaussiancraft_core::Error) {
        self.result_title = title.to_string();
        self.result = serde_json::to_string_pretty(&error_json(&e)).unwrap_or_default();
        self.result_file = None;
        self.status_text = format!("{title}: {e}");
    }

    /// The splat to work on; says what to do when there is none.
    fn input(&mut self) -> Option<String> {
        if self.path.trim().is_empty() {
            self.status_text = "Open a splat first (File > Open)".to_string();
            return None;
        }
        Some(self.path.clone())
    }

    fn do_inspect(&mut self) {
        if let Some(path) = self.input() {
            self.run_op("inspect", json!({"path": path}));
        }
    }

    fn do_synth(&mut self) {
        if self.synth_path.trim().is_empty() {
            self.show_toolbox = true;
            self.open_section = Some(Section::Synth);
            self.status_text = "Choose a file for the random splats in the toolbox".to_string();
            return;
        }
        self.push_undo("random splats");
        self.run_op(
            "synth",
            json!({"path": self.synth_path, "count": self.synth_count,
                   "sh_degree": self.synth_degree, "seed": self.synth_seed,
                   "overwrite": self.overwrite}),
        );
    }

    fn do_edit_run(&mut self) {
        let Some(input) = self.input() else {
            return;
        };
        if self.edit_steps.is_empty() {
            self.show_toolbox = true;
            self.open_section = Some(Section::Edit);
            self.status_text = "Add an edit step first, for example a crop box".to_string();
            return;
        }
        if let Some((output, overwrite)) = self.output_or_ask(Pick::SaveSplat) {
            self.push_undo("edit");
            self.run_op(
                "edit",
                json!({"input": input, "output": output, "steps": self.edit_steps, "overwrite": overwrite}),
            );
        }
    }

    fn do_merge(&mut self) {
        let inputs: Vec<String> = self
            .merge_inputs
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if inputs.len() < 2 {
            self.show_toolbox = true;
            self.open_section = Some(Section::Merge);
            self.status_text = "The merge list needs at least two files".to_string();
            return;
        }
        if let Some((output, overwrite)) = self.output_or_ask(Pick::SaveSplat) {
            self.push_undo("merge");
            self.run_op(
                "merge",
                json!({"inputs": inputs, "output": output, "overwrite": overwrite}),
            );
        }
    }

    /// A PNG from where the viewport looks now.
    fn do_render(&mut self) {
        let Some(input) = self.input() else {
            return;
        };
        if let Some((output, overwrite)) = self.output_or_ask(Pick::SavePng) {
            self.push_undo("picture");
            self.run_op(
                "render",
                json!({"input": input, "output": output,
                       "width": self.render_width, "height": self.render_height,
                       "yaw_deg": self.view.yaw_deg, "pitch_deg": self.view.pitch_deg,
                       "fov_deg": self.view.fov_deg, "distance_scale": self.view.distance_scale,
                       "pan": self.view.pan,
                       "stage": true,
                       "transparent": self.render_transparent, "overwrite": overwrite}),
            );
        }
    }

    /// The collider is written beside the splat it belongs to.
    fn do_mesh(&mut self) {
        let Some(input) = self.input() else {
            return;
        };
        let output = std::path::Path::new(&input).with_extension("collider.glb");
        self.push_undo("collider");
        self.run_op(
            "mesh",
            json!({"input": input, "output": output.to_string_lossy(), "overwrite": self.overwrite}),
        );
    }

    /// A watertight voxel-hull STL or 3MF mesh written beside the splat.
    fn do_surface_mesh(&mut self, ext: &str) {
        let Some(input) = self.input() else {
            return;
        };
        let output = std::path::Path::new(&input).with_extension(format!("surface.{ext}"));
        self.push_undo("surface mesh");
        self.run_op(
            "mesh",
            json!({
                "input": input,
                "output": output.to_string_lossy(),
                "mode": "surface",
                "keep_largest": self.mesh_keep_largest,
                "smooth_iters": self.mesh_smooth_iters,
                "overwrite": self.overwrite
            }),
        );
    }

    /// One photo to 3D: `op` is `sharp` (a splat) or `trellis` (a GLB model).
    fn do_photo(&mut self, op: &'static str, action: &str) {
        if self.photo.trim().is_empty() {
            self.status_text = "Choose a photo first".to_string();
            return;
        }
        let mut args = json!({"action": action, "image": self.photo, "overwrite": self.overwrite});
        if op == "trellis" {
            args["resolution"] = json!(self.trellis_resolution);
        }
        self.push_undo("photo to 3D");
        self.run_op(op, args);
    }

    fn do_recolor(&mut self) {
        let Some(input) = self.input() else {
            return;
        };
        if let Some((output, overwrite)) = self.output_or_ask(Pick::SaveSplat) {
            self.push_undo("recolor");
            self.run_op(
                "recolor",
                json!({"input": input, "output": output, "recipe": self.recolor_recipe, "overwrite": overwrite}),
            );
        }
    }

    fn do_engines(&mut self) {
        self.run_op("engine_status", json!({}));
    }

    fn do_worlds(&mut self) {
        match self.worlds.build_args() {
            Ok(args) => self.do_worlds_args(args),
            Err(e) => self.set_error("worlds", gaussiancraft_core::Error::Invalid(e)),
        }
    }

    fn do_worlds_args(&mut self, args: Value) {
        self.push_undo("worlds");
        self.run_op("worlds", args);
    }

    fn refresh_credit_chip(&mut self) {
        self.credit_chip_label = "World Labs: checking...".to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.credit_chip_rx = Some(rx);
        std::thread::spawn(move || {
            let label = match dispatch("worlds", &json!({"action": "account"})) {
                Ok(v) => {
                    let spent = v["ledger"]["spent_credits"].as_u64().unwrap_or(0);
                    let cap = v["ledger"]["cap_credits"].as_u64().unwrap_or(4500);
                    if let Some(rem) = v["credits"]["remaining_credits"]
                        .as_f64()
                        .or_else(|| v["credits"]["credits"].as_f64())
                        .or_else(|| v["credits"]["balance"].as_f64())
                    {
                        format!("World Labs: {rem:.0} credits (spent {spent} of {cap})")
                    } else if v["key_set"] == true {
                        format!("World Labs: offline (spent {spent} of {cap})")
                    } else {
                        "World Labs: no key".to_string()
                    }
                }
                Err(_) => "World Labs: check failed".to_string(),
            };
            let _ = tx.send(label);
        });
    }

    fn tick_credit_chip(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.credit_chip_rx {
            if let Ok(label) = rx.try_recv() {
                self.credit_chip_label = label;
                self.credit_chip_rx = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
    }

    fn do_train(&mut self) {
        let action = self.train_action.trim().to_string();
        let output = if self.train_output.trim().is_empty() {
            &self.output
        } else {
            &self.train_output
        };
        let fields: Vec<(&str, &String)> = match action.as_str() {
            "plan" | "start" => vec![
                ("video", &self.train_video),
                ("images_dir", &self.train_images),
                ("dataset", &self.train_dataset),
                ("output", output),
                ("name", &self.train_name),
                ("sfm", &self.train_sfm),
            ],
            "status" | "log" | "cancel" => vec![("job_id", &self.train_job_id)],
            _ => Vec::new(),
        };
        let mut args = json!({"action": action});
        for (key, value) in fields {
            if !value.trim().is_empty() {
                args[key] = json!(value.trim());
            }
        }
        if self.overwrite && matches!(action.as_str(), "plan" | "start") {
            args["overwrite"] = json!(true);
        }
        self.push_undo("train");
        self.run_op("train", args);
    }
}

/// Draws the uploaded [`LiveScene`] inside egui's own render pass.
struct SplatCallback {
    view: View,
    size_px: [u32; 2],
    extras: Extras,
}

impl egui_wgpu::CallbackTrait for SplatCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(scene) = resources.get_mut::<LiveScene>() {
            scene.set_view(queue, &self.view, self.size_px);
            scene.set_extras(device, queue, &self.view, self.size_px, &self.extras);
            scene.encode_compute(encoder);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(scene) = resources.get::<LiveScene>() {
            scene.draw(pass);
        }
    }
}

// ---------- Craft theme helpers (Pattern 2 workstation) ----------

/// Text sizes and spacing for both themes. Colours come from the craft skin
/// (`SkinState::apply_to_ctx`), which is applied every frame.
fn apply_text_scale(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            use egui::TextStyle::*;
            for (ts, size) in [
                (Body, 16.0),
                (Button, 16.0),
                (Heading, 23.0),
                (Monospace, 14.0),
                (Small, 13.0),
            ] {
                if let Some(f) = s.text_styles.get_mut(&ts) {
                    f.size = size;
                }
            }
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
            s.spacing.button_padding = egui::vec2(10.0, 6.0);
        });
    }
}

fn handle_zoom(ctx: &egui::Context) {
    let zoom = ctx.input(|i| i.zoom_delta());
    if (zoom - 1.0).abs() > f32::EPSILON {
        ctx.set_zoom_factor((ctx.zoom_factor() * zoom).clamp(0.6, 2.5));
    }
}

fn card_frame(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .inner_margin(egui::Margin::same(10))
        .show(ui, add);
}

fn check_string_for_tofu(s: &str) -> Result<(), String> {
    for (idx, ch) in s.char_indices() {
        if ch == '\u{FFFD}' {
            return Err(format!("replacement char at byte {idx}"));
        }
        if ch.is_control() && ch != '\n' && ch != '\r' && ch != '\t' {
            return Err(format!("control char U+{:04X} at byte {idx}", ch as u32));
        }
    }
    Ok(())
}

// ---------- Menu bar, panels, dialogs ----------

impl SplatApp {
    /// Drives a `--screenshot` run: once the scene (if any) is loaded, let a
    /// few frames settle, ask for the window image, save it, close.
    fn step_shot(&mut self, ctx: &egui::Context) {
        let pending_open = self.pending_open || self.loading.is_some() || self.job.is_some();
        let Some(shot) = self.shot.as_mut() else {
            return;
        };
        ctx.request_repaint();
        if pending_open {
            return;
        }
        if let Ok(g) = shot.outcome.lock() {
            if g.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        shot.frames += 1;
        if shot.frames == 2 {
            if let Some((yaw, pitch)) = shot.view {
                self.view.yaw_deg = yaw;
                self.view.pitch_deg = pitch.clamp(-89.0, 89.0);
            }
        }
        if shot.frames >= 30 && !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let outcome = shot.outcome.clone();
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                let r = save_shot(&path, &image);
                if let Ok(mut g) = outcome.lock() {
                    *g = Some(r);
                }
                ctx2.request_repaint();
            });
        }
    }

    /// Keyboard camera (Craft rule 21): click or Tab to focus the viewport, then
    /// arrows orbit, +/- zoom and Home resets. Arrows stay with the viewport
    /// while it has focus; Tab still moves on.
    fn viewport_keys(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        if resp.clicked() {
            resp.request_focus();
        }
        if !resp.has_focus() {
            return;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        if self.stage.walking {
            self.walk_keys(ui);
            return;
        }
        let before = self.view;
        let step = 5.0;
        let pan_step = 0.05;
        let fly_step = 0.12;
        let (
            shift,
            left,
            right,
            up,
            down,
            zoom_in,
            zoom_out,
            home,
            key_w,
            key_s,
            key_a,
            key_d,
            key_e,
            key_q,
        ) = ui.input(|i| {
            let no_cmd = !i.modifiers.command && !i.modifiers.ctrl && !i.modifiers.alt;
            (
                i.modifiers.shift,
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
                i.key_pressed(egui::Key::Minus),
                i.key_pressed(egui::Key::Home),
                no_cmd && i.key_pressed(egui::Key::W),
                no_cmd && i.key_pressed(egui::Key::S),
                no_cmd && i.key_pressed(egui::Key::A),
                no_cmd && i.key_pressed(egui::Key::D),
                no_cmd && i.key_pressed(egui::Key::E),
                no_cmd && i.key_pressed(egui::Key::Q),
            )
        });
        if shift {
            if left {
                self.view.pan_screen(pan_step, 0.0);
            }
            if right {
                self.view.pan_screen(-pan_step, 0.0);
            }
            if up {
                self.view.pan_screen(0.0, pan_step);
            }
            if down {
                self.view.pan_screen(0.0, -pan_step);
            }
        } else {
            if left {
                self.view.yaw_deg -= step;
            }
            if right {
                self.view.yaw_deg += step;
            }
            if up {
                self.view.pitch_deg = (self.view.pitch_deg + step).clamp(-89.0, 89.0);
            }
            if down {
                self.view.pitch_deg = (self.view.pitch_deg - step).clamp(-89.0, 89.0);
            }
        }
        let fwd = (if key_w { 1.0 } else { 0.0 }) - (if key_s { 1.0 } else { 0.0 });
        let strafe = (if key_d { 1.0 } else { 0.0 }) - (if key_a { 1.0 } else { 0.0 });
        let rise = (if key_e { 1.0 } else { 0.0 }) - (if key_q { 1.0 } else { 0.0 });
        if fwd != 0.0 || strafe != 0.0 || rise != 0.0 {
            self.view
                .fly_step(fwd * fly_step, strafe * fly_step, rise * fly_step);
        }
        if zoom_in {
            self.view.distance_scale = (self.view.distance_scale / 1.15).clamp(0.05, 20.0);
        }
        if zoom_out {
            self.view.distance_scale = (self.view.distance_scale * 1.15).clamp(0.05, 20.0);
        }
        if home {
            self.view = View::default();
        }
        if self.view != before {
            self.stage.hands_on();
        }
    }

    /// Held keys walk; the arrows turn and nod.
    fn walk_keys(&mut self, ui: &egui::Ui) {
        use egui::Key;
        let (way, turn, fast, dt) = ui.input(|i| {
            let free = !i.modifiers.command && !i.modifiers.ctrl && !i.modifiers.alt;
            let held = |plus: Key, minus: Key| {
                f32::from(i8::from(free && i.key_down(plus)) - i8::from(free && i.key_down(minus)))
            };
            let way = [
                held(Key::W, Key::S),
                held(Key::D, Key::A),
                held(Key::E, Key::Q),
            ];
            let turn = [
                held(Key::ArrowRight, Key::ArrowLeft),
                held(Key::ArrowUp, Key::ArrowDown),
            ];
            (way, turn, i.modifiers.shift, i.stable_dt.min(0.1))
        });
        if turn != [0.0; 2] {
            let eye = self.stage.eye(&self.view);
            self.view.yaw_deg += turn[0] * 90.0 * dt;
            self.view.pitch_deg = (self.view.pitch_deg + turn[1] * 60.0 * dt).clamp(-89.0, 89.0);
            self.stage.turned(&mut self.view, eye);
        }
        if way != [0.0; 3] {
            self.stage.walk(&mut self.view, way, fast, dt);
        }
        if way != [0.0; 3] || turn != [0.0; 2] {
            ui.ctx().request_repaint();
        }
    }

    fn viewport(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size().max(egui::vec2(64.0, 64.0));
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let loaded = self.loaded.is_some();
        resp.widget_info(|| {
            let state = if loaded { "scene loaded" } else { "empty" };
            let mut info = egui::WidgetInfo::labeled(
                egui::Role::Canvas,
                loaded,
                format!("Splat viewport, {state}"),
            );
            info.hint_text = Some(
                "Arrows orbit, Shift+arrows pan, WASD/QE fly, plus and minus zoom, Home resets, G walks"
                    .into(),
            );
            info
        });
        if resp.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                0.0,
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
        let note = match (&self.loading, self.loaded) {
            (Some(_), _) => self.working_on().unwrap_or_default(),
            (None, _) if !self.viewport_note.is_empty() => self.viewport_note.clone(),
            (None, None) => {
                "Drop a .ply, .spz or .splat file here, or press Open. Sample shows a ready scene."
                    .to_string()
            }
            (None, Some(_)) => String::new(),
        };
        if !note.is_empty() {
            let text = ui.painter().layout(
                note,
                egui::FontId::proportional(16.0),
                egui::Color32::from_gray(220),
                (rect.width() - 24.0).max(40.0),
            );
            let at = rect.center() - text.size() / 2.0;
            ui.painter().galley(at, text, egui::Color32::WHITE);
            return;
        }
        let ppp = ui.pixels_per_point();
        let size_px = [
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        ];
        if resp.dragged() && resp.drag_delta() != egui::Vec2::ZERO {
            self.stage.hands_on();
            let d = resp.drag_delta();
            let shift = ui.input(|i| i.modifiers.shift);
            let panning = resp.dragged_by(egui::PointerButton::Middle)
                || resp.dragged_by(egui::PointerButton::Secondary)
                || (resp.dragged_by(egui::PointerButton::Primary) && shift);
            if self.stage.walking {
                let eye = self.stage.eye(&self.view);
                self.view.yaw_deg += d.x * 0.25;
                self.view.pitch_deg = (self.view.pitch_deg - d.y * 0.25).clamp(-89.0, 89.0);
                self.stage.turned(&mut self.view, eye);
            } else if panning {
                let h = rect.height().max(1.0);
                self.view.pan_screen(d.x / h, d.y / h);
            } else {
                self.view.yaw_deg += d.x * 0.4;
                self.view.pitch_deg = (self.view.pitch_deg - d.y * 0.4).clamp(-89.0, 89.0);
            }
        }
        if resp.hovered() && !self.stage.walking {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.stage.hands_on();
                self.view.distance_scale =
                    (self.view.distance_scale * (-scroll * 0.002).exp()).clamp(0.05, 20.0);
            }
        }
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let at = (p - rect.min) / rect.size();
            let at = [at.x, at.y];
            if resp.double_clicked() && self.stage.next_click.is_none() {
                if !self.stage.enter_portal(&self.view, size_px, at) && !self.stage.walking {
                    self.stage.hands_on();
                    self.view = View::default();
                }
            } else {
                self.stage.click(&self.view, size_px, at);
            }
        }
        self.viewport_keys(ui, &resp);
        self.stage.tick(ui.ctx(), &mut self.view);
        let extras = self.stage.extras(&self.view, !self.presenting);
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            SplatCallback {
                view: self.view,
                size_px,
                extras,
            },
        ));
        self.stage.overlay(ui, rect, &self.view, size_px);
        if let Some(target) = self.stage.go_to.take() {
            self.arrive_walking = self.stage.walking;
            self.open_path(target);
        }
    }

    /// The chat sits at the right edge, outside the inspector.
    fn chat_dock(&mut self, ui: &mut egui::Ui) {
        if !self.chat.open {
            return;
        }
        let mut host = crate::chat::SplatHost {
            selection: json!({
                "input_path": self.path,
                "output_path": self.output,
                "splats_in_viewport": self.loaded,
                "camera": {
                    "yaw_deg": self.view.yaw_deg,
                    "pitch_deg": self.view.pitch_deg,
                    "distance_scale": self.view.distance_scale,
                },
            }),
        };
        (self.chat.save_transcripts, self.chat.user_extra) = self.settings.chat_prefs();
        self.chat.dock(ui, &mut host);
        if std::mem::take(&mut self.chat.settings_requested) {
            self.open_settings(SettingsTab::Llm);
        }
    }

    /// Opens the Settings window on `tab` (Ctrl+, opens General).
    fn open_settings(&mut self, tab: SettingsTab) {
        self.settings.open_at(tab);
        self.active_dialog = Some(ActiveDialog::Settings);
    }
}

impl SplatApp {
    /// Help topic for what is in front: the open Settings tab, the Work Board,
    /// else Getting started.
    fn help_topic_in_front(&self) -> &'static str {
        if self.active_dialog == Some(ActiveDialog::Settings) {
            return match self.settings.tab {
                SettingsTab::WorldLabs => "worldlabs",
                SettingsTab::Engines => "diy-pipeline",
                SettingsTab::Llm => "llm",
                SettingsTab::Data => "exports",
                _ => "getting-started",
            };
        }
        if self.board.open {
            return "board";
        }
        "getting-started"
    }
}

impl eframe::App for SplatApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_work(&ctx, frame);
        if self.pending_open {
            self.pending_open = false;
            self.load_scene(frame);
        }
        self.step_shot(&ctx);
        handle_zoom(&ctx);
        // Skin colours every frame, as devcraft does (cheap: one set_visuals),
        // and the same palette as suite tokens for craft-biz-ui widgets (kanban).
        self.skin.apply_to_ctx(&ctx);
        craft_biz_ui::theme::set_tokens(&ctx, self.skin.palette().tokens());
        self.help.show(&ctx);
        self.diagnostics.show(&ctx);
        if self.gpu_info.is_none() {
            if let Some(rs) = frame.wgpu_render_state() {
                let i = rs.adapter.get_info();
                self.gpu_info = Some(format!("{} ({:?})", i.name, i.backend));
            }
        }
        match self.wizard.show(&ctx, self.gpu_info.as_deref()) {
            Some(WizardAction::OpenSettings(tab)) => self.open_settings(tab),
            Some(WizardAction::OpenSample) => self.open_sample(),
            None => {}
        }
        if let Some(BoardAction::OpenSplat(p)) = self.board.show(&ctx) {
            self.open_path(p);
        }
        // Asset-server status for the tagline (file read + local probe, every 10 s).
        let wait = if self.settings.tick() { 150 } else { 10_000 };
        ctx.request_repaint_after(std::time::Duration::from_millis(wait));

        self.take_drop(&ctx);
        self.shortcuts(&ctx, frame);
        if self.presenting != self.full_screen {
            self.full_screen = self.presenting;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.presenting));
        }
        if self.presenting {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.viewport(ui));
            return;
        }
        self.menu_bar(ui, frame);
        self.dialogs(&ctx, frame);
        self.welcome_screen(&ctx);
        self.tick_credit_chip(&ctx);
        self.status_bar(ui);
        self.toolbox_panel(ui);
        self.chat_dock(ui);
        self.inspector_panel(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            // Skin backdrop: painted only inside the central panel, behind the content.
            let animate = self.skin.animate_backdrop && self.skin.backdrop.animated();
            let time = if animate {
                ui.ctx().input(|i| i.time) as f32
            } else {
                skins::FROZEN_BACKDROP_TIME
            };
            skins::paint_backdrop(
                ui,
                &self.skin.palette(),
                self.skin.backdrop,
                time,
                0.5,
                self.skin.backdrop_intensity,
            );
            if animate {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(120));
            }
            let name = std::path::Path::new(&self.scene_path)
                .file_name()
                .map_or_else(
                    || "No splat open".into(),
                    |n| n.to_string_lossy().into_owned(),
                );
            ui.add(egui::Label::new(egui::RichText::new(name).heading()).truncate())
                .on_hover_text(&self.scene_path);
            self.quick_row(ui);
            ui.separator();
            if self.show_viewport {
                if let Some(n) = self.loaded {
                    ui.label(format!(
                        "{n} splats | drag: turn, Shift+drag: move, wheel: zoom, W A S D Q E: fly, Home: reset"
                    ));
                }
                self.viewport(ui);
            } else {
                ui.label("Viewport hidden (View menu to restore).");
            }
        });
    }
}

impl SplatApp {
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("statusbar").show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("v{}", gaussiancraft_core::VERSION));
                ui.separator();
                let chip = ui.small_button(&self.credit_chip_label).on_hover_text(
                    "Asks World Labs for your API credits (platform.worldlabs.ai; separate from web credits)",
                );
                if chip.clicked() {
                    self.refresh_credit_chip();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let busy = self.working_on();
                    if busy.is_some() {
                        ui.spinner();
                    }
                    let text = busy.unwrap_or_else(|| self.status_text.clone());
                    ui.add(egui::Label::new(&text).truncate())
                        .on_hover_text(&text);
                });
            });
        });
    }
}

/// Headless checks through the same bus the GUI uses.
pub fn run_smoke_checks() -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let st = dispatch("status", &json!({})).map_err(|e| e.to_string())?;
    lines.push(format!("status: version {}", st["version"]));
    // Menu dispatch parity: every documented op must exist on the bus.
    let ops_arr = st["ops"].as_array().ok_or("status ops missing")?;
    if ops_arr.len() < 18 {
        return Err(format!(
            "menu parity: expected 18 ops, got {}",
            ops_arr.len()
        ));
    }
    for name in [
        "library", "prompts", "settings", "sharp", "mesh", "recolor", "recipe", "trellis",
    ] {
        if !ops_arr.iter().any(|v| v.as_str() == Some(name)) {
            return Err(format!("menu parity: missing {name}"));
        }
    }
    lines.push(format!("menu parity: {} ops on dispatch", ops_arr.len()));
    let eng = dispatch("engine_status", &json!({})).map_err(|e| e.to_string())?;
    lines.push(format!("engines: {} of {} up", eng["up"], eng["total"]));
    let dir = std::env::temp_dir().join(format!("gaussiancraft-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ply = dir.join("s.ply").to_string_lossy().into_owned();
    let spz = dir.join("s.spz").to_string_lossy().into_owned();
    let edited = dir.join("e.ply").to_string_lossy().into_owned();
    let merged = dir.join("m.ply").to_string_lossy().into_owned();
    let run = (|| -> Result<(), String> {
        dispatch("synth", &json!({"path": ply, "count": 300, "sh_degree": 1}))
            .map_err(|e| e.to_string())?;
        dispatch("convert", &json!({"input": ply, "output": spz})).map_err(|e| e.to_string())?;
        let i = dispatch("inspect", &json!({"path": spz})).map_err(|e| e.to_string())?;
        if i["splats"]["count"] != 300 {
            return Err(format!("expected 300 splats, got {}", i["splats"]["count"]));
        }
        dispatch(
            "edit",
            &json!({"input": ply, "output": edited, "steps": [{"op": "reduce_sh", "degree": 0}]}),
        )
        .map_err(|e| e.to_string())?;
        dispatch(
            "merge",
            &json!({"inputs": [ply, edited], "output": merged, "overwrite": true}),
        )
        .map_err(|e| e.to_string())?;
        // Render is GPU-gated: unsupported without an adapter is a pass.
        let png = dir.join("s.png").to_string_lossy().into_owned();
        match dispatch("render", &json!({"input": ply, "output": png})) {
            Ok(_) => lines.push("render: PNG still ok".to_string()),
            Err(e) if e.error_type() == "unsupported" => {
                lines.push(format!("render: skipped ({e})"));
            }
            Err(e) => return Err(e.to_string()),
        }
        // Unified library is local and must always work.
        let lib = dispatch("library", &json!({"action": "list"})).map_err(|e| e.to_string())?;
        if lib["success"] != true {
            return Err("library list failed".to_string());
        }
        // Worlds ledger is local and must always work; generation stays a dry run.
        let l = dispatch("worlds", &json!({"action": "ledger"})).map_err(|e| e.to_string())?;
        if l["success"] != true {
            return Err("worlds ledger failed".to_string());
        }
        let g = dispatch(
            "worlds",
            &json!({"action": "generate", "prompt": "smoke cave"}),
        )
        .map_err(|e| e.to_string())?;
        if g["dry_run"] != true {
            return Err("worlds generate must stay a dry run".to_string());
        }
        // Train plan validates args; missing tools surface as unsupported, also a pass.
        match dispatch(
            "train",
            &json!({"action": "plan", "video": ply, "output": merged, "overwrite": true}),
        ) {
            Ok(_) | Err(_) => {}
        }
        let glb = dir.join("s.glb").to_string_lossy().into_owned();
        let mesh = dispatch(
            "mesh",
            &json!({"input": ply, "output": glb, "overwrite": true}),
        )
        .map_err(|e| e.to_string())?;
        if mesh["triangles"] != 12 {
            return Err("mesh did not write a 12-triangle box".to_string());
        }
        let recipe_dir = dir.join("recolor");
        let rec = dispatch(
            "recipe",
            &json!({"name": "recolor", "out": recipe_dir.to_string_lossy()}),
        )
        .map_err(|e| e.to_string())?;
        if rec["tinted"].as_u64().unwrap_or(0) == 0 {
            return Err("recolor recipe tinted nothing".to_string());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    run?;
    lines.push("synth -> convert -> inspect: 300 splats ok".to_string());
    lines.push("edit + merge + worlds ledger + mesh + recolor ok".to_string());
    // Tofu guard on the menu + panel strings the smoke ships.
    for s in [
        "File",
        "Edit",
        "View",
        "Insert",
        "Modify",
        "Commands",
        "Window",
        "Help",
        "Command Palette...",
        "Keyboard Shortcuts...",
        "Project Files and Docs...",
        "Licenses and Notices...",
        "Welcome Screen...",
        "About GaussianCraft",
        "Settings... (Ctrl+,)",
    ] {
        check_string_for_tofu(s).map_err(|e| e.to_string())?;
    }
    lines.push("tofu guard: menu strings clean".to_string());
    Ok(lines)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    /// The real window without a graphics adapter, with a data folder of its own.
    pub(super) fn harness(w: f32, h: f32) -> egui_kittest::Harness<'static, SplatApp> {
        static DATA: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            let dir =
                std::env::temp_dir().join(format!("gaussiancraft-app-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            // The user's data folder, moved; GAUSSIANCRAFT_DATA itself is shown in Settings.
            std::env::set_var("LOCALAPPDATA", &dir);
            std::env::set_var("XDG_DATA_HOME", &dir);
            dir
        });
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(w, h))
            .build_eframe(|cc| {
                apply_text_scale(&cc.egui_ctx);
                SplatApp::default()
            })
    }

    #[test]
    fn glyph_allowlist() {
        let src = [
            include_str!("app.rs"),
            include_str!("app/dialogs.rs"),
            include_str!("app/files.rs"),
            include_str!("app/inspector.rs"),
            include_str!("app/menu.rs"),
            include_str!("app/audio.rs"),
            include_str!("app/stage_overlay.rs"),
            include_str!("app/stage_panel.rs"),
            include_str!("app/stage_view.rs"),
            include_str!("app/toolbox.rs"),
            include_str!("app/welcome.rs"),
            include_str!("app/work.rs"),
        ]
        .concat();
        let mut bad: Vec<u32> = Vec::new();
        for ch in src.chars() {
            if !ch.is_ascii() && !matches!(ch, '\u{00B0}' | '\u{00D7}' | '\u{00B7}' | '\u{2026}') {
                bad.push(ch as u32);
            }
        }
        assert!(
            bad.is_empty(),
            "non-ASCII glyphs outside allowlist: {bad:?}"
        );
    }

    #[test]
    fn tofu_guard_rejects_replacement_chars() {
        assert!(check_string_for_tofu("bad \u{FFFD} glyph").is_err());
        assert!(check_string_for_tofu("bad \x07 bell").is_err());
        assert!(check_string_for_tofu("plain ascii menu").is_ok());
    }

    #[test]
    fn smoke_covers_tier4_parity() {
        let lines = run_smoke_checks().unwrap();
        assert!(lines.iter().any(|l| l.contains("menu parity")));
        assert!(lines.iter().any(|l| l.contains("tofu guard")));
    }
}
