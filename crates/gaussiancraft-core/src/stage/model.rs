//! What a stage file holds, and the rules every entry has to meet.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths;
use crate::train::abs;

pub const MAX_OBJECTS: usize = 200;
pub const MAX_VIEWS: usize = 64;
/// Older messages are dropped.
pub const MAX_MESSAGES: usize = 20;
const MAX_TEXT: usize = 2000;
const MAX_NAME: usize = 120;

pub const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp"];
pub const FILMS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v"];
pub const SOUNDS: &[&str] = &["wav", "mp3", "ogg", "oga", "opus", "flac", "m4a", "aac"];
pub const SPLATS: &[&str] = &["ply", "spz", "splat"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A picture file on a flat board.
    Picture,
    /// A video file that plays, with sound.
    Screen,
    /// A person or thing: a .glb model, or the built-in figure.
    Figure,
    /// A ring that leads to another splat.
    Portal,
    /// A sound that comes from one place.
    Sound,
    /// A text that shows, and can be read aloud, when someone comes near.
    Note,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Picture,
        Kind::Screen,
        Kind::Figure,
        Kind::Portal,
        Kind::Sound,
        Kind::Note,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Picture => "picture",
            Kind::Screen => "screen",
            Kind::Figure => "figure",
            Kind::Portal => "portal",
            Kind::Sound => "sound",
            Kind::Note => "note",
        }
    }

    /// Height in metres when none is given.
    pub(super) fn size(self) -> f32 {
        match self {
            Kind::Picture => 1.0,
            Kind::Screen => 1.2,
            Kind::Figure => 1.7,
            Kind::Portal => 2.2,
            Kind::Sound => 0.15,
            Kind::Note => 0.25,
        }
    }

    /// How near one has to come: heard, shown or stepped through, in metres.
    pub(super) fn radius(self) -> f32 {
        match self {
            Kind::Screen | Kind::Sound => 8.0,
            Kind::Note => 2.5,
            Kind::Portal => 0.8,
            Kind::Picture | Kind::Figure => 0.0,
        }
    }

    /// Stands on its place (figure, portal, note) or hangs with its middle there.
    pub fn stands(self) -> bool {
        matches!(self, Kind::Figure | Kind::Portal | Kind::Note)
    }
}

fn yes() -> bool {
    true
}

fn full() -> f32 {
    1.0
}

/// One thing in the world. Places are metres of the file, Y up, looking along
/// -Z at yaw 0 (glTF's frame, the same as the collider's).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    #[serde(default)]
    pub id: String,
    pub kind: Kind,
    #[serde(default)]
    pub name: String,
    pub position: [f32; 3],
    /// Around the vertical; at 0 the front looks towards +Z.
    #[serde(default)]
    pub turn_deg: f32,
    #[serde(default)]
    pub tilt_deg: f32,
    /// Height.
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Portal: the splat it leads to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Figure: name of the movement in the model file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<String>,
    pub radius: f32,
    #[serde(default = "full")]
    pub volume: f32,
    /// Start again at the end (screen, sound).
    #[serde(default = "yes")]
    pub looped: bool,
    #[serde(default)]
    pub paused: bool,
    /// Note: read the text aloud.
    #[serde(default)]
    pub speak: bool,
    /// Always turned to the viewer.
    #[serde(default)]
    pub face_viewer: bool,
    /// Kept in the stage, but neither drawn nor heard.
    #[serde(default)]
    pub hidden: bool,
}

/// The arguments that describe an object, in the order help shows them.
pub const OBJECT_KEYS: &[&str] = &[
    "kind",
    "name",
    "position",
    "turn_deg",
    "tilt_deg",
    "size",
    "file",
    "target",
    "text",
    "motion",
    "radius",
    "volume",
    "looped",
    "paused",
    "speak",
    "face_viewer",
    "hidden",
];

/// A saved view; the saved views in order are the tour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewpoint {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub fov_deg: f32,
    pub distance_scale: f32,
    pub pan: [f32; 3],
    /// How long the tour stays.
    pub seconds: f32,
    /// How long the tour takes to get here from the view before.
    pub travel_seconds: f32,
    /// Shown while the tour stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub speak: bool,
}

pub const VIEW_KEYS: &[&str] = &[
    "name",
    "yaw_deg",
    "pitch_deg",
    "fov_deg",
    "distance_scale",
    "pan",
    "seconds",
    "travel_seconds",
    "text",
    "speak",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<[f32; 3]>,
    /// A picture of the whole surroundings (2:1), instead of the two colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panorama: Option<String>,
    #[serde(default)]
    pub turn_deg: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    Snow,
    Rain,
    Embers,
    Fireflies,
    Dust,
}

impl Weather {
    pub const ALL: [Weather; 5] = [
        Weather::Snow,
        Weather::Rain,
        Weather::Embers,
        Weather::Fireflies,
        Weather::Dust,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Weather::Snow => "snow",
            Weather::Rain => "rain",
            Weather::Embers => "embers",
            Weather::Fireflies => "fireflies",
            Weather::Dust => "dust",
        }
    }
}

/// A sound heard everywhere in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ambience {
    pub file: String,
    #[serde(default = "full")]
    pub volume: f32,
}

/// A short message to whoever has the world open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub at_ms: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub speak: bool,
}

pub(super) fn eye() -> f32 {
    1.6
}

pub(super) fn voice() -> String {
    "en".to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub version: u32,
    /// The splat this stage belongs to.
    pub world: String,
    /// File units per metre: 1 when the splat is in metres.
    #[serde(default = "full")]
    pub scale: f32,
    #[serde(default)]
    pub objects: Vec<Object>,
    #[serde(default)]
    pub views: Vec<Viewpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<Sky>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<Weather>,
    /// Colour of the light over everything; white changes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambience: Option<Ambience>,
    #[serde(default = "eye")]
    pub eye_height: f32,
    /// Height of a flat floor, used where the collider has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<f32>,
    /// Collider to walk on; without it the one beside the splat is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider: Option<String>,
    /// Voice of the speech program, for example en or de.
    #[serde(default = "voice")]
    pub voice: String,
    #[serde(default)]
    pub messages: Vec<Message>,
    /// Number for the next id; never used twice.
    #[serde(default)]
    pub next: u64,
}

/// What `set` changes.
pub const SETTING_KEYS: &[&str] = &[
    "scale",
    "sky",
    "weather",
    "light",
    "ambience",
    "eye_height",
    "floor",
    "collider",
    "voice",
];

pub(super) fn bad(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

pub(super) fn number(name: &str, v: f32, min: f32, max: f32) -> Result<()> {
    if v.is_finite() && (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(bad(format!("'{name}' must be {min} to {max}, got {v}")))
    }
}

fn place(name: &str, p: &[f32; 3]) -> Result<()> {
    p.iter().try_for_each(|v| number(name, *v, -1e5, 1e5))
}

pub(super) fn colour(name: &str, c: &[f32; 3]) -> Result<()> {
    c.iter().try_for_each(|v| number(name, *v, 0.0, 1.0))
}

fn short(name: &str, text: &str, max: usize) -> Result<()> {
    if text.chars().count() > max {
        return Err(bad(format!("'{name}' is longer than {max} characters")));
    }
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(bad(format!("'{name}' has control characters")));
    }
    Ok(())
}

/// The file, resolved, if it exists and has one of the endings.
pub fn file_of(name: &str, raw: &str, endings: &[&[&str]]) -> Result<String> {
    let p = abs(paths::resolve(raw)?)?;
    let ending = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !endings.iter().any(|l| l.contains(&ending.as_str())) {
        return Err(Error::Unsupported(format!(
            "'{name}' must be one of: {}",
            endings.concat().join(", ")
        )));
    }
    if !p.is_file() {
        return Err(Error::NotFound(format!("{name}: {}", paths::shown(&p))));
    }
    Ok(paths::shown(&p))
}

impl Object {
    /// The endings `file` may have.
    fn endings(&self) -> &'static [&'static [&'static str]] {
        match self.kind {
            Kind::Picture => &[PICTURES],
            Kind::Screen => &[FILMS],
            Kind::Figure => &[&["glb"]],
            Kind::Sound => &[SOUNDS, FILMS],
            Kind::Portal | Kind::Note => &[],
        }
    }

    /// Checks everything; file names become full paths.
    pub fn check(&mut self) -> Result<()> {
        let kind = self.kind.name();
        short("name", &self.name, MAX_NAME)?;
        place("position", &self.position)?;
        number("turn_deg", self.turn_deg, -36000.0, 36000.0)?;
        number("tilt_deg", self.tilt_deg, -360.0, 360.0)?;
        number("size", self.size, 0.001, 10_000.0)?;
        number("radius", self.radius, 0.0, 1e5)?;
        number("volume", self.volume, 0.0, 1.0)?;
        if let Some(t) = &self.text {
            short("text", t, MAX_TEXT)?;
        }
        if let Some(m) = &self.motion {
            short("motion", m, MAX_NAME)?;
        }
        let endings = self.endings();
        self.file = match self.file.take().filter(|f| !f.trim().is_empty()) {
            Some(_) if endings.is_empty() => {
                return Err(bad(format!("a {kind} takes no 'file'")));
            }
            Some(f) => Some(file_of("file", &f, endings)?),
            None if matches!(self.kind, Kind::Picture | Kind::Screen | Kind::Sound) => {
                return Err(bad(format!("a {kind} needs a 'file'")));
            }
            None => None,
        };
        self.target = match self.target.take().filter(|f| !f.trim().is_empty()) {
            Some(t) if self.kind == Kind::Portal => Some(file_of("target", &t, &[SPLATS])?),
            Some(_) => return Err(bad(format!("a {kind} takes no 'target'"))),
            None if self.kind == Kind::Portal => {
                return Err(bad("a portal needs a 'target': the splat it leads to"));
            }
            None => None,
        };
        if self.kind == Kind::Note && self.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            return Err(bad("a note needs a 'text'"));
        }
        Ok(())
    }
}

impl Viewpoint {
    pub fn check(&mut self) -> Result<()> {
        short("name", &self.name, MAX_NAME)?;
        number("yaw_deg", self.yaw_deg, -1e6, 1e6)?;
        number("pitch_deg", self.pitch_deg, -90.0, 90.0)?;
        number("fov_deg", self.fov_deg, 10.0, 150.0)?;
        number("distance_scale", self.distance_scale, 0.001, 100.0)?;
        self.pan
            .iter()
            .try_for_each(|v| number("pan", *v, -1e4, 1e4))?;
        number("seconds", self.seconds, 0.0, 600.0)?;
        number("travel_seconds", self.travel_seconds, 0.0, 600.0)?;
        self.text
            .as_ref()
            .map_or(Ok(()), |t| short("text", t, MAX_TEXT))
    }

    pub fn view(&self) -> splat_view::View {
        splat_view::View {
            yaw_deg: self.yaw_deg,
            pitch_deg: self.pitch_deg,
            fov_deg: self.fov_deg,
            distance_scale: self.distance_scale,
            pan: self.pan,
        }
    }
}

impl Message {
    pub fn check(&self) -> Result<()> {
        if self.text.trim().is_empty() {
            return Err(bad("'text' is empty"));
        }
        short("text", &self.text, MAX_TEXT)?;
        self.position.map_or(Ok(()), |p| place("position", &p))
    }
}
