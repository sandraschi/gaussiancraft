//! The plain `.splat` format of web viewers: no header, one 32 byte record per
//! splat (little endian).
//!
//! | bytes | content |
//! |---|---|
//! | 0..12 | position, 3 x f32 |
//! | 12..24 | size along each axis, 3 x f32 (linear, not log) |
//! | 24..28 | colour and opacity, RGBA, 4 x u8 |
//! | 28..32 | rotation (w, x, y, z), 4 x u8, `value * 128 + 128` |
//!
//! The format has no spherical harmonics: colour that changes with the viewing
//! angle is lost on write. Positions use the PLY frame (RDF).

use crate::error::{FormatError, Result};
use crate::model::{Coords, Splats, MAX_SPLATS};

const RECORD: usize = 32;
/// Zeroth spherical harmonic: `colour = 0.5 + SH_C0 * f_dc`.
const SH_C0: f32 = 0.282_094_8;
/// Smallest size kept on read, so that its logarithm stays finite.
const MIN_SIZE: f32 = 1e-12;

fn to_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

pub fn read(bytes: &[u8]) -> Result<Splats> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(RECORD) {
        return Err(FormatError::Invalid(format!(
            "a .splat file holds {RECORD} bytes per splat, this one has {} bytes",
            bytes.len()
        )));
    }
    let count = bytes.len() / RECORD;
    if count > MAX_SPLATS {
        return Err(FormatError::Limit(format!(
            "{count} splats exceeds the {MAX_SPLATS} cap"
        )));
    }
    let mut s = Splats::empty(0);
    s.coords = Coords::Rdf;
    for (i, r) in bytes.as_chunks::<RECORD>().0.iter().enumerate() {
        let f = |at: usize| f32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
        let position = [f(0), f(4), f(8)];
        let size = [f(12), f(16), f(20)];
        if !position.iter().chain(&size).all(|v| v.is_finite()) || size.iter().any(|v| *v < 0.0) {
            return Err(FormatError::Invalid(format!(
                "splat {i} has a position or size that is not a usable number; this may not be a .splat file"
            )));
        }
        s.positions.push(position);
        s.scales.push(size.map(|v| v.max(MIN_SIZE).ln()));
        s.sh_dc
            .push([r[24], r[25], r[26]].map(|c| (f32::from(c) / 255.0 - 0.5) / SH_C0));
        let alpha = (f32::from(r[27]) / 255.0).clamp(1e-6, 1.0 - 1e-6);
        s.opacities.push((alpha / (1.0 - alpha)).ln());
        let q = [r[28], r[29], r[30], r[31]].map(|b| (f32::from(b) - 128.0) / 128.0);
        let norm = q.iter().map(|v| v * v).sum::<f32>().sqrt();
        s.rotations.push(if norm > 1e-3 {
            q.map(|v| v / norm)
        } else {
            [1.0, 0.0, 0.0, 0.0]
        });
    }
    Ok(s)
}

/// Write `.splat` records. Spherical harmonics above degree 0 are left out.
pub fn write(splats: &Splats) -> Result<Vec<u8>> {
    splats.validate()?;
    if splats.is_empty() {
        return Err(FormatError::Invalid(
            "a .splat file needs at least one splat".into(),
        ));
    }
    let s = splats.to_coords(Coords::Rdf);
    let mut out = Vec::with_capacity(s.len() * RECORD);
    for i in 0..s.len() {
        let size = s.scales[i].map(f32::exp);
        if !s.is_finite_at(i) || !size.iter().all(|v| v.is_finite()) {
            return Err(FormatError::Invalid(format!(
                "splat {i} has a value that is not finite; prune it first (drop_non_finite)"
            )));
        }
        for v in s.positions[i].iter().chain(&size) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&s.sh_dc[i].map(|c| to_u8((0.5 + SH_C0 * c) * 255.0)));
        out.push(to_u8(255.0 / (1.0 + (-s.opacities[i]).exp())));
        let q = s.rotations[i];
        let norm = q.iter().map(|v| v * v).sum::<f32>().sqrt();
        let q = if norm > 0.0 && norm.is_finite() {
            q.map(|v| v / norm)
        } else {
            [1.0, 0.0, 0.0, 0.0]
        };
        out.extend_from_slice(&q.map(|v| to_u8(v * 128.0 + 128.0)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::synth::synthetic;

    #[test]
    fn what_the_format_holds_survives_a_round_trip() {
        let s = synthetic(400, 2, 8);
        let bytes = write(&s).unwrap();
        assert_eq!(bytes.len(), 400 * RECORD);
        let back = read(&bytes).unwrap();
        assert_eq!(back.sh_degree, 0);
        assert_eq!(back.positions, s.positions);
        for i in 0..s.len() {
            for k in 0..3 {
                assert!((back.scales[i][k] - s.scales[i][k]).abs() < 1e-4);
                assert!((back.sh_dc[i][k] - s.sh_dc[i][k]).abs() < 0.01);
            }
            let dot: f32 = (0..4)
                .map(|k| s.rotations[i][k] * back.rotations[i][k])
                .sum();
            assert!(dot.abs() > 0.999, "rotation {i}: {dot}");
            let alpha = |x: f32| 1.0 / (1.0 + (-x).exp());
            assert!((alpha(s.opacities[i]) - alpha(back.opacities[i])).abs() < 0.004);
        }
    }

    /// One record written out by hand from the description above.
    #[test]
    fn a_hand_made_record_is_read_as_described() {
        let mut r = Vec::new();
        for v in [1.0f32, -2.0, 3.0, 0.5, 1.0, 2.0] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        r.extend_from_slice(&[255, 0, 128, 255]); // red, no green, half blue, solid
        r.extend_from_slice(&[255, 128, 128, 128]); // no rotation
        let s = read(&r).unwrap();
        assert_eq!(s.positions, vec![[1.0, -2.0, 3.0]]);
        assert!((s.scales[0][0] - 0.5f32.ln()).abs() < 1e-6);
        assert!(s.sh_dc[0][0] > 1.0 && s.sh_dc[0][1] < -1.0 && s.sh_dc[0][2].abs() < 0.01);
        assert!(s.opacities[0] > 5.0);
        assert_eq!(s.rotations[0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(write(&s).unwrap(), r);
    }

    #[test]
    fn hostile_bytes_are_refused() {
        assert!(read(&[]).is_err());
        assert!(read(&[0u8; 33]).is_err());
        assert!(read(&[0xFFu8; 64]).is_err(), "NaN positions");
        assert!(
            read(&[0u8; 32]).unwrap().first_non_finite().is_none(),
            "a zero size stays finite"
        );
        let mut s = synthetic(2, 0, 1);
        s.scales[1][0] = 200.0;
        assert!(write(&s).is_err(), "an infinite size was written");
        assert!(write(&Splats::empty(0)).is_err());
    }
}
