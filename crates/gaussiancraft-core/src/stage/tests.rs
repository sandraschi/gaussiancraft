#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use serde_json::{json, Value};
use splat_view::glam::Vec3;
use splat_view::{Style, View};

use super::items::{Moment, Props};
use super::*;
use crate::dispatch;

struct World {
    dir: tempfile::TempDir,
    input: String,
    _one_at_a_time: std::sync::MutexGuard<'static, ()>,
}

/// A small splat and its own data folder.
fn world() -> World {
    let guard = crate::ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("GAUSSIANCRAFT_DATA", dir.path().join("data"));
    std::env::remove_var("GAUSSIANCRAFT_ROOT");
    let input = dir.path().join("w.ply").to_string_lossy().into_owned();
    dispatch("synth", &json!({"path": input, "count": 300})).unwrap();
    World {
        dir,
        input,
        _one_at_a_time: guard,
    }
}

impl World {
    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.dir.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        p.to_string_lossy().into_owned()
    }

    fn picture(&self, name: &str) -> String {
        let img = splat_view::Image {
            width: 4,
            height: 2,
            rgba: vec![200; 32],
        };
        self.file(name, &img.to_png().unwrap())
    }

    fn run(&self, action: &str, more: Value) -> crate::Result<Value> {
        let mut args = more;
        args["action"] = json!(action);
        args["input"] = json!(self.input);
        dispatch("stage", &args)
    }

    fn ok(&self, action: &str, more: Value) -> Value {
        self.run(action, more)
            .unwrap_or_else(|e| panic!("{action}: {e}"))
    }

    fn error(&self, action: &str, more: Value) -> String {
        self.run(action, more).unwrap_err().to_string()
    }

    fn stage(&self) -> Stage {
        load(Path::new(&self.input)).unwrap()
    }
}

#[test]
fn objects_are_kept_changed_removed_and_brought_back() {
    let w = world();
    let pic = w.picture("a.png");
    let o = w.ok(
        "add",
        json!({"kind": "picture", "file": pic, "position": [1, 2, 3], "name": "A"}),
    );
    let id = o["object"]["id"].as_str().unwrap().to_string();
    let o = w.ok("update", json!({"id": id, "size": 2.5, "name": null}));
    assert_eq!(
        (&o["object"]["size"], &o["object"]["name"]),
        (&json!(2.5), &json!(""))
    );
    // The same world written another way has the same stage.
    let again = w.dir.path().join(".").join("w.ply");
    assert_eq!(load(&again).unwrap().objects.len(), 1);
    w.ok("remove", json!({"id": id}));
    assert!(w.stage().objects.is_empty());
    w.ok("undo", json!({}));
    assert_eq!(w.stage().objects[0].size, 2.5);
    w.ok("undo", json!({}));
    assert!(w.stage().objects.is_empty(), "undo twice is redo");
    // An id is never given to something else.
    let o = w.ok("add", json!({"kind": "figure", "position": [0, 0, 0]}));
    assert_ne!(o["object"]["id"], json!(id));
    let all = dispatch("stage", &json!({"action": "list"})).unwrap();
    assert_eq!(
        (&all["count"], &all["stages"][0]["found"]),
        (&json!(1), &json!(true))
    );
}

#[test]
fn wrong_entries_are_refused_and_change_nothing() {
    let w = world();
    let txt = w.file("a.txt", b"x");
    let at = json!([0, 0, 0]);
    for (args, says) in [
        (json!({"kind": "tree", "position": at}), "kind"),
        (json!({"kind": "figure"}), "position"),
        (json!({"kind": "figure", "position": [0, 1]}), "object"),
        (
            json!({"kind": "figure", "position": [0, 0, 1e9]}),
            "position",
        ),
        (json!({"kind": "figure", "position": at, "size": 0}), "size"),
        (
            json!({"kind": "figure", "position": at, "colour": 1}),
            "colour",
        ),
        (json!({"kind": "picture", "position": at}), "file"),
        (
            json!({"kind": "picture", "position": at, "file": txt}),
            "png",
        ),
        (
            json!({"kind": "picture", "position": at, "file": "no.png"}),
            "no.png",
        ),
        (
            json!({"kind": "screen", "position": at, "file": "http://x/a.mp4"}),
            "a.mp4",
        ),
        (json!({"kind": "portal", "position": at}), "target"),
        (json!({"kind": "note", "position": at}), "text"),
        (
            json!({"kind": "note", "position": at, "text": "x".repeat(3000)}),
            "2000",
        ),
    ] {
        let e = w.error("add", args.clone());
        assert!(e.contains(says), "{args}: {e}");
    }
    assert!(w
        .error("update", json!({"id": "o9", "size": 1}))
        .contains("o9"));
    assert!(w.error("set", json!({})).contains("nothing to set"));
    assert!(w
        .error("set", json!({"light": [2, 0, 0]}))
        .contains("light"));
    assert!(w
        .error("set", json!({"voice": "en -w x"}))
        .contains("voice"));
    assert!(w.error("nonsense", json!({})).contains("nonsense"));
    assert!(!file_for(Path::new(&w.input)).unwrap().exists());
}

#[test]
fn settings_views_and_messages() {
    let w = world();
    let pano = w.picture("sky.png");
    w.ok(
        "set",
        json!({"weather": "snow", "sky": {"panorama": pano}, "light": [1, 0.9, 0.8], "scale": 2}),
    );
    // The size of new things follows the scale of the world.
    let o = w.ok("add", json!({"kind": "figure", "position": [0, 0, 0]}));
    assert!((o["object"]["size"].as_f64().unwrap() - 3.4).abs() < 1e-5);
    w.ok("set", json!({"weather": null}));
    let s = w.stage();
    assert!(s.weather.is_none() && s.sky.is_some() && s.light.is_some());

    let v = w.ok("view_save", json!({"yaw_deg": 30, "text": "Hello"}));
    let id = v["view"]["id"].clone();
    w.ok("view_save", json!({"id": id, "yaw_deg": 60}));
    let s = w.stage();
    assert_eq!((s.views.len(), s.views[0].yaw_deg), (1, 60.0));
    assert_eq!(s.views[0].text.as_deref(), Some("Hello"));
    w.ok("view_remove", json!({"id": id}));

    for i in 0..25 {
        w.ok(
            "say",
            json!({"text": format!("n{i}"), "position": [0, 1, 0]}),
        );
    }
    let s = w.stage();
    assert_eq!(
        (s.messages.len(), s.messages[19].text.as_str()),
        (20, "n24")
    );
    assert!(w.error("say", json!({"text": " "})).contains("text"));
    // A message is no change that undo would take back.
    w.ok("undo", json!({}));
    assert_eq!((w.stage().views.len(), w.stage().messages.len()), (1, 20));
}

#[test]
fn a_stage_travels_as_a_file_and_leaves_out_what_is_missing() {
    let w = world();
    let (a, b) = (w.picture("a.png"), w.picture("b.png"));
    for f in [&a, &b] {
        w.ok(
            "add",
            json!({"kind": "picture", "file": f, "position": [0, 0, 0]}),
        );
    }
    w.ok("set", json!({"sky": {"panorama": b}, "weather": "rain"}));
    let out = w.dir.path().join("s.json").to_string_lossy().into_owned();
    w.ok("export", json!({"output": out}));
    assert!(w.error("export", json!({"output": out})).contains("exists"));
    std::fs::remove_file(&b).unwrap();
    assert!(w
        .error("import", json!({"file": out}))
        .contains("overwrite"));
    let r = w.ok("import", json!({"file": out, "overwrite": true}));
    assert_eq!(
        r["left_out"].as_array().unwrap().len(),
        2,
        "{}",
        r["left_out"]
    );
    let s = w.stage();
    assert!(s.objects.len() == 1 && s.sky.is_none() && s.weather.is_some());
    assert!(w
        .error("import", json!({"file": a, "overwrite": true}))
        .contains("not a stage"));
}

#[test]
fn an_agent_cannot_place_or_open_files_outside_its_folders() {
    let w = world();
    let inside = w.dir.path().join("in");
    std::fs::create_dir_all(&inside).unwrap();
    let secret = w.picture("secret.png");
    let splat = inside.join("w.ply").to_string_lossy().into_owned();
    std::fs::copy(&w.input, &splat).unwrap();
    let place = json!({"action": "add", "input": splat, "kind": "picture",
                       "file": secret, "position": [0, 0, 0]});
    dispatch("stage", &place).unwrap();
    let stage = load(Path::new(&splat)).unwrap();
    crate::paths::set_automation_roots(&inside, &inside).unwrap();
    let refused = dispatch("stage", &place);
    // Placed earlier by someone else: not opened for the agent either.
    let mut props = Props::new(true);
    let shown = props.extras(&stage, &moment(0.0)).items.len();
    let (opened, screen) = (
        playback::Film::open(&secret, false, true).is_ok(),
        playback::Sound::open(&secret, 1, false).is_ok(),
    );
    crate::paths::clear_automation_roots();
    assert!(refused.is_err());
    assert_eq!((shown, props.problems().len()), (0, 1));
    assert!(!opened && !screen);
}

fn moment(seconds: f32) -> Moment {
    Moment {
        seconds,
        eye: Vec3::new(0.0, 1.6, 4.0),
        right: Vec3::X,
        ahead: Vec3::NEG_Z,
        markers: false,
    }
}

#[test]
fn every_kind_becomes_something_to_draw() {
    let w = world();
    let pic = w.picture("a.png");
    let glb = w.file("m.glb", &figure::tests::moving_glb());
    let at = json!([0, 0, 0]);
    for o in [
        json!({"kind": "picture", "file": pic}),
        json!({"kind": "figure"}),
        json!({"kind": "figure", "file": glb}),
        json!({"kind": "portal", "target": w.input}),
        json!({"kind": "note", "text": "hi", "face_viewer": true}),
        json!({"kind": "note", "text": "hidden", "hidden": true}),
    ] {
        let mut o = o;
        o["position"] = at.clone();
        w.ok("add", o);
    }
    w.ok(
        "set",
        json!({"weather": "fireflies", "sky": {"top": [0, 0, 0.2]}}),
    );
    let mut props = Props::new(true);
    let s = w.stage();
    let a = props.extras(&s, &moment(0.0));
    assert_eq!(props.problems(), Vec::<String>::new());
    assert!(a.sky.is_some());
    let mut keys: Vec<u64> = a.items.iter().map(|i| i.key).collect();
    keys.dedup();
    // picture, figure, model, ring and disc, pin, weather
    assert_eq!((a.items.len(), keys.len()), (7, 7));
    assert_eq!(a.items[4].style, Style::Swirl);
    // What stands still is not sent to the graphics card again; what moves is.
    let b = props.extras(&s, &moment(0.5));
    let same = |i: usize| std::sync::Arc::ptr_eq(&a.items[i].mesh, &b.items[i].mesh);
    assert!(same(0) && same(3) && !same(1) && !same(2));
}

#[test]
fn notes_show_near_by_and_portals_open_when_entered() {
    let w = world();
    let p = json!({"kind": "portal", "target": w.input, "position": [5, 0, 0]});
    w.ok("add", p);
    w.ok(
        "add",
        json!({"kind": "note", "text": "a", "position": [0, 0, 0]}),
    );
    let s = w.stage();
    let near = |x: f32| notes_near(&s, Vec3::new(x, 1.6, 0.0)).len();
    assert_eq!((near(1.0), near(3.0)), (1, 0));
    let inside = |x: f32, y: f32| portal_at(&s, Vec3::new(x, y, 0.0)).is_some();
    assert!(inside(4.8, 1.6) && !inside(3.0, 1.6) && !inside(5.0, 9.0));
}

#[test]
fn pick_finds_the_place_that_the_picture_shows() {
    let w = world();
    let dense = json!({"path": w.input, "count": 60000, "overwrite": true});
    dispatch("synth", &dense).unwrap();
    let r = w.ok(
        "pick",
        json!({"at": [320, 180], "width": 640, "height": 360}),
    );
    assert!(r["distance"].as_f64().unwrap() > 0.0);
    // Seen from the front the facing direction is the front.
    assert!(r["facing_turn_deg"].as_f64().unwrap().abs() < 5.0, "{r}");
    let e = w.error("pick", json!({"at": [1, 1], "width": 640, "height": 360}));
    assert!(e.contains("nothing solid"), "{e}");
}

/// Real pictures and films; skipped where there is no graphics card or ffmpeg.
#[test]
fn a_film_of_the_stage_is_written_and_plays_on_a_screen() {
    let w = world();
    if playback::ffmpeg().is_err() {
        eprintln!("skipped, no ffmpeg");
        return;
    }
    w.ok("add", json!({"kind": "figure", "position": [0, 0, 0]}));
    w.ok("view_save", json!({"yaw_deg": 0, "seconds": 0.5}));
    w.ok(
        "view_save",
        json!({"yaw_deg": 90, "seconds": 0.5, "travel_seconds": 1}),
    );
    let mp4 = w.dir.path().join("f.mp4").to_string_lossy().into_owned();
    let small = json!({"output": mp4, "width": 160, "height": 90, "fps": 10});
    match w.run("film", small.clone()) {
        Ok(r) => assert_eq!((&r["pictures"], &r["seconds"]), (&json!(20), &json!(2.0))),
        Err(e) if e.to_string().contains("no GPU") => {
            eprintln!("skipped: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    }
    assert!(w.error("film", small).contains("exists"));
    assert!(!w.dir.path().join("f.mp4.gaussiancraft-tmp").exists());
    // The film can hang in the world itself.
    w.ok(
        "add",
        json!({"kind": "screen", "file": mp4, "position": [0, 1, 0]}),
    );
    let mut props = Props::new(true);
    let s = w.stage();
    let view = View::default();
    let framing = Framing::of(&crate::ops::load(Path::new(&w.input)).unwrap().0).unwrap();
    let at = |props: &mut Props, t: f32| {
        let e = props.extras(&s, &Moment::of(&framing, &view, t));
        e.items.last().unwrap().picture.clone().unwrap()
    };
    let (a, b) = (at(&mut props, 0.0), at(&mut props, 1.0));
    assert_eq!((a.width, a.height), (160, 90));
    assert!(!std::sync::Arc::ptr_eq(&a, &b), "it plays");
    // Longer than the film: it starts again.
    at(&mut props, 5.0);
    assert_eq!(props.problems(), Vec::<String>::new());
    // And a stage can be part of a still picture.
    let png = w.dir.path().join("p.png").to_string_lossy().into_owned();
    let still = json!({"input": w.input, "output": png, "stage": true, "width": 160, "height": 90});
    let r = dispatch("render", &still).unwrap();
    assert_eq!(r["stage"]["objects"], json!(2));
}

#[test]
fn a_text_is_spoken_into_a_file_once() {
    let _w = world();
    if speech::find().is_none() {
        eprintln!("skipped, no eSpeak NG");
        return;
    }
    let (wav, long) = speech::speak("-h Welcome to the lighthouse.", "en").unwrap();
    assert!(long > 0.8 && long < 10.0, "{long} s");
    let made = std::fs::metadata(&wav).unwrap().modified().unwrap();
    let again = speech::speak("-h Welcome to the lighthouse.", "en").unwrap();
    assert_eq!(again.0, wav);
    assert_eq!(std::fs::metadata(&wav).unwrap().modified().unwrap(), made);
}
