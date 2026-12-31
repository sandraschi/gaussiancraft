//! Reading texts aloud with eSpeak NG: free, offline, nothing leaves the PC.

use std::path::PathBuf;
use std::time::Duration;

use splat_train::locate::locate;

use crate::error::{Error, Result};
use crate::train::tools_dir;

/// Spoken texts kept on disk; the oldest go first.
const KEPT: usize = 200;

pub fn find() -> Option<PathBuf> {
    let found = locate(
        "GAUSSIANCRAFT_ESPEAK",
        &["espeak-ng"],
        tools_dir().as_deref(),
    );
    if found.is_some() || !cfg!(windows) || crate::env_var("GAUSSIANCRAFT_ESPEAK").is_some() {
        return found;
    }
    let p = PathBuf::from(std::env::var_os("ProgramFiles")?)
        .join("eSpeak NG")
        .join("espeak-ng.exe");
    p.is_file().then_some(p)
}

/// The text as a .wav file and how long it lasts. The same text is spoken once.
pub fn speak(text: &str, voice: &str) -> Result<(PathBuf, f32)> {
    let dir = crate::worlds::data_dir()?.join("speech");
    let name = super::fingerprint(&format!("{voice}\n{text}"));
    let wav = dir.join(format!("{name}.wav"));
    if let Some(s) = seconds(&wav) {
        return Ok((wav, s));
    }
    let exe = find().ok_or_else(|| {
        Error::Unsupported(
            "reading aloud needs eSpeak NG (free): install it, or name it in GAUSSIANCRAFT_ESPEAK"
                .into(),
        )
    })?;
    std::fs::create_dir_all(&dir)?;
    prune(&dir);
    // Through a file, so a text that starts with "-" is not taken for an option.
    let mark = format!("{name}-{}", std::process::id());
    let (words, out) = (
        dir.join(format!("{mark}.txt")),
        dir.join(format!("{mark}.tmp")),
    );
    std::fs::write(&words, text)?;
    let arg = |p: &PathBuf| p.to_string_lossy().into_owned();
    let args = [
        "-b".into(),
        "1".into(),
        "-v".into(),
        voice.to_string(),
        "-s".into(),
        "150".into(),
        "-w".into(),
        arg(&out),
        "-f".into(),
        arg(&words),
    ];
    let done = crate::export::run_with_timeout(&exe, &args, Duration::from_secs(30));
    let _ = std::fs::remove_file(&words);
    let (code, said) = done?;
    let long = seconds(&out).filter(|_| code == Some(0));
    let Some(long) = long else {
        let _ = std::fs::remove_file(&out);
        return Err(Error::Io(format!("eSpeak NG failed: {}", said.trim())));
    };
    std::fs::rename(&out, &wav)?;
    Ok((wav, long))
}

/// Length of a plain .wav file.
fn seconds(wav: &std::path::Path) -> Option<f32> {
    let b = std::fs::read(wav).ok()?;
    if b.get(..4)? != b"RIFF" {
        return None;
    }
    let rate = u32::from_le_bytes(b.get(28..32)?.try_into().ok()?);
    (rate > 0 && b.len() > 44).then(|| (b.len() - 44) as f32 / rate as f32)
}

fn prune(dir: &std::path::Path) {
    let Ok(all) = std::fs::read_dir(dir) else {
        return;
    };
    let mut wavs: Vec<_> = all
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "wav"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if wavs.len() < KEPT {
        return;
    }
    wavs.sort();
    for (_, p) in &wavs[..=wavs.len() - KEPT] {
        let _ = std::fs::remove_file(p);
    }
}
