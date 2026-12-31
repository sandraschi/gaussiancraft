#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::super::tests::harness;
use super::*;
use egui_kittest::kittest::Queryable;
use splat_view::glam::Vec3;

/// A dense blob on disk and the window state that shows it.
fn world() -> (tempfile::TempDir, String, Framing, Points) {
    // The harness gives the tests a data folder of their own.
    drop(harness(400.0, 300.0));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.ply").to_string_lossy().into_owned();
    dispatch("synth", &json!({"path": path, "count": 60000})).unwrap();
    let splats = gaussiancraft_core::load_splats(&path).unwrap();
    let framing = Framing::of(&splats).unwrap();
    (dir, path, framing, Points::of(&splats))
}

const SIZE: [u32; 2] = [800, 600];

#[test]
fn a_click_places_a_thing_that_others_see_and_their_changes_come_back() {
    let (_d, path, framing, points) = world();
    let mut s = StageView::default();
    s.open(&path, framing, points);
    let view = View::default();
    s.next_click = Some(Click::Add(json!({"kind": "note", "text": "hi"})));
    s.click(&view, SIZE, [0.5, 0.5]);
    assert_eq!(s.note, "");
    let id = s.selected.clone().unwrap();
    assert!(s.next_click.is_none());
    let on_disk = |path: &str| stage::load(Path::new(path)).unwrap();
    assert_eq!(on_disk(&path).objects[0].id, id);

    // Changed in the panel, saved through the bus.
    s.object_mut(Some(&id)).unwrap().text = Some("hello".into());
    s.object_mut(Some(&id)).unwrap().name = "Pin".into();
    s.stage.weather = Some(gaussiancraft_core::stage::model::Weather::Snow);
    s.save_edits();
    let d = on_disk(&path);
    assert_eq!(d.objects[0].text.as_deref(), Some("hello"));
    assert!(d.weather.is_some());
    // A refused change goes back and says why.
    s.object_mut(Some(&id)).unwrap().text = None;
    s.save_edits();
    assert!(s.note.contains("text"), "{}", s.note);
    assert_eq!(s.stage.objects[0].text.as_deref(), Some("hello"));

    // An agent adds something: the window takes it in by itself.
    let add = json!({"action": "add", "input": path, "kind": "figure", "position": [0, 0, 0]});
    dispatch("stage", &add).unwrap();
    s.stamp = None;
    s.looked = Instant::now() - Duration::from_secs(1);
    let mut v = view;
    s.tick(&egui::Context::default(), &mut v);
    assert_eq!(s.stage.objects.len(), 2);

    // Clicking a thing selects it, clicking nothing lets go.
    s.selected = None;
    s.click(&view, SIZE, [0.5, 0.5]);
    assert!(s.selected.is_some());
    s.click(&view, SIZE, [0.01, 0.01]);
    assert!(s.selected.is_none());
}

#[test]
fn walking_stays_on_the_floor_and_a_portal_leads_on() {
    let (_d, path, framing, points) = world();
    let mut s = StageView::default();
    s.open(&path, framing, points);
    s.send("set", json!({"floor": -1.0}));
    let mut view = View::default();
    let before = s.eye(&view);
    s.set_walking(true, &mut view);
    let start = s.eye(&view);
    assert!((start.y - 0.6).abs() < 1e-3 && (start.x - before.x).abs() < 1e-3);
    for _ in 0..10 {
        s.walk(&mut view, [1.0, 0.0, 0.0], false, 0.1);
    }
    let there = s.eye(&view);
    assert!(
        (there.z - start.z + 1.6).abs() < 0.01,
        "ahead is -z: {there}"
    );
    assert!((there.y - 0.6).abs() < 1e-3);
    // Looking around does not move.
    view.yaw_deg += 90.0;
    s.turned(&mut view, there);
    assert!((s.eye(&view) - there).length() < 1e-3);

    let ctx = egui::Context::default();
    s.tick(&ctx, &mut view);
    let foot = [there.x, -1.0, there.z];
    s.send(
        "add",
        json!({"kind": "portal", "target": path, "position": foot}),
    );
    s.tick(&ctx, &mut view);
    assert_eq!(
        s.go_to.take().as_deref().map(Path::new),
        Some(Path::new(&path))
    );
    s.tick(&ctx, &mut view);
    assert!(s.go_to.is_none(), "once, not in every frame");
    // Back to turning around the scene without a jump.
    s.set_walking(false, &mut view);
    assert!((s.eye(&view) - there).length() < 1e-3);
    assert!(view.distance_scale >= 0.05);
}

#[test]
fn the_tour_runs_and_a_hand_on_the_camera_stops_it() {
    let (_d, path, framing, points) = world();
    let mut s = StageView::default();
    s.open(&path, framing, points);
    s.start_tour();
    assert!(!s.is_touring() && s.note.contains("save one first"));
    s.send("view_save", json!({"yaw_deg": 77, "text": "Hello"}));
    s.start_tour();
    let (ctx, mut view) = (egui::Context::default(), View::default());
    let end = Instant::now() + Duration::from_secs(10);
    while s.tour.is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        s.tick(&ctx, &mut view);
    }
    assert_eq!(view.yaw_deg, 77.0);
    s.hands_on();
    assert!(!s.is_touring());
}

#[test]
fn measuring_gives_metres() {
    let (_d, path, framing, points) = world();
    let mut s = StageView::default();
    s.open(&path, framing, points);
    s.next_click = Some(Click::Measure);
    for x in [0.45, 0.55, 0.5] {
        s.click(&View::default(), SIZE, [x, 0.5]);
        assert!(s.next_click.is_some());
    }
    assert_eq!(s.measured.len(), 1, "the third click starts anew");
}

/// Every field of the panel has a name (the harness checks it), for every kind.
#[test]
fn the_panel_shows_every_kind_of_thing() {
    let (d, path, framing, points) = world();
    let png = d.path().join("a.png");
    std::fs::write(&png, b"x").unwrap();
    let mp4 = d.path().join("a.mp4");
    std::fs::write(&mp4, b"x").unwrap();
    let mut ui = harness(1400.0, 1400.0);
    let app = ui.state_mut();
    app.stage.open(&path, framing, points);
    app.stage.sound_on = false;
    for (kind, more) in [
        ("picture", json!({"file": png})),
        ("screen", json!({"file": mp4})),
        ("figure", json!({})),
        ("portal", json!({"target": path})),
        ("sound", json!({"file": mp4})),
        ("note", json!({"text": "hi"})),
    ] {
        let mut args = more;
        args["kind"] = json!(kind);
        args["position"] = json!([0, 0, 0]);
        assert!(app.stage.send("add", args).is_some(), "{}", app.stage.note);
    }
    app.stage.send("set", json!({"sky": {"top": [0, 0, 1]}}));
    app.stage.send("view_save", json!({"yaw_deg": 5}));
    let ids: Vec<String> = app
        .stage
        .stage
        .objects
        .iter()
        .map(|o| o.id.clone())
        .collect();
    ui.run_steps(3);
    ui.get_by_label("Sky, weather, sound").click();
    ui.run_steps(8);
    ui.get_by_label("Saved views, tour, film").click();
    ui.run_steps(8);
    for id in ids {
        ui.state_mut().stage.selected = Some(id);
        ui.run_steps(8);
        ui.get_by_label("Move: click a place");
    }
    ui.get_by_label("Play tour (T)");
    // Looking at the panel changes nothing.
    let s = &ui.state().stage;
    assert_eq!(s.stage, s.saved);
    ui.get_by_label("Add Note").click();
    ui.run_steps(2);
    assert!(matches!(ui.state().stage.next_click, Some(Click::Add(_))));
    ui.key_press(egui::Key::Escape);
    ui.run_steps(2);
    assert!(ui.state().stage.next_click.is_none());
}

#[test]
fn the_ray_of_a_click_is_the_ray_of_the_picture() {
    let (_d, path, framing, points) = world();
    let mut s = StageView::default();
    s.open(&path, framing, points);
    let view = View::default();
    let args = json!({"kind": "note", "text": "a"});
    s.next_click = Some(Click::Add(args));
    s.click(&view, SIZE, [0.6, 0.45]);
    let p = Vec3::from_array(s.stage.objects[0].position);
    let (at, _) = framing.project(&view, SIZE, p).unwrap();
    assert!(
        (at[0] - 0.6).abs() < 0.01 && (at[1] - 0.45).abs() < 0.01,
        "{at:?}"
    );
}
