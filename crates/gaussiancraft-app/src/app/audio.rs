//! What the world sounds like from where the viewer stands. Every sound is
//! decoded by ffmpeg beside the window and mixed here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use gaussiancraft_core::stage::{playback::Sound, speech};
use gaussiancraft_core::Result;

/// How a sound is heard right now; shared with the thread that plays it.
#[derive(Default)]
struct Heard {
    ears: [AtomicU32; 2],
    paused: AtomicBool,
    stop: AtomicBool,
    ended: AtomicBool,
}

impl Heard {
    fn set(&self, ears: [f32; 2], paused: bool) {
        for (to, v) in self.ears.iter().zip(ears) {
            to.store(v.to_bits(), Ordering::Relaxed);
        }
        self.paused.store(paused, Ordering::Relaxed);
    }
}

/// One sound that should be playing.
pub struct Want {
    pub key: String,
    pub file: String,
    pub stereo: bool,
    pub looped: bool,
    pub paused: bool,
    pub ears: [f32; 2],
}

#[derive(Default)]
pub struct Speakers {
    out: device::Out,
    playing: HashMap<String, (String, Arc<Heard>)>,
    problem: Arc<Mutex<Option<String>>>,
}

impl Speakers {
    /// Starts, stops and moves sounds until exactly these are playing.
    /// What was said with [`Speakers::say`] goes on to its end.
    pub fn sync(&mut self, wanted: &[Want]) {
        self.playing.retain(|key, (file, h)| {
            let spoken = file.is_empty() && !h.ended.load(Ordering::Relaxed);
            let kept = spoken || wanted.iter().any(|w| w.key == *key && w.file == *file);
            if !kept {
                h.stop.store(true, Ordering::Relaxed);
            }
            kept
        });
        for w in wanted {
            let (_, h) = self.playing.entry(w.key.clone()).or_insert_with(|| {
                let h = Arc::new(Heard::default());
                let (file, looped) = (w.file.clone(), w.looped);
                let channels = if w.stereo { 2 } else { 1 };
                self.out.start(Arc::clone(&h), &self.problem, move || {
                    Sound::open(&file, channels, looped)
                });
                (w.file.clone(), h)
            });
            h.set(w.ears, w.paused);
        }
    }

    /// Reads a text aloud once. A new text under the same key replaces the old.
    pub fn say(&mut self, key: &str, text: String, voice: String, ears: [f32; 2]) {
        self.hush(key);
        let h = Arc::new(Heard::default());
        h.set(ears, false);
        self.out.start(Arc::clone(&h), &self.problem, move || {
            Sound::of(&speech::speak(&text, &voice)?.0, 1, false)
        });
        self.playing.insert(key.to_string(), (String::new(), h));
    }

    pub fn hush(&mut self, key: &str) {
        if let Some((_, h)) = self.playing.remove(key) {
            h.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn silence(&mut self) {
        for (_, (_, h)) in self.playing.drain() {
            h.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Why something cannot be heard.
    pub fn problem(&self) -> Option<String> {
        self.problem.lock().ok().and_then(|p| p.clone())
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        self.silence();
    }
}

/// Runs on the thread that plays: never waits, never allocates much.
struct Voice {
    sound: Sound,
    heard: Arc<Heard>,
    now: [f32; 2],
    left: bool,
    sample: f32,
}

impl Iterator for Voice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.heard.stop.load(Ordering::Relaxed) {
            return None;
        }
        self.left = !self.left;
        let ear = usize::from(!self.left);
        let paused = self.heard.paused.load(Ordering::Relaxed);
        let to = if paused {
            0.0
        } else {
            f32::from_bits(self.heard.ears[ear].load(Ordering::Relaxed))
        };
        // A sudden change of loudness would click.
        self.now[ear] += (to - self.now[ear]) * 0.002;
        if paused {
            return Some(0.0);
        }
        if self.left || self.sound.channels == 2 {
            let Some(s) = self.sound.next() else {
                self.heard.ended.store(true, Ordering::Relaxed);
                return None;
            };
            self.sample = s;
        }
        Some(self.sample * self.now[ear])
    }
}

#[cfg(not(target_os = "linux"))]
mod device {
    use std::num::{NonZeroU16, NonZeroU32};

    use gaussiancraft_core::stage::playback::SOUND_RATE;
    use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source};

    use super::{Arc, Heard, Mutex, Result, Sound, Voice};

    /// The loudspeaker, opened when the first sound is wanted.
    #[derive(Default)]
    pub struct Out(Option<std::result::Result<MixerDeviceSink, String>>);

    impl Source for Voice {
        fn current_span_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> NonZeroU16 {
            const TWO: NonZeroU16 = NonZeroU16::MIN.saturating_add(1);
            TWO
        }
        fn sample_rate(&self) -> NonZeroU32 {
            const RATE: NonZeroU32 = NonZeroU32::MIN.saturating_add(SOUND_RATE - 1);
            RATE
        }
        fn total_duration(&self) -> Option<std::time::Duration> {
            None
        }
    }

    impl Out {
        /// `open` runs on its own thread: starting ffmpeg or the speech
        /// program takes a moment.
        pub fn start(
            &mut self,
            heard: Arc<Heard>,
            problem: &Arc<Mutex<Option<String>>>,
            open: impl FnOnce() -> Result<Sound> + Send + 'static,
        ) {
            // The tests must not make a noise.
            if cfg!(test) && std::env::var_os("GAUSSIANCRAFT_TEST_SOUND").is_none() {
                return;
            }
            let sink = self.0.get_or_insert_with(|| {
                DeviceSinkBuilder::open_default_sink()
                    .map(|mut s| {
                        s.log_on_drop(false);
                        s
                    })
                    .map_err(|e| format!("no sound: {e}"))
            });
            let tell = |problem: &Mutex<Option<String>>, e: String| {
                if let Ok(mut p) = problem.lock() {
                    *p = Some(e);
                }
            };
            match sink {
                Err(e) => tell(problem, e.clone()),
                Ok(sink) => {
                    let (mixer, problem) = (sink.mixer().clone(), Arc::clone(problem));
                    std::thread::spawn(move || match open() {
                        Ok(sound) => mixer.add(Voice {
                            sound,
                            heard,
                            now: [0.0; 2],
                            left: false,
                            sample: 0.0,
                        }),
                        Err(e) => tell(&problem, e.to_string()),
                    });
                }
            }
        }
    }
}

/// Sound on Linux would need the ALSA headers at build time.
#[cfg(target_os = "linux")]
mod device {
    use super::{Arc, Heard, Mutex, Result, Sound, Voice};

    #[derive(Default)]
    pub struct Out;

    impl Out {
        pub fn start(
            &mut self,
            _heard: Arc<Heard>,
            problem: &Arc<Mutex<Option<String>>>,
            _open: impl FnOnce() -> Result<Sound> + Send + 'static,
        ) {
            let _: Option<Voice> = None;
            if let Ok(mut p) = problem.lock() {
                *p = Some("sound is not supported on Linux yet".to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Plays a file to its end through the real device, at volume 0.
    #[test]
    #[ignore = "needs a sound device, ffmpeg, and GAUSSIANCRAFT_TEST_SOUND=<file>"]
    fn the_real_device_plays_a_file_to_its_end() {
        let file = std::env::var("GAUSSIANCRAFT_TEST_SOUND").unwrap();
        let mut s = Speakers::default();
        s.sync(&[Want {
            key: "a".into(),
            file,
            stereo: true,
            looped: false,
            paused: false,
            ears: [0.0; 2],
        }]);
        let heard = Arc::clone(&s.playing["a"].1);
        let began = std::time::Instant::now();
        while !heard.ended.load(Ordering::Relaxed) {
            assert_eq!(s.problem(), None);
            assert!(began.elapsed().as_secs() < 30, "it never ended");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        println!("played for {:.1} s", began.elapsed().as_secs_f32());
    }

    #[test]
    fn only_what_is_wanted_plays_and_a_spoken_text_ends_by_itself() {
        let want = |key: &str| Want {
            key: key.into(),
            file: "a.wav".into(),
            stereo: false,
            looped: true,
            paused: false,
            ears: [0.5, 0.25],
        };
        let mut s = Speakers::default();
        s.sync(&[want("a"), want("b")]);
        let b = Arc::clone(&s.playing["b"].1);
        assert_eq!(f32::from_bits(b.ears[1].load(Ordering::Relaxed)), 0.25);
        s.say("note", "hello".into(), "en".into(), [1.0; 2]);
        s.sync(&[want("a")]);
        assert!(b.stop.load(Ordering::Relaxed));
        assert_eq!(s.playing.len(), 2, "the text goes on");
        s.playing["note"].1.ended.store(true, Ordering::Relaxed);
        s.sync(&[want("a")]);
        assert_eq!(s.playing.len(), 1);
        s.silence();
        assert!(s.playing.is_empty());
    }
}
