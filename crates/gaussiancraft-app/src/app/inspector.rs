//! The inspector: facts about the open scene, programs, training, library.

use eframe::egui;
use serde_json::json;

use super::files::{path_row, Pick};
use super::{card_frame, SplatApp};
use crate::panels::library;
use crate::panels::media::{self, MediaUiEvent};
use crate::panels::worlds::{self, WorldsPanelState, WorldsUiEvent};
use crate::settings::Tab as SettingsTab;

impl SplatApp {
    pub(super) fn inspector_panel(&mut self, ui: &mut egui::Ui) {
        if !self.show_inspector {
            return;
        }
        let widest = (ui.available_width() * 0.45).max(180.0);
        egui::Panel::right("inspector")
            .default_size(widest.min(340.0))
            .max_size(widest)
            .show(ui, |ui| {
                ui.heading("Inspector");
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.inspector(ui));
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        card_frame(ui, |ui| {
            ui.label(egui::RichText::new("Scene").strong());
            if let Some(n) = self.loaded {
                ui.label(format!("{n} splats in the viewport"));
            } else {
                ui.label("no scene open");
            }
            if let Some(v) = self.last_inspect.clone() {
                let count = v
                    .get("splats")
                    .and_then(|s| s.get("count"))
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                let sh = v
                    .get("splats")
                    .and_then(|s| s.get("sh_degree"))
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                ui.label(format!("inspected: count {count}, sh {sh}"));
                if let Some(bb_min) = v.get("splats").and_then(|s| s.get("bbox_min")) {
                    ui.monospace(format!("bbox_min {bb_min}"));
                }
                if let Some(bb_max) = v.get("splats").and_then(|s| s.get("bbox_max")) {
                    ui.monospace(format!("bbox_max {bb_max}"));
                }
            } else {
                ui.label("Inspect shows count, size and colour data.");
            }
        });
        if self.show_stage {
            card_frame(ui, |ui| self.stage_panel(ui));
        }
        if self.show_engines {
            card_frame(ui, |ui| {
                ui.label(egui::RichText::new("Separate programs").strong());
                ui.small(
                    "For training and photo to 3D. This only looks for them; nothing is started.",
                );
                if ui.button("Look for programs").clicked() {
                    self.do_engines();
                }
            });
        }
        if self.show_train {
            card_frame(ui, |ui| {
                ui.label(egui::RichText::new("Training jobs").strong());
                ui.horizontal(|ui| {
                    let label = ui.label("action");
                    egui::ComboBox::from_id_salt("train_action")
                        .selected_text(self.train_action.clone())
                        .show_ui(ui, |ui| {
                            for a in ["plan", "start", "status", "log", "cancel", "list"] {
                                ui.selectable_value(&mut self.train_action, a.to_string(), a);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    let label = ui.label("sfm");
                    egui::ComboBox::from_id_salt("train_sfm")
                        .selected_text(self.train_sfm.clone())
                        .show_ui(ui, |ui| {
                            for s in ["colmap", "glomap"] {
                                ui.selectable_value(&mut self.train_sfm, s.to_string(), s);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                });
                ui.small("Needs FFmpeg, COLMAP and Brush. Fill in one of the first three.");
                path_row(ui, "Video:", &mut self.train_video, Pick::OpenVideo);
                path_row(ui, "Photo folder:", &mut self.train_images, Pick::Folder);
                path_row(ui, "Dataset folder:", &mut self.train_dataset, Pick::Folder);
                path_row(
                    ui,
                    "Output (.ply or .spz):",
                    &mut self.train_output,
                    Pick::SaveSplat,
                );
                ui.horizontal(|ui| {
                    let label = ui.label("Job");
                    ui.add(egui::TextEdit::singleline(&mut self.train_job_id).desired_width(90.0))
                        .labelled_by(label.id);
                    let label = ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.train_name).desired_width(90.0))
                        .labelled_by(label.id);
                });
                if ui.button("Run train action").clicked() {
                    self.do_train();
                }
                ui.small("A started job goes on when this window is closed; status and log show how far it is.");
            });
        }
        if self.show_library {
            card_frame(ui, |ui| {
                if let Some(chosen) = library::show(ui, &mut self.library) {
                    self.open_path(chosen);
                }
            });
        }
        if self.show_worlds {
            card_frame(ui, |ui| match worlds::show(ui, &mut self.worlds) {
                WorldsUiEvent::None => {}
                WorldsUiEvent::OpenSettings => self.open_settings(SettingsTab::WorldLabs),
                WorldsUiEvent::RunAction => self.do_worlds(),
                WorldsUiEvent::PromptHelper(args) => self.run_op("prompts", args),
                WorldsUiEvent::QuickGet(id) => {
                    self.worlds.world_id = id.clone();
                    self.do_worlds_args(json!({"action": "get", "world_id": id}));
                }
                WorldsUiEvent::QuickFetch(id) => {
                    self.worlds.world_id = id.clone();
                    let args = WorldsPanelState::fetch_args_for(&id, &self.worlds.dest);
                    self.do_worlds_args(args);
                }
                WorldsUiEvent::GalleryFetch { url, name } => {
                    self.do_worlds_args(
                        json!({"action": "gallery_fetch", "url": url, "name": name}),
                    );
                }
            });
        }
        if self.show_media {
            card_frame(ui, |ui| {
                if let MediaUiEvent::Dispatch { op, args } = media::show(ui, &mut self.media) {
                    self.push_undo(op);
                    self.run_op(op, args);
                }
            });
        }
        if !self.result.is_empty() {
            card_frame(ui, |ui| {
                ui.label(egui::RichText::new(self.result_title.clone()).strong());
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.monospace(&self.result);
                    });
                if let Some(p) = self.result_file.clone() {
                    if ui.button("Open result").on_hover_text(&p).clicked() {
                        self.open_path(p);
                    }
                }
                if ui.button("Copy result").clicked() {
                    ui.ctx().copy_text(self.result.clone());
                }
            });
        }
    }
}
