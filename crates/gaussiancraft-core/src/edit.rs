//! Edit ops: a step pipeline (`edit`) and `merge`. Edits run in RDF (the PLY
//! convention: x right, y down, z front) regardless of the input format.

use std::path::Path;

use serde_json::{json, Value};
use splat_formats::{Coords, Splats};
use splat_ops::color::{adjust_color_in_region, ColorAdjust};
use splat_ops::decimate::{decimate, decimate_ratio};
use splat_ops::{
    center, crop_aabb, crop_plane, crop_sphere, merge as merge_sets, prune, quat_axis_angle,
    reduce_sh, scale_opacity_in_region, scale_to_size, transform, CenterMode, Prune, Region,
    Transform,
};

use crate::error::{Error, Result};
use crate::ops::{format_of, load, save};
use crate::paths::{resolve, str_arg};

const MAX_STEPS: usize = 32;
const MAX_MERGE_INPUTS: usize = 64;

fn num(step: &Value, key: &str) -> Result<Option<f32>> {
    match step.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .map(|x| Some(x as f32))
            .ok_or_else(|| Error::Invalid(format!("'{key}' must be a finite number"))),
    }
}

fn vec3(step: &Value, key: &str) -> Result<Option<[f32; 3]>> {
    match step.get(key) {
        None | Some(Value::Null) => Ok(None),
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
            Ok(Some(out))
        }
    }
}

/// A misspelt key must not be ignored: the edit would run without it.
pub(crate) fn only_keys(what: &str, v: &Value, known: &[&str]) -> Result<()> {
    let map = v
        .as_object()
        .ok_or_else(|| Error::Invalid(format!("{what} must be an object")))?;
    match map.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(Error::Invalid(format!(
            "{what} does not know '{k}' (known: {})",
            known.join(", ")
        ))),
        None => Ok(()),
    }
}

fn flag(v: &Value, key: &str, default: bool) -> Result<bool> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(b) => b
            .as_bool()
            .ok_or_else(|| Error::Invalid(format!("'{key}' must be true or false"))),
    }
}

fn non_finite(s: &Splats) -> usize {
    (0..s.len()).filter(|&i| !s.is_finite_at(i)).count()
}

/// Refuse a result with splats that are not finite, unless the input had them
/// already; those are reported.
fn check_finite(s: &Splats, before: usize) -> Result<Vec<String>> {
    let now = non_finite(s);
    if now > before {
        return Err(Error::Invalid(format!(
            "the result would hold {now} splats with values that are not finite (numbers too large); nothing was written"
        )));
    }
    Ok(if now > 0 {
        vec![format!(
            "{now} splats have values that are not finite, as in the input; a prune step removes them"
        )]
    } else {
        Vec::new()
    })
}

fn check_output(output: &Path, overwrite: bool) -> Result<()> {
    format_of(output)?;
    if output.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            output.display()
        )));
    }
    Ok(())
}

fn parse_region(step: &Value) -> Result<Option<Region>> {
    let Some(r) = step.get("region") else {
        return Ok(None);
    };
    if r.is_null() {
        return Ok(None);
    }
    if r.get("min").is_some() || r.get("max").is_some() {
        only_keys("region", r, &["min", "max"])?;
        let min = vec3(r, "min")?.ok_or_else(|| Error::Invalid("region box needs 'min'".into()))?;
        let max = vec3(r, "max")?.ok_or_else(|| Error::Invalid("region box needs 'max'".into()))?;
        Ok(Some(Region::Box { min, max }))
    } else if r.get("center").is_some() || r.get("radius").is_some() {
        only_keys("region", r, &["center", "radius"])?;
        let center = vec3(r, "center")?
            .ok_or_else(|| Error::Invalid("region sphere needs 'center'".into()))?;
        let radius = num(r, "radius")?
            .ok_or_else(|| Error::Invalid("region sphere needs 'radius'".into()))?;
        Ok(Some(Region::Sphere { center, radius }))
    } else {
        Err(Error::Invalid(
            "region must be {min, max} or {center, radius}".into(),
        ))
    }
}

fn apply(s: &Splats, step: &Value) -> Result<Splats> {
    let op = step
        .get("op")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Invalid("each step needs a string 'op'".into()))?;
    match op {
        "crop" => {
            only_keys("crop", step, &["op", "min", "max", "invert"])?;
            let min =
                vec3(step, "min")?.ok_or_else(|| Error::Invalid("crop needs 'min'".into()))?;
            let max =
                vec3(step, "max")?.ok_or_else(|| Error::Invalid("crop needs 'max'".into()))?;
            let invert = flag(step, "invert", false)?;
            Ok(crop_aabb(s, min, max, invert)?)
        }
        "crop_sphere" => {
            only_keys("crop_sphere", step, &["op", "center", "radius", "invert"])?;
            let center = vec3(step, "center")?
                .ok_or_else(|| Error::Invalid("crop_sphere needs 'center'".into()))?;
            let radius = num(step, "radius")?
                .ok_or_else(|| Error::Invalid("crop_sphere needs 'radius'".into()))?;
            let invert = flag(step, "invert", false)?;
            Ok(crop_sphere(s, center, radius, invert)?)
        }
        "crop_plane" => {
            only_keys("crop_plane", step, &["op", "point", "normal", "invert"])?;
            let point = vec3(step, "point")?
                .ok_or_else(|| Error::Invalid("crop_plane needs 'point'".into()))?;
            let normal = vec3(step, "normal")?
                .ok_or_else(|| Error::Invalid("crop_plane needs 'normal'".into()))?;
            let invert = flag(step, "invert", false)?;
            Ok(crop_plane(s, point, normal, invert)?)
        }
        "decimate" => {
            only_keys("decimate", step, &["op", "max_count", "ratio"])?;
            let max_count = match step.get("max_count") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| {
                            Error::Invalid("'max_count' must be a positive integer".into())
                        })?,
                ),
            };
            let ratio = num(step, "ratio")?;
            match (max_count, ratio) {
                (Some(n), None) => Ok(decimate(s, n)?),
                (None, Some(r)) => Ok(decimate_ratio(s, r)?),
                (Some(_), Some(_)) => Err(Error::Invalid(
                    "decimate takes either 'max_count' or 'ratio', not both".into(),
                )),
                (None, None) => Err(Error::Invalid(
                    "decimate needs 'max_count' or 'ratio'".into(),
                )),
            }
        }
        "prune" => {
            only_keys(
                "prune",
                step,
                &[
                    "op",
                    "min_opacity",
                    "max_scale",
                    "drop_non_finite",
                    "floater_radius",
                    "min_neighbors",
                ],
            )?;
            let min_neighbors = match step.get("min_neighbors") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| {
                            Error::Invalid("'min_neighbors' must be a positive integer".into())
                        })?,
                ),
            };
            let p = Prune {
                min_opacity: num(step, "min_opacity")?,
                max_scale: num(step, "max_scale")?,
                drop_non_finite: flag(step, "drop_non_finite", true)?,
                floater_radius: num(step, "floater_radius")?,
                min_neighbors,
            };
            Ok(prune(s, &p)?)
        }
        "opacity" => {
            only_keys("opacity", step, &["op", "scale", "region"])?;
            let factor = num(step, "scale")?
                .ok_or_else(|| Error::Invalid("opacity needs 'scale'".into()))?;
            let region = parse_region(step)?;
            Ok(scale_opacity_in_region(s, factor, region)?)
        }
        "color" => {
            only_keys(
                "color",
                step,
                &[
                    "op",
                    "exposure",
                    "brightness",
                    "contrast",
                    "saturation",
                    "hue_deg",
                    "region",
                ],
            )?;
            let d = ColorAdjust::default();
            let c = ColorAdjust {
                exposure: num(step, "exposure")?.unwrap_or(d.exposure),
                brightness: num(step, "brightness")?.unwrap_or(d.brightness),
                contrast: num(step, "contrast")?.unwrap_or(d.contrast),
                saturation: num(step, "saturation")?.unwrap_or(d.saturation),
                hue_deg: num(step, "hue_deg")?.unwrap_or(d.hue_deg),
            };
            let region = parse_region(step)?;
            Ok(adjust_color_in_region(s, &c, region)?)
        }
        "transform" => {
            only_keys("transform", step, &["op", "translate", "scale", "rotate"])?;
            let rotate = match step.get("rotate") {
                None | Some(Value::Null) => None,
                Some(r) => {
                    only_keys("rotate", r, &["axis", "degrees"])?;
                    let axis = vec3(r, "axis")?
                        .ok_or_else(|| Error::Invalid("rotate needs 'axis'".into()))?;
                    let deg = num(r, "degrees")?
                        .ok_or_else(|| Error::Invalid("rotate needs 'degrees'".into()))?;
                    Some(quat_axis_angle(axis, deg)?)
                }
            };
            let t = Transform {
                translate: vec3(step, "translate")?.unwrap_or([0.0; 3]),
                scale: num(step, "scale")?.unwrap_or(1.0),
                rotate,
            };
            Ok(transform(s, &t)?)
        }
        "reduce_sh" => {
            only_keys("reduce_sh", step, &["op", "degree"])?;
            let d = step
                .get("degree")
                .and_then(Value::as_u64)
                .filter(|d| *d <= 3)
                .ok_or_else(|| Error::Invalid("reduce_sh needs 'degree' 0..=3".into()))?;
            Ok(reduce_sh(s, d as u8)?)
        }
        "center" => {
            only_keys("center", step, &["op", "mode"])?;
            let mode = match step.get("mode").and_then(Value::as_str).unwrap_or("origin") {
                "origin" => CenterMode::Origin,
                "ground" => CenterMode::Ground,
                other => {
                    return Err(Error::Invalid(format!(
                        "unknown center mode '{other}' (origin, ground)"
                    )))
                }
            };
            Ok(center(s, mode)?)
        }
        "scale_to_size" => {
            only_keys("scale_to_size", step, &["op", "target_size", "axis"])?;
            let target_size = num(step, "target_size")?
                .ok_or_else(|| Error::Invalid("scale_to_size needs 'target_size'".into()))?;
            let axis = match step.get("axis") {
                None | Some(Value::Null) => None,
                Some(v) => match v.as_str() {
                    Some("x") | Some("X") => Some(0),
                    Some("y") | Some("Y") => Some(1),
                    Some("z") | Some("Z") => Some(2),
                    _ => {
                        return Err(Error::Invalid(
                            "'axis' must be 'x', 'y' or 'z'".into(),
                        ))
                    }
                },
            };
            Ok(scale_to_size(s, target_size, axis)?)
        }
        other => Err(Error::Invalid(format!(
            "unknown step op '{other}' (crop, crop_sphere, crop_plane, decimate, prune, opacity, color, transform, center, scale_to_size, reduce_sh)"
        ))),
    }
}

pub fn edit(args: &Value) -> Result<Value> {
    let input = resolve(str_arg(args, "input")?)?;
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let steps = args
        .get("steps")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty() && a.len() <= MAX_STEPS)
        .ok_or_else(|| Error::Invalid(format!("'steps' must hold 1 to {MAX_STEPS} steps")))?;
    if input == output {
        return Err(Error::Invalid("input and output are the same path".into()));
    }
    check_output(&output, overwrite)?;
    let (loaded, _, _) = load(&input)?;
    let started = loaded.len();
    let started_non_finite = non_finite(&loaded);
    let mut cur = loaded.to_coords(Coords::Rdf);
    let mut report = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let before = cur.len();
        cur = apply(&cur, step).map_err(|e| match e {
            Error::Invalid(m) => Error::Invalid(format!("step {i}: {m}")),
            Error::Unsupported(m) => Error::Unsupported(format!("step {i}: {m}")),
            other => other,
        })?;
        report.push(json!({
            "step": i,
            "op": step.get("op"),
            "before": before,
            "after": cur.len(),
        }));
        if cur.is_empty() {
            return Err(Error::Invalid(format!(
                "no splats are left after step {i} ({}, {before} before it); nothing was written",
                step["op"].as_str().unwrap_or("?")
            )));
        }
    }
    let mut warnings = check_finite(&cur, started_non_finite)?;
    warnings.extend(crate::ops::write_warnings(&cur, format_of(&output)?));
    let bytes = save(&output, &cur, format_of(&output)?)?;
    Ok(json!({
        "success": true,
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "frame": "rdf",
        "splats_in": started,
        "splats_out": cur.len(),
        "sh_degree": cur.sh_degree,
        "output_bytes": bytes,
        "steps": report,
        "warnings": warnings,
    }))
}

pub fn merge(args: &Value) -> Result<Value> {
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let inputs = args
        .get("inputs")
        .and_then(Value::as_array)
        .filter(|a| a.len() >= 2 && a.len() <= MAX_MERGE_INPUTS)
        .ok_or_else(|| {
            Error::Invalid(format!("'inputs' must list 2 to {MAX_MERGE_INPUTS} paths"))
        })?;
    check_output(&output, overwrite)?;
    let mut parts = Vec::new();
    for v in inputs {
        let raw = v
            .as_str()
            .ok_or_else(|| Error::Invalid("'inputs' must be strings".into()))?;
        let wrapped = json!({ "p": raw });
        let path = resolve(str_arg(&wrapped, "p")?)?;
        if path == output {
            return Err(Error::Invalid("output is also an input".into()));
        }
        parts.push(load(&path)?.0.to_coords(Coords::Rdf));
    }
    let degrees: Vec<u8> = parts.iter().map(|p| p.sh_degree).collect();
    let counts: Vec<usize> = parts.iter().map(Splats::len).collect();
    let merged = merge_sets(&parts)?;
    if merged.is_empty() {
        return Err(Error::Invalid(
            "the inputs hold no splats; nothing was written".into(),
        ));
    }
    let mut warnings = check_finite(&merged, non_finite(&merged))?;
    warnings.extend(crate::ops::write_warnings(&merged, format_of(&output)?));
    let bytes = save(&output, &merged, format_of(&output)?)?;
    Ok(json!({
        "success": true,
        "output": output.to_string_lossy(),
        "frame": "rdf",
        "input_counts": counts,
        "input_sh_degrees": degrees,
        "splats_out": merged.len(),
        "sh_degree": merged.sh_degree,
        "output_bytes": bytes,
        "warnings": warnings,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::dispatch;

    fn p(d: &tempfile::TempDir, n: &str) -> String {
        d.path().join(n).to_string_lossy().into_owned()
    }

    #[test]
    fn pipeline_reports_each_step() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.spz"));
        dispatch("synth", &json!({"path": a, "count": 2000, "sh_degree": 2})).unwrap();
        let r = dispatch(
            "edit",
            &json!({"input": a, "output": b, "steps": [
                {"op": "crop", "min": [-3, -3, -3], "max": [3, 3, 3]},
                {"op": "prune", "min_opacity": 0.3},
                {"op": "reduce_sh", "degree": 0},
                {"op": "transform", "translate": [1, 0, 0], "scale": 0.5,
                 "rotate": {"axis": [0, 1, 0], "degrees": 45}}
            ]}),
        )
        .unwrap();
        let steps = r["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 4);
        assert!(steps[0]["after"].as_u64().unwrap() < 2000);
        assert_eq!(steps[3]["before"], steps[3]["after"]);
        let i = dispatch("inspect", &json!({"path": b})).unwrap();
        assert_eq!(i["splats"]["count"], r["splats_out"]);
        assert_eq!(i["splats"]["sh_degree"], 0);
    }

    #[test]
    fn rotation_with_sh_preserves_degree_and_writes_output() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.ply"));
        dispatch("synth", &json!({"path": a, "count": 10, "sh_degree": 3})).unwrap();
        let r = dispatch(
            "edit",
            &json!({"input": a, "output": b, "steps": [
                {"op": "transform", "rotate": {"axis": [0, 0, 1], "degrees": 35}},
                {"op": "opacity", "scale": 0.75, "region": {"center": [0, 0, 0], "radius": 10.0}},
                {"op": "color", "exposure": 0.25, "saturation": 1.1, "hue_deg": 15, "region": {"min": [-10, -10, -10], "max": [10, 10, 10]}},
                {"op": "crop_sphere", "center": [0, 0, 0], "radius": 20.0},
                {"op": "crop_plane", "point": [0, -20, 0], "normal": [0, 1, 0]},
                {"op": "decimate", "max_count": 8},
                {"op": "center", "mode": "ground"},
                {"op": "scale_to_size", "target_size": 100.0},
                {"op": "prune", "floater_radius": 500.0, "min_neighbors": 1}
            ]}),
        )
        .unwrap();
        assert_eq!(r["sh_degree"], 3);
        assert!(r["splats_out"].as_u64().unwrap() <= 8);
        assert!(std::path::Path::new(&b).exists());
    }

    #[test]
    fn bad_steps_are_rejected() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.ply"));
        dispatch("synth", &json!({"path": a, "count": 10})).unwrap();
        for steps in [
            json!([]),
            json!([{"op": "nope"}]),
            json!([{"op": "crop", "min": [0, 0], "max": [1, 1, 1]}]),
            json!([{"op": "reduce_sh", "degree": 9}]),
            json!([{"op": "transform", "scale": -1}]),
        ] {
            let e = dispatch("edit", &json!({"input": a, "output": b, "steps": steps}));
            assert!(e.is_err());
        }
    }

    #[test]
    fn misspelt_step_keys_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.ply"));
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        for (step, word) in [
            (json!({"op": "prune", "min_opacty": 0.5}), "min_opacty"),
            (
                json!({"op": "crop", "min": [-3, -3, -3], "max": [3, 3, 3], "inverted": true}),
                "inverted",
            ),
            (
                json!({"op": "crop", "min": [-3, -3, -3], "max": [3, 3, 3], "invert": "yes"}),
                "invert",
            ),
            (
                json!({"op": "transform", "translation": [1, 0, 0]}),
                "translation",
            ),
            (
                json!({"op": "transform", "rotate": {"axis": [0, 1, 0], "degrees": 5, "deg": 9}}),
                "deg",
            ),
            (json!({"op": "reduce_sh", "degree": 0, "sh": 1}), "sh"),
        ] {
            let e = dispatch("edit", &json!({"input": a, "output": b, "steps": [step]}))
                .expect_err("a misspelt key was ignored");
            assert!(e.to_string().contains(word), "{e}");
            assert!(!std::path::Path::new(&b).exists());
        }
    }

    #[test]
    fn an_edit_that_removes_everything_writes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.ply"));
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        let e = dispatch(
            "edit",
            &json!({"input": a, "output": b, "steps": [
                {"op": "crop", "min": [90, 90, 90], "max": [91, 91, 91]}]}),
        )
        .unwrap_err();
        assert!(e.to_string().contains("no splats"), "{e}");
        assert!(!std::path::Path::new(&b).exists());
    }

    #[test]
    fn an_edit_that_makes_infinite_values_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.ply"));
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        let e = dispatch(
            "edit",
            &json!({"input": a, "output": b, "steps": [{"op": "transform", "scale": 3e38}]}),
        )
        .unwrap_err();
        assert!(e.to_string().contains("not finite"), "{e}");
        assert!(!std::path::Path::new(&b).exists());
    }

    #[test]
    fn merge_mixed_formats_and_degrees() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, m) = (p(&d, "a.ply"), p(&d, "b.spz"), p(&d, "m.ply"));
        dispatch("synth", &json!({"path": a, "count": 100, "sh_degree": 3})).unwrap();
        dispatch(
            "synth",
            &json!({"path": b, "count": 50, "sh_degree": 1, "seed": 9}),
        )
        .unwrap();
        let r = dispatch("merge", &json!({"inputs": [a, b], "output": m})).unwrap();
        assert_eq!(r["splats_out"], 150);
        assert_eq!(r["sh_degree"], 1);
        assert_eq!(r["input_counts"], json!([100, 50]));
        let e = dispatch("merge", &json!({"inputs": [a], "output": m})).unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let e = dispatch(
            "merge",
            &json!({"inputs": [a, b], "output": a, "overwrite": true}),
        );
        assert!(e.is_err());
    }
}
