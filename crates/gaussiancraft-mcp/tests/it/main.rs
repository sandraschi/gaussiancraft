//! The real program, started by somebody who used it as SplatCraft before.
//! Every run has its own application data folder; the user's is never touched.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// A home folder of its own, with the place for application data inside it.
struct Home {
    _dir: tempfile::TempDir,
    base: PathBuf,
    cwd: PathBuf,
}

impl Home {
    fn new() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let base = if cfg!(target_os = "macos") {
            root.join("Library").join("Application Support")
        } else {
            root.join("share")
        };
        let cwd = root.join("elsewhere");
        for d in [&base, &cwd] {
            std::fs::create_dir_all(d).unwrap();
        }
        Home {
            _dir: dir,
            base,
            cwd,
        }
    }

    /// Runs the command line without any variable of the old or new name.
    fn run(&self, args: &[&str], vars: &[(&str, &Path)]) -> Value {
        let mut c = Command::new(env!("CARGO_BIN_EXE_gaussiancraft-cli"));
        for (name, _) in std::env::vars_os() {
            let n = name.to_string_lossy();
            if n.starts_with("SPLATCRAFT_") || n.starts_with("GAUSSIANCRAFT_") {
                c.env_remove(&name);
            }
        }
        let root = self.cwd.parent().unwrap();
        c.env("LOCALAPPDATA", &self.base)
            .env("XDG_DATA_HOME", &self.base)
            .env("HOME", root)
            .current_dir(&self.cwd);
        for (k, v) in vars {
            c.env(k, v);
        }
        let out = c.args(args).output().unwrap();
        // Errors are JSON on stdout too.
        let text = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str(&text).unwrap_or_else(|e| unreachable!("no JSON ({e}): {text}"))
    }

    fn data_dir(&self) -> PathBuf {
        PathBuf::from(self.run(&["status"], &[])["data_dir"].as_str().unwrap())
    }
}

/// A folder as SplatCraft left it: money spent, and a cap the user chose.
fn used(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"marble_cap": 1234}"#).unwrap();
    std::fs::write(dir.join("marble-ledger.jsonl"), "").unwrap();
}

#[test]
fn a_new_user_gets_a_folder_with_the_new_name() {
    let h = Home::new();
    assert_eq!(h.data_dir(), h.base.join("gaussiancraft"));
}

#[test]
fn the_splatcraft_data_folder_stays_in_use() {
    let h = Home::new();
    let old = h.base.join("splatcraft");
    used(&old);
    assert_eq!(h.data_dir(), old);
    assert_eq!(h.data_dir(), old, "also the second time");
    let s = h.run(&["settings"], &[]);
    assert!(s.to_string().contains("1234"), "{s}");
    assert!(old.join("marble-ledger.jsonl").is_file(), "nothing moved");
}

/// 0.4.0 kept `data` beside the installed program. The new one is installed elsewhere.
#[test]
fn data_beside_the_installed_splatcraft_stays_in_use() {
    let h = Home::new();
    let old = h.base.join("Programs").join("splatcraft").join("data");
    used(&old);
    // The old window left its colours here; that alone is no data folder.
    let looks = h.base.join("splatcraft");
    std::fs::create_dir_all(looks.join("chat")).unwrap();
    std::fs::write(looks.join("skin.json"), "{}").unwrap();
    assert_eq!(h.data_dir(), old);
}

/// SplatCraft itself may only point at an older folder.
#[test]
fn a_folder_splatcraft_pointed_at_stays_in_use() {
    let h = Home::new();
    let old = h.base.join("somewhere").join("data");
    used(&old);
    let named = h.base.join("splatcraft");
    std::fs::create_dir_all(&named).unwrap();
    std::fs::write(named.join("location.txt"), format!("{}\n", old.display())).unwrap();
    assert_eq!(h.data_dir(), old);
}

/// Otherwise the spending limit would start again at zero.
#[test]
fn a_missing_drive_is_said_not_replaced() {
    let h = Home::new();
    let named = h.base.join("splatcraft");
    std::fs::create_dir_all(&named).unwrap();
    let gone = h.base.join("gone").join("data");
    std::fs::write(named.join("location.txt"), format!("{}\n", gone.display())).unwrap();
    let s = h.run(&["status"], &[]);
    assert!(s["data_dir"]["error"].is_string(), "{s}");
}

#[test]
fn variables_with_the_old_name_still_work_and_the_new_name_wins() {
    let h = Home::new();
    let (old, new) = (h.base.join("old"), h.base.join("new"));
    let dir = |vars: &[(&str, &Path)]| {
        PathBuf::from(h.run(&["status"], vars)["data_dir"].as_str().unwrap())
    };
    assert_eq!(dir(&[("SPLATCRAFT_DATA", &old)]), old);
    assert_eq!(
        dir(&[("SPLATCRAFT_DATA", &old), ("GAUSSIANCRAFT_DATA", &new)]),
        new
    );
    // The limit for file paths must not be lost either.
    let s = h.run(
        &["inspect", "--path", "../x.ply"],
        &[("SPLATCRAFT_ROOT", &h.cwd)],
    );
    assert_eq!(s["error_type"], "outside", "{s}");
}

/// An agent may be the first to start the new program.
#[test]
fn an_agent_uses_the_splatcraft_folder_too() {
    use std::io::Write;
    let h = Home::new();
    let old = h.base.join("splatcraft");
    used(&old);
    let mut c = Command::new(env!("CARGO_BIN_EXE_gaussiancraft-cli"))
        .args([
            "mcp",
            "--automation-read-root",
            ".",
            "--automation-write-root",
            ".",
        ])
        .env_remove("SPLATCRAFT_DATA")
        .env_remove("GAUSSIANCRAFT_DATA")
        .env("LOCALAPPDATA", &h.base)
        .env("XDG_DATA_HOME", &h.base)
        .env("HOME", h.cwd.parent().unwrap())
        .current_dir(&h.cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"splat_settings","arguments":{}}}"#;
    writeln!(c.stdin.take().unwrap(), "{ask}").unwrap();
    let out = c.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("1234"), "{text}");
}
