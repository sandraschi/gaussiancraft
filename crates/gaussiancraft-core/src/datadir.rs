//! Where GaussianCraft keeps its own files: settings, spend ledger, jobs, fetched
//! worlds.
//!
//! `GAUSSIANCRAFT_DATA` wins. Otherwise it is the user's application data folder
//! (`%LOCALAPPDATA%\gaussiancraft` on Windows). Up to version 0.4.0 it was `data`
//! in whatever folder the program was started from. If such a folder is found
//! and the new one holds nothing yet, it stays in use: a small file
//! `location.txt` in the new folder names it. Nothing is copied, moved or lost,
//! and the spend ledger keeps counting.
//!
//! GaussianCraft was called SplatCraft before. What that program kept is used the
//! same way: its `splatcraft` folder, or the `data` folder beside its installed
//! copy.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::paths;

const POINTER: &str = "location.txt";
/// The folder SplatCraft used.
const OLD_NAME: &str = "splatcraft";
/// What the window keeps in its folder. These say nothing about where data is.
const LOOKS: [&str; 3] = ["skin.json", "locale.json", "chat"];

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn default_dir() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        env_dir("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env_dir("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        env_dir("XDG_DATA_HOME").or_else(|| env_dir("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map(|b| b.join("gaussiancraft")).ok_or_else(|| {
        Error::Invalid(
            "no application data folder is known; set GAUSSIANCRAFT_DATA to a folder".into(),
        )
    })
}

/// True when a folder holds files GaussianCraft wrote (many projects have a folder
/// called `data`).
fn is_ours(dir: &Path) -> bool {
    let settings = || {
        std::fs::read_to_string(dir.join("settings.json")).is_ok_and(|t| {
            [
                "marble_cap",
                "tools_dir",
                "onboarding_done",
                "chat_transcripts",
            ]
            .iter()
            .any(|k| t.contains(k))
        })
    };
    let jobs = || {
        std::fs::read_dir(dir.join("jobs")).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|e| e.path().join("job.json").is_file())
        })
    };
    dir.join("marble-ledger.jsonl").is_file() || settings() || jobs()
}

/// `data` folders of earlier versions: beside the working folder and the program.
fn older() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    let mut found: Vec<PathBuf> = Vec::new();
    for base in [
        std::env::current_dir().ok(),
        exe.as_deref().and_then(Path::parent).map(Path::to_path_buf),
    ]
    .into_iter()
    .flatten()
    {
        let dir = base.join("data");
        if is_ours(&dir) && !found.contains(&dir) {
            found.push(dir);
        }
    }
    found
}

/// True when the program's own folder holds more than what the window keeps there.
fn holds_data(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| !LOOKS.iter().any(|l| e.file_name() == *l))
    })
}

/// The folder a `location.txt` names, if `home` has one.
fn pointed(home: &Path) -> Result<Option<PathBuf>> {
    let pointer = home.join(POINTER);
    let Ok(text) = std::fs::read_to_string(&pointer) else {
        return Ok(None);
    };
    let named = PathBuf::from(text.trim());
    if named.is_absolute() && named.is_dir() {
        return Ok(Some(named));
    }
    Err(Error::NotFound(format!(
        "the data folder '{}' named in {} is not there; connect its drive, or delete that file to start with a new folder",
        named.display(),
        pointer.display()
    )))
}

/// What SplatCraft used for the same user. These are fixed places in the user's
/// own application data, so an agent may use them too.
fn of_splatcraft(home: &Path) -> Result<Option<PathBuf>> {
    let old = home.with_file_name(OLD_NAME);
    if let Some(named) = pointed(&old)? {
        return Ok(Some(named));
    }
    if holds_data(&old) {
        return Ok(Some(old));
    }
    let installed = home.with_file_name("Programs").join(OLD_NAME).join("data");
    Ok(Some(installed).filter(|d| is_ours(d)))
}

/// The folder in use, given the new place and folders of earlier versions.
fn choose(home: &Path, older: &[PathBuf], may_adopt: bool) -> Result<PathBuf> {
    if let Some(named) = pointed(home)? {
        return Ok(named);
    }
    let previous = if holds_data(home) {
        None
    } else {
        of_splatcraft(home)?
    };
    let found = match previous {
        Some(p) => Some(p),
        None if may_adopt && !is_ours(home) => older.first().cloned(),
        None => None,
    };
    let Some(old) = found else {
        return Ok(home.to_path_buf());
    };
    if may_adopt {
        std::fs::create_dir_all(home)?;
        std::fs::write(home.join(POINTER), format!("{}\n", old.display()))?;
    }
    Ok(old)
}

/// The data folder. Not a user path: the folders given to an agent do not
/// apply to it, and an agent never makes GaussianCraft take over a found folder.
pub fn data_dir() -> Result<PathBuf> {
    let agent = paths::automation_roots().is_some();
    if let Some(raw) = crate::env_var("GAUSSIANCRAFT_DATA").map(PathBuf::from) {
        return if agent {
            Ok(std::path::absolute(raw)?)
        } else {
            paths::resolve(&raw.to_string_lossy())
        };
    }
    choose(&default_dir()?, &older(), !agent)
}

/// Copies the skin and the language that were chosen in SplatCraft, once. The
/// shared window code keeps both in `<LOCALAPPDATA>/<app>`, so this looks there.
pub fn keep_window_settings() {
    let base = env_dir("LOCALAPPDATA").unwrap_or_else(|| PathBuf::from("."));
    copy_looks(&base.join(OLD_NAME), &base.join("gaussiancraft"));
}

/// Failing costs the user a colour scheme, no more, so it is not reported.
fn copy_looks(old: &Path, new: &Path) {
    for name in ["skin.json", "locale.json"] {
        let (from, to) = (old.join(name), new.join(name));
        if from.is_file() && !to.exists() {
            let _ = std::fs::create_dir_all(new);
            let _ = std::fs::copy(from, to);
        }
    }
}

/// Data folders of earlier versions that are not in use, so they can be named.
pub fn unused_older(in_use: &Path) -> Vec<String> {
    let previous = default_dir().and_then(|home| of_splatcraft(&home));
    let mut found = older();
    found.extend(previous.ok().flatten().filter(|p| !found.contains(p)));
    found
        .into_iter()
        .filter(|d| !paths::within(d, in_use))
        .map(|d| d.to_string_lossy().into_owned())
        .collect()
}

/// Where fetched worlds go when no folder is given. An agent's go to its write
/// folder, where it can open them.
pub(crate) fn worlds_dir() -> Result<PathBuf> {
    match paths::automation_roots() {
        Some((_, write)) => Ok(PathBuf::from(write).join("worlds")),
        None => Ok(data_dir()?.join("worlds")),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn an_older_folder_stays_in_use_wherever_the_program_starts() {
        let d = tempfile::tempdir().unwrap();
        let (home, old) = (d.path().join("home"), d.path().join("old").join("data"));
        std::fs::create_dir_all(&old).unwrap();
        let list = [old.clone()];
        assert!(!is_ours(&old), "an empty data folder is not ours");
        std::fs::write(old.join("marble-ledger.jsonl"), "{}\n").unwrap();
        assert!(is_ours(&old));
        assert_eq!(
            choose(&home, &list, false).unwrap(),
            home,
            "an agent takes nothing over"
        );
        assert!(!home.exists());
        assert_eq!(choose(&home, &list, true).unwrap(), old);
        assert_eq!(
            choose(&home, &[], true).unwrap(),
            old,
            "started from another folder"
        );
        assert_eq!(choose(&home, &[], false).unwrap(), old);
        std::fs::remove_dir_all(&old).unwrap();
        assert!(
            choose(&home, &[], true).is_err(),
            "a missing folder is said, not replaced"
        );
    }

    #[test]
    fn the_chosen_skin_comes_along_once() {
        let d = tempfile::tempdir().unwrap();
        let (old, new) = (d.path().join("splatcraft"), d.path().join("gaussiancraft"));
        copy_looks(&old, &new);
        assert!(!new.exists(), "a new user gets no empty folder");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("skin.json"), "old").unwrap();
        copy_looks(&old, &new);
        let skin = |dir: &Path| std::fs::read_to_string(dir.join("skin.json")).unwrap();
        assert_eq!(skin(&new), "old");
        std::fs::write(new.join("skin.json"), "new").unwrap();
        copy_looks(&old, &new);
        assert_eq!((skin(&new).as_str(), skin(&old).as_str()), ("new", "old"));
        assert_eq!(
            choose(&new, &[], true).unwrap(),
            new,
            "a skin alone is no data folder"
        );
    }

    #[test]
    fn data_already_kept_under_the_new_name_wins() {
        let d = tempfile::tempdir().unwrap();
        let (old, new) = (d.path().join("splatcraft"), d.path().join("gaussiancraft"));
        for f in [&old, &new] {
            std::fs::create_dir_all(f.join("worlds")).unwrap();
        }
        assert_eq!(choose(&new, &[], true).unwrap(), new);
        std::fs::remove_dir_all(&new).unwrap();
        assert_eq!(choose(&new, &[], false).unwrap(), old, "an agent uses it");
        assert!(!new.exists(), "but writes nothing down");
    }

    #[test]
    fn a_new_folder_in_use_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let (home, old) = (d.path().join("home"), d.path().join("data"));
        for f in [&home, &old] {
            std::fs::create_dir_all(f).unwrap();
            std::fs::write(f.join("settings.json"), r#"{"marble_cap": 5}"#).unwrap();
        }
        assert_eq!(choose(&home, &[old], true).unwrap(), home);
    }
}
