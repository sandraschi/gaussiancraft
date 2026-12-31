//! Work that can take long (loading, converting, rendering) runs on a thread,
//! so the window keeps drawing and shows what is going on.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::{egui, wgpu};
use gaussiancraft_core::{dispatch, Error};
use serde_json::{json, Value};
use splat_view::{LiveScene, Points, View};

use super::SplatApp;

/// One bus call in progress.
pub(super) struct Job {
    op: &'static str,
    args: Value,
    started: Instant,
    rx: Receiver<Result<Value, Error>>,
}

enum LoadStep {
    Stage(&'static str),
    Ready(Box<LiveScene>, Points),
    Failed(Error),
}

/// One file on its way to the viewport.
pub(super) struct Loading {
    path: String,
    stage: &'static str,
    started: Instant,
    rx: Receiver<LoadStep>,
}

/// The parts of the renderer a thread needs to upload a scene.
type Gpu = (wgpu::Device, wgpu::Queue, wgpu::TextureFormat);

fn load(
    path: &str,
    gpu: Option<Gpu>,
    tell: &mpsc::Sender<LoadStep>,
) -> Result<(LiveScene, Points), Error> {
    let splats = gaussiancraft_core::load_splats(path)?;
    let (device, queue, format) =
        gpu.ok_or_else(|| Error::Unsupported("there is no graphics adapter to draw with".into()))?;
    let _ = tell.send(LoadStep::Stage("sending it to the graphics card"));
    let scene = LiveScene::new(&device, &queue, format, &splats, 1.0)
        .map_err(|e| Error::Io(e.to_string()))?;
    Ok((scene, Points::of(&splats)))
}

impl SplatApp {
    /// Start loading `self.path` for the viewport.
    pub(super) fn load_scene(&mut self, frame: &eframe::Frame) {
        if self.path.trim().is_empty() {
            self.status_text = "Choose a splat file first (File > Open)".to_string();
            return;
        }
        let gpu = frame
            .wgpu_render_state()
            .map(|rs| (rs.device.clone(), rs.queue.clone(), rs.target_format));
        let (tx, rx) = mpsc::channel();
        let path = self.path.clone();
        std::thread::spawn(move || {
            let step = match load(&path, gpu, &tx) {
                Ok((scene, points)) => LoadStep::Ready(Box::new(scene), points),
                Err(e) => LoadStep::Failed(e),
            };
            let _ = tx.send(step);
        });
        self.status_text = format!("Opening {}", self.path);
        // A load that is still running is dropped: only the newest one counts.
        self.loading = Some(Loading {
            path: self.path.clone(),
            stage: "reading the file",
            started: Instant::now(),
            rx,
        });
    }

    fn poll_loading(&mut self, frame: &eframe::Frame) {
        let Some(l) = self.loading.as_mut() else {
            return;
        };
        let step = match l.rx.try_recv() {
            Ok(LoadStep::Stage(s)) => {
                l.stage = s;
                return;
            }
            Ok(step) => step,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                LoadStep::Failed(Error::Io("loading stopped unexpectedly".into()))
            }
        };
        let path = std::mem::take(&mut l.path);
        self.loading = None;
        match step {
            LoadStep::Ready(scene, points) => {
                let count = scene.count();
                self.stage.open(&path, scene.framing(), points);
                if let Some(rs) = frame.wgpu_render_state() {
                    rs.renderer.write().callback_resources.insert(*scene);
                }
                self.loaded = Some(count);
                self.scene_path = path.clone();
                self.last_inspect = None;
                self.view = if super::is_sample(&path) {
                    super::SAMPLE_VIEW
                } else {
                    View::default()
                };
                if std::mem::take(&mut self.arrive_walking) {
                    // The first saved view is where one arrives.
                    if let Some(v) = self.stage.stage.views.first() {
                        self.view = v.view();
                    }
                    self.stage.set_walking(true, &mut self.view);
                }
                self.viewport_note.clear();
                let name = std::path::Path::new(&path)
                    .file_name()
                    .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                self.status_text = format!("Opened {name}: {count} splats");
                self.remember(path);
            }
            LoadStep::Failed(e) => {
                self.viewport_note = format!("Could not open {path}: {e}");
                self.set_error("open", e);
            }
            LoadStep::Stage(_) => {}
        }
    }

    pub(super) fn remember(&mut self, path: String) {
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(10);
    }

    /// Run one bus call on a thread. One at a time: two edits of the same file
    /// must not run into each other.
    pub(super) fn run_op(&mut self, op: &'static str, args: Value) {
        if let Some(j) = &self.job {
            self.status_text = format!("Still busy with '{}'. Try again when it is done.", j.op);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let sent = args.clone();
        std::thread::spawn(move || {
            let _ = tx.send(dispatch(op, &sent));
        });
        self.status_text = format!("{op}: working...");
        self.job = Some(Job {
            op,
            args,
            started: Instant::now(),
            rx,
        });
    }

    fn poll_job(&mut self) {
        let Some(j) = &self.job else {
            return;
        };
        let result = match j.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(Error::Io("it stopped unexpectedly".into())),
        };
        if let Some(j) = self.job.take() {
            self.finish_op(j.op, j.args, result);
        }
    }

    fn finish_op(&mut self, op: &'static str, args: Value, result: Result<Value, Error>) {
        let v = match result {
            Ok(v) => v,
            Err(e) => {
                if e.error_type() == "needs_download" {
                    self.ask_download = Some(args);
                }
                self.worlds.confirm_spend = false;
                self.worlds.confirm_delete = false;
                self.media.disarm();
                self.set_error(op, e);
                return;
            }
        };
        let warnings: Vec<&str> = v["warnings"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let made = v["output"].as_str().or(v["path"].as_str());
        let mut status = match made.filter(|_| op != "inspect" && v["dry_run"] != true) {
            Some(p) => format!("{op}: wrote {p}"),
            None => format!("{op}: done"),
        };
        if !warnings.is_empty() {
            status = format!("{status}. Note: {}", warnings.join("; "));
        }
        self.result_file = made
            .filter(|p| matches!(op, "convert" | "edit" | "merge" | "recolor") && is_splat(p))
            .map(str::to_string);
        match op {
            "inspect" => self.last_inspect = Some(v.clone()),
            "synth" => {
                if let Some(p) = v["path"].as_str() {
                    self.path = p.to_string();
                    self.pending_open = true;
                }
            }
            "worlds" => {
                let action = args["action"].as_str().unwrap_or_default();
                self.worlds.ingest_result(action, &v);
                if matches!(action, "fetch" | "gallery_fetch") {
                    self.library.refresh();
                }
                if action == "gallery_fetch" {
                    if let Some(p) = v.pointer("/result/path").and_then(Value::as_str) {
                        self.open_path(p.to_string());
                    }
                }
                if action == "generate" && v["dry_run"] == false {
                    self.refresh_credit_chip();
                }
            }
            "prompts" => self.worlds.ingest_helper(&v),
            "plex" | "paintings" => {
                self.media.ingest_result(op, &v);
                if v["dry_run"] == false {
                    self.refresh_credit_chip();
                }
            }
            _ => {}
        }
        self.set_result(op, v);
        self.status_text = status;
    }

    /// The answer to "may GaussianCraft download splat-transform?".
    pub(super) fn download_allowed(&mut self, yes: bool) {
        let Some(mut args) = self.ask_download.take() else {
            return;
        };
        if yes {
            args["allow_download"] = json!(true);
            self.run_op("convert", args);
        } else {
            self.status_text = "Nothing was downloaded".to_string();
        }
    }

    /// Take in finished work; ask for the next frame while some is running.
    pub(super) fn poll_work(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.poll_loading(frame);
        self.poll_job();
        if self.loading.is_some() || self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// What is running, for the status bar and the viewport.
    pub(super) fn working_on(&self) -> Option<String> {
        if let Some(l) = &self.loading {
            let s = l.started.elapsed().as_secs();
            return Some(format!("Opening {}: {} ({s} s)", l.path, l.stage));
        }
        let j = self.job.as_ref()?;
        Some(format!(
            "{}: working ({} s)",
            j.op,
            j.started.elapsed().as_secs()
        ))
    }
}

/// A file the viewport can draw.
pub(super) fn is_splat(path: &str) -> bool {
    has_extension(path, &["ply", "spz", "splat"])
}

pub(super) fn has_extension(path: &str, known: &[&str]) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| known.iter().any(|k| e.eq_ignore_ascii_case(k)))
}
