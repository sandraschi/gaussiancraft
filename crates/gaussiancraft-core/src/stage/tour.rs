//! The tour: the saved views one after the other, and a film of it.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use splat_view::{path, RenderOptions, View};

use super::items::{Moment, Props};
use super::model::{Stage, Viewpoint};
use super::playback::{Track, Writer};
use super::speech;
use crate::error::{Error, Result};

struct Stop {
    view: View,
    arrive: f32,
    leave: f32,
}

/// When the tour is where.
pub struct Tour {
    stops: Vec<Stop>,
}

impl Tour {
    /// `spoken` gives how long the text of a view takes to read aloud; the tour
    /// waits for it. `None` without views.
    pub fn of(views: &[Viewpoint], spoken: impl Fn(usize) -> Option<f32>) -> Option<Tour> {
        let mut now = 0.0;
        let stops: Vec<Stop> = views
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let arrive = if i == 0 { 0.0 } else { now + v.travel_seconds };
                now = arrive + v.seconds.max(spoken(i).map_or(0.0, |s| s + 0.5));
                Stop {
                    view: v.view(),
                    arrive,
                    leave: now,
                }
            })
            .collect();
        (!stops.is_empty()).then_some(Tour { stops })
    }

    pub fn seconds(&self) -> f32 {
        self.stops.last().map_or(0.0, |s| s.leave)
    }

    /// Start of a stop.
    pub fn arrive(&self, stop: usize) -> Option<f32> {
        self.stops.get(stop).map(|s| s.arrive)
    }

    /// The view at a moment, and the stop while it stays there.
    pub fn at(&self, seconds: f32) -> (View, Option<usize>) {
        let i = self
            .stops
            .partition_point(|s| s.arrive <= seconds)
            .saturating_sub(1);
        let here = &self.stops[i];
        match self.stops.get(i + 1) {
            Some(next) if seconds > here.leave => {
                let t = (seconds - here.leave) / (next.arrive - here.leave).max(1e-3);
                (glide(&here.view, &next.view, t), None)
            }
            _ => (here.view, Some(i)),
        }
    }
}

/// From one view to another with a soft start and end, `t` in 0..1.
pub fn glide(a: &View, b: &View, t: f32) -> View {
    let t = t.clamp(0.0, 1.0);
    path::lerp_view(a, b, t * t * (3.0 - 2.0 * t))
}

/// One full turn, when no views are saved.
const TURN_SECONDS: f32 = 12.0;

pub(super) struct FilmPlan {
    pub output: PathBuf,
    pub size: [u32; 2],
    pub fps: u32,
}

/// Writes the tour, with its background sound and read-aloud texts, as .mp4.
pub(super) fn film(input: &Path, stage: &Stage, plan: &FilmPlan) -> Result<Value> {
    // Before the minutes of drawing, not after them.
    super::playback::ffmpeg()?;
    let mut notes = Vec::new();
    let mut spoken: Vec<Option<(PathBuf, f32)>> = Vec::new();
    for v in &stage.views {
        let text = v
            .text
            .as_deref()
            .filter(|t| v.speak && !t.trim().is_empty());
        spoken.push(match text.map(|t| speech::speak(t, &stage.voice)) {
            Some(Ok(s)) => Some(s),
            Some(Err(e)) => {
                notes.push(format!("not read aloud: {e}"));
                None
            }
            None => None,
        });
    }
    let tour = Tour::of(&stage.views, |i| spoken[i].as_ref().map(|s| s.1));
    let seconds = tour.as_ref().map_or(TURN_SECONDS, Tour::seconds).max(0.1);
    let count = (seconds * plan.fps as f32).round() as usize;
    if count > path::MAX_FILM_FRAMES {
        return Err(Error::Invalid(format!(
            "this film has {count} pictures (at most {}): fewer seconds or a lower fps",
            path::MAX_FILM_FRAMES
        )));
    }
    let count = count.max(1);
    let views: Vec<View> = (0..count)
        .map(|i| match &tour {
            Some(t) => t.at(i as f32 / plan.fps as f32).0,
            None => View {
                yaw_deg: 360.0 * i as f32 / count as f32,
                ..View::default()
            },
        })
        .collect();
    let mut sounds = Vec::new();
    if let Some(a) = &stage.ambience {
        sounds.push(Track {
            file: crate::paths::resolve(&a.file)?,
            start: 0.0,
            volume: a.volume,
            looped: true,
        });
    }
    if let Some(t) = &tour {
        for (i, s) in spoken.into_iter().enumerate() {
            if let Some((file, _)) = s {
                sounds.push(Track {
                    file,
                    start: t.arrive(i).unwrap_or(0.0),
                    volume: 1.0,
                    looped: false,
                });
            }
        }
    }
    let (splats, _, _) = crate::ops::load(input)?;
    let opts = RenderOptions {
        width: plan.size[0],
        height: plan.size[1],
        ..RenderOptions::default()
    };
    let mut writer = Writer::start(&plan.output, plan.size, plan.fps, seconds, &sounds)?;
    let mut props = Props::new(true);
    let drawn = splat_view::render_staged(
        &splats,
        &opts,
        &views,
        |i, framing| {
            let moment = Moment::of(framing, &views[i], i as f32 / plan.fps as f32);
            Some(props.extras(stage, &moment))
        },
        |img| {
            writer.picture(&img.rgba)?;
            if writer.is_open() {
                Ok(())
            } else {
                Err(Error::Io("ffmpeg stopped".into()))
            }
        },
    );
    if let (Err(e), true) = (&drawn, writer.is_open()) {
        let e = Error::Io(e.to_string());
        writer.give_up();
        return Err(e);
    }
    writer.finish()?;
    drawn?;
    notes.extend(props.problems());
    Ok(json!({
        "success": true,
        "output": plan.output.to_string_lossy(),
        "seconds": seconds,
        "pictures": count,
        "fps": plan.fps,
        "width": plan.size[0] / 2 * 2,
        "height": plan.size[1] / 2 * 2,
        "way": if tour.is_some() { "saved views" } else { "one full turn (no views saved)" },
        "sounds": sounds.len(),
        "problems": notes,
        "note": "the film has the background sound and the read-aloud texts; sounds placed in \
                 the world and written texts are only in the window",
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn the_tour_stays_travels_and_waits_for_the_voice() {
        let mut s = Stage::new(String::new());
        for yaw in [0.0, 90.0] {
            let v = json!({"yaw_deg": yaw, "seconds": 2.0, "travel_seconds": 4.0});
            s.put_view(None, &v).unwrap();
        }
        let t = Tour::of(&s.views, |i| (i == 1).then_some(5.0)).unwrap();
        assert_eq!(t.seconds(), 2.0 + 4.0 + 5.5);
        assert_eq!(t.at(1.0).1, Some(0));
        let (half, stop) = t.at(4.0);
        assert!((half.yaw_deg - 45.0).abs() < 1e-3 && stop.is_none());
        assert_eq!((t.at(6.0).0.yaw_deg, t.at(99.0).1), (90.0, Some(1)));
        assert!(Tour::of(&[], |_| None).is_none());
    }
}
