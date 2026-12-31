//! Turns a stage into what the renderer draws at one moment, and keeps the
//! loaded files between moments.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use splat_view::glam::{Mat4, Vec3};
use splat_view::{Extras, Framing, Item, Mesh, Picture, Style, View};

use super::figure::{load_picture, Model};
use super::model::{Kind, Object, Stage};
use super::playback::Film;
use super::shapes;
use crate::error::Result;

/// Moving figures change this often a second.
const STEPS: f32 = 30.0;

/// Who looks from where, when.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub seconds: f32,
    pub eye: Vec3,
    pub right: Vec3,
    pub ahead: Vec3,
    /// Show where sounds are.
    pub markers: bool,
}

impl Moment {
    pub fn of(framing: &Framing, view: &View, seconds: f32) -> Moment {
        Moment {
            seconds,
            eye: framing.eye(view),
            right: framing.right(view),
            ahead: framing.forward(view),
            markers: false,
        }
    }
}

enum File<T> {
    Coming(Receiver<Result<T>>),
    Here(Arc<T>),
    Broken(String),
}

/// Files by name, read beside the window so it never stands still.
struct Files<T> {
    all: HashMap<String, File<T>>,
    read: fn(&Path) -> Result<T>,
    wait: bool,
}

impl<T: Send + 'static> Files<T> {
    fn new(read: fn(&Path) -> Result<T>, wait: bool) -> Files<T> {
        Files {
            all: HashMap::new(),
            read,
            wait,
        }
    }

    fn get(&mut self, name: &str) -> Option<Arc<T>> {
        let (read, wait) = (self.read, self.wait);
        let f = self.all.entry(name.to_string()).or_insert_with(|| {
            let (send, coming) = channel();
            // Asked again: the allowed folders may be others than when it was added.
            let path = crate::paths::resolve(name);
            std::thread::spawn(move || {
                let _ = send.send(path.and_then(|p| read(&p)));
            });
            File::Coming(coming)
        });
        if let File::Coming(coming) = f {
            let got = if wait {
                coming.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                coming.try_recv()
            };
            match got {
                Ok(Ok(v)) => *f = File::Here(Arc::new(v)),
                Ok(Err(e)) => *f = File::Broken(e.to_string()),
                Err(TryRecvError::Disconnected) => *f = File::Broken("cannot be read".into()),
                Err(TryRecvError::Empty) => {}
            }
        }
        match f {
            File::Here(v) => Some(Arc::clone(v)),
            _ => None,
        }
    }

    fn keep(&mut self, used: &[&str]) {
        self.all.retain(|k, _| used.contains(&k.as_str()));
    }

    fn broken(&self) -> impl Iterator<Item = String> + '_ {
        self.all.iter().filter_map(|(k, f)| match f {
            File::Broken(e) => Some(format!("{k}: {e}")),
            _ => None,
        })
    }
}

struct Screen {
    file: String,
    looped: bool,
    film: std::result::Result<Film, String>,
    last: f32,
}

/// The meshes of a figure at one step of its movement.
struct Pose {
    of: (Option<String>, Option<String>, u32, i64),
    meshes: Vec<Arc<Mesh>>,
}

/// The loaded files and running films of one world.
pub struct Props {
    pictures: Files<Picture>,
    models: Files<Model>,
    screens: HashMap<String, Screen>,
    poses: HashMap<String, Pose>,
    shapes: HashMap<(Kind, u8, [u32; 2]), Arc<Mesh>>,
    wait: bool,
}

/// Distance between two pictures of the same thing on the graphics card.
const PARTS: u64 = 1 << 20;

impl Props {
    /// `wait`: every file and film picture is there when it is asked for (for
    /// pictures and films); otherwise things appear once they are loaded.
    pub fn new(wait: bool) -> Props {
        Props {
            pictures: Files::new(load_picture, wait),
            models: Files::new(Model::load, wait),
            screens: HashMap::new(),
            poses: HashMap::new(),
            shapes: HashMap::new(),
            wait,
        }
    }

    /// What could not be loaded or played, in words.
    pub fn problems(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .pictures
            .broken()
            .chain(self.models.broken())
            .chain(self.screens.values().filter_map(|s| {
                let e = s.film.as_ref().err()?;
                Some(format!("{}: {e}", s.file))
            }))
            .collect();
        all.sort();
        all
    }

    /// Whether the film of this screen has begun, so its sound can.
    pub fn film_started(&self, id: &str) -> bool {
        let s = self.screens.get(id).and_then(|s| s.film.as_ref().ok());
        s.is_some_and(Film::has_started)
    }

    /// The names of the movements in the model of this file, once it is loaded.
    pub fn motions(&mut self, file: &str) -> Vec<String> {
        let m = self.models.get(file);
        m.map_or_else(Vec::new, |m| {
            m.motions().into_iter().map(str::to_string).collect()
        })
    }

    fn shape(
        &mut self,
        kind: Kind,
        part: u8,
        size: [f32; 2],
        make: impl Fn() -> Mesh,
    ) -> Arc<Mesh> {
        if self.shapes.len() > 1000 {
            self.shapes.clear();
        }
        let key = (kind, part, size.map(f32::to_bits));
        Arc::clone(self.shapes.entry(key).or_insert_with(|| Arc::new(make())))
    }

    /// Everything to draw besides the splats.
    pub fn extras(&mut self, stage: &Stage, m: &Moment) -> Extras {
        self.forget_unused(stage);
        let mut items = Vec::new();
        for (i, o) in stage.objects.iter().enumerate() {
            if o.hidden {
                self.screens.remove(&o.id);
                continue;
            }
            // Ids are unique, so their place in the list would do; but it changes
            // when another object goes, and everything would be sent again.
            let number = o.id.trim_start_matches('o').parse().unwrap_or(i as u64);
            self.add(o, number.wrapping_mul(PARTS), m, &mut items);
        }
        if let Some(w) = stage.weather {
            let mesh = shapes::weather(w, m.seconds, m.eye, m.right, m.ahead, stage.scale);
            items.push(Item {
                key: u64::MAX,
                mesh: Arc::new(mesh),
                picture: None,
                place: Mat4::IDENTITY,
                tint: shapes::WHITE,
                style: Style::Glow,
            });
        }
        let sky = stage.sky.as_ref().and_then(|s| match &s.panorama {
            Some(p) => self
                .pictures
                .get(p)
                .map(|picture| splat_view::Sky::Panorama {
                    picture,
                    turn_deg: s.turn_deg,
                }),
            None => {
                let top = s.top.or(s.bottom)?;
                Some(splat_view::Sky::Gradient {
                    top,
                    bottom: s.bottom.unwrap_or(top),
                })
            }
        });
        Extras {
            items,
            sky,
            light: stage.light.unwrap_or([1.0; 3]),
            seconds: m.seconds,
        }
    }

    fn forget_unused(&mut self, stage: &Stage) {
        let of = |kind: Kind| {
            let all = stage.objects.iter().filter(move |o| o.kind == kind);
            all.filter_map(|o| o.file.as_deref())
        };
        let panorama = stage.sky.as_ref().and_then(|s| s.panorama.as_deref());
        let pictures: Vec<&str> = of(Kind::Picture).chain(panorama).collect();
        self.pictures.keep(&pictures);
        self.models.keep(&of(Kind::Figure).collect::<Vec<_>>());
        let there =
            |id: &String, kind: Kind| stage.objects.iter().any(|o| o.kind == kind && o.id == *id);
        self.screens.retain(|id, _| there(id, Kind::Screen));
        self.poses.retain(|id, _| there(id, Kind::Figure));
    }

    fn add(&mut self, o: &Object, key: u64, m: &Moment, items: &mut Vec<Item>) {
        let at = Vec3::from_array(o.position);
        let turn = if o.face_viewer {
            let to = m.eye - at;
            to.x.atan2(to.z).to_degrees()
        } else {
            o.turn_deg
        };
        let place = shapes::placed(at, turn, o.tilt_deg);
        let size = o.size;
        let mut put = |part: u64, mesh, picture, place, tint, style| {
            items.push(Item {
                key: key.wrapping_add(part),
                mesh,
                picture,
                place,
                tint,
                style,
            });
        };
        match o.kind {
            Kind::Picture => {
                let Some(p) = o.file.as_deref().and_then(|f| self.pictures.get(f)) else {
                    return;
                };
                let wide = size * p.width as f32 / p.height as f32;
                let board = self.shape(o.kind, 0, [wide, size], || shapes::board(wide, size));
                put(0, board, Some(p), place, shapes::WHITE, Style::Plain);
            }
            Kind::Screen => {
                let p = self.film_picture(o, m.seconds);
                let shape = p
                    .as_ref()
                    .map_or(16.0 / 9.0, |p| p.width as f32 / p.height as f32);
                let wide = size * shape;
                let edge = size * 0.03;
                let case = self.shape(o.kind, 0, [wide, size], || {
                    let half = Vec3::new(wide * 0.5 + edge, size * 0.5 + edge, 0.0);
                    let deep = Vec3::Z * edge;
                    shapes::block(-half - deep, half, [0.05, 0.05, 0.06, 1.0])
                });
                put(0, case, None, place, shapes::WHITE, Style::Lit);
                if let Some(p) = p {
                    let board = self.shape(o.kind, 1, [wide, size], || shapes::board(wide, size));
                    let front = place * Mat4::from_translation(Vec3::Z * edge * 0.3);
                    put(1, board, Some(p), front, shapes::WHITE, Style::Plain);
                }
            }
            Kind::Figure => {
                let pictures: Vec<_> = match o.file.as_deref() {
                    Some(f) => match self.models.get(f) {
                        Some(model) => model.pictures().collect(),
                        None => return,
                    },
                    None => Vec::new(),
                };
                for (i, mesh) in self.pose(o, m.seconds).into_iter().enumerate() {
                    let picture = pictures.get(i).cloned().flatten();
                    put(i as u64, mesh, picture, place, shapes::WHITE, Style::Lit);
                }
            }
            Kind::Portal => {
                let ring = self.shape(o.kind, 0, [size, 0.0], || {
                    shapes::ring(size, [0.55, 0.6, 0.7, 1.0])
                });
                let disc = self.shape(o.kind, 1, [size, 0.0], || shapes::disc(size));
                put(0, ring, None, place, shapes::WHITE, Style::Lit);
                put(1, disc, None, place, [0.2, 0.5, 0.95, 1.0], Style::Swirl);
            }
            Kind::Sound if m.markers => {
                let mesh = self.shape(o.kind, 0, [size, 0.0], || shapes::speaker(size));
                put(0, mesh, None, place, shapes::WHITE, Style::Lit);
            }
            Kind::Sound => {}
            Kind::Note => {
                let mesh = self.shape(o.kind, 0, [size, 0.0], || shapes::pin(size));
                put(0, mesh, None, place, shapes::WHITE, Style::Lit);
            }
        }
    }

    fn film_picture(&mut self, o: &Object, seconds: f32) -> Option<Arc<Picture>> {
        let file = o.file.as_deref()?;
        let same = |s: &Screen| s.file == file && s.looped == o.looped;
        if !self.screens.get(&o.id).is_some_and(same) {
            let film = Film::open(file, o.looped, self.wait).map_err(|e| e.to_string());
            let screen = Screen {
                file: file.to_string(),
                looped: o.looped,
                film,
                last: seconds,
            };
            self.screens.insert(o.id.clone(), screen);
        }
        let s = self.screens.get_mut(&o.id)?;
        let since = seconds - std::mem::replace(&mut s.last, seconds);
        let film = s.film.as_mut().ok()?;
        if o.paused && film.has_started() {
            film.hold(since);
        }
        film.at(seconds)
    }

    fn pose(&mut self, o: &Object, seconds: f32) -> Vec<Arc<Mesh>> {
        let model = o.file.as_deref().and_then(|f| self.models.get(f));
        let moves = !o.paused && model.as_ref().is_none_or(|m| m.moves());
        let step = if moves {
            (seconds * STEPS).floor() as i64
        } else {
            0
        };
        let of = (o.file.clone(), o.motion.clone(), o.size.to_bits(), step);
        if let Some(p) = self.poses.get(&o.id).filter(|p| p.of == of) {
            return p.meshes.clone();
        }
        let at = step as f32 / STEPS;
        let meshes: Vec<Arc<Mesh>> = match model {
            Some(m) => m.at(o.motion.as_deref(), at, o.size),
            None => vec![shapes::person(o.size, at)],
        }
        .into_iter()
        .map(Arc::new)
        .collect();
        let pose = Pose {
            of,
            meshes: meshes.clone(),
        };
        self.poses.insert(o.id.clone(), pose);
        meshes
    }
}
