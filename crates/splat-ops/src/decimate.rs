//! Visual-importance decimation (level-of-detail / splat budget reduction).
//!
//! Ranks splats by `sigmoid(opacity) * geometric_mean_scale`, where
//! `geometric_mean_scale = exp((sx + sy + sz) / 3)`, keeping the highest-impact
//! splats up to a target count or ratio while preserving their original order.

use splat_formats::{FormatError, Result, Splats};

use crate::take;

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn importance(s: &Splats, i: usize) -> f32 {
    if !s.is_finite_at(i) {
        return -1.0;
    }
    let alpha = sigmoid(s.opacities[i]);
    let sc = s.scales[i];
    let mean_log = (sc[0] + sc[1] + sc[2]) / 3.0;
    let size = mean_log.clamp(-30.0, 30.0).exp();
    let score = alpha * size;
    if score.is_finite() {
        score
    } else {
        -1.0
    }
}

/// Keep at most `max_count` splats, choosing those with the highest visual
/// importance (`opacity * geometric_mean_scale`). Preserves original order.
pub fn decimate(s: &Splats, max_count: usize) -> Result<Splats> {
    if max_count == 0 {
        return Err(FormatError::Invalid(
            "decimate max_count must be at least 1".into(),
        ));
    }
    if s.len() <= max_count {
        return Ok(s.clone());
    }
    let mut ranked: Vec<(usize, f32)> = (0..s.len()).map(|i| (i, importance(s, i))).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut keep: Vec<usize> = ranked.into_iter().take(max_count).map(|(i, _)| i).collect();
    keep.sort_unstable();
    Ok(take(s, &keep))
}

/// Keep `ratio` (in `(0.0, 1.0]`) of the splats, at least 1 when non-empty.
pub fn decimate_ratio(s: &Splats, ratio: f32) -> Result<Splats> {
    if !(ratio.is_finite() && ratio > 0.0 && ratio <= 1.0) {
        return Err(FormatError::Invalid(
            "decimate ratio must be finite in (0, 1]".into(),
        ));
    }
    if s.is_empty() {
        return Ok(s.clone());
    }
    let target = ((s.len() as f32 * ratio).round() as usize).clamp(1, s.len());
    decimate(s, target)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use splat_formats::synth::synthetic;

    #[test]
    fn decimate_keeps_most_important_splats_in_order() {
        let mut s = synthetic(10, 1, 3);
        // Make indices 2 and 7 large and opaque; all others tiny and faint.
        s.opacities.fill(-5.0);
        s.scales.fill([-6.0; 3]);
        for i in [2usize, 7] {
            s.opacities[i] = 4.0;
            s.scales[i] = [-1.0; 3];
        }
        let out = decimate(&s, 2).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out.positions[0], s.positions[2]);
        assert_eq!(out.positions[1], s.positions[7]);
        out.validate().unwrap();
    }

    #[test]
    fn decimate_ratio_and_validation() {
        let s = synthetic(100, 0, 5);
        let half = decimate_ratio(&s, 0.25).unwrap();
        assert_eq!(half.len(), 25);
        assert_eq!(decimate(&s, 500).unwrap().len(), 100);
        assert!(decimate(&s, 0).is_err());
        assert!(decimate_ratio(&s, 0.0).is_err());
        assert!(decimate_ratio(&s, 1.5).is_err());
    }
}
