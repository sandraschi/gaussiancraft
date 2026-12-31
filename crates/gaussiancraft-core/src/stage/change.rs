//! Changing a stage: every change is checked before it is kept.

use serde::Serialize;
use serde_json::{json, Map, Value};

use super::model::{
    bad, colour, eye, file_of, number, voice, Kind, Message, Object, Stage, Viewpoint, FILMS,
    MAX_MESSAGES, MAX_OBJECTS, MAX_VIEWS, OBJECT_KEYS, PICTURES, SETTING_KEYS, SOUNDS, VIEW_KEYS,
};
use crate::error::{Error, Result};

/// Lays the given keys over what is there; `null` takes a key away.
fn lay_over(base: Value, args: &Value, keys: &[&str]) -> Value {
    let mut out: Map<String, Value> = base.as_object().cloned().unwrap_or_default();
    for key in keys {
        match args.get(*key) {
            None => {}
            Some(Value::Null) => {
                out.remove(*key);
            }
            Some(v) => {
                out.insert((*key).to_string(), v.clone());
            }
        }
    }
    Value::Object(out)
}

fn read<T: serde::de::DeserializeOwned>(what: &str, v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|e| bad(format!("{what}: {e}")))
}

fn plain<T: Serialize>(v: &T) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| Error::Io(e.to_string()))
}

impl Stage {
    pub fn new(world: String) -> Stage {
        Stage {
            version: 1,
            world,
            scale: 1.0,
            objects: Vec::new(),
            views: Vec::new(),
            sky: None,
            weather: None,
            light: None,
            ambience: None,
            eye_height: eye(),
            floor: None,
            collider: None,
            voice: voice(),
            messages: Vec::new(),
            next: 1,
        }
    }

    fn new_id(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}{}", self.next.max(1));
        self.next = self.next.max(1) + 1;
        id
    }

    /// A new object from the arguments, with the defaults of its kind.
    pub fn add(&mut self, args: &Value) -> Result<Object> {
        if self.objects.len() >= MAX_OBJECTS {
            return Err(bad(format!("a stage holds at most {MAX_OBJECTS} objects")));
        }
        let kind: Kind = read(
            "'kind' (picture, screen, figure, portal, sound or note)",
            args.get("kind").cloned().unwrap_or_default(),
        )?;
        let base = json!({"kind": kind, "size": kind.size() * self.scale,
                          "radius": kind.radius() * self.scale});
        let mut o: Object = read("object", lay_over(base, args, OBJECT_KEYS))?;
        o.check()?;
        o.id = self.new_id("o");
        self.objects.push(o.clone());
        Ok(o)
    }

    pub fn update(&mut self, id: &str, args: &Value) -> Result<Object> {
        let old = self
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or_else(|| Error::NotFound(format!("no object '{id}' in this stage")))?;
        let mut new: Object = read("object", lay_over(plain(old)?, args, OBJECT_KEYS))?;
        new.check()?;
        *old = new.clone();
        Ok(new)
    }

    /// Adds a saved view, or changes the one with this id.
    pub fn put_view(&mut self, id: Option<&str>, args: &Value) -> Result<Viewpoint> {
        let at = match id {
            Some(id) => Some(
                self.views
                    .iter()
                    .position(|v| v.id == id)
                    .ok_or_else(|| Error::NotFound(format!("no view '{id}' in this stage")))?,
            ),
            None => None,
        };
        let base = match at {
            Some(i) => plain(&self.views[i])?,
            None if self.views.len() >= MAX_VIEWS => {
                return Err(bad(format!("a stage holds at most {MAX_VIEWS} views")));
            }
            None => json!({"yaw_deg": 0.0, "pitch_deg": 0.0, "fov_deg": 60.0,
                           "distance_scale": 1.0, "pan": [0.0, 0.0, 0.0],
                           "seconds": 4.0, "travel_seconds": 3.0}),
        };
        let mut v: Viewpoint = read("view", lay_over(base, args, VIEW_KEYS))?;
        v.check()?;
        match at {
            Some(i) => self.views[i] = v.clone(),
            None => {
                v.id = self.new_id("v");
                self.views.push(v.clone());
            }
        }
        Ok(v)
    }

    /// Sky, weather, light and the other things that belong to no object.
    pub fn set(&mut self, args: &Value) -> Result<()> {
        if !SETTING_KEYS.iter().any(|k| args.get(*k).is_some()) {
            return Err(bad(format!(
                "nothing to set (known: {})",
                SETTING_KEYS.join(", ")
            )));
        }
        let mut new: Stage = read("stage", lay_over(plain(self)?, args, SETTING_KEYS))?;
        new.check_settings()?;
        *self = new;
        Ok(())
    }

    fn check_settings(&mut self) -> Result<()> {
        number("scale", self.scale, 0.0001, 10_000.0)?;
        number("eye_height", self.eye_height, 0.01, 1000.0)?;
        if let Some(f) = self.floor {
            number("floor", f, -1e5, 1e5)?;
        }
        if let Some(c) = &self.light {
            colour("light", c)?;
        }
        if let Some(s) = &mut self.sky {
            for (name, c) in [("sky.top", &s.top), ("sky.bottom", &s.bottom)] {
                c.as_ref().map_or(Ok(()), |c| colour(name, c))?;
            }
            number("sky.turn_deg", s.turn_deg, -3600.0, 3600.0)?;
            if let Some(p) = s.panorama.take() {
                s.panorama = Some(file_of("sky.panorama", &p, &[PICTURES])?);
            } else if s.top.is_none() && s.bottom.is_none() {
                return Err(bad("'sky' needs top and bottom colours or a panorama"));
            }
        }
        if let Some(a) = &mut self.ambience {
            number("ambience.volume", a.volume, 0.0, 1.0)?;
            a.file = file_of("ambience.file", &a.file, &[SOUNDS, FILMS])?;
        }
        if let Some(c) = self.collider.take() {
            self.collider = Some(file_of("collider", &c, &[&["glb"]])?);
        }
        let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '_');
        if self.voice.is_empty() || self.voice.len() > 40 || !self.voice.chars().all(ok) {
            return Err(bad("'voice' is a short name such as en or de"));
        }
        Ok(())
    }

    pub fn say(
        &mut self,
        text: &str,
        position: Option<[f32; 3]>,
        speak: bool,
        at_ms: u64,
    ) -> Result<Message> {
        let mut m = Message {
            id: String::new(),
            at_ms,
            text: text.to_string(),
            position,
            speak,
        };
        m.check()?;
        m.id = self.new_id("m");
        self.messages.push(m.clone());
        let extra = self.messages.len().saturating_sub(MAX_MESSAGES);
        self.messages.drain(..extra);
        Ok(m)
    }

    /// Checks a stage that comes from a file. Entries that cannot be used here
    /// are taken out and named, so one missing picture does not cost the rest.
    pub fn check_all(&mut self) -> Result<Vec<String>> {
        if self.version != 1 {
            return Err(Error::Unsupported(format!(
                "stage version {} (this program knows 1)",
                self.version
            )));
        }
        if self.objects.len() > MAX_OBJECTS || self.views.len() > MAX_VIEWS {
            return Err(bad("too many objects or views in this stage"));
        }
        let mut left_out = Vec::new();
        self.objects.retain_mut(|o| {
            let r = o.check();
            if let Err(e) = &r {
                left_out.push(format!("{} '{}': {e}", o.kind.name(), o.name));
            }
            r.is_ok()
        });
        for v in &mut self.views {
            v.check()?;
        }
        let whole = plain(self)?;
        let mut kept = whole.clone();
        for part in ["sky", "ambience", "collider"] {
            let Some(v) = whole.get(part) else { continue };
            if let Err(e) = Stage::new(String::new()).set(&json!({ part: v })) {
                left_out.push(format!("{part}: {e}"));
                kept = lay_over(kept, &json!({ part: Value::Null }), &[part]);
            }
        }
        *self = read("stage", kept)?;
        self.check_settings()?;
        self.messages.clear();
        self.next = 1;
        for i in 0..self.objects.len() {
            self.objects[i].id = self.new_id("o");
        }
        for i in 0..self.views.len() {
            self.views[i].id = self.new_id("v");
        }
        Ok(left_out)
    }
}
