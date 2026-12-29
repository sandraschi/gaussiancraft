//! The Help windows, the command palette and the questions.

use eframe::egui;

use super::menu;
use super::{ActiveDialog, Section, SplatApp};
use crate::panels::new_splat::{self, NewSplatChoice};
use crate::settings::{SettingsEvent, Tab as SettingsTab};

impl SplatApp {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.download_question(ctx);
        let dlg = self.active_dialog;
        if dlg == Some(ActiveDialog::CommandPalette) {
            egui::Window::new("Command Palette (Ctrl+K)")
                .collapsible(false)
                .resizable(true)
                .show(ctx, |ui| {
                    let typed = ui.text_edit_singleline(&mut self.palette_query);
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !typed.has_focus() && !enter {
                        typed.request_focus();
                    }
                    ui.small("Type to filter. Enter runs the first command.");
                    let found = menu::matching(&self.palette_query);
                    let mut run = found.first().map(|c| c.0).filter(|_| enter);
                    for (id, label) in found {
                        if ui.button(format!("{id} - {label}")).clicked() {
                            run = Some(id);
                        }
                    }
                    if let Some(id) = run {
                        self.active_dialog = None;
                        self.run_command(id, frame);
                    }
                    if ui.button("Close (Esc)").clicked() {
                        self.active_dialog = None;
                    }
                });
        }
        if dlg == Some(ActiveDialog::KeyboardShortcuts) {
            egui::Window::new("Keyboard Shortcuts").show(ctx, |ui| {
                for (k, v) in [
                    ("Ctrl+O", "Open a splat"),
                    ("Ctrl+S", "Save a copy (asks when no output is set)"),
                    ("Ctrl+Shift+S", "Save a copy as..."),
                    ("Ctrl+E", "Save a picture (PNG)"),
                    ("Ctrl+W", "Close the scene"),
                    ("Ctrl+Q", "Quit"),
                    ("Ctrl+K", "Command palette"),
                    ("Ctrl+J", "Chat"),
                    ("F1", "Help"),
                    ("Ctrl+Z / Ctrl+Y", "Undo / redo fields and edit steps"),
                    ("Ctrl+,", "Settings"),
                    ("Ctrl+wheel", "Make the whole window larger or smaller"),
                    ("Drag, arrow keys", "Turn the scene"),
                    ("Right/middle/Shift-drag, Shift+arrows", "Pan the camera"),
                    (
                        "W/A/S/D, Q/E (viewport focus)",
                        "Fly forward/back/strafe/up/down",
                    ),
                    ("Wheel, + and -", "Zoom the scene"),
                    ("Double-click, Home", "Reset the camera"),
                ] {
                    ui.monospace(format!("{k:22} {v}"));
                }
                if ui.button("Close").clicked() {
                    self.active_dialog = None;
                }
            });
        }
        if dlg == Some(ActiveDialog::ProjectDocs) {
            egui::Window::new("Project Files and Docs").show(ctx, |ui| {
                ui.label("These open in your web browser:");
                for (label, page) in [
                    ("Project page and readme", ""),
                    ("Releases", "/releases"),
                    ("What changed", "/blob/master/CHANGELOG.md"),
                    ("Report a problem", "/issues"),
                ] {
                    ui.hyperlink_to(label, format!("https://github.com/sandraschi/gaussiancraft{page}"));
                }
                ui.small("Keys: Settings > World Labs, or `gaussiancraft-cli secret set worlds`. Stored values are never shown.");
                if ui.button("Close").clicked() {
                    self.active_dialog = None;
                }
            });
        }
        if dlg == Some(ActiveDialog::LicensesNotices) {
            egui::Window::new("Licenses and Notices").show(ctx, |ui| {
                ui.label("GaussianCraft: MIT OR Apache-2.0. 100% Safe Rust in L3 (forbid unsafe).");
                ui.label("Crates: splat-formats, splat-ops, splat-view (wgpu-3dgs-viewer 0.8), splat-worlds, splat-train, craft-secrets, gaussiancraft-core, gaussiancraft-mcp, gaussiancraft-app.");
                ui.label("Third-party: eframe/egui 0.37, wgpu 30, serde_json, clap, reqwest (rustls), keyring, png, pollster.");
                ui.label("SPZ layout verified against the reference `spz` crate; no code copied.");
                if ui.button("Close").clicked() {
                    self.active_dialog = None;
                }
            });
        }
        if dlg == Some(ActiveDialog::About) {
            egui::Window::new("About GaussianCraft").show(ctx, |ui| {
                ui.heading("GaussianCraft");
                ui.label(format!("Version {}", gaussiancraft_core::VERSION));
                ui.label("Views, edits and converts Gaussian splats, on this computer.");
                ui.label("Making new splats needs separate programs or a World Labs account.");
                ui.label(concat!("Commit ", env!("GAUSSIANCRAFT_COMMIT")));
                if ui.button("Close").clicked() {
                    self.active_dialog = None;
                }
            });
        }
        if dlg == Some(ActiveDialog::Settings)
            && self.settings.show(ctx, &mut self.skin) == SettingsEvent::Close
        {
            self.active_dialog = None;
        }
        if dlg == Some(ActiveDialog::NewSplat) {
            match new_splat::show(ctx) {
                NewSplatChoice::None => {}
                NewSplatChoice::Close => self.active_dialog = None,
                NewSplatChoice::DiyTrainVideoOrPhotos { use_glomap } => {
                    self.show_inspector = true;
                    self.show_train = true;
                    self.train_action = "plan".to_string();
                    self.train_sfm = if use_glomap { "glomap" } else { "colmap" }.to_string();
                    self.status_text =
                        "Choose a video or a photo folder in the Training jobs panel".to_string();
                    self.active_dialog = None;
                }
                NewSplatChoice::DiySharpPhoto => {
                    self.show_toolbox = true;
                    self.open_section = Some(Section::Photo);
                    self.status_text = "Choose the photo in the toolbox".to_string();
                    self.active_dialog = None;
                }
                NewSplatChoice::WorldLabs { kind } => {
                    self.show_inspector = true;
                    self.show_worlds = true;
                    self.worlds.action = "generate".to_string();
                    self.worlds.kind = kind.to_string();
                    self.status_text =
                        format!("The World Labs panel is set to {kind}; it plans first and spends nothing yet");
                    self.active_dialog = None;
                }
                NewSplatChoice::OpenSettingsWorldLabs => {
                    self.open_settings(SettingsTab::WorldLabs);
                }
                NewSplatChoice::OpenSettingsEngines => {
                    self.open_settings(SettingsTab::Engines);
                }
            }
        }
    }

    /// Nothing is ever downloaded without this yes.
    fn download_question(&mut self, ctx: &egui::Context) {
        if self.ask_download.is_none() {
            return;
        }
        let mut answer = None;
        egui::Window::new("Download splat-transform?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label("This format is converted by a separate program, splat-transform by PlayCanvas (MIT licence). It is not installed on this computer.");
                ui.label(format!(
                    "If you say yes, bunx downloads {} from the npm registry and runs it. Your splat file is not sent anywhere.",
                    gaussiancraft_core::ops::SPLAT_TRANSFORM_PACKAGE
                ));
                ui.horizontal(|ui| {
                    if ui.button("Download and convert").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("No").clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.download_allowed(yes);
        }
    }
}
