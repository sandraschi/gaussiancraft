//! Core operations: status, inspect, convert, synth.

use std::path::Path;

use serde_json::{json, Value};
use splat_formats::{compressed_ply, ply, splat, spz, stats, synth, Splats};

use crate::error::{Error, Result};
use crate::paths::{resolve, str_arg};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Ply,
    CompressedPly,
    Spz,
    Splat,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Format::Ply => "ply",
            Format::CompressedPly => "compressed.ply",
            Format::Spz => "spz",
            Format::Splat => "splat",
        }
    }
}

pub(crate) fn format_of(path: &Path) -> Result<Format> {
    let lower_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if lower_name.ends_with(".compressed.ply") {
        return Ok(Format::CompressedPly);
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ply") => Ok(Format::Ply),
        Some("spz") => Ok(Format::Spz),
        Some("splat") => Ok(Format::Splat),
        Some(other) => Err(Error::Unsupported(format!(
            "file extension '.{other}' (supported: .ply, .compressed.ply, .spz, .splat)"
        ))),
        None => Err(Error::Unsupported(
            "no file extension (supported: .ply, .compressed.ply, .spz, .splat)".into(),
        )),
    }
}

pub(crate) fn load(path: &Path) -> Result<(Splats, Format, u64)> {
    let fmt = format_of(path)?;
    let bytes = std::fs::read(path)?;
    let size = bytes.len() as u64;
    let s = match fmt {
        Format::Ply => ply::read(&bytes)?,
        Format::CompressedPly => compressed_ply::read(&bytes)?,
        Format::Spz => spz::read(&bytes)?,
        Format::Splat => splat::read(&bytes)?,
    };
    Ok((s, fmt, size))
}

pub(crate) fn save(path: &Path, s: &Splats, fmt: Format) -> Result<u64> {
    save_with_version(path, s, fmt, splat_formats::spz::SpzVersion::V3)
}

pub(crate) fn save_with_version(
    path: &Path,
    s: &Splats,
    fmt: Format,
    spz_version: splat_formats::spz::SpzVersion,
) -> Result<u64> {
    let bytes = match fmt {
        Format::Ply => ply::write(s)?,
        Format::CompressedPly => compressed_ply::write(s)?,
        Format::Spz => spz::write_version(s, spz_version)?,
        Format::Splat => splat::write(s)?,
    };
    crate::paths::write_atomic(path, &bytes)?;
    Ok(bytes.len() as u64)
}

/// What writing `s` in this format loses beyond the usual rounding.
pub(crate) fn write_warnings(s: &Splats, fmt: Format) -> Vec<String> {
    match fmt {
        Format::Spz => spz::write_warnings(s),
        Format::Splat if s.sh_degree > 0 => vec![
            ".splat has no spherical harmonics: colour that changes with the viewing angle was left out".into(),
        ],
        _ => Vec::new(),
    }
}

pub fn status() -> Value {
    let data = crate::datadir::data_dir();
    json!({
        "success": true,
        "name": "gaussiancraft",
        "version": crate::VERSION,
        "ops": crate::OPS,
        "formats": {"read": ["ply", "compressed.ply", "spz (v2, v3, v4)", "splat"], "write": ["ply", "compressed.ply", "spz (v3, v4)", "splat"]},
        "root": crate::env_var("GAUSSIANCRAFT_ROOT").map(|r| r.to_string_lossy().into_owned()),
        "data_dir": match &data {
            Ok(d) => json!(d.to_string_lossy()),
            Err(e) => json!({"error": e.to_string()}),
        },
        "older_data_not_in_use": data.as_deref().map(crate::datadir::unused_older).unwrap_or_default(),
        "automation_roots": crate::paths::automation_roots()
            .map(|(read, write)| json!({"read": read, "write": write})),
    })
}

fn stats_json(s: &Splats) -> Value {
    let st = stats::compute(s);
    json!({
        "count": st.count,
        "sh_degree": st.sh_degree,
        "antialiased": st.antialiased,
        "coords": s.coords.as_str(),
        "bbox_min": st.bbox_min,
        "bbox_max": st.bbox_max,
        "mean_opacity": st.mean_opacity,
        "scale_min": st.scale_min,
        "scale_max": st.scale_max,
        "non_finite": st.non_finite,
    })
}

pub fn inspect(args: &Value) -> Result<Value> {
    let path = resolve(str_arg(args, "path")?)?;
    let (s, fmt, size) = load(&path)?;
    Ok(json!({
        "success": true,
        "path": path.to_string_lossy(),
        "format": fmt.name(),
        "file_bytes": size,
        "splats": stats_json(&s),
    }))
}

fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

fn is_extended_splat_ext(ext: Option<&str>) -> bool {
    matches!(ext, Some("sog" | "ksplat" | "glb"))
}

/// The one version that is ever downloaded, so a yes means this program and
/// not whatever is newest that day.
pub const SPLAT_TRANSFORM_PACKAGE: &str = "@playcanvas/splat-transform@3.13.1";

/// The program for .sog, .ksplat and .glb: an installed splat-transform, or,
/// only with `allow_download`, the pinned package through bunx.
fn splat_transform_command(allow_download: bool) -> Result<(std::path::PathBuf, Vec<String>)> {
    use splat_train::locate::locate;
    let tools = crate::train::tools_dir();
    let d = tools.as_deref();
    if let Some(st) = locate("GAUSSIANCRAFT_SPLAT_TRANSFORM", &["splat-transform"], d) {
        return Ok((st, Vec::new()));
    }
    let missing = "files in .sog, .ksplat and .glb need the separate program splat-transform \
                   (PlayCanvas, MIT), which was not found";
    match locate("GAUSSIANCRAFT_BUNX", &["bunx"], d) {
        Some(bunx) if allow_download => Ok((bunx, vec![SPLAT_TRANSFORM_PACKAGE.to_string()])),
        Some(_) => Err(Error::NeedsDownload(format!(
            "{missing}. Install it yourself, or allow GaussianCraft to download and run \
             {SPLAT_TRANSFORM_PACKAGE} from npm with bunx (allow_download=true, \
             --allow-download on the command line). Nothing was downloaded."
        ))),
        None => Err(Error::Unsupported(format!(
            "{missing}. Install it and put it on PATH, or set GAUSSIANCRAFT_SPLAT_TRANSFORM. \
             .ply, .spz and .splat need no extra program."
        ))),
    }
}

fn convert_via_splat_transform(
    input: &Path,
    output: &Path,
    overwrite: bool,
    allow_download: bool,
) -> Result<Value> {
    use std::process::Command;

    if !input.is_file() {
        return Err(Error::NotFound(format!(
            "input not found: {}",
            input.display()
        )));
    }
    let (program, mut cmd_args) = splat_transform_command(allow_download)?;
    if overwrite {
        cmd_args.push("-w".to_string());
    }
    cmd_args.push(input.to_string_lossy().into_owned());
    cmd_args.push(output.to_string_lossy().into_owned());

    let mut cmd = Command::new(&program);
    cmd.args(&cmd_args);
    crate::launch::no_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| Error::Io(format!("failed to run {}: {e}", program.display())))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(Error::Io(format!(
            "splat-transform exited {}: {} {}",
            out.status,
            stderr.trim(),
            stdout.trim()
        )));
    }
    let in_bytes = std::fs::metadata(input).map_or(0, |m| m.len());
    let out_bytes = std::fs::metadata(output).map_or(0, |m| m.len());
    if out_bytes == 0 {
        return Err(Error::Io(format!(
            "splat-transform ended without an error but wrote no {}",
            output.display()
        )));
    }
    Ok(json!({
        "success": true,
        "engine": "splat-transform",
        "program": program.to_string_lossy(),
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "from": ext_lower(input).unwrap_or_default(),
        "to": ext_lower(output).unwrap_or_default(),
        "input_bytes": in_bytes,
        "output_bytes": out_bytes,
    }))
}

pub fn convert(args: &Value) -> Result<Value> {
    let input = resolve(str_arg(args, "input")?)?;
    let output = crate::paths::resolve_out(str_arg(args, "output")?)?;
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if input == output {
        return Err(Error::Invalid("input and output are the same path".into()));
    }
    if output.exists() && !overwrite {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            output.display()
        )));
    }
    let allow_download = args
        .get("allow_download")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let in_ext = ext_lower(&input);
    let out_ext = ext_lower(&output);
    if is_extended_splat_ext(in_ext.as_deref()) || is_extended_splat_ext(out_ext.as_deref()) {
        return convert_via_splat_transform(&input, &output, overwrite, allow_download);
    }
    let out_fmt = format_of(&output)?;
    let spz_version = match args.get("spz_version").and_then(Value::as_u64) {
        None | Some(3) => splat_formats::spz::SpzVersion::V3,
        Some(4) => splat_formats::spz::SpzVersion::V4,
        Some(other) => {
            return Err(Error::Invalid(format!(
                "spz_version must be 3 or 4 (got {other})"
            )));
        }
    };
    let (s, in_fmt, in_bytes) = load(&input)?;
    let mut warnings = write_warnings(&s, out_fmt);
    let broken = stats::compute(&s).non_finite;
    if broken > 0 {
        warnings.push(format!(
            "{broken} splats have values that are not finite, as in the input"
        ));
    }
    let out_bytes = save_with_version(&output, &s, out_fmt, spz_version)?;
    let mut notes = Vec::new();
    if out_fmt == Format::Spz {
        notes.push("SPZ is lossy (8-bit colour, quantised scale, 24-bit positions)");
        if spz_version == splat_formats::spz::SpzVersion::V4 {
            notes.push("SPZ v4 (zstd container)");
        }
    }
    if out_fmt == Format::CompressedPly {
        notes.push("compressed PLY is lossy (8-bit colour, position and size rounded per group of 256 splats)");
    }
    Ok(json!({
        "success": true,
        "engine": "native",
        "input": input.to_string_lossy(),
        "output": output.to_string_lossy(),
        "from": in_fmt.name(),
        "to": out_fmt.name(),
        "splats": s.len(),
        "input_bytes": in_bytes,
        "output_bytes": out_bytes,
        "notes": notes,
        "warnings": warnings,
    }))
}

pub fn synth(args: &Value) -> Result<Value> {
    let path = crate::paths::resolve_out(str_arg(args, "path")?)?;
    let count = args.get("count").and_then(Value::as_u64).unwrap_or(1000);
    if count > 5_000_000 {
        return Err(Error::Invalid(
            "count above 5,000,000 for synthetic data".into(),
        ));
    }
    let degree = args.get("sh_degree").and_then(Value::as_u64).unwrap_or(0);
    if degree > 3 {
        return Err(Error::Invalid("sh_degree must be 0..=3".into()));
    }
    let seed = args.get("seed").and_then(Value::as_u64).unwrap_or(1);
    let fmt = format_of(&path)?;
    if path.exists()
        && !args
            .get("overwrite")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        return Err(Error::Exists(format!(
            "'{}' exists (pass overwrite=true)",
            path.display()
        )));
    }
    let (s, note) = match args.get("scene").and_then(Value::as_str) {
        None | Some("noise") => (
            synth::synthetic(count as usize, degree as u8, seed),
            "synthetic random splats, not a real scene",
        ),
        Some("lighthouse") => (
            splat_formats::sample::lighthouse(),
            "the sample scene, generated by GaussianCraft, not a capture",
        ),
        Some(other) => {
            return Err(Error::Invalid(format!(
                "unknown scene '{other}' (known: noise, lighthouse)"
            )))
        }
    };
    let bytes = save(&path, &s, fmt)?;
    Ok(json!({
        "success": true,
        "path": path.to_string_lossy(),
        "format": fmt.name(),
        "splats": s.len(),
        "file_bytes": bytes,
        "note": note,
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
    fn synth_inspect_convert_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let a = p(&d, "a.ply");
        let b = p(&d, "b.spz");
        let c = p(&d, "c.ply");
        dispatch("synth", &json!({"path": a, "count": 400, "sh_degree": 2})).unwrap();
        let i = dispatch("inspect", &json!({"path": a})).unwrap();
        assert_eq!(i["splats"]["count"], 400);
        assert_eq!(i["splats"]["sh_degree"], 2);
        let v = dispatch("convert", &json!({"input": a, "output": b})).unwrap();
        assert_eq!(v["to"], "spz");
        assert!(v["output_bytes"].as_u64().unwrap() < v["input_bytes"].as_u64().unwrap());
        dispatch("convert", &json!({"input": b, "output": c})).unwrap();
        let i2 = dispatch("inspect", &json!({"path": c})).unwrap();
        assert_eq!(i2["splats"]["count"], 400);
        assert_eq!(i2["splats"]["sh_degree"], 2);
        assert_eq!(i2["splats"]["coords"], "rdf");
    }

    #[test]
    fn compressed_ply_says_it_is_lossy() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.compressed.ply"));
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        let v = dispatch("convert", &json!({"input": a, "output": b})).unwrap();
        assert_eq!(v["to"], "compressed.ply");
        assert!(v["notes"][0].as_str().unwrap().contains("lossy"), "{v}");
    }

    /// The file waiting under the name of our unfinished file may be a second
    /// name of one that is none of our business.
    #[test]
    fn writing_does_not_reach_through_a_link_to_the_unfinished_file() {
        let d = tempfile::tempdir().unwrap();
        let other = d.path().join("other.txt");
        std::fs::write(&other, "keep").unwrap();
        for name in ["a.ply", "a.glb", "a.png"] {
            std::fs::hard_link(&other, p(&d, &format!("{name}.gaussiancraft-tmp"))).unwrap();
        }
        let a = p(&d, "a.ply");
        dispatch("synth", &json!({"path": a, "count": 50})).unwrap();
        dispatch("mesh", &json!({"input": a, "output": p(&d, "a.glb")})).unwrap();
        // Needs a graphics card; without one nothing is written at all.
        let _ = dispatch("render", &json!({"input": a, "output": p(&d, "a.png")}));
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "keep");
    }

    #[test]
    fn convert_refuses_overwrite_and_same_path() {
        let d = tempfile::tempdir().unwrap();
        let a = p(&d, "a.ply");
        let b = p(&d, "b.spz");
        dispatch("synth", &json!({"path": a, "count": 10})).unwrap();
        dispatch("convert", &json!({"input": a, "output": b})).unwrap();
        let e = dispatch("convert", &json!({"input": a, "output": b})).unwrap_err();
        assert_eq!(e.error_type(), "exists");
        dispatch(
            "convert",
            &json!({"input": a, "output": b, "overwrite": true}),
        )
        .unwrap();
        let e = dispatch("convert", &json!({"input": a, "output": a})).unwrap_err();
        assert_eq!(e.error_type(), "invalid");
    }

    #[test]
    fn splat_files_convert_without_another_program() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (p(&d, "a.ply"), p(&d, "b.splat"), p(&d, "c.ply"));
        dispatch("synth", &json!({"path": a, "count": 40, "sh_degree": 1})).unwrap();
        let v = dispatch("convert", &json!({"input": a, "output": b})).unwrap();
        assert_eq!(v["engine"], "native");
        assert_eq!(v["output_bytes"], 40 * 32);
        assert!(v["warnings"][0].as_str().unwrap().contains("harmonics"));
        dispatch("convert", &json!({"input": b, "output": c})).unwrap();
        let i = dispatch("inspect", &json!({"path": c})).unwrap();
        assert_eq!(i["splats"]["count"], 40);
    }

    /// This test program stands in for bunx: it starts, and would end well.
    #[test]
    fn nothing_is_downloaded_without_a_yes() {
        let _g = crate::ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (p(&d, "a.ply"), p(&d, "b.sog"));
        dispatch("synth", &json!({"path": a, "count": 10})).unwrap();
        std::env::set_var("GAUSSIANCRAFT_SPLAT_TRANSFORM", d.path().join("missing"));
        std::env::set_var("GAUSSIANCRAFT_BUNX", std::env::current_exe().unwrap());
        for args in [
            json!({"input": a, "output": b}),
            json!({"input": a, "output": b, "allow_download": "yes"}),
        ] {
            let e = dispatch("convert", &args).unwrap_err();
            assert_eq!(e.error_type(), "needs_download", "{e}");
        }
        let (_, args) = splat_transform_command(true).unwrap();
        let version = args[0].rsplit_once('@').unwrap().1;
        assert!(
            version.starts_with(|c: char| c.is_ascii_digit()),
            "the version is pinned: {args:?}"
        );
        // The stand-in writes nothing; that must not count as a conversion.
        let e = dispatch(
            "convert",
            &json!({"input": a, "output": b, "allow_download": true}),
        )
        .unwrap_err();
        assert!(e.to_string().contains("wrote no"), "{e}");
        std::env::set_var("GAUSSIANCRAFT_BUNX", d.path().join("missing"));
        let e = dispatch("convert", &json!({"input": a, "output": b})).unwrap_err();
        assert_eq!(e.error_type(), "unsupported");
        std::env::remove_var("GAUSSIANCRAFT_SPLAT_TRANSFORM");
        std::env::remove_var("GAUSSIANCRAFT_BUNX");
    }

    #[test]
    fn errors_are_typed() {
        let d = tempfile::tempdir().unwrap();
        let missing = p(&d, "nope.ply");
        let e = dispatch("inspect", &json!({"path": missing})).unwrap_err();
        assert_eq!(e.error_type(), "not_found");
        let bad = p(&d, "x.obj");
        let e = dispatch("inspect", &json!({"path": bad})).unwrap_err();
        assert_eq!(e.error_type(), "unsupported");
        let e = dispatch("bogus", &json!({})).unwrap_err();
        assert_eq!(e.error_type(), "invalid");
        let corrupt = p(&d, "bad.spz");
        std::fs::write(&corrupt, b"junk").unwrap();
        assert!(dispatch("inspect", &json!({"path": corrupt})).is_err());
    }

    #[test]
    fn status_lists_ops() {
        let v = dispatch("status", &json!({})).unwrap();
        assert_eq!(v["success"], true);
        assert!(v["ops"].as_array().unwrap().len() >= 5);
    }
}
