//! The menu bar, the quick buttons, the keyboard shortcuts and the commands
//! they share. Every entry does what it says, or is not here.

use craft_biz_ui::skins::{self, SkinId};
use eframe::egui;
use serde_json::{json, Value};
use splat_view::View;

use super::files::Pick;
use super::{ActiveDialog, Section, SplatApp};
use crate::settings::Tab as SettingsTab;

/// Command palette entries: id, what it does.
pub(super) const COMMANDS: &[(&str, &str)] = &[
    ("open", "Open a splat file"),
    ("sample", "Open the sample scene"),
    (
        "save copy as",
        "Convert the open splat to .ply, .spz or .splat",
    ),
    ("inspect", "Count, bounds and other facts of the open splat"),
    ("render", "Save a PNG picture of the open splat"),
    ("edit", "Run the edit steps"),
    ("merge", "Join the files of the merge list"),
    ("mesh", "Write a box collider (GLB)"),
    ("recolor", "Tint near-grey splats"),
    ("reset camera", "Back to the first view"),
    ("walk", "Walk through the scene, or stop walking (G)"),
    ("tour", "Play the tour of the saved views, or stop it (T)"),
    ("film", "Save the tour as a film (MP4)"),
    ("full screen", "Only the scene, on the whole screen (F11)"),
    ("train plan", "Show what a training run would do"),
    ("train list", "List training jobs"),
    ("engines", "Look for the separate programs"),
    ("worlds ledger", "World Labs credits spent so far"),
    ("worlds credits", "Ask World Labs for the balance"),
    ("synth", "Write random splats for tests"),
    ("welcome", "Open the welcome screen"),
    ("settings", "Open the settings"),
];

/// Commands that match what was typed, in list order.
pub(super) fn matching(query: &str) -> Vec<(&'static str, &'static str)> {
    let q = query.trim().to_lowercase();
    COMMANDS
        .iter()
        .copied()
        .filter(|(id, label)| id.contains(&q) || label.to_lowercase().contains(&q))
        .collect()
}

/// A typed number: empty means "not set", anything else must be a number.
fn number(name: &str, text: &str) -> Result<Option<f64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(Some)
        .ok_or_else(|| format!("{name}: '{t}' is not a number (write decimals with a point)"))
}

impl SplatApp {
    pub(super) fn run_command(&mut self, id: &str, frame: &eframe::Frame) {
        match id {
            "open" => self.open_dialog(),
            "sample" => self.open_sample(),
            "save copy as" => self.save_as(),
            "inspect" => self.do_inspect(),
            "render" => self.do_render(),
            "edit" => self.do_edit_run(),
            "merge" => self.do_merge(),
            "mesh" => self.do_mesh(),
            "recolor" => self.do_recolor(),
            "reset camera" => self.reset_camera(),
            "walk" | "tour" | "full screen" if !self.stage.is_open() => {
                self.status_text = "Open a splat first (File > Open)".to_string();
            }
            "walk" => {
                let on = !self.stage.walking;
                self.stage.set_walking(on, &mut self.view);
            }
            "tour" => self.toggle_tour(),
            "film" => self.do_film(),
            "full screen" => self.presenting = true,
            "train plan" => self.train("plan"),
            "train list" => self.train("list"),
            "engines" => self.do_engines(),
            "worlds ledger" => self.worlds_action("ledger"),
            "worlds credits" => self.worlds_action("credits"),
            "synth" => self.do_synth(),
            "welcome" => self.welcome.start(),
            "settings" => self.open_settings(SettingsTab::General),
            "close" => self.close_scene(frame),
            _ => {}
        }
    }

    fn reset_camera(&mut self) {
        self.stage.hands_on();
        self.stage.walking = false;
        self.view = View::default();
    }

    fn train(&mut self, action: &str) {
        self.train_action = action.to_string();
        self.do_train();
    }

    fn worlds_action(&mut self, action: &str) {
        self.worlds.action = action.to_string();
        self.do_worlds();
    }

    pub(super) fn add_crop_step(&mut self) {
        self.edit_add(json!({"op": "crop", "min": self.crop_min, "max": self.crop_max, "invert": self.crop_invert}));
    }

    pub(super) fn add_prune_step(&mut self) {
        let parsed = (|| -> Result<Value, String> {
            let opacity = number("Smallest opacity", &self.prune_min_opacity)?;
            let scale = number("Largest size", &self.prune_max_scale)?;
            let radius = number("Floater radius", &self.prune_floater_radius)?;
            let neighbors = if self.prune_min_neighbors.trim().is_empty() {
                None
            } else {
                Some(
                    self.prune_min_neighbors
                        .trim()
                        .parse::<usize>()
                        .map_err(|_| "Min neighbors must be a positive integer".to_string())?,
                )
            };
            let mut step = json!({"op": "prune"});
            if let Some(v) = opacity {
                step["min_opacity"] = json!(v);
            }
            if let Some(v) = scale {
                step["max_scale"] = json!(v);
            }
            if let Some(v) = radius {
                step["floater_radius"] = json!(v);
            }
            if let Some(v) = neighbors {
                step["min_neighbors"] = json!(v);
            }
            Ok(step)
        })();
        match parsed {
            Ok(step) => self.edit_add(step),
            Err(e) => self.status_text = e,
        }
    }

    pub(super) fn add_opacity_step(&mut self) {
        match number("Opacity scale", &self.opacity_scale) {
            Ok(Some(v)) => self.edit_add(json!({"op": "opacity", "scale": v})),
            Ok(None) => self.status_text = "Opacity scale needs a positive number".to_string(),
            Err(e) => self.status_text = e,
        }
    }

    pub(super) fn add_color_step(&mut self) {
        let parsed = (|| -> Result<Value, String> {
            let mut step = json!({"op": "color"});
            if let Some(v) = number("Exposure", &self.color_exposure)? {
                step["exposure"] = json!(v);
            }
            if let Some(v) = number("Brightness", &self.color_brightness)? {
                step["brightness"] = json!(v);
            }
            if let Some(v) = number("Contrast", &self.color_contrast)? {
                step["contrast"] = json!(v);
            }
            if let Some(v) = number("Saturation", &self.color_saturation)? {
                step["saturation"] = json!(v);
            }
            if let Some(v) = number("Hue deg", &self.color_hue_deg)? {
                step["hue_deg"] = json!(v);
            }
            Ok(step)
        })();
        match parsed {
            Ok(step) => self.edit_add(step),
            Err(e) => self.status_text = e,
        }
    }

    pub(super) fn add_transform_step(&mut self) {
        let numbers = number("Scale", &self.tr_scale)
            .and_then(|scale| number("Degrees", &self.tr_deg).map(|deg| (scale, deg)));
        match numbers {
            Ok((scale, degrees)) => {
                let mut step = json!({"op": "transform", "translate": self.tr_translate});
                if let Some(v) = scale {
                    step["scale"] = json!(v);
                }
                if let Some(d) = degrees {
                    step["rotate"] = json!({"axis": self.tr_axis, "degrees": d});
                }
                self.edit_add(step);
            }
            Err(e) => self.status_text = e,
        }
    }

    pub(super) fn add_reduce_step(&mut self) {
        self.edit_add(json!({"op": "reduce_sh", "degree": self.reduce_degree}));
    }

    pub(super) fn add_decimate_step(&mut self) {
        let t = self.decimate_max_count.trim();
        match t.parse::<usize>() {
            Ok(n) if n > 0 => self.edit_add(json!({"op": "decimate", "max_count": n})),
            _ => self.status_text = "Max splats must be a positive integer".to_string(),
        }
    }

    pub(super) fn add_center_step(&mut self, mode: &str) {
        self.edit_add(json!({"op": "center", "mode": mode}));
    }

    pub(super) fn add_scale_to_size_step(&mut self) {
        match number("Target size", &self.scale_target_size) {
            Ok(Some(v)) if v > 0.0 => {
                self.edit_add(json!({"op": "scale_to_size", "target_size": v}))
            }
            Ok(_) => self.status_text = "Target size needs a positive number".to_string(),
            Err(e) => self.status_text = e,
        }
    }

    fn edit_add(&mut self, step: Value) {
        self.push_undo("edit step");
        self.edit_steps.push(step);
        self.show_toolbox = true;
        self.open_section = Some(Section::Edit);
        self.status_text = format!(
            "{} edit steps. Run edit writes the result to a new file.",
            self.edit_steps.len()
        );
    }

    pub(super) fn clear_steps(&mut self) {
        self.push_undo("clear edit steps");
        self.edit_steps.clear();
        self.status_text = "Edit steps cleared".to_string();
    }

    pub(super) fn show_all_panels(&mut self) {
        self.show_toolbox = true;
        self.show_viewport = true;
        self.show_inspector = true;
        self.show_engines = true;
        self.show_train = true;
        self.show_worlds = true;
        self.show_library = true;
        self.show_stage = true;
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::Panel::top("top_menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| self.file_menu(ui, frame));
                ui.menu_button("Edit", |ui| self.edit_menu(ui));
                ui.menu_button("View", |ui| self.view_menu(ui, frame));
                ui.menu_button("Insert", |ui| self.insert_menu(ui));
                ui.menu_button("Modify", |ui| self.modify_menu(ui));
                ui.menu_button("Commands", |ui| self.commands_menu(ui));
                ui.menu_button("Window", |ui| self.window_menu(ui));
                ui.menu_button("Help", |ui| self.help_menu(ui));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if skins::theme_toggle_button(ui, self.skin.skin == SkinId::DaylightStudio) {
                        self.skin.toggle_daylight();
                    }
                    // Secondary text colour: contrast-tested on every skin, light included.
                    let tagline = crate::settings::tagline(self.settings.server_port());
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tagline)
                                .color(self.skin.palette().text_secondary)
                                .small(),
                        )
                        .truncate(),
                    );
                });
            });
        });
    }

    fn file_menu(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        if ui.button("Open... (Ctrl+O)").clicked() {
            ui.close();
            self.open_dialog();
        }
        if ui.button("Open Sample Scene").clicked() {
            ui.close();
            self.open_sample();
        }
        ui.menu_button("Open Recent", |ui| {
            if self.recent.is_empty() {
                ui.label("nothing opened yet");
            }
            for r in self.recent.clone() {
                if ui.button(&r).clicked() {
                    ui.close();
                    self.open_path(r);
                }
            }
            ui.separator();
            if ui.button("Clear Recent Files").clicked() {
                self.recent.clear();
                ui.close();
            }
        });
        if ui.button("New Splat...").clicked() {
            self.active_dialog = Some(ActiveDialog::NewSplat);
            ui.close();
        }
        ui.separator();
        if ui.button("Save Copy (Ctrl+S)").clicked() {
            ui.close();
            self.do_convert();
        }
        if ui.button("Save Copy As... (Ctrl+Shift+S)").clicked() {
            ui.close();
            self.save_as();
        }
        if ui.button("Export Picture (PNG)... (Ctrl+E)").clicked() {
            ui.close();
            self.do_render();
        }
        ui.separator();
        if ui.button("Close Scene (Ctrl+W)").clicked() {
            ui.close();
            self.close_scene(frame);
        }
        if ui.button("Quit (Ctrl+Q)").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let note = "Brings back file fields and edit steps. Files on disk are not touched.";
        if ui.button("Undo (Ctrl+Z)").on_hover_text(note).clicked() {
            self.undo();
            ui.close();
        }
        if ui.button("Redo (Ctrl+Y)").on_hover_text(note).clicked() {
            self.redo();
            ui.close();
        }
        ui.separator();
        let some = !self.result.is_empty();
        if ui
            .add_enabled(some, egui::Button::new("Copy Result"))
            .clicked()
        {
            ui.ctx().copy_text(self.result.clone());
            self.status_text = "Result copied".to_string();
            ui.close();
        }
        if ui
            .add_enabled(some, egui::Button::new("Clear Result"))
            .clicked()
        {
            self.result.clear();
            self.result_file = None;
            ui.close();
        }
        ui.separator();
        if ui.button("Settings... (Ctrl+,)").clicked() {
            self.open_settings(SettingsTab::General);
            ui.close();
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        ui.checkbox(&mut self.show_viewport, "3D Viewport");
        ui.checkbox(&mut self.show_toolbox, "Toolbox");
        ui.checkbox(&mut self.show_inspector, "Inspector");
        ui.checkbox(&mut self.show_stage, "Stage Panel");
        ui.checkbox(&mut self.show_engines, "Programs Panel");
        ui.checkbox(&mut self.show_train, "Training Jobs Panel");
        ui.checkbox(&mut self.show_library, "Library Panel");
        ui.checkbox(&mut self.show_worlds, "World Labs Panel");
        ui.checkbox(&mut self.show_media, "Media Panel (Plex and Paintings)");
        if ui.button("Show All Panels").clicked() {
            self.show_all_panels();
            self.show_media = true;
            ui.close();
        }
        if ui.selectable_label(self.board.open, "Work Board").clicked() {
            self.board.toggle();
            ui.close();
        }
        ui.separator();
        if ui.button("Reset Camera (Home)").clicked() {
            self.reset_camera();
            ui.close();
        }
        for (label, id) in [
            ("Walk (G)", "walk"),
            ("Tour (T)", "tour"),
            ("Film (MP4)...", "film"),
            ("Full Screen (F11)", "full screen"),
        ] {
            if ui.button(label).clicked() {
                ui.close();
                self.run_command(id, frame);
            }
        }
        ui.menu_button("Skin", |ui| {
            for skin in SkinId::ALL {
                if ui
                    .selectable_label(self.skin.skin == skin, skin.label())
                    .clicked()
                {
                    self.skin.select(skin);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Toggle light / dark").clicked() {
                self.skin.toggle_daylight();
                ui.close();
            }
            if ui.button("More in Settings > Appearance...").clicked() {
                self.open_settings(SettingsTab::Appearance);
                ui.close();
            }
        });
    }

    fn insert_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Add Splats to Merge...").clicked() {
            ui.close();
            self.merge_dialog();
        }
        if ui.button("Add Training Video...").clicked() {
            ui.close();
            self.footage_dialog(false);
        }
        if ui.button("Add Training Photo Folder...").clicked() {
            ui.close();
            self.footage_dialog(true);
        }
    }

    fn modify_menu(&mut self, ui: &mut egui::Ui) {
        ui.label("Add a step with the toolbox values:");
        if ui.button("Crop Box").clicked() {
            self.add_crop_step();
            ui.close();
        }
        if ui.button("Prune Faint or Large Splats").clicked() {
            self.add_prune_step();
            ui.close();
        }
        if ui.button("Move, Turn, Scale").clicked() {
            self.add_transform_step();
            ui.close();
        }
        if ui.button("Reduce View-Dependent Colour (SH)").clicked() {
            self.add_reduce_step();
            ui.close();
        }
        ui.separator();
        if ui.button("Clear Edit Steps").clicked() {
            self.clear_steps();
            ui.close();
        }
        if ui.button("Run Edit...").clicked() {
            ui.close();
            self.do_edit_run();
        }
    }

    fn commands_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Inspect").clicked() {
            self.do_inspect();
            ui.close();
        }
        if ui.button("Build Box Collider (GLB)").clicked() {
            self.do_mesh();
            ui.close();
        }
        if ui.button("Recolor Grey Splats...").clicked() {
            ui.close();
            self.do_recolor();
        }
        ui.separator();
        if ui.button("Plan Training Job").clicked() {
            self.train("plan");
            ui.close();
        }
        if ui.button("List Training Jobs").clicked() {
            self.train("list");
            ui.close();
        }
        if ui.button("Cancel Training Job").clicked() {
            self.train("cancel");
            ui.close();
        }
        ui.separator();
        if ui.button("Check World Labs Credits").clicked() {
            self.worlds_action("credits");
            ui.close();
        }
    }

    fn window_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Reset Layout").clicked() {
            self.show_all_panels();
            self.show_media = false;
            self.status_text = "Layout reset".to_string();
            ui.close();
        }
        ui.checkbox(&mut self.chat.open, "Chat (Ctrl+J)");
        if ui.button("LLM & Chat Settings...").clicked() {
            self.open_settings(SettingsTab::Llm);
            ui.close();
        }
    }

    fn help_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Help Topics... (F1)").clicked() {
            let topic = self.help_topic_in_front();
            self.help.open_at(topic);
            ui.close();
        }
        if ui.button("Welcome Screen...").clicked() {
            self.welcome.start();
            ui.close();
        }
        if ui.button("User Guide...").clicked() {
            let url = gaussiancraft_user_guide_url();
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            ui.close();
        }
        if ui.button("Setup...").clicked() {
            self.wizard.start();
            ui.close();
        }
        if ui.button("Command Palette... (Ctrl+K)").clicked() {
            self.open_palette();
            ui.close();
        }
        for (label, dialog) in [
            ("Keyboard Shortcuts...", ActiveDialog::KeyboardShortcuts),
            ("Project Files and Docs...", ActiveDialog::ProjectDocs),
            ("Licenses and Notices...", ActiveDialog::LicensesNotices),
        ] {
            if ui.button(label).clicked() {
                self.active_dialog = Some(dialog);
                ui.close();
            }
        }
        if ui.button("Diagnostics...").clicked() {
            self.diagnostics.open_now();
            ui.close();
        }
        ui.separator();
        if ui.button("About GaussianCraft").clicked() {
            self.active_dialog = Some(ActiveDialog::About);
            ui.close();
        }
    }

    pub(super) fn open_palette(&mut self) {
        self.palette_query.clear();
        self.active_dialog = Some(ActiveDialog::CommandPalette);
    }

    /// The buttons above the viewport. They wrap, so none is ever cut off.
    pub(super) fn quick_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (label, id) in [
                ("Open...", "open"),
                ("Sample", "sample"),
                ("Save copy as...", "save copy as"),
                ("Picture...", "render"),
                ("Inspect", "inspect"),
            ] {
                if ui.button(label).clicked() {
                    match id {
                        "open" => self.open_dialog(),
                        "sample" => self.open_sample(),
                        "save copy as" => self.save_as(),
                        "render" => self.do_render(),
                        _ => self.do_inspect(),
                    }
                }
            }
            if ui.button("New splat...").clicked() {
                self.active_dialog = Some(ActiveDialog::NewSplat);
            }
            if ui.button("Commands (Ctrl+K)").clicked() {
                self.open_palette();
            }
        });
    }

    pub(super) fn shortcuts(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        // Shift first: a plain shortcut would also match with Shift held.
        let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        let pressed = |m: Modifiers, k: Key| {
            ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)))
        };
        if pressed(shift, Key::S) {
            self.save_as();
        }
        for (key, id) in [
            (Key::O, "open"),
            (Key::E, "render"),
            (Key::W, "close"),
            (Key::Comma, "settings"),
        ] {
            if pressed(Modifiers::COMMAND, key) {
                self.run_command(id, frame);
            }
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            self.do_convert();
        }
        if pressed(Modifiers::COMMAND, Key::K) {
            self.open_palette();
        }
        if pressed(Modifiers::COMMAND, Key::J) {
            self.chat.open = !self.chat.open;
        }
        if pressed(Modifiers::COMMAND, Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if pressed(Modifiers::NONE, Key::F1) {
            let topic = self.help_topic_in_front();
            self.help.open_at(topic);
        }
        if pressed(Modifiers::NONE, Key::F11) {
            self.presenting = !self.presenting && self.stage.is_open();
        }
        // A text field undoes its own typing.
        if !ctx.egui_wants_keyboard_input() {
            for (key, id) in [(Key::G, "walk"), (Key::T, "tour")] {
                if self.stage.is_open() && pressed(Modifiers::NONE, key) {
                    self.run_command(id, frame);
                }
            }
            if self.stage.is_open() && pressed(Modifiers::NONE, Key::M) {
                self.stage.sound_on = !self.stage.sound_on;
            }
            if pressed(Modifiers::COMMAND, Key::Z) {
                self.undo();
            }
            if pressed(Modifiers::COMMAND, Key::Y) {
                self.redo();
            }
        }
        if !self.welcome.open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            // One thing at a time: a click that is waited for, the full screen.
            if self.stage.next_click.take().is_some() {
                self.stage.measured.clear();
            } else if self.presenting {
                self.presenting = false;
            } else {
                self.active_dialog = None;
            }
        }
    }

    pub(super) fn do_convert(&mut self) {
        if self.path.trim().is_empty() {
            self.save_as();
        } else if let Some((out, overwrite)) = self.output_or_ask(Pick::SaveSplat) {
            self.convert_to(out, overwrite);
        }
    }
}

fn gaussiancraft_user_guide_url() -> String {
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                let candidate = d.join("docs").join("guide").join("index.md");
                if candidate.is_file() {
                    let normalized = candidate.to_string_lossy().replace('\\', "/");
                    return format!("file:///{normalized}");
                }
                dir = d.parent();
            } else {
                break;
            }
        }
    }
    "https://github.com/sandraschi/gaussiancraft/blob/master/docs/guide/index.md".to_string()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::super::tests::harness;
    use super::*;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn a_typed_number_that_is_none_adds_no_step() {
        let mut app = SplatApp {
            prune_min_opacity: "0,5".to_string(),
            ..SplatApp::default()
        };
        app.add_prune_step();
        assert!(app.edit_steps.is_empty());
        assert!(app.status_text.contains("0,5"));
        app.prune_min_opacity = "0.5".to_string();
        app.add_prune_step();
        assert_eq!(
            app.edit_steps,
            vec![json!({"op": "prune", "min_opacity": 0.5})]
        );
        app.undo();
        assert!(app.edit_steps.is_empty(), "undo takes the step back");
        app.redo();
        assert_eq!(app.edit_steps.len(), 1);
    }

    #[test]
    fn every_palette_command_is_carried_out() {
        // The ones that open a system dialog or need the network are left out.
        for (id, _) in COMMANDS {
            if ["open", "sample", "worlds credits"].contains(id) {
                continue;
            }
            let mut app = SplatApp::default();
            let before = (app.status_text.clone(), app.view.yaw_deg);
            app.view.yaw_deg = 40.0;
            app.run_command(id, &eframe::Frame::_new_kittest());
            let done = app.status_text != before.0
                || app.view.yaw_deg == 0.0
                || app.welcome.open
                || app.active_dialog.is_some();
            assert!(done, "'{id}' does nothing");
        }
    }

    /// The harness itself fails when a field has no name for screen readers.
    #[test]
    fn every_field_in_every_panel_has_a_name() {
        let mut ui = harness(1400.0, 900.0);
        ui.state_mut().show_media = true;
        for section in [
            Section::Edit,
            Section::Merge,
            Section::Picture,
            Section::Convert,
            Section::Collider,
            Section::Photo,
            Section::Synth,
        ] {
            ui.state_mut().open_section = Some(section);
            ui.run_steps(2);
        }
        for action in ["generate", "status", "gallery", "delete", "fetch"] {
            for kind in ["text", "image", "multi-image"] {
                ui.state_mut().worlds.action = action.to_string();
                ui.state_mut().worlds.kind = kind.to_string();
                ui.run_steps(2);
            }
        }
        ui.get_by_label("Write random splats");
    }

    #[test]
    fn the_quick_buttons_fit_in_every_window_size() {
        for (w, h) in [(1400.0, 900.0), (1100.0, 700.0), (820.0, 560.0)] {
            let mut ui = harness(w, h);
            ui.run_steps(4);
            let viewport = ui.get_by_label_contains("Splat viewport").rect();
            assert!(viewport.width() >= 150.0 && viewport.height() >= 100.0);
            for label in [
                "Open...",
                "Sample",
                "Save copy as...",
                "Picture...",
                "New splat...",
                "Commands (Ctrl+K)",
            ] {
                let r = ui.get_by_label(label).rect();
                assert!(
                    r.left() >= viewport.left() - 1.0 && r.right() <= viewport.right() + 1.0,
                    "{label} {r:?} is cut off at {w}x{h}, there is {viewport:?}"
                );
                assert!(r.bottom() <= viewport.top() + 1.0, "{label} at {w}x{h}");
            }
        }
    }

    #[test]
    fn no_button_of_the_toolbox_is_cut_off() {
        for (section, labels) in [
            (
                Section::Edit,
                &[
                    "Add crop step",
                    "Add prune step",
                    "Add opacity step",
                    "Add colour step",
                    "Add transform step",
                    "Add reduce step",
                    "Clear",
                ][..],
            ),
            (
                Section::Collider,
                &["Build box collider (GLB)", "Surface mesh (STL)", "Recolor"][..],
            ),
        ] {
            let mut ui = harness(1280.0, 1600.0);
            ui.state_mut().open_section = Some(section);
            ui.run_steps(30);
            let edge = ui.get_by_label_contains("Splat viewport").rect().left();
            for label in labels {
                let r = ui.get_by_label(label).rect();
                assert!(r.right() <= edge, "{label} {r:?} is cut off at {edge}");
            }
        }
    }

    #[test]
    fn the_new_edit_fields_give_steps_that_run() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.ply"), dir.path().join("b.ply"));
        let r = gaussiancraft_core::dispatch(
            "synth",
            &json!({"path": a, "count": 200, "sh_degree": 1}),
        );
        assert!(r.is_ok(), "{r:?}");
        let mut ui = harness(1280.0, 1600.0);
        ui.state_mut().open_section = Some(Section::Edit);
        ui.run_steps(30);
        for (field, text) in [
            ("Floater radius", "1000"),
            ("Min neighbors", "3"),
            ("Opacity scale", "0.5"),
            ("Exposure", "-1"),
            ("Hue deg", "20"),
        ] {
            let node = ui.get_by_role_and_label(egui::accesskit::Role::TextInput, field);
            node.focus();
            node.type_text(text);
            ui.run_steps(2);
        }
        for button in ["Add prune step", "Add opacity step", "Add colour step"] {
            ui.get_by_label(button).click();
            ui.run_steps(2);
        }
        let steps = ui.state().edit_steps.clone();
        assert_eq!(
            steps,
            [
                json!({"op": "prune", "floater_radius": 1000.0, "min_neighbors": 3}),
                json!({"op": "opacity", "scale": 0.5}),
                json!({"op": "color", "exposure": -1.0, "hue_deg": 20.0}),
            ]
        );
        let r =
            gaussiancraft_core::dispatch("edit", &json!({"input": a, "output": b, "steps": steps}));
        assert!(r.is_ok(), "{r:?}");
    }

    #[test]
    fn enter_runs_the_first_match_of_the_palette() {
        let mut ui = harness(1200.0, 800.0);
        ui.state_mut().open_palette();
        ui.state_mut().palette_query = "random splats".to_string();
        assert_eq!(matching("random splats")[0].0, "synth");
        ui.state_mut().palette_query = "welcome".to_string();
        ui.run_steps(3);
        ui.key_press(egui::Key::Enter);
        ui.run_steps(3);
        assert!(ui.state().welcome.open);
        assert!(ui.state().active_dialog.is_none());
    }
}
