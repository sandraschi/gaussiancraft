//! `render`: headless GPU still of a splat file, written as PNG.

use serde_json::{json, Value};
use splat_view::{path, Extras, Framing, RenderOptions, View, ViewError};

use crate::edit::only_keys;
use crate::error::{Error, Result};
use crate::ops::load;
use crate::paths::{resolve, str_arg, write_atomic};
use crate::stage::items::{Moment, Props};
use crate::stage::model::Stage;

fn opt_f32(args: &Value, key: &str, default: f32) -> Result<f32> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .map(|x| x as f32)
            .ok_or_else(|| Error::Invalid(format!("'{key}' must be a finite number"))),
    }
}

fn opt_u32(args: &Value, key: &str, default: u32) -> Result<u32> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .and_then(|x| u32::try_from(x).ok())
            .ok_or_else(|| Error::Invalid(format!("'{key}' must be a positive integer"))),
    }
}

fn opt_vec3(args: &Value, key: &str, default: [f32; 3]) -> Result<[f32; 3]> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let a = v
                .as_array()
                .filter(|a| a.len() == 3)
                .ok_or_else(|| Error::Invalid(format!("'{key}' must be an array of 3 numbers")))?;
            let mut out = [0.0f32; 3];
            for (i, x) in a.iter().enumerate() {
                out[i] =
                    x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| {
                        Error::Invalid(format!("'{key}' must hold finite numbers"))
                    })? as f32;
            }
            Ok(out)
        }
    }
}

impl From<ViewError> for Error {
    fn from(e: ViewError) -> Self {
        match e {
            ViewError::NoGpu(m) => {
                Error::Unsupported(format!("no GPU available for rendering: {m}"))
            }
            ViewError::Input(m) => Error::Invalid(m),
            ViewError::Gpu(m) | ViewError::Encode(m) => Error::Io(m),
        }
    }
}

fn parse_keyframes(args: &Value, base: &View) -> Result<Option<Vec<View>>> {
    let Some(raw) = args.get("keyframes") else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let arr = raw
        .as_array()
        .filter(|a| a.len() >= 2 && a.len() <= 64)
        .ok_or_else(|| Error::Invalid("'keyframes' must hold 2 to 64 camera objects".into()))?;
    let mut out = Vec::with_capacity(arr.len());
    for kf in arr {
        only_keys(
            "a keyframe",
            kf,
            &["yaw_deg", "pitch_deg", "fov_deg", "distance_scale", "pan"],
        )?;
        out.push(View {
            yaw_deg: opt_f32(kf, "yaw_deg", base.yaw_deg)?,
            pitch_deg: opt_f32(kf, "pitch_deg", base.pitch_deg)?,
            fov_deg: opt_f32(kf, "fov_deg", base.fov_deg)?,
            distance_scale: opt_f32(kf, "distance_scale", base.distance_scale)?,
            pan: opt_vec3(kf, "pan", base.pan)?,
        });
    }
    Ok(Some(out))
}

/// The things placed in the world, when `stage` asks for them.
struct Staged {
    stage: Stage,
    props: Props,
    /// Moment of the first picture; the others follow at 30 a second.
    from: f32,
}

impl Staged {
    fn of(args: &Value, input: &std::path::Path) -> Result<Option<Staged>> {
        let wanted = match args.get("stage") {
            None | Some(Value::Null) => false,
            Some(v) => v
                .as_bool()
                .ok_or_else(|| Error::Invalid("'stage' must be true or false".into()))?,
        };
        if !wanted {
            return Ok(None);
        }
        Ok(Some(Staged {
            stage: crate::stage::load(input)?,
            props: Props::new(true),
            from: opt_f32(args, "at_seconds", 0.0)?.clamp(0.0, 3600.0),
        }))
    }

    fn at(&mut self, framing: &Framing, view: &View, i: usize) -> Extras {
        let moment = Moment::of(framing, view, self.from + i as f32 / 30.0);
        self.props.extras(&self.stage, &moment)
    }

    fn report(&self) -> Value {
        json!({"objects": self.stage.objects.iter().filter(|o| !o.hidden).count(),
               "problems": self.props.problems()})
    }
}

pub fn render(args: &Value) -> Result<Value> {
    let input = resolve(str_arg(args, "input")?)?;
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let d = RenderOptions::default();
    let opts = RenderOptions {
        width: opt_u32(args, "width", d.width)?,
        height: opt_u32(args, "height", d.height)?,
        yaw_deg: opt_f32(args, "yaw_deg", d.yaw_deg)?,
        pitch_deg: opt_f32(args, "pitch_deg", d.pitch_deg)?,
        fov_deg: opt_f32(args, "fov_deg", d.fov_deg)?,
        distance_scale: opt_f32(args, "distance_scale", d.distance_scale)?,
        gaussian_scale: opt_f32(args, "gaussian_scale", d.gaussian_scale)?,
        pan: opt_vec3(args, "pan", d.pan)?,
        transparent: args
            .get("transparent")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let base_view = View {
        yaw_deg: opts.yaw_deg,
        pitch_deg: opts.pitch_deg,
        fov_deg: opts.fov_deg,
        distance_scale: opts.distance_scale,
        pan: opts.pan,
    };
    let keyframes = parse_keyframes(args, &base_view)?;
    let frames_arg = match args.get("frames") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| (1..=path::MAX_FRAMES).contains(&n))
                .ok_or_else(|| {
                    Error::Invalid(format!(
                        "'frames' must be an integer in 1..={}",
                        path::MAX_FRAMES
                    ))
                })?,
        ),
    };
    let mut staged = Staged::of(args, &input)?;
    let is_sequence = keyframes.is_some() || frames_arg.is_some_and(|n| n > 1);
    if is_sequence {
        let (mode, views) = match keyframes {
            Some(kfs) => {
                let count = frames_arg.unwrap_or(kfs.len());
                ("path", path::interpolate_path(&kfs, count)?)
            }
            None => {
                let count = frames_arg.unwrap_or(1);
                let sweep_deg = opt_f32(args, "sweep_deg", 360.0)?;
                (
                    "turntable",
                    path::turntable_views(&base_view, count, sweep_deg)?,
                )
            }
        };
        let targets: Vec<std::path::PathBuf> = (0..views.len())
            .map(|i| output.join(format!("frame_{i:04}.png")))
            .collect();
        if !overwrite {
            if let Some(existing) = targets.iter().find(|p| p.exists()) {
                return Err(Error::Exists(format!(
                    "'{}' exists (pass overwrite=true)",
                    existing.display()
                )));
            }
        }
        let (splats, _, _) = load(&input)?;
        let mut written = Vec::with_capacity(targets.len());
        let mut total_bytes = 0usize;
        let mut next = targets.iter();
        let write = |img: splat_view::Image| -> Result<()> {
            if let Some(target) = next.next() {
                let png = img.to_png()?;
                write_atomic(target, &png)?;
                total_bytes += png.len();
                written.push(target.to_string_lossy().into_owned());
            }
            Ok(())
        };
        let extras = |i: usize, f: &Framing| staged.as_mut().map(|s| s.at(f, &views[i], i));
        splat_view::render_staged(&splats, &opts, &views, extras, write)?;
        return Ok(json!({
            "success": true,
            "mode": mode,
            "input": input.to_string_lossy(),
            "output_dir": output.to_string_lossy(),
            "frame_count": written.len(),
            "frames": written,
            "width": opts.width,
            "height": opts.height,
            "splats": splats.len(),
            "output_bytes": total_bytes,
            "background": if opts.transparent { "transparent" } else { "black" },
            "stage": staged.map(|s| s.report()),
            "note": "scene uploaded once; frames written as numbered PNGs",
        }));
    }

    let is_png = output
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if !is_png {
        return Err(Error::Unsupported(
            "render output must be a .png file".into(),
        ));
    }
    if output.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            output.display()
        )));
    }
    let (splats, _, _) = load(&input)?;
    let mut image = None;
    splat_view::render_staged(
        &splats,
        &opts,
        &[base_view],
        |_, f| staged.as_mut().map(|s| s.at(f, &base_view, 0)),
        |img| -> Result<()> {
            image = Some(img);
            Ok(())
        },
    )?;
    let image = image.ok_or_else(|| Error::Io("no picture came back".into()))?;
    let png = image.to_png()?;
    write_atomic(&output, &png)?;
    Ok(json!({
        "success": true,
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "width": image.width,
        "height": image.height,
        "splats": splats.len(),
        "covered_fraction": image.covered_fraction(),
        "output_bytes": png.len(),
        "background": if opts.transparent { "transparent" } else { "black" },
        "stage": staged.map(|s| s.report()),
        "note": "camera auto-frames the scene",
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::dispatch;

    #[test]
    fn render_validates_before_touching_the_gpu() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.ply").to_string_lossy().into_owned();
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        let bad = d.path().join("o.jpg").to_string_lossy().into_owned();
        let e = dispatch("render", &json!({"input": a, "output": bad})).unwrap_err();
        assert_eq!(e.error_type(), "unsupported");
        let png = d.path().join("o.png").to_string_lossy().into_owned();
        let e = dispatch("render", &json!({"input": a, "output": png, "width": 3})).unwrap_err();
        assert!(matches!(e.error_type(), "invalid" | "unsupported"));
        let e = dispatch(
            "render",
            &json!({"input": a, "output": png, "width": "wide"}),
        )
        .unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let e = dispatch(
            "render",
            &json!({"input": a, "output": png, "pan": [1.0, 2.0]}),
        )
        .unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let dir = d.path().join("frames").to_string_lossy().into_owned();
        let e = dispatch("render", &json!({"input": a, "output": dir, "frames": 999})).unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let e = dispatch(
            "render",
            &json!({"input": a, "output": dir, "keyframes": [{"yaw_deg": 0}]}),
        )
        .unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let e = dispatch(
            "render",
            &json!({"input": a, "output": dir, "keyframes": [{"yaw": 0}, {"yaw_deg": 9}]}),
        )
        .unwrap_err();
        assert!(e.to_string().contains("'yaw'"), "{e}");
    }
}
