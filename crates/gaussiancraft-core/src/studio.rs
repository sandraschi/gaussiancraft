//! Tier 5: local collision mesh, grey-splat recolor, and democraft recipes.
//!
//! `mesh` writes a GLB box from the splat's own positions. `recolor` tints
//! near-grey SH DC and writes a texturecraft bridge file beside the output.
//! `recipe` is the offline entry democraft already calls.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use splat_formats::{synth, Splats};
use splat_ops::{mesh, recolor, surface};

use crate::error::{Error, Result};
use crate::ops::{self, format_of};
use crate::paths::{resolve, str_arg};

const DEFAULT_GREY_DELTA: f64 = 0.08;

pub fn mesh_op(args: &Value) -> Result<Value> {
    let input = resolve(str_arg(args, "input")?)?;
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = flag(args, "overwrite");
    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let fmt = match ext.as_deref() {
        Some("glb") => "glb",
        Some("stl") => "stl",
        Some("3mf") => "3mf",
        _ => {
            return Err(Error::Unsupported(
                "mesh output must be a .glb, .stl or .3mf file".into(),
            ))
        }
    };
    let mode = args
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("box")
        .to_ascii_lowercase();
    if mode != "box" && mode != "surface" {
        return Err(Error::Invalid(format!(
            "unknown mesh mode '{mode}' (box, surface)"
        )));
    }
    let scale = match args.get("scale") {
        None | Some(Value::Null) => 1.0f32,
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite() && *x > 0.0)
            .map(|x| x as f32)
            .ok_or_else(|| Error::Invalid("'scale' must be a finite positive number".into()))?,
    };
    refuse_same(&input, &output)?;
    if output.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            output.display()
        )));
    }
    let (splats, _fmt, _bytes) = ops::load(&input)?;
    let (tri_mesh, finite) = if mode == "surface" {
        let resolution = match args.get("resolution") {
            None | Some(Value::Null) => 32u32,
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    Error::Invalid("'resolution' must be an integer in 8..=128".into())
                })?,
        };
        let min_opacity = match args.get("min_opacity") {
            None | Some(Value::Null) => 0.1f32,
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite())
                .map(|x| x as f32)
                .ok_or_else(|| Error::Invalid("'min_opacity' must be a finite number".into()))?,
        };
        let keep_largest = flag(args, "keep_largest");
        let smooth_iters = match args.get("smooth_iters") {
            None | Some(Value::Null) => 0u32,
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    Error::Invalid("'smooth_iters' must be an integer in 0..=64".into())
                })?,
        };
        let mut m =
            surface::voxel_surface_filtered(&splats, resolution, min_opacity, scale, keep_largest)?;
        if smooth_iters > 0 {
            surface::taubin_smooth(&mut m, smooth_iters)?;
        }
        let finite = splats
            .positions
            .iter()
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .count();
        (m, finite)
    } else {
        let gltf = splats.to_coords(splat_formats::Coords::Rub);
        let mut b = mesh::bounds(&gltf.positions)?;
        for k in 0..3 {
            b.min[k] *= scale;
            b.max[k] *= scale;
        }
        let finite = b.finite;
        (surface::box_mesh(&b), finite)
    };
    let check = surface::check_watertight(&tri_mesh);
    let b = mesh::bounds(&tri_mesh.vertices)?;
    let bytes = if fmt == "stl" {
        surface::write_stl_binary(&tri_mesh, &mode)?
    } else if fmt == "3mf" {
        surface::write_3mf(&tri_mesh)?
    } else if mode == "box" {
        mesh::box_glb(&b)?.bytes
    } else {
        surface::write_glb_mesh(&tri_mesh, "surface")?
    };
    let n = write_bytes(&output, &bytes)?;
    Ok(json!({
        "success": true,
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "mode": mode,
        "format": fmt,
        "finite": finite,
        "min": b.min,
        "max": b.max,
        "vertices": tri_mesh.vertices.len(),
        "triangles": tri_mesh.triangles.len(),
        "watertight": check.watertight,
        "boundary_edges": check.boundary_edges,
        "non_manifold_edges": check.non_manifold_edges,
        "signed_volume": check.signed_volume,
        "output_bytes": n,
        "note": if mode == "surface" {
            "rough mesh made of small cubes, Y up (3D printing programs use Z up: turn it by 90 degrees); one unit is one millimetre in .stl and .3mf, so set scale; may hold loose parts"
        } else {
            "box collider from this splat's finite positions; not a Marble download"
        },
    }))
}

pub fn recolor_op(args: &Value) -> Result<Value> {
    if args.get("action").and_then(Value::as_str) == Some("list") {
        return Ok(recipe_list());
    }
    let input = resolve(str_arg(args, "input")?)?;
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = flag(args, "overwrite");
    let recipe_id = str_arg(args, "recipe")?;
    let grey_delta = args
        .get("grey_delta")
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_GREY_DELTA) as f32;
    format_of(&output)?;
    refuse_same(&input, &output)?;
    let bridge = bridge_path(&output)?;
    if output.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            output.display()
        )));
    }
    if bridge.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            bridge.display()
        )));
    }
    let recipe = recolor::find(recipe_id)?;
    let (splats, fmt, _bytes) = ops::load(&input)?;
    let (tinted, stats) = recolor::apply(&splats, recipe, grey_delta)?;
    let out_bytes = ops::save(&output, &tinted, fmt)?;
    let bridge_json = json!({
        "schema": "gaussiancraft.texturecraft-bridge/1",
        "recipe": recipe.id,
        "tint_rgb": recipe.tint,
        "grey_delta": grey_delta,
        "tinted": stats.tinted,
        "skipped_color": stats.skipped_color,
        "skipped_bad": stats.skipped_bad,
        "splat": output.to_string_lossy(),
        "note": "Near-grey SH DC was multiplied by tint_rgb and higher SH bands on those splats were cleared. TextureCraft paints mesh textures; apply this tint when painting the collider.",
    });
    let bridge_bytes = write_bytes(
        &bridge,
        serde_json::to_string_pretty(&bridge_json)
            .map_err(|e| Error::Invalid(format!("bridge json: {e}")))?
            .as_bytes(),
    )?;
    Ok(json!({
        "success": true,
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "bridge": bridge.to_string_lossy(),
        "recipe": recipe.id,
        "tint_rgb": recipe.tint,
        "grey_delta": grey_delta,
        "tinted": stats.tinted,
        "skipped_color": stats.skipped_color,
        "skipped_bad": stats.skipped_bad,
        "output_bytes": out_bytes,
        "bridge_bytes": bridge_bytes,
    }))
}

pub fn recipe_op(args: &Value) -> Result<Value> {
    let name = str_arg(args, "name")?.to_ascii_lowercase();
    let out = crate::paths::resolve_out(str_arg(args, "out")?)?;
    if out.exists() && !out.is_dir() {
        return Err(Error::Invalid(format!(
            "'{}' is a file; --out must be a directory",
            out.display()
        )));
    }
    std::fs::create_dir_all(&out)?;
    match name.as_str() {
        "info" => recipe_info(&out),
        "convert" => recipe_convert(&out),
        "collider" => recipe_collider(&out),
        "recolor" => recipe_recolor(&out),
        other => Err(Error::Invalid(format!(
            "unknown recipe '{other}' (known: info, convert, collider, recolor)"
        ))),
    }
}

fn recipe_list() -> Value {
    let recipes: Vec<Value> = recolor::RECIPES
        .iter()
        .map(|r| json!({"id": r.id, "tint_rgb": r.tint}))
        .collect();
    json!({
        "success": true,
        "recipes": recipes,
        "grey_delta_default": DEFAULT_GREY_DELTA,
    })
}

fn recipe_info(out: &Path) -> Result<Value> {
    let ply = out.join("scene.ply");
    write_synth(&ply, 64, 1, 7)?;
    let inspected = ops::inspect(&json!({"path": ply.to_string_lossy()}))?;
    let report = out.join("info-report.md");
    write_bytes(
        &report,
        format!(
            "# GaussianCraft inspect recipe\n\n- file: scene.ply\n- splats: {}\n- sh_degree: {}\n",
            inspected["splats"]["count"], inspected["splats"]["sh_degree"]
        )
        .as_bytes(),
    )?;
    Ok(json!({
        "success": true,
        "recipe": "info",
        "out": out.to_string_lossy(),
        "scene": ply.to_string_lossy(),
        "report": report.to_string_lossy(),
        "splats": inspected["splats"]["count"],
    }))
}

fn recipe_convert(out: &Path) -> Result<Value> {
    let ply = out.join("scene.ply");
    let spz = out.join("scene.spz");
    write_synth(&ply, 64, 0, 9)?;
    let converted = ops::convert(&json!({
        "input": ply.to_string_lossy(),
        "output": spz.to_string_lossy(),
        "overwrite": true,
    }))?;
    let report = out.join("convert-report.md");
    write_bytes(
        &report,
        format!(
            "# GaussianCraft convert recipe\n\n- from: scene.ply ({} bytes)\n- to: scene.spz ({} bytes)\n",
            converted["input_bytes"], converted["output_bytes"]
        )
        .as_bytes(),
    )?;
    Ok(json!({
        "success": true,
        "recipe": "convert",
        "out": out.to_string_lossy(),
        "scene": ply.to_string_lossy(),
        "spz": spz.to_string_lossy(),
        "report": report.to_string_lossy(),
        "input_bytes": converted["input_bytes"],
        "output_bytes": converted["output_bytes"],
    }))
}

fn recipe_collider(out: &Path) -> Result<Value> {
    let ply = out.join("scene.ply");
    let glb = out.join("collider.glb");
    write_synth(&ply, 48, 0, 3)?;
    let built = mesh_op(&json!({
        "input": ply.to_string_lossy(),
        "output": glb.to_string_lossy(),
        "overwrite": true,
    }))?;
    let report = out.join("collider-report.md");
    write_bytes(
        &report,
        format!(
            "# GaussianCraft collider recipe\n\n- scene: scene.ply\n- glb: collider.glb\n- finite: {}\n- triangles: {}\n",
            built["finite"], built["triangles"]
        )
        .as_bytes(),
    )?;
    Ok(json!({
        "success": true,
        "recipe": "collider",
        "out": out.to_string_lossy(),
        "scene": ply.to_string_lossy(),
        "glb": glb.to_string_lossy(),
        "report": report.to_string_lossy(),
        "finite": built["finite"],
        "triangles": built["triangles"],
        "output_bytes": built["output_bytes"],
    }))
}

fn recipe_recolor(out: &Path) -> Result<Value> {
    let ply = out.join("grey.ply");
    let tinted = out.join("recolored.ply");
    let scene = grey_scene(24);
    ops::save(&ply, &scene, crate::ops::Format::Ply)?;
    let done = recolor_op(&json!({
        "input": ply.to_string_lossy(),
        "output": tinted.to_string_lossy(),
        "recipe": "pastoral",
        "overwrite": true,
    }))?;
    let report = out.join("recolor-report.md");
    write_bytes(
        &report,
        format!(
            "# GaussianCraft recolor recipe\n\n- recipe: pastoral\n- tinted: {}\n- bridge: {}\n",
            done["tinted"], done["bridge"]
        )
        .as_bytes(),
    )?;
    Ok(json!({
        "success": true,
        "recipe": "recolor",
        "out": out.to_string_lossy(),
        "scene": ply.to_string_lossy(),
        "output": tinted.to_string_lossy(),
        "bridge": done["bridge"],
        "report": report.to_string_lossy(),
        "tinted": done["tinted"],
        "skipped_color": done["skipped_color"],
    }))
}

fn grey_scene(n: usize) -> Splats {
    let mut s = Splats::empty(0);
    for i in 0..n {
        let t = i as f32;
        s.positions.push([(t - 4.0) * 0.2, 0.0, (t * 0.15) - 1.0]);
        s.scales.push([-4.0, -4.0, -4.0]);
        s.rotations.push([1.0, 0.0, 0.0, 0.0]);
        s.opacities.push(2.0);
        s.sh_dc.push([0.0, 0.0, 0.0]);
    }
    s
}

fn write_synth(path: &Path, count: usize, degree: u8, seed: u64) -> Result<()> {
    let s = synth::synthetic(count, degree, seed);
    ops::save(path, &s, crate::ops::Format::Ply)?;
    Ok(())
}

fn bridge_path(output: &Path) -> Result<PathBuf> {
    let stem = output
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| Error::Invalid("output file name is not valid UTF-8".into()))?;
    let name = format!("{stem}.texturecraft.json");
    Ok(match output.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(name),
        _ => PathBuf::from(name),
    })
}

fn refuse_same(a: &Path, b: &Path) -> Result<()> {
    if a == b {
        Err(Error::Invalid("input and output are the same path".into()))
    } else {
        Ok(())
    }
}

fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<u64> {
    crate::paths::write_atomic(path, bytes)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::dispatch;

    /// The same splat as .ply (RDF) and as .spz (RUB) must give the same box,
    /// in glTF's Y-up frame: RDF y=+3 is glTF y=-3.
    #[test]
    fn mesh_box_is_in_gltf_frame_for_ply_and_spz() {
        let d = tempfile::tempdir().unwrap();
        let p = |n: &str| d.path().join(n).to_string_lossy().into_owned();
        dispatch("synth", &json!({"path": p("s.ply"), "count": 200})).unwrap();
        dispatch(
            "edit",
            &json!({"input": p("s.ply"), "output": p("m.ply"),
                    "steps": [{"op": "transform", "translate": [2.0, 3.0, 4.0]}]}),
        )
        .unwrap();
        dispatch(
            "convert",
            &json!({"input": p("m.ply"), "output": p("m.spz")}),
        )
        .unwrap();
        let a = dispatch("mesh", &json!({"input": p("m.ply"), "output": p("a.glb")})).unwrap();
        let b = dispatch("mesh", &json!({"input": p("m.spz"), "output": p("b.glb")})).unwrap();
        let centre = |v: &Value, i: usize| {
            (v["min"][i].as_f64().unwrap() + v["max"][i].as_f64().unwrap()) / 2.0
        };
        for i in 0..3 {
            // SPZ quantises positions, so allow a small difference.
            assert!(
                (centre(&a, i) - centre(&b, i)).abs() < 0.05,
                "axis {i}: {a} vs {b}"
            );
        }
        assert!((centre(&a, 0) - 2.0).abs() < 0.5, "x stays: {a}");
        assert!(
            (centre(&a, 1) + 3.0).abs() < 0.5,
            "RDF y=+3 is glTF y=-3: {a}"
        );
        assert!(
            (centre(&a, 2) + 4.0).abs() < 0.5,
            "RDF z=+4 is glTF z=-4: {a}"
        );
    }

    #[test]
    fn mesh_recolor_and_recipes_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let ply = d.path().join("g.ply");
        ops::save(&ply, &grey_scene(16), crate::ops::Format::Ply).unwrap();
        let ply_s = ply.to_string_lossy().into_owned();
        let glb = d.path().join("c.glb").to_string_lossy().into_owned();
        let mesh = dispatch("mesh", &json!({"input": ply_s, "output": glb})).unwrap();
        assert_eq!(mesh["triangles"], 12);
        assert_eq!(mesh["finite"], 16);
        let bytes = std::fs::read(d.path().join("c.glb")).unwrap();
        assert_eq!(&bytes[0..4], b"glTF");

        let out = d.path().join("t.ply").to_string_lossy().into_owned();
        let rec = dispatch(
            "recolor",
            &json!({"input": ply_s, "output": out, "recipe": "cyberpunk"}),
        )
        .unwrap();
        assert_eq!(rec["tinted"], 16);
        let bridge = std::fs::read_to_string(d.path().join("t.texturecraft.json")).unwrap();
        assert!(bridge.contains("gaussiancraft.texturecraft-bridge/1"));
        assert!(bridge.contains("cyberpunk"));

        let listed = dispatch("recolor", &json!({"action": "list"})).unwrap();
        assert_eq!(listed["recipes"].as_array().unwrap().len(), 3);

        for name in ["info", "convert", "collider", "recolor"] {
            let dir = d.path().join(name);
            let v = dispatch(
                "recipe",
                &json!({"name": name, "out": dir.to_string_lossy()}),
            )
            .unwrap();
            assert_eq!(v["recipe"], name);
            assert_eq!(v["success"], true);
        }
        let glb = std::fs::read(d.path().join("collider").join("collider.glb")).unwrap();
        assert_eq!(&glb[0..4], b"glTF");
        let tinted = dispatch(
            "inspect",
            &json!({"path": d.path().join("recolor").join("recolored.ply").to_string_lossy()}),
        )
        .unwrap();
        assert_eq!(tinted["splats"]["count"], 24);
    }

    #[test]
    fn unknown_recipe_name_is_invalid() {
        let d = tempfile::tempdir().unwrap();
        let e = dispatch(
            "recipe",
            &json!({"name": "nope", "out": d.path().to_string_lossy()}),
        )
        .unwrap_err();
        assert_eq!(e.error_type(), "invalid");
    }

    #[test]
    fn surface_stl_mesh_is_written_and_checked() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("scene.ply");
        let out = d.path().join("scene.stl");
        dispatch(
            "synth",
            &json!({"path": src.to_string_lossy(), "count": 400, "seed": 5}),
        )
        .unwrap();
        let r = dispatch(
            "mesh",
            &json!({
                "input": src.to_string_lossy(),
                "output": out.to_string_lossy(),
                "mode": "surface",
                "resolution": 16,
                "min_opacity": 0.1,
                "scale": 10.0
            }),
        )
        .unwrap();
        assert_eq!(r["mode"], "surface");
        assert_eq!(r["format"], "stl");
        assert!(r["triangles"].as_u64().unwrap() > 0);
        assert!(r["watertight"].is_boolean());
        let stl = std::fs::read(&out).unwrap();
        assert_eq!(
            stl.len(),
            84 + r["triangles"].as_u64().unwrap() as usize * 50
        );

        let out_3mf = d.path().join("scene.3mf");
        let r3 = dispatch(
            "mesh",
            &json!({
                "input": src.to_string_lossy(),
                "output": out_3mf.to_string_lossy(),
                "mode": "surface",
                "resolution": 12,
                "keep_largest": true,
                "smooth_iters": 2
            }),
        )
        .unwrap();
        assert_eq!(r3["format"], "3mf");
        let mf = std::fs::read(&out_3mf).unwrap();
        assert_eq!(&mf[0..4], b"PK\x03\x04");
    }
}
