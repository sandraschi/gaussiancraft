//! The stage in the window: shows and plays what was placed in the open world,
//! walks through it, runs the tour, and puts things where one clicks.
//!
//! The panel changes `stage` directly; [`StageView::tick`] saves the
//! difference through the bus and takes in what others changed meanwhile.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use gaussiancraft_core::dispatch;
use gaussiancraft_core::stage::ground::Ground;
use gaussiancraft_core::stage::items::{Moment, Props};
use gaussiancraft_core::stage::model::{Kind, Object, Stage, OBJECT_KEYS, SETTING_KEYS, VIEW_KEYS};
use gaussiancraft_core::stage::tour::{glide, Tour};
use gaussiancraft_core::stage::{self, playback::heard, speech};
use serde_json::{json, Value};
use splat_view::glam::Vec3;
use splat_view::{Extras, Framing, Points, View};

use super::audio::{Speakers, Want};

/// What the next click in the view does.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    Add(Value),
    Move(String),
    Floor,
    Measure,
}

struct Running {
    tour: Tour,
    began: Instant,
    /// The stop whose text was last read aloud.
    said: Option<usize>,
}

/// Spoken length of each view's text, worked out beside the window.
type Lengths = Vec<Option<f32>>;

struct World {
    path: PathBuf,
    framing: Framing,
    points: Points,
    opened: Instant,
}

/// A line of text shown for a while.
struct Toast {
    text: String,
    until: Instant,
}

pub struct StageView {
    world: Option<World>,
    pub stage: Stage,
    saved: Stage,
    edited: Option<Instant>,
    stamp: Option<SystemTime>,
    looked: Instant,
    props: Props,
    audio: Speakers,
    ground: Option<Ground>,
    ground_rx: Option<Receiver<Result<Ground, String>>>,
    pub walking: bool,
    in_portal: bool,
    tour: Option<Running>,
    tour_rx: Option<Receiver<Lengths>>,
    flight: Option<(View, View, Instant)>,
    pub turning: bool,
    pub next_click: Option<Click>,
    pub measured: Vec<Vec3>,
    pub selected: Option<String>,
    pub sound_on: bool,
    pub show_info: bool,
    near: Vec<String>,
    last_message: u64,
    toasts: Vec<Toast>,
    /// Another world that a portal leads to.
    pub go_to: Option<String>,
    pub note: String,
}

impl Default for StageView {
    fn default() -> Self {
        StageView {
            world: None,
            stage: Stage::new(String::new()),
            saved: Stage::new(String::new()),
            edited: None,
            stamp: None,
            looked: Instant::now(),
            props: Props::new(false),
            audio: Speakers::default(),
            ground: None,
            ground_rx: None,
            walking: false,
            in_portal: false,
            tour: None,
            tour_rx: None,
            flight: None,
            turning: false,
            next_click: None,
            measured: Vec::new(),
            selected: None,
            sound_on: true,
            show_info: false,
            near: Vec::new(),
            last_message: 0,
            toasts: Vec::new(),
            go_to: None,
            note: String::new(),
        }
    }
}

const POLL: Duration = Duration::from_millis(500);
const SETTLE: Duration = Duration::from_millis(400);

/// The parts of an entry that a call may set; a missing one is taken away.
fn only(entry: &impl serde::Serialize, keys: &[&str]) -> Value {
    let all = serde_json::to_value(entry).unwrap_or_default();
    let mut out = json!({});
    for k in keys {
        out[*k] = all.get(*k).cloned().unwrap_or(Value::Null);
    }
    out
}

impl StageView {
    pub fn is_open(&self) -> bool {
        self.world.is_some()
    }

    pub fn open(&mut self, path: &str, framing: Framing, points: Points) {
        self.save_edits();
        *self = StageView {
            sound_on: self.sound_on,
            show_info: self.show_info,
            // Arriving inside a portal does not send one on at once.
            in_portal: true,
            // What was said before the world was opened is old news.
            last_message: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            ..StageView::default()
        };
        self.world = Some(World {
            path: PathBuf::from(path),
            framing,
            points,
            opened: Instant::now(),
        });
        self.reload();
        self.load_ground();
    }

    pub fn close(&mut self) {
        self.save_edits();
        *self = StageView {
            sound_on: self.sound_on,
            show_info: self.show_info,
            ..StageView::default()
        };
    }

    fn reload(&mut self) {
        let Some(w) = &self.world else { return };
        self.stamp = stamp(&w.path);
        match stage::load(&w.path) {
            Ok(s) => {
                let collider = s.collider != self.saved.collider;
                self.saved = s.clone();
                self.stage = s;
                self.edited = None;
                if collider {
                    self.load_ground();
                }
            }
            Err(e) => self.note = e.to_string(),
        }
    }

    fn load_ground(&mut self) {
        self.ground = None;
        self.ground_rx = None;
        let Some(w) = &self.world else { return };
        let Some(glb) = stage::collider(&self.stage, &w.path) else {
            return;
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(Ground::load(&glb).map_err(|e| e.to_string()));
        });
        self.ground_rx = Some(rx);
    }

    /// One change through the bus, like everybody else's.
    pub fn send(&mut self, action: &str, mut args: Value) -> Option<Value> {
        self.save_edits();
        let out = self.call(action, &mut args);
        self.reload();
        out
    }

    fn call(&mut self, action: &str, args: &mut Value) -> Option<Value> {
        let w = self.world.as_ref()?;
        args["action"] = json!(action);
        args["input"] = json!(w.path);
        match dispatch("stage", args) {
            Ok(v) => {
                self.note.clear();
                Some(v)
            }
            Err(e) => {
                self.note = e.to_string();
                None
            }
        }
    }

    /// Sends what the panel changed. An entry that is refused goes back to
    /// what it was, with the reason in `note`.
    pub fn save_edits(&mut self) {
        if self.stage == self.saved || self.world.is_none() {
            self.edited = None;
            return;
        }
        let mut calls = Vec::new();
        for o in &self.stage.objects {
            if self.saved.objects.iter().any(|s| s.id == o.id && s != o) {
                let mut args = only(o, OBJECT_KEYS);
                args["id"] = json!(o.id);
                calls.push(("update", args));
            }
        }
        for v in &self.stage.views {
            if self.saved.views.iter().any(|s| s.id == v.id && s != v) {
                let mut args = only(v, VIEW_KEYS);
                args["id"] = json!(v.id);
                calls.push(("view_save", args));
            }
        }
        let settings = only(&self.stage, SETTING_KEYS);
        if settings != only(&self.saved, SETTING_KEYS) {
            calls.push(("set", settings));
        }
        let mut problem = String::new();
        for (action, mut args) in calls {
            if self.call(action, &mut args).is_none() {
                problem.clone_from(&self.note);
            }
        }
        self.reload();
        self.note = problem;
    }

    pub fn eye(&self, view: &View) -> Vec3 {
        self.world
            .as_ref()
            .map_or(Vec3::ZERO, |w| w.framing.eye(view))
    }

    fn seconds(&self) -> f32 {
        self.world
            .as_ref()
            .map_or(0.0, |w| w.opened.elapsed().as_secs_f32())
    }

    /// The person moved the camera: whatever moved it by itself stops.
    pub fn hands_on(&mut self) {
        self.flight = None;
        self.turning = false;
        self.stop_tour();
    }

    pub fn fly_to(&mut self, from: &View, to: View) {
        self.hands_on();
        self.walking = false;
        self.flight = Some((*from, to, Instant::now()));
    }

    pub fn is_touring(&self) -> bool {
        self.tour.is_some() || self.tour_rx.is_some()
    }

    pub fn stop_tour(&mut self) {
        if self.tour.take().is_some() || self.tour_rx.take().is_some() {
            self.audio.hush("tour");
        }
    }

    /// Starts once it is known how long the texts take to read.
    pub fn start_tour(&mut self) {
        self.save_edits();
        if self.stage.views.is_empty() {
            self.note = "The tour goes through the saved views: save one first".to_string();
            return;
        }
        self.hands_on();
        self.walking = false;
        let texts: Vec<Option<String>> = self
            .stage
            .views
            .iter()
            .map(|v| v.text.clone().filter(|_| v.speak && self.sound_on))
            .collect();
        let voice = self.stage.voice.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let long = |t: Option<String>| speech::speak(&t?, &voice).ok().map(|s| s.1);
            let _ = tx.send(texts.into_iter().map(long).collect());
        });
        self.tour_rx = Some(rx);
    }

    fn tall(&self) -> f32 {
        self.stage.eye_height * self.stage.scale
    }

    pub fn set_walking(&mut self, on: bool, view: &mut View) {
        self.hands_on();
        let Some(w) = &self.world else { return };
        let eye = w.framing.eye(view);
        self.walking = on;
        if on {
            *view = w.framing.look_from(view, eye);
            self.land(view);
            if self.ground.is_none() && self.ground_rx.is_none() && self.stage.floor.is_none() {
                self.toast(
                    "No collider and no floor height here: E and Q change the height".to_string(),
                );
            }
        } else {
            *view = w.framing.orbit_from(view, eye);
        }
    }

    /// Down (or up) to the floor below.
    fn land(&self, view: &mut View) {
        let Some(w) = &self.world else { return };
        let mut eye = w.framing.eye(view);
        let floor = self.ground.as_ref().and_then(|g| g.below(eye));
        if let Some(floor) = floor.or(self.stage.floor) {
            eye.y = floor + self.tall();
            *view = w.framing.look_from(view, eye);
        }
    }

    /// One step: ahead, to the right, up; each -1 to 1.
    pub fn walk(&mut self, view: &mut View, way: [f32; 3], fast: bool, dt: f32) {
        let Some(w) = &self.world else { return };
        let eye = w.framing.eye(view);
        let level = |v: Vec3| v.with_y(0.0).normalize_or_zero();
        let speed = self.stage.scale * if fast { 4.5 } else { 1.6 };
        let along = level(w.framing.forward(view)) * way[0] + level(w.framing.right(view)) * way[1];
        let step = along.clamp_length_max(1.0) * speed * dt.min(0.1);
        let eye = match (&self.ground, self.stage.floor) {
            (Some(g), _) => g.walk(eye, step, self.tall()),
            (None, Some(floor)) => (eye + step).with_y(floor + self.tall()),
            (None, None) => eye + step + Vec3::Y * way[2] * speed * 0.5 * dt.min(0.1),
        };
        *view = w.framing.look_from(view, eye);
    }

    /// Turn on the spot after the direction changed.
    pub fn turned(&self, view: &mut View, eye: Vec3) {
        if let Some(w) = self.world.as_ref().filter(|_| self.walking) {
            *view = w.framing.look_from(view, eye);
        }
    }

    pub fn toast(&mut self, text: String) {
        self.toasts.push(Toast {
            text,
            until: Instant::now() + Duration::from_secs(8),
        });
        let extra = self.toasts.len().saturating_sub(4);
        self.toasts.drain(..extra);
    }

    /// Everything that happens by itself. Called once per frame.
    pub fn tick(&mut self, ctx: &egui::Context, view: &mut View) {
        if self.world.is_none() {
            return;
        }
        if self.stage == self.saved {
            self.edited = None;
        } else {
            let since = self.edited.get_or_insert_with(Instant::now);
            // Not in the middle of a drag or of a word.
            let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
            if since.elapsed() > SETTLE && !busy {
                self.save_edits();
            }
        }
        if self.edited.is_none() && self.looked.elapsed() > POLL {
            self.looked = Instant::now();
            let now = self.world.as_ref().and_then(|w| stamp(&w.path));
            if now != self.stamp {
                self.reload();
            }
        }
        if let Some(r) = self.ground_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.ground_rx = None;
            match r {
                Ok(g) => {
                    self.ground = Some(g);
                    if self.walking {
                        self.land(view);
                    }
                }
                Err(e) => self.note = format!("the collider cannot be used: {e}"),
            }
        }
        self.move_camera(ctx, view);
        self.messages(view);
        self.come_near(view);
        self.play(view);
        self.toasts.retain(|t| t.until > Instant::now());
        if self.lives() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(POLL);
        }
    }

    /// Whether the picture changes without anybody touching it.
    fn lives(&self) -> bool {
        self.tour.is_some()
            || self.tour_rx.is_some()
            || self.flight.is_some()
            || self.turning
            || self.stage.weather.is_some()
            || self
                .stage
                .objects
                .iter()
                .any(|o| !o.hidden && matches!(o.kind, Kind::Screen | Kind::Figure | Kind::Portal))
    }

    fn move_camera(&mut self, ctx: &egui::Context, view: &mut View) {
        if let Some(spoken) = self.tour_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.tour_rx = None;
            self.tour =
                Tour::of(&self.stage.views, |i| spoken.get(i).copied().flatten()).map(|tour| {
                    Running {
                        tour,
                        began: Instant::now(),
                        said: None,
                    }
                });
        }
        if let Some(t) = &mut self.tour {
            let now = t.began.elapsed().as_secs_f32();
            let (v, stop) = t.tour.at(now);
            *view = v;
            if stop.is_some() && stop != t.said {
                t.said = stop;
                let here = stop.and_then(|i| self.stage.views.get(i));
                if let Some(text) = here.filter(|v| v.speak).and_then(|v| v.text.clone()) {
                    if self.sound_on {
                        let voice = self.stage.voice.clone();
                        self.audio.say("tour", text, voice, [1.0; 2]);
                    }
                }
            }
            if now > t.tour.seconds() {
                self.tour = None;
            }
        } else if let Some((from, to, began)) = self.flight {
            let t = began.elapsed().as_secs_f32() / 1.2;
            *view = glide(&from, &to, t);
            if t >= 1.0 {
                self.flight = None;
            }
        } else if self.turning {
            view.yaw_deg += ctx.input(|i| i.stable_dt).min(0.1) * 10.0;
        }
    }

    fn messages(&mut self, view: &View) {
        let new: Vec<_> = self
            .stage
            .messages
            .iter()
            .filter(|m| m.at_ms > self.last_message)
            .cloned()
            .collect();
        for m in new {
            self.last_message = m.at_ms;
            if m.speak && self.sound_on {
                let ears = match m.position {
                    Some(p) => self.ears(view, Vec3::from_array(p), 15.0 * self.stage.scale, 1.0),
                    None => [1.0; 2],
                };
                let voice = self.stage.voice.clone();
                self.audio.say("message", m.text.clone(), voice, ears);
            }
            self.toast(m.text);
        }
    }

    /// Notes that begin to be read, portals that are stepped into.
    fn come_near(&mut self, view: &View) {
        let eye = self.eye(view);
        let near: Vec<&Object> = stage::notes_near(&self.stage, eye);
        let new = near
            .iter()
            .find(|o| o.speak && !self.near.contains(&o.id))
            .and_then(|o| o.text.clone());
        self.near = near.into_iter().map(|o| o.id.clone()).collect();
        if let Some(text) = new.filter(|_| self.sound_on) {
            let voice = self.stage.voice.clone();
            self.audio.say("note", text, voice, [1.0; 2]);
        }
        if self.walking {
            let portal = stage::portal_at(&self.stage, eye);
            if let Some(o) = portal.filter(|_| !self.in_portal) {
                self.go_to.clone_from(&o.target);
            }
            self.in_portal = portal.is_some();
        }
    }

    fn ears(&self, view: &View, from: Vec3, radius: f32, volume: f32) -> [f32; 2] {
        let Some(w) = &self.world else {
            return [0.0; 2];
        };
        heard(
            w.framing.eye(view),
            w.framing.right(view),
            from,
            radius,
            volume,
        )
    }

    fn play(&mut self, view: &View) {
        if !self.sound_on {
            self.audio.silence();
            return;
        }
        let mut wanted = Vec::new();
        for o in &self.stage.objects {
            let sounds =
                o.kind == Kind::Sound || o.kind == Kind::Screen && self.props.film_started(&o.id);
            let Some(file) = o.file.clone().filter(|_| sounds && !o.hidden) else {
                continue;
            };
            wanted.push(Want {
                key: o.id.clone(),
                file,
                stereo: false,
                looped: o.looped,
                paused: o.paused,
                ears: self.ears(view, Vec3::from_array(o.position), o.radius, o.volume),
            });
        }
        if let Some(a) = &self.stage.ambience {
            wanted.push(Want {
                key: "ambience".to_string(),
                file: a.file.clone(),
                stereo: true,
                looped: true,
                paused: false,
                ears: [a.volume; 2],
            });
        }
        self.audio.sync(&wanted);
    }

    /// What to draw besides the splats.
    pub fn extras(&mut self, view: &View, markers: bool) -> Extras {
        let Some(w) = &self.world else {
            return Extras::default();
        };
        let mut moment = Moment::of(&w.framing, view, self.seconds());
        moment.markers = markers;
        self.props.extras(&self.stage, &moment)
    }

    pub fn motions(&mut self, file: &str) -> Vec<String> {
        self.props.motions(file)
    }

    pub fn problems(&self) -> Vec<String> {
        let mut all = self.props.problems();
        all.extend(self.audio.problem());
        all
    }
}

fn stamp(splat: &Path) -> Option<SystemTime> {
    let file = stage::file_for(splat).ok()?;
    std::fs::metadata(file).ok()?.modified().ok()
}

#[path = "stage_overlay.rs"]
mod overlay;
#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
