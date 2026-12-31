//! The Stage panel: put things into the open world and change them, its sky
//! and sound, the saved views, the tour and the film of it.

use eframe::egui::{self, DragValue};
use gaussiancraft_core::stage::model::{Ambience, Kind, Object, Sky, Weather};
use serde_json::json;
use splat_view::View;

use super::files::{dialog, path_row, Pick};
use super::stage_view::Click;
use super::SplatApp;

fn drag(ui: &mut egui::Ui, name: &str, value: &mut f32, speed: f32) {
    let label = ui.label(name);
    ui.add(DragValue::new(value).speed(speed).max_decimals(3))
        .labelled_by(label.id);
}

/// A text that may be missing; an empty field takes it away.
fn text_row(ui: &mut egui::Ui, name: &str, value: &mut Option<String>, lines: usize) {
    let label = ui.label(name);
    let mut text = value.clone().unwrap_or_default();
    let field = egui::TextEdit::multiline(&mut text)
        .desired_rows(lines)
        .desired_width(f32::INFINITY);
    if ui.add(field).labelled_by(label.id).changed() {
        *value = (!text.is_empty()).then_some(text);
    }
}

fn combo<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    all: &[(T, &str)],
) -> bool {
    let label = ui.label(name);
    let before = *value;
    let shown = all.iter().find(|(v, _)| *v == before).map_or("", |a| a.1);
    egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, text) in all {
                ui.selectable_value(value, *v, *text);
            }
        })
        .response
        .labelled_by(label.id);
    *value != before
}

/// True when it was changed.
fn colour(ui: &mut egui::Ui, name: &str, c: &mut [f32; 3]) -> bool {
    let label = ui.label(name);
    // The numbers are screen values, as in the picture.
    let mut bytes = c.map(|v| (v * 255.0).round() as u8);
    let changed = ui
        .color_edit_button_srgb(&mut bytes)
        .labelled_by(label.id)
        .changed();
    if changed {
        *c = bytes.map(|b| f32::from(b) / 255.0);
    }
    changed
}

fn name_of(o: &Object) -> String {
    if !o.name.is_empty() {
        return o.name.clone();
    }
    let file = o.file.as_deref().or(o.target.as_deref()).map(|f| {
        std::path::Path::new(f)
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    });
    let what = file.or_else(|| o.text.clone()).unwrap_or_default();
    let short: String = what.chars().take(28).collect();
    format!("{} {short}", o.kind.name()).trim_end().to_string()
}

impl SplatApp {
    pub(super) fn stage_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Stage").strong());
        if !self.stage.is_open() {
            ui.small(
                "Open a splat to put pictures, videos, figures, portals, sounds and notes into it.",
            );
            return;
        }
        ui.small("Things you put into this world. The splat file itself is not changed.");
        self.stage_modes(ui);
        self.stage_add(ui);
        self.stage_objects(ui);
        egui::CollapsingHeader::new("Sky, weather, sound").show(ui, |ui| self.stage_world(ui));
        egui::CollapsingHeader::new("Saved views, tour, film").show(ui, |ui| self.stage_views(ui));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Undo stage change")
                .on_hover_text("A second time brings the change back")
                .clicked()
            {
                self.stage.send("undo", json!({}));
            }
            if ui.button("Empty stage").clicked() {
                self.stage.send("clear", json!({}));
            }
            if ui.button("Export...").clicked() {
                if let Some(p) = dialog(Pick::SaveStage, &self.scene_path) {
                    self.stage
                        .send("export", json!({"output": p, "overwrite": true}));
                }
            }
            if ui
                .button("Import...")
                .on_hover_text("Replaces this stage; undo brings it back")
                .clicked()
            {
                if let Some(p) = dialog(Pick::OpenStage, &self.scene_path) {
                    self.stage
                        .send("import", json!({"file": p, "overwrite": true}));
                }
            }
        });
        let mut problems = self.stage.problems();
        if !self.stage.note.is_empty() {
            problems.insert(0, self.stage.note.clone());
        }
        for p in problems {
            ui.label(egui::RichText::new(p).color(ui.visuals().warn_fg_color));
        }
    }

    fn stage_modes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut walking = self.stage.walking;
            if ui
                .checkbox(&mut walking, "Walk (G)")
                .on_hover_text("W A S D to walk, Shift to run, drag to look around")
                .changed()
            {
                self.stage.set_walking(walking, &mut self.view);
            }
            let mut turning = self.stage.turning;
            if ui.checkbox(&mut turning, "Turn slowly").changed() {
                self.stage.hands_on();
                self.stage.turning = turning;
            }
            ui.checkbox(&mut self.stage.sound_on, "Sound (M)");
            ui.checkbox(&mut self.stage.show_info, "Position");
            let mut measuring = self.stage.next_click == Some(Click::Measure);
            if ui.checkbox(&mut measuring, "Measure").changed() {
                self.stage.next_click = measuring.then_some(Click::Measure);
                self.stage.measured.clear();
            }
            if ui.button("Full screen (F11)").clicked() {
                self.presenting = true;
            }
        });
    }

    fn stage_add(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Add:");
            for (label, kind, pick) in [
                ("Picture...", Kind::Picture, Some(Pick::OpenPhoto)),
                ("Video...", Kind::Screen, Some(Pick::OpenVideo)),
                ("Person", Kind::Figure, None),
                ("Model...", Kind::Figure, Some(Pick::OpenModel)),
                ("Portal...", Kind::Portal, Some(Pick::OpenSplat)),
                ("Sound...", Kind::Sound, Some(Pick::OpenSound)),
                ("Note", Kind::Note, None),
            ] {
                // "Picture..." is also the name of the button above the view.
                let b = ui.button(label);
                b.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Add {label}"))
                });
                if !b.clicked() {
                    continue;
                }
                let mut args = json!({"kind": kind});
                if let Some(pick) = pick {
                    let Some(file) = dialog(pick, &self.scene_path) else {
                        continue;
                    };
                    let key = if kind == Kind::Portal {
                        "target"
                    } else {
                        "file"
                    };
                    args[key] = json!(file);
                }
                if kind == Kind::Note {
                    args["text"] = json!("New note");
                }
                self.stage.next_click = Some(Click::Add(args));
            }
        });
    }

    fn stage_objects(&mut self, ui: &mut egui::Ui) {
        for o in &self.stage.stage.objects {
            let chosen = self.stage.selected.as_deref() == Some(&o.id);
            let mut text = egui::RichText::new(name_of(o));
            if o.hidden {
                text = text.weak();
            }
            if ui.selectable_label(chosen, text).clicked() {
                self.stage.selected = (!chosen).then(|| o.id.clone());
            }
        }
        let id = self.stage.selected.clone();
        let scale = self.stage.stage.scale;
        let file = self.stage.object_mut(id.as_deref()).and_then(|o| {
            let file = o.file.clone();
            file.filter(|_| o.kind == Kind::Figure)
        });
        let motions = file.map_or_else(Vec::new, |f| self.stage.motions(&f));
        let Some(o) = self.stage.object_mut(id.as_deref()) else {
            return;
        };
        let id = o.id.clone();
        ui.separator();
        object_fields(ui, o, &motions, scale);
        let at = o.position;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Move: click a place").clicked() {
                self.stage.next_click = Some(Click::Move(id.clone()));
            }
            if ui.button("Remove").clicked() {
                self.stage.send("remove", json!({"id": id}));
                self.stage.selected = None;
            }
        });
        ui.small(format!("at {:.2}, {:.2}, {:.2}", at[0], at[1], at[2]));
        ui.separator();
    }

    fn stage_world(&mut self, ui: &mut egui::Ui) {
        #[derive(Clone, Copy, PartialEq)]
        enum Kinds {
            Empty,
            Colours,
            Panorama,
        }
        let s = &mut self.stage.stage;
        ui.horizontal_wrapped(|ui| {
            let mut kind = match &s.sky {
                None => Kinds::Empty,
                Some(k) if k.panorama.is_some() => Kinds::Panorama,
                Some(_) => Kinds::Colours,
            };
            let names = [
                (Kinds::Empty, "black"),
                (Kinds::Colours, "two colours"),
                (Kinds::Panorama, "panorama picture..."),
            ];
            if combo(ui, "Sky", &mut kind, &names) {
                let two = Sky {
                    top: Some([0.25, 0.45, 0.8]),
                    bottom: Some([0.85, 0.9, 0.95]),
                    panorama: None,
                    turn_deg: 0.0,
                };
                match kind {
                    Kinds::Empty => s.sky = None,
                    Kinds::Colours => s.sky = Some(two),
                    Kinds::Panorama => {
                        if let Some(p) = dialog(Pick::OpenPhoto, &self.scene_path) {
                            s.sky = Some(Sky {
                                panorama: Some(p),
                                ..two
                            });
                        }
                    }
                }
            }
            if let Some(sky) = &mut s.sky {
                if sky.panorama.is_some() {
                    drag(ui, "Turn", &mut sky.turn_deg, 1.0);
                } else {
                    let (mut top, mut bottom) =
                        (sky.top.unwrap_or_default(), sky.bottom.unwrap_or_default());
                    if colour(ui, "Top", &mut top) {
                        sky.top = Some(top);
                    }
                    if colour(ui, "Bottom", &mut bottom) {
                        sky.bottom = Some(bottom);
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut all = vec![(None, "none")];
            all.extend(Weather::ALL.map(|w| (Some(w), w.name())));
            combo(ui, "Weather", &mut s.weather, &all);
            let mut light = s.light.unwrap_or([1.0; 3]);
            colour(ui, "Light", &mut light);
            s.light = (light != [1.0; 3]).then_some(light);
        });
        let mut sound = s.ambience.clone().map_or_else(String::new, |a| a.file);
        let before = sound.clone();
        path_row(ui, "Background sound:", &mut sound, Pick::OpenSound);
        if sound != before {
            let volume = s.ambience.as_ref().map_or(0.5, |a| a.volume);
            s.ambience = (!sound.trim().is_empty()).then_some(Ambience {
                file: sound,
                volume,
            });
        }
        if let Some(a) = &mut s.ambience {
            let label = ui.label("Its volume");
            ui.add(egui::Slider::new(&mut a.volume, 0.0..=1.0))
                .labelled_by(label.id);
        }
        ui.horizontal_wrapped(|ui| {
            drag(ui, "Units per metre", &mut s.scale, 0.01);
            drag(ui, "Eye height (m)", &mut s.eye_height, 0.01);
            let label = ui.label("Voice");
            ui.add(egui::TextEdit::singleline(&mut s.voice).desired_width(60.0))
                .labelled_by(label.id);
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Set floor: click a place")
                .on_hover_text("For walking where there is no collider")
                .clicked()
            {
                self.stage.next_click = Some(Click::Floor);
            }
            if let Some(f) = self.stage.stage.floor {
                ui.small(format!("floor at {f:.2}"));
                if ui.small_button("No floor").clicked() {
                    self.stage.stage.floor = None;
                }
            }
        });
        let mut collider = self.stage.stage.collider.clone().unwrap_or_default();
        path_row(ui, "Collider (.glb):", &mut collider, Pick::OpenModel);
        self.stage.stage.collider = (!collider.trim().is_empty()).then_some(collider);
        ui.small("Empty: the .glb beside the splat, if there is one.");
    }

    fn stage_views(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save this view").clicked() {
                let v = self.view;
                let n = self.stage.stage.views.len() + 1;
                self.stage.send(
                    "view_save",
                    json!({"name": format!("View {n}"), "yaw_deg": v.yaw_deg,
                           "pitch_deg": v.pitch_deg, "fov_deg": v.fov_deg,
                           "distance_scale": v.distance_scale, "pan": v.pan}),
                );
            }
            let label = if self.stage.is_touring() {
                "Stop tour (T)"
            } else {
                "Play tour (T)"
            };
            if ui.button(label).clicked() {
                self.toggle_tour();
            }
            if ui.button("Film (MP4)...").clicked() {
                self.do_film();
            }
        });
        let mut go: Option<View> = None;
        let mut remove = None;
        for v in &mut self.stage.stage.views {
            ui.separator();
            ui.push_id(v.id.clone(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label("View");
                    ui.add(egui::TextEdit::singleline(&mut v.name).desired_width(110.0))
                        .labelled_by(label.id);
                    if ui.button("Go").clicked() {
                        go = Some(v.view());
                    }
                    if ui.button("Remove view").clicked() {
                        remove = Some(v.id.clone());
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    drag(ui, "Travel (s)", &mut v.travel_seconds, 0.1);
                    drag(ui, "Stay (s)", &mut v.seconds, 0.1);
                    ui.checkbox(&mut v.speak, "Read aloud");
                });
                text_row(ui, "Text on the tour", &mut v.text, 1);
            });
        }
        if let Some(to) = go {
            self.stage.fly_to(&self.view, to);
        }
        if let Some(id) = remove {
            self.stage.send("view_remove", json!({"id": id}));
        }
    }

    pub(super) fn toggle_tour(&mut self) {
        if self.stage.is_touring() {
            self.stage.stop_tour();
        } else {
            self.stage.start_tour();
        }
    }

    /// The tour as a film; without saved views one turn around the scene.
    pub(super) fn do_film(&mut self) {
        if !self.stage.is_open() {
            self.status_text = "Open a splat first, then make a film of it".to_string();
            return;
        }
        self.stage.save_edits();
        if let Some(output) = dialog(Pick::SaveFilm, &self.scene_path) {
            let args = json!({"action": "film", "input": self.scene_path, "output": output,
                              "width": self.render_width, "height": self.render_height,
                              "overwrite": true});
            self.run_op("stage", args);
        }
    }
}

fn object_fields(ui: &mut egui::Ui, o: &mut Object, motions: &[String], scale: f32) {
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(f32::INFINITY))
            .labelled_by(label.id);
    });
    if o.kind == Kind::Note {
        text_row(ui, "Text", &mut o.text, 2);
        ui.checkbox(&mut o.speak, "Read aloud when someone comes near");
    }
    ui.horizontal_wrapped(|ui| {
        let step = 0.02 * scale;
        for (name, v) in ["x", "y", "z"].into_iter().zip(&mut o.position) {
            drag(ui, name, v, step);
        }
        drag(ui, "Height", &mut o.size, step);
        drag(ui, "Turn", &mut o.turn_deg, 1.0);
        if matches!(o.kind, Kind::Picture | Kind::Screen) {
            drag(ui, "Tilt", &mut o.tilt_deg, 1.0);
        }
        if !matches!(o.kind, Kind::Picture | Kind::Figure) {
            drag(ui, "Reach", &mut o.radius, step);
        }
    });
    o.size = o.size.max(0.001);
    o.radius = o.radius.max(0.0);
    if !motions.is_empty() {
        let label = ui.label("Movement");
        egui::ComboBox::from_id_salt("motion")
            .selected_text(o.motion.clone().unwrap_or_else(|| "as in the file".into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut o.motion, None, "as in the file");
                for m in motions {
                    ui.selectable_value(&mut o.motion, Some(m.clone()), m);
                }
            })
            .response
            .labelled_by(label.id);
    }
    let sounds = matches!(o.kind, Kind::Screen | Kind::Sound);
    if sounds {
        let label = ui.label("Volume");
        ui.add(egui::Slider::new(&mut o.volume, 0.0..=1.0))
            .labelled_by(label.id);
    }
    ui.horizontal_wrapped(|ui| {
        if sounds {
            ui.checkbox(&mut o.looped, "Again and again");
        }
        if sounds || o.kind == Kind::Figure {
            ui.checkbox(&mut o.paused, "Stopped");
        }
        if o.kind != Kind::Sound {
            ui.checkbox(&mut o.face_viewer, "Always faces me");
        }
        ui.checkbox(&mut o.hidden, "Hidden");
    });
}
