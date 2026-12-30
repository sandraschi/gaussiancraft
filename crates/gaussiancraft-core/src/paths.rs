//! Path handling: input caps and root confinement.
//!
//! Two confinements exist:
//! - Automation roots (Craft rule 18): `gaussiancraft-cli mcp` must be started with
//!   `--automation-read-root` and `--automation-write-root`. User paths are then
//!   read only inside either root and written only inside the write root.
//!   Relative paths resolve against the write root.
//! - `GAUSSIANCRAFT_ROOT` (older, single root for reads and writes), used when no
//!   automation roots are set.
//!
//! With automation roots a path is judged by its real place: links and
//! junctions are followed, what does not exist yet is judged by its nearest
//! folder that does, and network paths, devices, hidden streams and files with
//! a second name (hard links) are refused. Not covered: a folder swapped
//! between the check and the opening. `GAUSSIANCRAFT_ROOT` is checked by spelling
//! only. Files the app keeps for itself under its data folder are not user
//! paths and are not checked here (see [`crate::datadir`]).
use std::io::Write;
use std::path::{Component, Path, PathBuf};
#[cfg(not(test))]
use std::sync::{PoisonError, RwLock};

use serde_json::Value;

use crate::error::{Error, Result};

pub const MAX_ARG_CHARS: usize = 4096;

/// Fetch a required string argument, capped in length.
pub fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    let s = args
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Invalid(format!("missing string argument '{key}'")))?;
    if s.is_empty() {
        return Err(Error::Invalid(format!("'{key}' must not be empty")));
    }
    if s.chars().count() > MAX_ARG_CHARS {
        return Err(Error::Invalid(format!(
            "'{key}' exceeds {MAX_ARG_CHARS} characters"
        )));
    }
    if s.contains('\0') {
        return Err(Error::Invalid(format!("'{key}' contains a NUL byte")));
    }
    Ok(s)
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Case-folded on Windows, where `D:\\Dev` and `d:\\dev` are one folder.
fn fold(p: PathBuf) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(p.to_string_lossy().to_lowercase())
    } else {
        p
    }
}

/// True when `path` is inside `root` after lexical normalisation.
pub fn within(root: &Path, path: &Path) -> bool {
    fold(normalize(path)).starts_with(fold(normalize(root)))
}

#[derive(Clone)]
struct Roots {
    read: PathBuf,
    write: PathBuf,
}

#[cfg(not(test))]
static ROOTS: RwLock<Option<Roots>> = RwLock::new(None);

/// A damaged lock still answers: it must never look like "no limit".
#[cfg(not(test))]
fn roots() -> Option<Roots> {
    ROOTS.read().unwrap_or_else(PoisonError::into_inner).clone()
}

#[cfg(not(test))]
fn keep_roots(r: Option<Roots>) {
    *ROOTS.write().unwrap_or_else(PoisonError::into_inner) = r;
}

// Tests run side by side in one process, so each one has its own limit.
#[cfg(test)]
thread_local! {
    static ROOTS: std::cell::RefCell<Option<Roots>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn roots() -> Option<Roots> {
    ROOTS.with_borrow(Clone::clone)
}

#[cfg(test)]
fn keep_roots(r: Option<Roots>) {
    ROOTS.set(r);
}

fn real_dir(p: &Path, what: &str) -> Result<PathBuf> {
    p.canonicalize()
        .ok()
        .filter(|full| full.is_dir())
        .ok_or_else(|| {
            Error::Invalid(format!(
                "{what} '{}' is not an existing folder",
                p.display()
            ))
        })
}

/// A resolved path as people and programs write it, without the `\\?\` that
/// Windows puts in front.
pub(crate) fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => rest.to_owned(),
        _ => text.into_owned(),
    }
}

/// Paths that must not even be looked at, with the reason.
fn never_a_file(path: &str) -> Option<&'static str> {
    let slashed = path.replace('\\', "/");
    if slashed.starts_with("//") || slashed.starts_with("/??/") {
        return Some("it is a network or device path");
    }
    if !cfg!(windows) {
        return None;
    }
    let rest = match slashed.as_bytes() {
        [letter, b':', after @ ..] if letter.is_ascii_alphabetic() => {
            if after.first() != Some(&b'/') {
                return Some("it depends on the current folder of a drive");
            }
            &slashed[2..]
        }
        _ => slashed.as_str(),
    };
    if rest.contains(':') {
        return Some("it names a hidden stream");
    }
    const DEVICES: [&str; 7] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"];
    let device = rest.split('/').any(|part| {
        let stem = part.split('.').next().unwrap_or_default();
        let stem = stem.trim_end().to_uppercase();
        let port = stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|n| {
                n.chars().count() == 1
                    && n.chars().all(|c| "123456789\u{b9}\u{b2}\u{b3}".contains(c))
            });
        port || DEVICES.contains(&stem.as_str())
    });
    device.then_some("it is a device name")
}

/// The real place of a path. What is not there yet is judged by its nearest
/// folder that is.
fn real_place(path: &Path) -> Option<PathBuf> {
    let mut rest = Vec::new();
    let mut here = path;
    loop {
        match here.canonicalize() {
            Ok(real) => return Some(rest.iter().rev().fold(real, |p, part| p.join(part))),
            // A link to nowhere: writing to it would create its target.
            Err(_) if here.symlink_metadata().is_ok() => return None,
            Err(_) => {
                match here.components().next_back()? {
                    Component::Normal(name) => rest.push(name.to_owned()),
                    _ => return None, // `..` below something that is not there
                }
                here = here.parent()?;
            }
        }
    }
}

/// How many names (hard links) a file has. `None` when the system does not say.
#[cfg(windows)]
fn names(file: &Path) -> Option<u64> {
    let handle = winapi_util::Handle::from_path(file).ok()?;
    let info = winapi_util::file::information(&handle).ok()?;
    Some(info.number_of_links())
}

/// How many names (hard links) a file has. `None` when the system does not say.
#[cfg(unix)]
fn names(file: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(file.metadata().ok()?.nlink())
}

impl Roots {
    /// The real path, if an agent may use it that way. Relative paths belong to
    /// the write folder.
    fn allow(&self, given: &Path, write: bool) -> Result<PathBuf> {
        let what = if write { "write" } else { "read" };
        let refuse = |why: &str| {
            Error::Outside(format!(
                "not allowed to {what} '{}': {why} (read folder: {}; write folder: {})",
                given.display(),
                shown(&self.read),
                shown(&self.write)
            ))
        };
        if let Some(why) = never_a_file(&given.to_string_lossy()) {
            return Err(refuse(why));
        }
        let full = Path::new(&shown(&self.write)).join(given);
        let real = real_place(&full).ok_or_else(|| refuse("the path cannot be resolved"))?;
        if !(real.starts_with(&self.write) || !write && real.starts_with(&self.read)) {
            return Err(refuse("it is outside the folders this agent was given"));
        }
        if real.is_file() && names(&real) != Some(1) {
            return Err(refuse(
                "the same file has a second name (hard link), which may be outside; use a copy",
            ));
        }
        Ok(PathBuf::from(shown(&real)))
    }
}

/// Confine user paths to the automation roots for the rest of the process.
pub fn set_automation_roots(read: &Path, write: &Path) -> Result<()> {
    let r = Roots {
        read: real_dir(read, "--automation-read-root")?,
        write: real_dir(write, "--automation-write-root")?,
    };
    keep_roots(Some(r));
    Ok(())
}

/// The automation roots as strings, for status output.
pub fn automation_roots() -> Option<(String, String)> {
    roots().map(|r| (shown(&r.read), shown(&r.write)))
}

#[cfg(test)]
pub(crate) fn clear_automation_roots() {
    keep_roots(None);
}

/// Check a path the op is about to write (also one derived from an input,
/// such as `<input stem>.blend`). Without automation roots it is returned as is.
pub fn writable(p: PathBuf) -> Result<PathBuf> {
    match roots() {
        Some(r) => r.allow(&p, true),
        None => Ok(p),
    }
}

/// Resolve a user path the op will write.
pub fn resolve_out(raw: &str) -> Result<PathBuf> {
    writable(resolve(raw)?)
}

/// Write beside the target, then rename, so a crash never leaves a half file.
/// What waits under the unfinished file's name may be a link to a file
/// elsewhere, so it is removed first and never written into.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".gaussiancraft-tmp");
    let tmp = PathBuf::from(tmp);
    let _ = std::fs::remove_file(&tmp);
    let done = std::fs::File::create_new(&tmp)
        .and_then(|mut f| f.write_all(bytes))
        .and_then(|()| std::fs::rename(&tmp, path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Resolve a user path the op will read (or list).
pub fn resolve(raw: &str) -> Result<PathBuf> {
    let p = PathBuf::from(raw);
    if let Some(r) = roots() {
        return r.allow(&p, false);
    }
    if let Some(root) = crate::env_var("GAUSSIANCRAFT_ROOT") {
        let root = PathBuf::from(root);
        let full = if p.is_absolute() { p } else { root.join(p) };
        if !within(&root, &full) {
            return Err(Error::Outside(format!(
                "path '{raw}' is outside GAUSSIANCRAFT_ROOT"
            )));
        }
        return Ok(normalize(&full));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use serde_json::json;

    #[test]
    fn within_accepts_children_rejects_escape() {
        let root = Path::new("/data/splats");
        assert!(within(root, Path::new("/data/splats/a/b.ply")));
        assert!(!within(root, Path::new("/data/splats/../secret.ply")));
        assert!(!within(root, Path::new("/etc/passwd")));
    }

    #[test]
    fn automation_roots_confine_reads_and_writes() {
        let _g = crate::ENV_LOCK.lock().unwrap();
        let base = std::env::temp_dir().join(format!("sc-roots-{}", std::process::id()));
        let read = base.join("in");
        let write = base.join("out");
        std::fs::create_dir_all(&read).unwrap();
        std::fs::create_dir_all(&write).unwrap();
        assert!(set_automation_roots(&base.join("missing"), &write).is_err());
        set_automation_roots(&read, &write).unwrap();
        let in_read = read.join("a.ply");
        let in_write = write.join("b.ply");
        let outside = base.join("c.ply");
        let s = |p: &Path| p.to_string_lossy().into_owned();
        assert!(resolve(&s(&in_read)).is_ok());
        assert!(resolve(&s(&in_write)).is_ok());
        assert!(resolve(&s(&outside)).is_err());
        assert!(resolve_out(&s(&in_read)).is_err());
        assert!(resolve_out(&s(&in_write)).is_ok());
        assert!(writable(in_read.with_extension("blend")).is_err());
        assert!(resolve_out("../escape.ply").is_err());
        // By real name: macOS reaches its temp folder through a link.
        let rel = resolve_out("rel.ply").unwrap();
        let real = |p: &Path| std::fs::canonicalize(p).unwrap();
        assert_eq!(real(rel.parent().unwrap()), real(&write));
        clear_automation_roots();
        assert!(resolve(&s(&outside)).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Ways out of the folders that a check of the spelling alone lets through.
    #[test]
    fn links_streams_and_devices_do_not_lead_out() {
        let _g = crate::ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let (read, write, secret) = (
            d.path().join("in"),
            d.path().join("out"),
            d.path().join("secret"),
        );
        for f in [&read, &write, &secret] {
            std::fs::create_dir(f).unwrap();
        }
        std::fs::write(secret.join("s.ply"), b"x").unwrap();
        std::fs::write(read.join("ok.ply"), b"x").unwrap();
        std::fs::hard_link(secret.join("s.ply"), read.join("hard.ply")).unwrap();
        for folder in [&read, &write] {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&secret, folder.join("link")).unwrap();
            #[cfg(windows)]
            assert!(std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(folder.join("link"))
                .arg(&secret)
                .output()
                .unwrap()
                .status
                .success());
        }
        set_automation_roots(&read, &write).unwrap();
        let s = |p: PathBuf| p.to_string_lossy().into_owned();
        let mut passed = Vec::new();
        for raw in [
            s(read.join("link").join("s.ply")),
            s(read.join("hard.ply")),
            s(read.join("..").join("secret").join("s.ply")),
            "link/s.ply".to_string(),
        ] {
            if resolve(&raw).is_ok() {
                passed.push(raw);
            }
        }
        for raw in [
            s(write.join("link").join("new.ply")),
            "link/deeper/new.ply".to_string(),
        ] {
            if resolve_out(&raw).is_ok() {
                passed.push(raw);
            }
        }
        if cfg!(windows) {
            for raw in [
                s(read.join("ok.ply:hidden")),
                "C:drive-relative.ply".to_string(),
                "NUL.ply".to_string(),
                "\\\\server\\share\\a.ply".to_string(),
                "//./pipe/x".to_string(),
            ] {
                if resolve(&raw).is_ok() {
                    passed.push(raw);
                }
            }
        }
        let good = resolve(&s(read.join("ok.ply")));
        let new = resolve_out("new folder/new.ply");
        clear_automation_roots();
        assert!(passed.is_empty(), "let through: {passed:#?}");
        assert!(good.unwrap().is_file());
        assert!(!new.unwrap().to_string_lossy().starts_with(r"\\?\"));
    }

    #[test]
    fn str_arg_validates() {
        assert!(str_arg(&json!({}), "p").is_err());
        assert!(str_arg(&json!({"p": ""}), "p").is_err());
        assert!(str_arg(&json!({"p": "a\u{0}b"}), "p").is_err());
        let long = "x".repeat(MAX_ARG_CHARS + 1);
        assert!(str_arg(&json!({"p": long}), "p").is_err());
        assert_eq!(str_arg(&json!({"p": "ok"}), "p").unwrap(), "ok");
    }
}
