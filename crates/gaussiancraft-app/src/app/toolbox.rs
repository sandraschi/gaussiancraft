//! The toolbox at the left: files in and out, edit steps, merge, picture.

use eframe::egui;

use super::files::{path_row, Pick};
use super::{Section, SplatApp};

fn three(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        let name = ui.label(label);
        for x in v {
            ui.add(egui::DragValue::new(x).speed(0.1))
                .labelled_by(name.id);
        }
    });
}

fn short_text(ui: &mut egui::Ui, label: &str, text: &mut String) {
    ui.horizontal(|ui| {
        let name = ui.label(label);
        ui.add(egui::TextEdit::singleline(text).desired_width(60.0))
            .labelled_by(name.id);
    });
}

impl SplatApp {
    /// A foldable part of the toolbox; opened once when a menu entry points at it.
    fn section(
        &mut self,
        ui: &mut egui::Ui,
        section: Section,
        add: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let open = (self.open_section == Some(section)).then_some(true);
        if open.is_some() {
            self.open_section = None;
        }
        egui::CollapsingHeader::new(section.title())
            .open(open)
            .show(ui, |ui| add(self, ui));
    }

    pub(super) fn toolbox_panel(&mut self, ui: &mut egui::Ui) {
        if !self.show_toolbox {
            return;
        }
        let widest = (ui.available_width() * 0.36).max(180.0);
        egui::Panel::left("toolbox")
            .default_size(widest.min(300.0))
            .max_size(widest)
            .show(ui, |ui| {
                ui.heading("Toolbox");
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.toolbox(ui));
            });
    }

    fn toolbox(&mut self, ui: &mut egui::Ui) {
        if path_row(ui, "Splat file:", &mut self.path, Pick::OpenSplat) {
            let p = std::mem::take(&mut self.path);
            self.open_path(p);
        }
        if ui.button("Open this file").clicked() {
            self.pending_open = true;
        }
        if path_row(
            ui,
            "Output (empty: ask):",
            &mut self.output,
            Pick::SaveSplat,
        ) {
            self.overwrite = std::path::Path::new(&self.output).exists();
        }
        ui.checkbox(&mut self.overwrite, "Replace an existing output file");
        ui.separator();
        self.section(ui, Section::Edit, Self::edit_section);
        self.section(ui, Section::Merge, |app, ui| {
            let label = ui.label("Files to join (2 to 64), one path per line:");
            ui.text_edit_multiline(&mut app.merge_inputs)
                .labelled_by(label.id);
            ui.horizontal(|ui| {
                if ui.button("Add files...").clicked() {
                    app.merge_dialog();
                }
                if ui.button("Clear").clicked() {
                    app.merge_inputs.clear();
                }
            });
            if ui.button("Run merge").clicked() {
                app.do_merge();
            }
        });
        self.section(ui, Section::Picture, |app, ui| {
            if path_row(
                ui,
                "Picture file (empty: ask):",
                &mut app.render_output,
                Pick::SavePng,
            ) {
                app.overwrite = std::path::Path::new(&app.render_output).exists();
            }
            ui.horizontal(|ui| {
                let label = ui.label("Width");
                ui.add(egui::DragValue::new(&mut app.render_width).range(16..=4096))
                    .labelled_by(label.id);
                let label = ui.label("Height");
                ui.add(egui::DragValue::new(&mut app.render_height).range(16..=4096))
                    .labelled_by(label.id);
            });
            ui.checkbox(&mut app.render_transparent, "Transparent background");
            if ui.button("Save picture").clicked() {
                app.do_render();
            }
            ui.small("The picture is taken from where the viewport looks now.");
        });
        self.section(ui, Section::Convert, |app, ui| {
            if ui.button("Convert to the output file").clicked() {
                app.do_convert();
            }
            ui.small("The ending decides the format: .ply, .compressed.ply, .spz or .splat. The endings .sog, .ksplat and .glb need the separate program splat-transform.");
        });
        self.section(ui, Section::Collider, |app, ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Build box collider (GLB)").clicked() {
                    app.do_mesh();
                }
                if ui.button("Surface mesh (STL)").clicked() {
                    app.do_surface_mesh("stl");
                }
                if ui.button("Surface mesh (3MF)").clicked() {
                    app.do_surface_mesh("3mf");
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.mesh_keep_largest, "Keep largest solid");
                let label = ui.label("Smooth");
                ui.add(egui::DragValue::new(&mut app.mesh_smooth_iters).range(0..=32))
                    .labelled_by(label.id);
            });
            ui.small("Written beside the splat: a box around the scene, or a closed smoothed voxel mesh. One unit is one millimetre in STL/3MF.");
            let label = ui.label("Recolor near-grey splats:");
            egui::ComboBox::from_id_salt("recolor_recipe")
                .selected_text(app.recolor_recipe.clone())
                .show_ui(ui, |ui| {
                    for name in ["pastoral", "cyberpunk", "ova"] {
                        ui.selectable_value(&mut app.recolor_recipe, name.to_string(), name);
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.button("Recolor").clicked() {
                app.do_recolor();
            }
        });
        self.section(ui, Section::Photo, Self::photo_section);
        self.section(ui, Section::Synth, |app, ui| {
            ui.small("Random splats for trying things out. They show no real scene.");
            path_row(ui, "File:", &mut app.synth_path, Pick::SaveSplat);
            ui.horizontal(|ui| {
                let label = ui.label("Count");
                ui.add(egui::DragValue::new(&mut app.synth_count).range(1..=5_000_000))
                    .labelled_by(label.id);
                let label = ui.label("SH");
                ui.add(egui::DragValue::new(&mut app.synth_degree).range(0..=3))
                    .labelled_by(label.id);
                let label = ui.label("Seed");
                ui.add(egui::DragValue::new(&mut app.synth_seed))
                    .labelled_by(label.id);
            });
            if ui.button("Write random splats").clicked() {
                app.do_synth();
            }
        });
    }

    fn edit_section(&mut self, ui: &mut egui::Ui) {
        ui.strong("Crop box");
        three(ui, "from", &mut self.crop_min);
        three(ui, "to", &mut self.crop_max);
        ui.checkbox(&mut self.crop_invert, "Keep what is outside instead");
        if ui.button("Add crop step").clicked() {
            self.add_crop_step();
        }
        ui.strong("Prune");
        short_text(ui, "Smallest opacity", &mut self.prune_min_opacity);
        short_text(ui, "Largest size", &mut self.prune_max_scale);
        short_text(ui, "Floater radius", &mut self.prune_floater_radius);
        short_text(ui, "Min neighbors", &mut self.prune_min_neighbors);
        if ui.button("Add prune step").clicked() {
            self.add_prune_step();
        }
        short_text(ui, "Opacity scale", &mut self.opacity_scale);
        if ui.button("Add opacity step").clicked() {
            self.add_opacity_step();
        }
        ui.strong("Colour");
        short_text(ui, "Exposure", &mut self.color_exposure);
        short_text(ui, "Brightness", &mut self.color_brightness);
        short_text(ui, "Contrast", &mut self.color_contrast);
        short_text(ui, "Saturation", &mut self.color_saturation);
        short_text(ui, "Hue deg", &mut self.color_hue_deg);
        if ui.button("Add colour step").clicked() {
            self.add_color_step();
        }
        ui.strong("Move, turn, scale");
        three(ui, "move", &mut self.tr_translate);
        three(ui, "axis", &mut self.tr_axis);
        short_text(ui, "Degrees", &mut self.tr_deg);
        short_text(ui, "Scale", &mut self.tr_scale);
        if ui.button("Add transform step").clicked() {
            self.add_transform_step();
        }
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("SH degree");
            ui.add(egui::DragValue::new(&mut self.reduce_degree).range(0..=3))
                .labelled_by(label.id);
            if ui.button("Add reduce step").clicked() {
                self.add_reduce_step();
            }
        });
        ui.strong("Budget and real-world scale");
        short_text(ui, "Max splats", &mut self.decimate_max_count);
        if ui.button("Add decimate step").clicked() {
            self.add_decimate_step();
        }
        short_text(ui, "Target size", &mut self.scale_target_size);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Scale to size").clicked() {
                self.add_scale_to_size_step();
            }
            if ui.button("Center origin").clicked() {
                self.add_center_step("origin");
            }
            if ui.button("Rest on ground").clicked() {
                self.add_center_step("ground");
            }
        });
        ui.separator();
        ui.label(format!("Steps, in this order: {}", self.edit_steps.len()));
        for (i, s) in self.edit_steps.iter().enumerate() {
            ui.monospace(format!("{}: {s}", i + 1));
        }
        ui.horizontal(|ui| {
            if ui.button("Run edit").clicked() {
                self.do_edit_run();
            }
            if ui.button("Clear").clicked() {
                self.clear_steps();
            }
        });
        ui.small("x points right, y down, z forward. Rotation turns SH bands 1 to 3 along with the scene.");
    }

    fn photo_section(&mut self, ui: &mut egui::Ui) {
        ui.small("One photo in. Both ways need a separate program; Plan says what is missing.");
        path_row(ui, "Photo:", &mut self.photo, Pick::OpenPhoto);
        ui.strong("To a splat (ml-sharp)");
        ui.horizontal(|ui| {
            for (label, action) in [("Plan splat", "plan"), ("Start splat", "start")] {
                if ui.button(label).clicked() {
                    self.do_photo("sharp", action);
                }
            }
        });
        ui.strong("To a textured GLB model (TRELLIS.2)");
        ui.horizontal(|ui| {
            let label = ui.label("Detail");
            egui::ComboBox::from_id_salt("trellis_resolution")
                .selected_text(self.trellis_resolution.to_string())
                .show_ui(ui, |ui| {
                    for n in [512, 1024, 1536] {
                        ui.selectable_value(&mut self.trellis_resolution, n, n.to_string());
                    }
                })
                .response
                .labelled_by(label.id);
            for (label, action) in [("Plan model", "plan"), ("Start model", "start")] {
                if ui.button(label).clicked() {
                    self.do_photo("trellis", action);
                }
            }
        });
    }
}
