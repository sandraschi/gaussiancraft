//! Camera path generation: turntables and keyframed paths for multi-frame rendering.

use crate::{View, ViewError};

/// Maximum frames rendered in a single sequence call.
pub const MAX_FRAMES: usize = 360;

/// Maximum frames of a film: four minutes at 30 pictures a second.
pub const MAX_FILM_FRAMES: usize = 7200;

fn validate_view(v: &View) -> Result<(), ViewError> {
    if !(v.fov_deg > 5.0 && v.fov_deg < 170.0)
        || !(v.distance_scale.is_finite() && v.distance_scale > 0.0)
        || !v.yaw_deg.is_finite()
        || !v.pitch_deg.is_finite()
        || !v.pan.iter().all(|c| c.is_finite())
    {
        return Err(ViewError::Input("camera parameters out of range".into()));
    }
    Ok(())
}

/// Shortest angular delta from `a` to `b` in degrees, in `(-180, 180]`.
fn shortest_deg_delta(a: f32, b: f32) -> f32 {
    let mut d = (b - a).rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Between two views, the short way round.
pub fn lerp_view(a: &View, b: &View, t: f32) -> View {
    View {
        yaw_deg: a.yaw_deg + shortest_deg_delta(a.yaw_deg, b.yaw_deg) * t,
        pitch_deg: lerp(a.pitch_deg, b.pitch_deg, t),
        fov_deg: lerp(a.fov_deg, b.fov_deg, t),
        distance_scale: lerp(a.distance_scale, b.distance_scale, t),
        pan: [
            lerp(a.pan[0], b.pan[0], t),
            lerp(a.pan[1], b.pan[1], t),
            lerp(a.pan[2], b.pan[2], t),
        ],
    }
}

/// Generate `frames` orbit views starting from `base` and sweeping `sweep_deg`
/// around yaw. A full 360 degree sweep divides by `frames` so the loop is seamless
/// without duplicating the first frame.
pub fn turntable_views(base: &View, frames: usize, sweep_deg: f32) -> Result<Vec<View>, ViewError> {
    validate_view(base)?;
    if frames == 0 || frames > MAX_FRAMES {
        return Err(ViewError::Input(format!(
            "frames must be in 1..={MAX_FRAMES}"
        )));
    }
    if !sweep_deg.is_finite() {
        return Err(ViewError::Input("sweep_deg must be finite".into()));
    }
    if frames == 1 {
        return Ok(vec![*base]);
    }
    let full_loop = (sweep_deg.abs() - 360.0).abs() < 1e-3;
    let denom = if full_loop {
        frames as f32
    } else {
        (frames - 1) as f32
    };
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut v = *base;
        v.yaw_deg = base.yaw_deg + sweep_deg * (i as f32 / denom);
        out.push(v);
    }
    Ok(out)
}

/// Interpolate `frames` views evenly across `keyframes` (>= 2) with shortest-arc
/// yaw blending.
pub fn interpolate_path(keyframes: &[View], frames: usize) -> Result<Vec<View>, ViewError> {
    if keyframes.len() < 2 {
        return Err(ViewError::Input(
            "camera path needs at least 2 keyframes".into(),
        ));
    }
    if !(2..=MAX_FRAMES).contains(&frames) {
        return Err(ViewError::Input(format!(
            "frames must be in 2..={MAX_FRAMES}"
        )));
    }
    for kf in keyframes {
        validate_view(kf)?;
    }
    let segments = (keyframes.len() - 1) as f32;
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let u = (i as f32 / (frames - 1) as f32) * segments;
        let idx = (u.floor() as usize).min(keyframes.len() - 2);
        let t = (u - idx as f32).clamp(0.0, 1.0);
        out.push(lerp_view(&keyframes[idx], &keyframes[idx + 1], t));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn turntable_full_loop_is_seamless() {
        let base = View::default();
        let views = turntable_views(&base, 4, 360.0).unwrap();
        assert_eq!(views.len(), 4);
        assert!((views[0].yaw_deg - 0.0).abs() < 1e-5);
        assert!((views[1].yaw_deg - 90.0).abs() < 1e-5);
        assert!((views[2].yaw_deg - 180.0).abs() < 1e-5);
        assert!((views[3].yaw_deg - 270.0).abs() < 1e-5);
    }

    #[test]
    fn turntable_partial_sweep_hits_both_endpoints() {
        let base = View {
            yaw_deg: 10.0,
            ..View::default()
        };
        let views = turntable_views(&base, 3, 90.0).unwrap();
        assert!((views[0].yaw_deg - 10.0).abs() < 1e-5);
        assert!((views[1].yaw_deg - 55.0).abs() < 1e-5);
        assert!((views[2].yaw_deg - 100.0).abs() < 1e-5);
    }

    #[test]
    fn interpolate_path_takes_shortest_yaw_arc_and_blends_pan() {
        let a = View {
            yaw_deg: 350.0,
            pitch_deg: -10.0,
            pan: [0.0, 0.0, 0.0],
            ..View::default()
        };
        let b = View {
            yaw_deg: 10.0,
            pitch_deg: 10.0,
            pan: [1.0, -2.0, 0.5],
            ..View::default()
        };
        let views = interpolate_path(&[a, b], 3).unwrap();
        assert_eq!(views.len(), 3);
        // Midpoint between 350 and 10 is 360 (0 mod 360), not 180.
        assert!((views[1].yaw_deg.rem_euclid(360.0)).abs() < 1e-4);
        assert!(views[1].pitch_deg.abs() < 1e-4);
        assert!((views[1].pan[0] - 0.5).abs() < 1e-4);
        assert!((views[1].pan[1] - (-1.0)).abs() < 1e-4);
    }

    #[test]
    fn path_rejects_bad_counts() {
        let v = View::default();
        assert!(turntable_views(&v, 0, 360.0).is_err());
        assert!(turntable_views(&v, MAX_FRAMES + 1, 360.0).is_err());
        assert!(interpolate_path(&[v], 5).is_err());
        assert!(interpolate_path(&[v, v], 1).is_err());
    }
}
