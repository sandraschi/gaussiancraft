//! Clicks in the scene, and the texts drawn over it.

use super::*;

impl StageView {
    /// A click in the view, `at` in 0..1 from the top left.
    pub fn click(&mut self, view: &View, size: [u32; 2], at: [f32; 2]) {
        let Some(w) = &self.world else { return };
        let (eye, dir) = w.framing.ray(view, size, at);
        let Some(what) = self.next_click.clone() else {
            self.selected = self.object_at(eye, dir).map(|o| o.id.clone());
            return;
        };
        let Some(hit) = w.points.hit(eye, dir) else {
            self.toast("There is nothing solid here. Click on the scene itself.".to_string());
            return;
        };
        let facing = (eye.x - hit.x).atan2(eye.z - hit.z).to_degrees().round();
        match what {
            Click::Add(mut args) => {
                args["position"] = json!(hit.to_array());
                args["turn_deg"] = json!(facing);
                self.next_click = None;
                if let Some(v) = self.send("add", args) {
                    let id = v["object"]["id"].as_str().map(str::to_string);
                    self.selected.clone_from(&id);
                    // Things that hang have their middle here: up by half.
                    if let Some(o) = self.object_mut(id.as_deref()) {
                        if !o.kind.stands() {
                            o.position[1] += o.size * 0.5;
                        }
                    }
                }
            }
            Click::Move(id) => {
                self.next_click = None;
                if let Some(o) = self.object_mut(Some(&id)) {
                    o.position = hit.to_array();
                    if !o.kind.stands() {
                        o.position[1] += o.size * 0.5;
                    }
                }
            }
            Click::Floor => {
                self.next_click = None;
                self.stage.floor = Some(hit.y);
            }
            Click::Measure => {
                if self.measured.len() > 1 {
                    self.measured.clear();
                }
                self.measured.push(hit);
            }
        }
    }

    /// Through the portal that was double-clicked, if one was.
    pub fn enter_portal(&mut self, view: &View, size: [u32; 2], at: [f32; 2]) -> bool {
        let Some(w) = &self.world else { return false };
        let (eye, dir) = w.framing.ray(view, size, at);
        let target = self
            .object_at(eye, dir)
            .filter(|o| o.kind == Kind::Portal)
            .and_then(|o| o.target.clone());
        let found = target.is_some();
        self.go_to = target.or(self.go_to.take());
        found
    }

    pub fn object_mut(&mut self, id: Option<&str>) -> Option<&mut Object> {
        let id = id?;
        self.stage.objects.iter_mut().find(|o| o.id == id)
    }

    /// The nearest object that a ray passes through, taken as a ball.
    fn object_at(&self, eye: Vec3, dir: Vec3) -> Option<&Object> {
        self.stage
            .objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| {
                let up = if o.kind.stands() { o.size * 0.5 } else { 0.0 };
                let to = Vec3::from_array(o.position) + Vec3::Y * up - eye;
                let ahead = to.dot(dir);
                let off = (to - dir * ahead).length();
                // Small pins can be hit as well.
                (ahead > 0.0 && off < (o.size * 0.5).max(ahead * 0.02)).then_some((ahead, o))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, o)| o)
    }

    /// Texts over the picture.
    pub fn overlay(&self, ui: &egui::Ui, rect: egui::Rect, view: &View, size: [u32; 2]) {
        let Some(w) = &self.world else { return };
        let painter = ui.painter_at(rect);
        let on_screen = |p: Vec3| {
            let (at, _) = w.framing.project(view, size, p)?;
            Some(rect.min + egui::vec2(at[0] * rect.width(), at[1] * rect.height()))
        };
        for id in &self.near {
            let Some(o) = self.stage.objects.iter().find(|o| o.id == *id) else {
                continue;
            };
            let top = Vec3::from_array(o.position) + Vec3::Y * o.size;
            if let (Some(p), Some(text)) = (on_screen(top), &o.text) {
                boxed(&painter, p, egui::Align2::CENTER_BOTTOM, text, 15.0, 320.0);
            }
        }
        let line = egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 200, 60));
        let ends: Vec<_> = self.measured.iter().filter_map(|p| on_screen(*p)).collect();
        for p in &ends {
            painter.circle_filled(*p, 4.0, line.color);
        }
        if let ([a, b], [p, q]) = (self.measured.as_slice(), ends.as_slice()) {
            painter.line_segment([*p, *q], line);
            let text = format!("{:.2} m", (*b - *a).length() / self.stage.scale);
            let middle = p.lerp(*q, 0.5);
            boxed(
                &painter,
                middle,
                egui::Align2::CENTER_BOTTOM,
                &text,
                15.0,
                200.0,
            );
        }
        let caption = self.tour.as_ref().and_then(|t| {
            let stop = t.tour.at(t.began.elapsed().as_secs_f32()).1?;
            self.stage.views.get(stop)?.text.clone()
        });
        if let Some(text) = caption {
            let at = rect.center_bottom() - egui::vec2(0.0, 24.0);
            boxed(
                &painter,
                at,
                egui::Align2::CENTER_BOTTOM,
                &text,
                20.0,
                rect.width() * 0.8,
            );
        }
        let mut at = rect.center_top() + egui::vec2(0.0, 12.0);
        for t in &self.toasts {
            let r = boxed(
                &painter,
                at,
                egui::Align2::CENTER_TOP,
                &t.text,
                16.0,
                rect.width() * 0.7,
            );
            at.y = r.bottom() + 6.0;
        }
        let asks = match &self.next_click {
            Some(Click::Measure) => Some("Click two places to measure. Esc ends it."),
            Some(Click::Floor) => Some("Click on the floor. Esc cancels."),
            Some(_) => Some("Click the place in the scene. Esc cancels."),
            None => None,
        };
        if let Some(text) = asks {
            boxed(
                &painter,
                at,
                egui::Align2::CENTER_TOP,
                text,
                16.0,
                rect.width() * 0.7,
            );
        }
        if self.show_info {
            let eye = w.framing.eye(view);
            let dt = ui.input(|i| i.stable_dt).max(1e-3);
            let text = format!(
                "x {:.2}  y {:.2}  z {:.2}\nheading {:.0}\u{00B0}  pitch {:.0}\u{00B0}\n{:.0} pictures/s, {} things",
                eye.x,
                eye.y,
                eye.z,
                view.yaw_deg.rem_euclid(360.0),
                view.pitch_deg,
                1.0 / dt,
                self.stage.objects.len()
            );
            let at = rect.min + egui::vec2(10.0, 10.0);
            boxed(&painter, at, egui::Align2::LEFT_TOP, &text, 13.0, 300.0);
        }
    }
}

/// White on dark, whatever is behind it.
fn boxed(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    size: f32,
    width: f32,
) -> egui::Rect {
    let font = egui::FontId::proportional(size);
    let text = painter.layout(
        text.to_string(),
        font,
        egui::Color32::WHITE,
        width.max(80.0),
    );
    let pad = egui::vec2(8.0, 5.0);
    let r = anchor.anchor_size(at, text.size() + pad * 2.0);
    painter.rect_filled(r, 5.0, egui::Color32::from_black_alpha(190));
    painter.galley(r.min + pad, text, egui::Color32::WHITE);
    r
}
