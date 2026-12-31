//! `stage`: things placed in a world besides its splats - pictures, video
//! screens, figures, portals, sounds, notes - with sky, weather, light, saved
//! views and a tour.
//!
//! Each splat has one small JSON file in the data folder; the splat file is
//! never touched. The window, the command line and agents all change it here,
//! and an open window shows every change within a second.

mod change;
pub mod figure;
pub mod ground;
pub mod items;
pub mod model;
pub mod playback;
pub mod shapes;
pub mod speech;
mod tool;
pub mod tour;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use splat_view::glam::Vec3;
use splat_view::{Framing, Points, View};

use crate::edit::only_keys;
use crate::error::{Error, Result};
use crate::paths::{resolve, resolve_out, shown, str_arg, write_atomic};
use crate::train::{abs, clean, opt_str, uint};
pub use tool::tool;

use model::{Kind, Object, Stage, Weather, OBJECT_KEYS, SETTING_KEYS, VIEW_KEYS};

pub const ACTIONS: &[&str] = &[
    "get",
    "list",
    "kinds",
    "add",
    "update",
    "remove",
    "clear",
    "set",
    "undo",
    "say",
    "view_save",
    "view_remove",
    "pick",
    "film",
    "export",
    "import",
];

/// A stage file is far smaller; anything larger is not one.
const MAX_FILE: u64 = 4 * 1024 * 1024;

/// Name for a text that stays the same in every version (FNV-1a).
pub(crate) fn fingerprint(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn folder() -> Result<PathBuf> {
    Ok(crate::worlds::data_dir()?.join("stages"))
}

/// The one name of a splat, however it was written.
fn world_of(splat: &Path) -> Result<String> {
    let full = abs(splat.to_path_buf())?;
    let real = std::fs::canonicalize(&full).unwrap_or(full);
    Ok(shown(&real))
}

/// Where the stage of a splat is kept, whether or not it exists yet.
pub fn file_for(splat: &Path) -> Result<PathBuf> {
    let world = world_of(splat)?;
    let same = if cfg!(windows) {
        world.to_lowercase()
    } else {
        world
    };
    let stem = splat.file_stem().unwrap_or_default().to_string_lossy();
    let stem: String = clean(&stem).chars().take(40).collect();
    Ok(folder()?.join(format!("{stem}-{}.json", fingerprint(&same))))
}

fn read_file(file: &Path) -> Result<Stage> {
    if std::fs::metadata(file)?.len() > MAX_FILE {
        return Err(Error::Invalid(format!(
            "{} is too large for a stage",
            file.display()
        )));
    }
    serde_json::from_slice(&std::fs::read(file)?)
        .map_err(|e| Error::Invalid(format!("{} is not a stage: {e}", file.display())))
}

/// The stage of a splat; an empty one if nothing was placed yet.
pub fn load(splat: &Path) -> Result<Stage> {
    let file = file_for(splat)?;
    if file.is_file() {
        read_file(&file)
    } else {
        Ok(Stage::new(world_of(splat)?))
    }
}

fn before(file: &Path) -> PathBuf {
    file.with_extension("before")
}

/// Reads, changes and writes a stage while nobody else does.
fn change<T>(splat: &Path, undoable: bool, f: impl FnOnce(&mut Stage) -> Result<T>) -> Result<T> {
    let file = file_for(splat)?;
    let _held = hold()?;
    let mut stage = load(splat)?;
    let out = f(&mut stage)?;
    if undoable && file.is_file() {
        write_atomic(&before(&file), &std::fs::read(&file)?)?;
    } else if undoable {
        write_atomic(&before(&file), &text(&Stage::new(world_of(splat)?))?)?;
    }
    write_atomic(&file, &text(&stage)?)?;
    Ok(out)
}

fn text(stage: &Stage) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(stage).map_err(|e| Error::Io(e.to_string()))
}

/// Held until the file is dropped; other programs wait.
fn hold() -> Result<std::fs::File> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir)?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?;
    f.lock()?;
    Ok(f)
}

/// The collider to walk on: the chosen one, or the .glb beside the splat.
pub fn collider(stage: &Stage, splat: &Path) -> Option<PathBuf> {
    match &stage.collider {
        Some(c) => resolve(c).ok(),
        None => crate::export::sibling_mesh(splat)
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb"))),
    }
}

/// The notes whose text shows from here, nearest first.
pub fn notes_near(stage: &Stage, eye: Vec3) -> Vec<&Object> {
    let mut near: Vec<(f32, &Object)> = stage
        .objects
        .iter()
        .filter(|o| o.kind == Kind::Note && !o.hidden)
        .map(|o| (level(o, eye), o))
        .filter(|(d, o)| *d <= o.radius)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().map(|(_, o)| o).collect()
}

/// The portal one stands in.
pub fn portal_at(stage: &Stage, eye: Vec3) -> Option<&Object> {
    stage.objects.iter().find(|o| {
        let up = eye.y - o.position[1];
        o.kind == Kind::Portal
            && !o.hidden
            && level(o, eye) <= o.radius
            && (0.0..=o.size * 1.2).contains(&up)
    })
}

/// Distance on the ground: an eye is always above the foot of a thing.
fn level(o: &Object, eye: Vec3) -> f32 {
    (Vec3::from_array(o.position) - eye).with_y(0.0).length()
}

fn keys(action: &str) -> Vec<&'static str> {
    let own: &[&[&str]] = match action {
        "add" => &[OBJECT_KEYS],
        "update" => &[&["id"], OBJECT_KEYS],
        "remove" | "view_remove" => &[&["id"]],
        "set" => &[SETTING_KEYS],
        "say" => &[&["text", "position", "speak"]],
        "view_save" => &[&["id"], VIEW_KEYS],
        "pick" => &[&["at", "width", "height"], VIEW_KEYS],
        "film" => &[&["output", "width", "height", "fps", "overwrite"]],
        "export" => &[&["output", "overwrite"]],
        "import" => &[&["file", "overwrite"]],
        _ => &[],
    };
    let mut all = vec!["action"];
    if !matches!(action, "list" | "kinds") {
        all.push("input");
    }
    all.extend(own.concat());
    all
}

pub fn stage(args: &Value) -> Result<Value> {
    let action = opt_str(args, "action")?.unwrap_or("get");
    if !ACTIONS.contains(&action) {
        return Err(Error::Invalid(format!(
            "unknown stage action '{action}' (known: {})",
            ACTIONS.join(", ")
        )));
    }
    only_keys(&format!("stage {action}"), args, &keys(action))?;
    match action {
        "list" => return list(),
        "kinds" => return Ok(kinds()),
        _ => {}
    }
    let input = abs(resolve(str_arg(args, "input")?)?)?;
    if !input.is_file() {
        return Err(Error::NotFound(format!("no file {}", input.display())));
    }
    let id = || str_arg(args, "id");
    match action {
        "add" => {
            let o = change(&input, true, |s| s.add(args))?;
            Ok(json!({"success": true, "object": o}))
        }
        "update" => {
            let o = change(&input, true, |s| s.update(id()?, args))?;
            Ok(json!({"success": true, "object": o}))
        }
        "remove" => {
            change(&input, true, |s| {
                let (id, n) = (id()?, s.objects.len());
                s.objects.retain(|o| o.id != id);
                gone(n > s.objects.len(), "object", id)
            })?;
            Ok(json!({"success": true, "note": "undo brings it back"}))
        }
        "clear" => {
            change(&input, true, |s| {
                *s = Stage {
                    next: s.next,
                    ..Stage::new(s.world.clone())
                };
                Ok(())
            })?;
            Ok(json!({"success": true, "note": "the stage is empty; undo brings it back"}))
        }
        "set" => {
            change(&input, true, |s| s.set(args))?;
            get(&input)
        }
        "undo" => undo(&input),
        "say" => {
            let position = match args.get("position") {
                None | Some(Value::Null) => None,
                Some(p) => Some(serde_json::from_value(p.clone()).map_err(|_| {
                    Error::Invalid("'position' must be an array of 3 numbers".into())
                })?),
            };
            let speak = args.get("speak").and_then(Value::as_bool).unwrap_or(false);
            let words = str_arg(args, "text")?;
            let m = change(&input, false, |s| s.say(words, position, speak, now_ms()))?;
            Ok(json!({"success": true, "message": m,
                      "note": "shown by a window that has this world open"}))
        }
        "view_save" => {
            let v = change(&input, true, |s| s.put_view(opt_str(args, "id")?, args))?;
            Ok(json!({"success": true, "view": v}))
        }
        "view_remove" => {
            change(&input, true, |s| {
                let (id, n) = (id()?, s.views.len());
                s.views.retain(|v| v.id != id);
                gone(n > s.views.len(), "view", id)
            })?;
            Ok(json!({"success": true, "note": "undo brings it back"}))
        }
        "pick" => pick(&input, args),
        "film" => film(&input, args),
        "export" => export(&input, args),
        "import" => import(&input, args),
        _ => get(&input),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn gone(found: bool, what: &str, id: &str) -> Result<()> {
    if found {
        Ok(())
    } else {
        Err(Error::NotFound(format!("no {what} '{id}' in this stage")))
    }
}

fn get(input: &Path) -> Result<Value> {
    let s = load(input)?;
    Ok(json!({
        "success": true,
        "file": file_for(input)?.to_string_lossy(),
        "collider": collider(&s, input).map(|p| shown(&p)),
        "stage": s,
        "note": "places are in the splat file's units, x right, y up, z towards the viewer at yaw 0",
    }))
}

fn list() -> Result<Value> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(folder()?).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "json") {
            continue;
        }
        if let Ok(s) = read_file(&p) {
            all.push(
                json!({"world": s.world, "found": Path::new(&s.world).is_file(),
                            "objects": s.objects.len(), "views": s.views.len()}),
            );
        }
    }
    all.sort_by_key(|v| v["world"].as_str().unwrap_or_default().to_lowercase());
    Ok(json!({"success": true, "count": all.len(), "stages": all}))
}

fn kinds() -> Value {
    let path = |p: Option<PathBuf>| p.map(|p| shown(&p));
    json!({
        "success": true,
        "kinds": {
            "picture": "a picture file on a board (png, jpg, webp)",
            "screen": "a video file that plays, with sound",
            "figure": "a person or thing: a .glb model with its movements, or the built-in figure",
            "portal": "a ring that leads to another splat ('target')",
            "sound": "a sound that comes from one place",
            "note": "a text that shows when someone comes near; 'speak' reads it aloud",
        },
        "weather": Weather::ALL.map(Weather::name),
        "object_keys": OBJECT_KEYS,
        "view_keys": VIEW_KEYS,
        "settings": SETTING_KEYS,
        "ffmpeg": path(playback::ffmpeg().ok()),
        "espeak_ng": path(speech::find()),
    })
}

fn undo(input: &Path) -> Result<Value> {
    let file = file_for(input)?;
    {
        let _held = hold()?;
        let old = before(&file);
        if !old.is_file() {
            return Err(Error::NotFound("nothing to undo in this stage".into()));
        }
        let (mut back, now) = (read_file(&old)?, load(input)?);
        // Ids are never given twice, and messages are not part of the undo.
        back.next = back.next.max(now.next);
        back.messages.clone_from(&now.messages);
        write_atomic(&old, &text(&now)?)?;
        write_atomic(&file, &text(&back)?)?;
    }
    let mut out = get(input)?;
    out["undone"] = json!("the last change; undo again to redo it");
    Ok(out)
}

fn size(args: &Value) -> Result<[u32; 2]> {
    let s = [uint(args, "width", 1280)?, uint(args, "height", 720)?];
    if s.iter().any(|v| !(16..=4096).contains(v)) {
        return Err(Error::Invalid(
            "'width' and 'height' must be 16 to 4096".into(),
        ));
    }
    Ok(s)
}

/// The place in the world that one sees at a pixel of a picture made by `render`
/// with the same view and size.
fn pick(input: &Path, args: &Value) -> Result<Value> {
    let size = size(args)?;
    let at: [f32; 2] = serde_json::from_value(args["at"].clone())
        .map_err(|_| Error::Invalid("'at' must be [x, y] in pixels from the top left".into()))?;
    let d = View::default();
    let mut seen = args.clone();
    if seen.get("fov_deg").is_none() {
        seen["fov_deg"] = json!(d.fov_deg);
    }
    // A saved view checks the same numbers.
    let view = Stage::new(String::new()).put_view(None, &seen)?.view();
    let (splats, _, _) = crate::ops::load(input)?;
    let framing =
        Framing::of(&splats).ok_or_else(|| Error::Invalid("the splat is empty".into()))?;
    let share = [at[0] / size[0] as f32, at[1] / size[1] as f32];
    let (eye, dir) = framing.ray(&view, size, share);
    let hit = Points::of(&splats)
        .hit(eye, dir)
        .ok_or_else(|| Error::NotFound("nothing solid at this place of the picture".into()))?;
    // Turned to the viewer, for something that stands there.
    let turn = (eye.x - hit.x).atan2(eye.z - hit.z).to_degrees();
    Ok(
        json!({"success": true, "position": hit.to_array(), "distance": (hit - eye).length(),
              "facing_turn_deg": turn, "eye": eye.to_array()}),
    )
}

fn target(args: &Value, ending: &str) -> Result<PathBuf> {
    let out = abs(resolve_out(str_arg(args, "output")?)?)?;
    if !out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ending))
    {
        return Err(Error::Unsupported(format!(
            "'output' must be a .{ending} file"
        )));
    }
    let overwrite = args["overwrite"].as_bool().unwrap_or(false);
    if out.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            out.display()
        )));
    }
    Ok(out)
}

fn film(input: &Path, args: &Value) -> Result<Value> {
    let fps = uint(args, "fps", 30)?;
    if !(1..=60).contains(&fps) {
        return Err(Error::Invalid("'fps' must be 1 to 60".into()));
    }
    let plan = tour::FilmPlan {
        output: target(args, "mp4")?,
        size: size(args)?,
        fps,
    };
    tour::film(input, &load(input)?, &plan)
}

fn export(input: &Path, args: &Value) -> Result<Value> {
    let out = target(args, "json")?;
    let mut s = load(input)?;
    s.messages.clear();
    write_atomic(&out, &text(&s)?)?;
    Ok(json!({"success": true, "output": out.to_string_lossy(),
              "note": "pictures, models, films and sounds stay where they are; the file names them"}))
}

fn import(input: &Path, args: &Value) -> Result<Value> {
    let file = resolve(str_arg(args, "file")?)?;
    let mut new = read_file(&file)?;
    new.world = world_of(input)?;
    let left_out = new.check_all()?;
    let overwrite = args["overwrite"].as_bool().unwrap_or(false);
    change(input, true, |s| {
        if !overwrite && !(s.objects.is_empty() && s.views.is_empty()) {
            return Err(Error::Exists(
                "this world already has a stage (pass overwrite=true to replace it)".into(),
            ));
        }
        *s = new;
        Ok(())
    })?;
    let mut out = get(input)?;
    out["left_out"] = json!(left_out);
    Ok(out)
}

#[cfg(test)]
mod tests;
