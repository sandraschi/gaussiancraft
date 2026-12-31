//! Films and sounds through ffmpeg: read them for the world, write a film of it.
//!
//! ffmpeg may open files only (no addresses), so a prepared video file cannot
//! make it call out.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;

use splat_view::glam::Vec3;
use splat_view::Picture;

use crate::error::{Error, Result};

/// Pictures a second that a screen shows.
const SCREEN_FPS: u32 = 25;
/// Samples a second of every sound handed out.
pub const SOUND_RATE: u32 = 48_000;
const MAX_SIDE: usize = 4096;

pub fn ffmpeg() -> Result<PathBuf> {
    crate::train::find_tools().ffmpeg.ok_or_else(|| {
        Error::Unsupported(
            "films and sounds need ffmpeg: put it in the tools folder, on the PATH or in \
             GAUSSIANCRAFT_FFMPEG"
                .into(),
        )
    })
}

fn reading(path: &Path, looped: bool, how: &[&str]) -> Result<Child> {
    let mut cmd = Command::new(ffmpeg()?);
    cmd.args(["-nostdin", "-loglevel", "error"]);
    cmd.args(["-protocol_whitelist", "file,pipe"]);
    if looped {
        cmd.args(["-stream_loop", "-1"]);
    }
    cmd.arg("-i").arg(path).args(how).arg("pipe:1");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::launch::no_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| Error::Io(format!("cannot start ffmpeg: {e}")))
}

/// Ends ffmpeg together with whatever was reading from it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A playing video. Dropping it stops ffmpeg.
pub struct Film {
    pictures: Receiver<Picture>,
    _ffmpeg: Running,
    shown: Option<Arc<Picture>>,
    taken: u64,
    started: Option<f32>,
    /// Wait for each picture (for files) instead of showing the last (for the window).
    wait: bool,
}

impl Film {
    pub fn open(file: &str, looped: bool, wait: bool) -> Result<Film> {
        // Asked again: the allowed folders may be others than when it was added.
        let file = crate::paths::resolve(file)?;
        let look = format!("fps={SCREEN_FPS},scale='min(1280,iw)':-2");
        let mut child = reading(
            &file,
            looped,
            &[
                "-an",
                "-sn",
                "-dn",
                "-vf",
                &look,
                "-pix_fmt",
                "rgba",
                "-c:v",
                "pam",
                "-f",
                "image2pipe",
            ],
        )?;
        let out = child.stdout.take();
        let (send, pictures) = sync_channel(4);
        std::thread::spawn(move || {
            let Some(out) = out else { return };
            let mut out = BufReader::with_capacity(1 << 20, out);
            while let Some(p) = read_pam(&mut out) {
                if send.send(p).is_err() {
                    break;
                }
            }
        });
        Ok(Film {
            pictures,
            _ffmpeg: Running(child),
            shown: None,
            taken: 0,
            started: wait.then_some(0.0),
            wait,
        })
    }

    /// The picture for this moment. In the window the film starts when its
    /// first picture has arrived.
    pub fn at(&mut self, seconds: f32) -> Option<Arc<Picture>> {
        loop {
            let played = seconds - self.started.unwrap_or(seconds);
            if self.taken > (played.max(0.0) * SCREEN_FPS as f32) as u64 {
                break;
            }
            let next = if self.wait {
                self.pictures.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                self.pictures.try_recv()
            };
            let Ok(p) = next else { break };
            self.started.get_or_insert(seconds);
            self.taken += 1;
            self.shown = Some(Arc::new(p));
        }
        self.shown.clone()
    }

    pub fn has_started(&self) -> bool {
        self.taken > 0
    }

    /// Stand still for this long.
    pub fn hold(&mut self, seconds: f32) {
        if let Some(s) = &mut self.started {
            *s += seconds;
        }
    }
}

/// One picture in PAM form, which says its own size.
fn read_pam(from: &mut impl BufRead) -> Option<Picture> {
    let (mut width, mut height) = (0usize, 0usize);
    let mut line = String::new();
    loop {
        line.clear();
        if from.by_ref().take(200).read_line(&mut line).ok()? == 0 {
            return None;
        }
        let mut words = line.split_ascii_whitespace();
        match (words.next(), words.next()) {
            (Some("WIDTH"), Some(v)) => width = v.parse().ok()?,
            (Some("HEIGHT"), Some(v)) => height = v.parse().ok()?,
            (Some("DEPTH"), v) if v != Some("4") => return None,
            (Some("ENDHDR"), _) => break,
            _ => {}
        }
    }
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return None;
    }
    let mut rgba = vec![0; width * height * 4];
    from.read_exact(&mut rgba).ok()?;
    Some(Picture {
        width: width as u32,
        height: height as u32,
        rgba,
    })
}

/// A sound as numbers, `channels` interleaved at [`SOUND_RATE`]. It never makes
/// the loudspeaker wait: while nothing has arrived yet it is silent.
pub struct Sound {
    parts: Receiver<Vec<f32>>,
    _ffmpeg: Running,
    part: std::vec::IntoIter<f32>,
    pub channels: u16,
}

impl Sound {
    pub fn open(file: &str, channels: u16, looped: bool) -> Result<Sound> {
        Sound::of(&crate::paths::resolve(file)?, channels, looped)
    }

    /// A file of our own, such as a spoken text.
    pub fn of(file: &Path, channels: u16, looped: bool) -> Result<Sound> {
        let (rate, ch) = (SOUND_RATE.to_string(), channels.max(1).to_string());
        let mut child = reading(
            file,
            looped,
            &[
                "-vn",
                "-sn",
                "-dn",
                "-ac",
                &ch,
                "-ar",
                &rate,
                "-c:a",
                "pcm_f32le",
                "-f",
                "f32le",
            ],
        )?;
        let out = child.stdout.take();
        let (send, parts) = sync_channel(16);
        std::thread::spawn(move || {
            let Some(mut out) = out else { return };
            // Whole frames only, for one or two channels.
            let mut bytes = vec![0u8; 4800 * 4];
            loop {
                let mut n = 0;
                while n < bytes.len() {
                    match out.read(&mut bytes[n..]) {
                        Ok(0) | Err(_) => break,
                        Ok(k) => n += k,
                    }
                }
                let part = bytes[..n].as_chunks::<4>().0;
                let part: Vec<f32> = part.iter().map(|b| f32::from_le_bytes(*b)).collect();
                if part.is_empty() || send.send(part).is_err() || n < bytes.len() {
                    break;
                }
            }
        });
        Ok(Sound {
            parts,
            _ffmpeg: Running(child),
            part: Vec::new().into_iter(),
            channels: channels.max(1),
        })
    }
}

impl Iterator for Sound {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(s) = self.part.next() {
            return Some(s);
        }
        self.part = match self.parts.try_recv() {
            Ok(p) => p,
            Err(TryRecvError::Empty) => vec![0.0; 240 * self.channels as usize],
            Err(TryRecvError::Disconnected) => return None,
        }
        .into_iter();
        self.part.next()
    }
}

/// How loud a sound is in the left and the right ear.
pub fn heard(eye: Vec3, right: Vec3, from: Vec3, radius: f32, volume: f32) -> [f32; 2] {
    let to = from - eye;
    let far = to.length();
    if radius <= 0.0 || far >= radius {
        return [0.0; 2];
    }
    // Full within a tenth of the radius, then falling to nothing at its edge.
    let near = radius * 0.1;
    let fall = 1.0 - ((far - near) / (radius - near)).clamp(0.0, 1.0);
    let side = if far > 1e-4 {
        // Beside the ear the direction means little.
        (to / far).dot(right) * (far / near).min(1.0)
    } else {
        0.0
    };
    let turn = (side.clamp(-1.0, 1.0) * 0.85 + 1.0) * std::f32::consts::FRAC_PI_4;
    let loud = volume.clamp(0.0, 1.0) * fall * fall * std::f32::consts::SQRT_2;
    [(turn.cos() * loud).min(1.0), (turn.sin() * loud).min(1.0)]
}

/// A sound under a film that is written.
pub struct Track {
    pub file: PathBuf,
    pub start: f32,
    pub volume: f32,
    pub looped: bool,
}

/// Writes an .mp4 picture by picture.
pub struct Writer {
    child: Running,
    stdin: Option<ChildStdin>,
    said: JoinHandle<String>,
    unfinished: PathBuf,
    output: PathBuf,
}

impl Writer {
    pub fn start(
        output: &Path,
        size: [u32; 2],
        fps: u32,
        seconds: f32,
        sounds: &[Track],
    ) -> Result<Writer> {
        if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let mut unfinished = output.as_os_str().to_owned();
        unfinished.push(".gaussiancraft-tmp");
        let unfinished = PathBuf::from(unfinished);
        // It may be a link to somewhere else: never write into it.
        let _ = std::fs::remove_file(&unfinished);
        let mut cmd = Command::new(ffmpeg()?);
        cmd.args(["-loglevel", "error", "-y", "-f", "rawvideo"]);
        cmd.args(["-pix_fmt", "rgba", "-s"]);
        cmd.arg(format!("{}x{}", size[0], size[1]));
        cmd.arg("-r").arg(fps.to_string()).args(["-i", "pipe:0"]);
        let mut mix = String::new();
        for (i, t) in sounds.iter().enumerate() {
            cmd.args(["-protocol_whitelist", "file,pipe"]);
            if t.looped {
                cmd.args(["-stream_loop", "-1"]);
            }
            cmd.arg("-i").arg(&t.file);
            mix += &format!(
                "[{}:a]aresample=48000,volume={},adelay={}:all=1[s{i}];",
                i + 1,
                t.volume,
                (t.start.max(0.0) * 1000.0) as u64
            );
        }
        let picture = "scale=trunc(iw/2)*2:trunc(ih/2)*2:out_color_matrix=bt709:out_range=tv,\
                       format=yuv420p";
        if sounds.is_empty() {
            cmd.args(["-vf", picture]);
        } else {
            let names: String = (0..sounds.len()).map(|i| format!("[s{i}]")).collect();
            cmd.arg("-filter_complex").arg(format!(
                "[0:v]{picture}[v];{mix}{names}amix=inputs={}:normalize=0:duration=longest,\
                 apad[a]",
                sounds.len()
            ));
            cmd.args(["-map", "[v]", "-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
        }
        cmd.args(["-c:v", "libx264", "-crf", "18", "-preset", "medium"]);
        for tag in ["-colorspace", "-color_primaries", "-color_trc"] {
            cmd.args([tag, "bt709"]);
        }
        cmd.args(["-movflags", "+faststart", "-t"])
            .arg(format!("{seconds:.3}"))
            .args(["-f", "mp4"])
            .arg(&unfinished);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::launch::no_window(&mut cmd);
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Io(format!("cannot start ffmpeg: {e}")))?;
        let stdin = child.stdin.take();
        let err = child.stderr.take();
        let said = std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut e) = err {
                let _ = e.by_ref().take(20_000).read_to_end(&mut s);
                let _ = std::io::copy(&mut e, &mut std::io::sink());
            }
            String::from_utf8_lossy(&s).trim().to_string()
        });
        Ok(Writer {
            child: Running(child),
            stdin,
            said,
            unfinished,
            output: output.to_path_buf(),
        })
    }

    pub fn picture(&mut self, rgba: &[u8]) -> Result<()> {
        // When ffmpeg gives up, its own words come from `finish`.
        if let Some(w) = &mut self.stdin {
            if w.write_all(rgba).is_err() {
                self.stdin = None;
            }
        }
        Ok(())
    }

    /// Whether ffmpeg still takes pictures.
    pub fn is_open(&self) -> bool {
        self.stdin.is_some()
    }

    pub fn finish(self) -> Result<()> {
        let Writer {
            mut child,
            stdin,
            said,
            unfinished,
            output,
        } = self;
        drop(stdin);
        let ok = child.0.wait()?.success();
        let said = said.join().unwrap_or_default();
        if !ok {
            let _ = std::fs::remove_file(&unfinished);
            return Err(Error::Io(format!(
                "ffmpeg could not write the film: {said}"
            )));
        }
        std::fs::rename(&unfinished, &output)?;
        Ok(())
    }

    /// Stop and leave nothing behind.
    pub fn give_up(self) {
        drop(self.stdin);
        drop(self.child);
        let _ = std::fs::remove_file(&self.unfinished);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn a_sound_is_louder_near_by_and_on_its_side() {
        let at = |p: Vec3| heard(Vec3::ZERO, Vec3::X, p, 10.0, 1.0);
        assert_eq!(at(Vec3::Z * 10.0), [0.0; 2]);
        let [l, r] = at(Vec3::NEG_Z * 3.0);
        assert!((l - r).abs() < 1e-5 && l > 0.3, "ahead: {l} {r}");
        let [l, r] = at(Vec3::X * 3.0);
        assert!(r > l * 3.0, "right: {l} {r}");
        assert!(at(Vec3::NEG_Z)[0] > at(Vec3::NEG_Z * 5.0)[0]);
        assert!(at(Vec3::ZERO)[0] > 0.999);
        assert_eq!(heard(Vec3::ZERO, Vec3::X, Vec3::Z, 0.0, 1.0), [0.0; 2]);
    }

    #[test]
    fn a_pam_picture_is_read_and_a_wrong_one_refused() {
        let head = |w: &str| format!("P7\nWIDTH {w}\nHEIGHT 1\nDEPTH 4\nMAXVAL 255\nENDHDR\n");
        let mut two = head("2").into_bytes();
        two.extend([7u8; 8]);
        let p = read_pam(&mut two.as_slice()).unwrap();
        assert_eq!((p.width, p.height, p.rgba.len()), (2, 1, 8));
        assert!(read_pam(&mut &two[..two.len() - 1]).is_none(), "cut off");
        assert!(read_pam(&mut head("99999999").as_bytes()).is_none());
    }
}
