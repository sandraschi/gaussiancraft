//! Scene-wide colour adjustments on SH DC (`exposure`, `brightness`, `contrast`,
//! `saturation`, `hue_deg`).
//!
//! Operates on the 3DGS base colour `rgb = 0.5 + SH_C0 * dc`, leaving higher SH
//! bands intact and skipping non-finite splats.

use splat_formats::{FormatError, Result, Splats};

use crate::Region;

/// 3DGS DC scale: `rgb = 0.5 + SH_C0 * dc`.
const SH_C0: f32 = 0.282_094_8;

#[derive(Clone, Copy, Debug)]
pub struct ColorAdjust {
    /// Exposure shift in stops (`rgb *= 2^exposure`, default 0.0).
    pub exposure: f32,
    /// Additive brightness offset (`rgb += brightness`, default 0.0).
    pub brightness: f32,
    /// Contrast multiplier around 0.5 (default 1.0).
    pub contrast: f32,
    /// Saturation multiplier (0 = greyscale, 1 = unchanged, default 1.0).
    pub saturation: f32,
    /// Hue rotation in degrees around the (1, 1, 1) luma axis (default 0.0).
    pub hue_deg: f32,
}

impl Default for ColorAdjust {
    fn default() -> Self {
        ColorAdjust {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue_deg: 0.0,
        }
    }
}

fn validate(c: &ColorAdjust) -> Result<()> {
    if !c.exposure.is_finite() || !(-10.0..=10.0).contains(&c.exposure) {
        return Err(FormatError::Invalid(
            "exposure must be finite in -10..=10".into(),
        ));
    }
    if !c.brightness.is_finite() || !(-2.0..=2.0).contains(&c.brightness) {
        return Err(FormatError::Invalid(
            "brightness must be finite in -2..=2".into(),
        ));
    }
    if !c.contrast.is_finite() || !(0.0..=10.0).contains(&c.contrast) {
        return Err(FormatError::Invalid(
            "contrast must be finite in 0..=10".into(),
        ));
    }
    if !c.saturation.is_finite() || !(0.0..=10.0).contains(&c.saturation) {
        return Err(FormatError::Invalid(
            "saturation must be finite in 0..=10".into(),
        ));
    }
    if !c.hue_deg.is_finite() {
        return Err(FormatError::Invalid("hue_deg must be finite".into()));
    }
    Ok(())
}

/// Rotate an RGB triple around the unit diagonal `k = (1, 1, 1) / sqrt(3)`
/// using Rodrigues' rotation formula.
fn rotate_hue(rgb: [f32; 3], cos_a: f32, sin_a: f32) -> [f32; 3] {
    let k = 1.0 / 3.0f32.sqrt();
    let dot = (rgb[0] + rgb[1] + rgb[2]) * k;
    let cross = [
        k * (rgb[2] - rgb[1]),
        k * (rgb[0] - rgb[2]),
        k * (rgb[1] - rgb[0]),
    ];
    let one_minus = 1.0 - cos_a;
    [
        rgb[0] * cos_a + cross[0] * sin_a + k * dot * one_minus,
        rgb[1] * cos_a + cross[1] * sin_a + k * dot * one_minus,
        rgb[2] * cos_a + cross[2] * sin_a + k * dot * one_minus,
    ]
}

pub fn adjust_color(s: &Splats, c: &ColorAdjust) -> Result<Splats> {
    adjust_color_in_region(s, c, None)
}

/// Apply colour adjustments to splats inside `region` (or all splats when `None`).
pub fn adjust_color_in_region(
    s: &Splats,
    c: &ColorAdjust,
    region: Option<Region>,
) -> Result<Splats> {
    validate(c)?;
    if let Some(r) = region {
        r.validate()?;
    }
    let gain = 2.0f32.powf(c.exposure);
    let has_hue = c.hue_deg.abs() > 1e-6;
    let (cos_h, sin_h) = if has_hue {
        let rad = c.hue_deg.to_radians();
        (rad.cos(), rad.sin())
    } else {
        (1.0, 0.0)
    };
    let mut out = s.clone();
    for (i, dc) in out.sh_dc.iter_mut().enumerate() {
        if let Some(r) = region {
            if !r.contains(out.positions[i]) {
                continue;
            }
        }
        if !dc.iter().all(|v| v.is_finite()) {
            continue;
        }
        let mut rgb = [
            0.5 + SH_C0 * dc[0],
            0.5 + SH_C0 * dc[1],
            0.5 + SH_C0 * dc[2],
        ];
        // Exposure + brightness + contrast
        for v in &mut rgb {
            *v = (*v * gain + c.brightness - 0.5) * c.contrast + 0.5;
        }
        // Saturation (Rec.709 luminance)
        if (c.saturation - 1.0).abs() > 1e-6 {
            let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            for v in &mut rgb {
                *v = luma + (*v - luma) * c.saturation;
            }
        }
        // Hue rotation
        if has_hue {
            rgb = rotate_hue(rgb, cos_h, sin_h);
        }
        for (dst, v) in dc.iter_mut().zip(rgb) {
            *dst = (v.clamp(0.0, 1.0) - 0.5) / SH_C0;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use splat_formats::synth::synthetic;

    fn rgb_of(dc: [f32; 3]) -> [f32; 3] {
        [
            0.5 + SH_C0 * dc[0],
            0.5 + SH_C0 * dc[1],
            0.5 + SH_C0 * dc[2],
        ]
    }

    fn dc_of(rgb: [f32; 3]) -> [f32; 3] {
        [
            (rgb[0] - 0.5) / SH_C0,
            (rgb[1] - 0.5) / SH_C0,
            (rgb[2] - 0.5) / SH_C0,
        ]
    }

    #[test]
    fn identity_leaves_colours_unchanged() {
        let mut s = synthetic(10, 1, 3);
        s.sh_dc[0] = dc_of([0.2, 0.5, 0.8]);
        let out = adjust_color(&s, &ColorAdjust::default()).unwrap();
        let got = rgb_of(out.sh_dc[0]);
        assert!((got[0] - 0.2).abs() < 1e-5);
        assert!((got[1] - 0.5).abs() < 1e-5);
        assert!((got[2] - 0.8).abs() < 1e-5);
    }

    #[test]
    fn desaturate_collapses_channels_to_luma() {
        let mut s = synthetic(1, 0, 1);
        s.sh_dc[0] = dc_of([0.8, 0.2, 0.4]);
        let out = adjust_color(
            &s,
            &ColorAdjust {
                saturation: 0.0,
                ..ColorAdjust::default()
            },
        )
        .unwrap();
        let got = rgb_of(out.sh_dc[0]);
        let want = 0.2126 * 0.8 + 0.7152 * 0.2 + 0.0722 * 0.4;
        for c in got {
            assert!((c - want).abs() < 1e-4, "got {c}, want {want}");
        }
    }

    #[test]
    fn exposure_and_hue_full_turn_behave_as_expected() {
        let mut s = synthetic(2, 0, 2);
        s.sh_dc[0] = dc_of([0.25, 0.25, 0.25]);
        s.sh_dc[1] = dc_of([0.8, 0.3, 0.2]);
        let brighter = adjust_color(
            &s,
            &ColorAdjust {
                exposure: 1.0,
                ..ColorAdjust::default()
            },
        )
        .unwrap();
        let got0 = rgb_of(brighter.sh_dc[0]);
        assert!((got0[0] - 0.5).abs() < 1e-4);

        let full_turn = adjust_color(
            &s,
            &ColorAdjust {
                hue_deg: 360.0,
                ..ColorAdjust::default()
            },
        )
        .unwrap();
        let got1 = rgb_of(full_turn.sh_dc[1]);
        assert!((got1[0] - 0.8).abs() < 1e-4);
        assert!((got1[1] - 0.3).abs() < 1e-4);
        assert!((got1[2] - 0.2).abs() < 1e-4);
    }

    #[test]
    fn rejects_out_of_range_values() {
        let s = synthetic(1, 0, 1);
        assert!(adjust_color(
            &s,
            &ColorAdjust {
                exposure: 50.0,
                ..ColorAdjust::default()
            }
        )
        .is_err());
        assert!(adjust_color(
            &s,
            &ColorAdjust {
                saturation: -0.1,
                ..ColorAdjust::default()
            }
        )
        .is_err());
    }
}
