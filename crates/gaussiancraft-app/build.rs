//! Puts the commit and its date into the program for Help > About. A build
//! outside a git checkout says so; it never fails because of that.

use std::process::Command;

fn main() {
    let commit = Command::new("git")
        .args(["log", "-1", "--format=%h of %cs"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "not known (built outside a git checkout)".to_owned());
    println!("cargo:rustc-env=GAUSSIANCRAFT_COMMIT={commit}");
    println!("cargo:rerun-if-changed=build.rs");
    let log = "../../.git/logs/HEAD";
    if std::path::Path::new(log).exists() {
        println!("cargo:rerun-if-changed={log}");
    }
}
