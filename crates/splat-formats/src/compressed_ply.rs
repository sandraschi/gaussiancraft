//! Quantised-chunk compressed PLY (`.compressed.ply`), read and write.
//!
//! Format layout (binary little-endian PLY):
//! - `element chunk <C>`: 1 chunk per 256 vertices; 18 float32s (min/max xyz,
//!   min/max log-scale xyz, min/max rgb) or legacy 12 float32s (rgb defaults to 0..1).
//! - `element vertex <N>`: 4 uint32s (`packed_position` 11-10-11, `packed_rotation`
//!   2-10-10-10 smallest-three quaternion, `packed_scale` 11-10-11, `packed_color` 8-8-8-8).
//! - optional `element sh <N>`: `f_rest_0..K` uint8 coefficients quantised to `[-4, 4]`.

use crate::error::{FormatError, Result};
use crate::model::{degree_for_rest_floats, Coords, Splats, MAX_SPLATS};

const MAX_HEADER: usize = 64 * 1024;
const CHUNK_SIZE: usize = 256;
const SH_C0: f32 = 0.282_094_8;
const INV_SQRT2: f32 = std::f32::consts::FRAC_1_SQRT_2;
const SQRT2: f32 = std::f32::consts::SQRT_2;

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn logit(p: f32) -> f32 {
    let p = p.clamp(1e-6, 1.0 - 1e-6);
    (p / (1.0 - p)).ln()
}

fn pack_unorm(v: f32, bits: u32) -> u32 {
    let max = ((1u32 << bits) - 1) as f32;
    (v.clamp(0.0, 1.0) * max).round() as u32
}

fn unpack_unorm(bits_val: u32, bits: u32) -> f32 {
    let max = ((1u32 << bits) - 1) as f32;
    (bits_val & ((1u32 << bits) - 1)) as f32 / max
}

fn norm_in_range(v: f32, lo: f32, hi: f32) -> f32 {
    let span = hi - lo;
    if span.abs() < 1e-12 || !span.is_finite() {
        0.0
    } else {
        ((v - lo) / span).clamp(0.0, 1.0)
    }
}

fn lerp(lo: f32, hi: f32, t: f32) -> f32 {
    lo + (hi - lo) * t
}

fn pack_11_10_11(x: f32, y: f32, z: f32) -> u32 {
    (pack_unorm(x, 11) << 21) | (pack_unorm(y, 10) << 11) | pack_unorm(z, 11)
}

fn unpack_11_10_11(p: u32) -> [f32; 3] {
    [
        unpack_unorm(p >> 21, 11),
        unpack_unorm(p >> 11, 10),
        unpack_unorm(p, 11),
    ]
}

fn pack_quat(q: [f32; 4]) -> u32 {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let mut q = if n > 1e-12 && n.is_finite() {
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    };
    let mut largest = 0usize;
    for i in 1..4 {
        if q[i].abs() > q[largest].abs() {
            largest = i;
        }
    }
    if q[largest] < 0.0 {
        for v in &mut q {
            *v = -*v;
        }
    }
    let mut packed = (largest as u32) << 30;
    let mut shift = 20u32;
    for (i, &c) in q.iter().enumerate() {
        if i == largest {
            continue;
        }
        let norm = (c * INV_SQRT2 + 0.5).clamp(0.0, 1.0);
        packed |= pack_unorm(norm, 10) << shift;
        shift = shift.saturating_sub(10);
    }
    packed
}

fn unpack_quat(p: u32) -> [f32; 4] {
    let largest = ((p >> 30) & 3) as usize;
    let a = (unpack_unorm(p >> 20, 10) - 0.5) * SQRT2;
    let b = (unpack_unorm(p >> 10, 10) - 0.5) * SQRT2;
    let c = (unpack_unorm(p, 10) - 0.5) * SQRT2;
    let rem = (1.0 - a * a - b * b - c * c).max(0.0).sqrt();
    let vals = [a, b, c];
    let mut q = [0.0f32; 4];
    let mut vi = 0usize;
    for (i, slot) in q.iter_mut().enumerate() {
        if i == largest {
            *slot = rem;
        } else {
            *slot = vals[vi];
            vi += 1;
        }
    }
    q
}

fn f32_le(bytes: &[u8], off: usize) -> f32 {
    let mut b = [0u8; 4];
    if let Some(s) = bytes.get(off..off + 4) {
        b.copy_from_slice(s);
    }
    f32::from_le_bytes(b)
}

fn u32_le(bytes: &[u8], off: usize) -> u32 {
    let mut b = [0u8; 4];
    if let Some(s) = bytes.get(off..off + 4) {
        b.copy_from_slice(s);
    }
    u32::from_le_bytes(b)
}

struct CompressedHeader {
    chunks: usize,
    chunk_floats: usize,
    vertices: usize,
    sh_count: usize,
    sh_props: usize,
    data_start: usize,
}

/// Returns `true` when `bytes` begins with a compressed PLY header (`element chunk`).
pub fn is_compressed_ply(bytes: &[u8]) -> bool {
    let limit = bytes.len().min(MAX_HEADER);
    let marker = b"end_header";
    let Some(pos) = bytes
        .get(..limit)
        .and_then(|b| b.windows(marker.len()).position(|w| w == marker))
    else {
        return false;
    };
    let text = String::from_utf8_lossy(bytes.get(..pos).unwrap_or(&[]));
    text.contains("element chunk ") && text.contains("packed_position")
}

fn parse_header(bytes: &[u8]) -> Result<CompressedHeader> {
    let limit = bytes.len().min(MAX_HEADER);
    let marker = b"end_header";
    let pos = bytes
        .get(..limit)
        .and_then(|b| b.windows(marker.len()).position(|w| w == marker))
        .ok_or_else(|| FormatError::Invalid("PLY header not found".into()))?;
    let mut data_start = pos + marker.len();
    if bytes.get(data_start) == Some(&b'\r') {
        data_start += 1;
    }
    if bytes.get(data_start) != Some(&b'\n') {
        return Err(FormatError::Invalid("malformed end_header".into()));
    }
    data_start += 1;

    let text = String::from_utf8_lossy(bytes.get(..pos).unwrap_or(&[]));
    let mut lines = text.lines().map(str::trim);
    if lines.next() != Some("ply") {
        return Err(FormatError::Invalid("missing ply magic".into()));
    }
    let mut format_ok = false;
    let mut section = "";
    let mut chunks = 0usize;
    let mut chunk_floats = 0usize;
    let mut vertices = 0usize;
    let mut vertex_u32s = 0usize;
    let mut sh_count = 0usize;
    let mut sh_props = 0usize;

    for line in lines {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["format", fmt, _] => {
                if *fmt != "binary_little_endian" {
                    return Err(FormatError::Unsupported(format!(
                        "compressed PLY format '{fmt}' (only binary_little_endian)"
                    )));
                }
                format_ok = true;
            }
            ["element", name, n] => {
                let count: usize = n
                    .parse()
                    .map_err(|_| FormatError::Invalid(format!("bad {name} count")))?;
                if count > MAX_SPLATS {
                    return Err(FormatError::Limit(format!(
                        "{count} entries exceeds the {MAX_SPLATS} cap"
                    )));
                }
                section = match *name {
                    "chunk" => {
                        chunks = count;
                        "chunk"
                    }
                    "vertex" => {
                        vertices = count;
                        "vertex"
                    }
                    "sh" => {
                        sh_count = count;
                        "sh"
                    }
                    _ => "",
                };
            }
            ["property", ty, _name] => match section {
                "chunk" => {
                    if *ty != "float" && *ty != "float32" {
                        return Err(FormatError::Unsupported(format!(
                            "chunk property type '{ty}' (expected float)"
                        )));
                    }
                    chunk_floats += 1;
                }
                "vertex" => {
                    if *ty != "uint" && *ty != "uint32" {
                        return Err(FormatError::Unsupported(format!(
                            "compressed vertex property type '{ty}' (expected uint)"
                        )));
                    }
                    vertex_u32s += 1;
                }
                "sh" => {
                    if *ty != "uchar" && *ty != "uint8" {
                        return Err(FormatError::Unsupported(format!(
                            "compressed sh property type '{ty}' (expected uchar)"
                        )));
                    }
                    sh_props += 1;
                }
                _ => {}
            },
            _ => {}
        }
    }
    if !format_ok {
        return Err(FormatError::Invalid("missing PLY format line".into()));
    }
    if chunk_floats != 12 && chunk_floats != 18 {
        return Err(FormatError::Invalid(format!(
            "compressed PLY chunk has {chunk_floats} floats (expected 12 or 18)"
        )));
    }
    if vertex_u32s != 4 {
        return Err(FormatError::Invalid(format!(
            "compressed PLY vertex has {vertex_u32s} uints (expected 4)"
        )));
    }
    if sh_count > 0 && sh_count != vertices {
        return Err(FormatError::Invalid(format!(
            "compressed PLY sh count {sh_count} != vertex count {vertices}"
        )));
    }
    Ok(CompressedHeader {
        chunks,
        chunk_floats,
        vertices,
        sh_count,
        sh_props,
        data_start,
    })
}

/// Decode a `.compressed.ply` byte buffer into [`Splats`] (RDF coordinates).
pub fn read(bytes: &[u8]) -> Result<Splats> {
    let h = parse_header(bytes)?;
    let sh_degree = if h.sh_count > 0 && h.sh_props > 0 {
        degree_for_rest_floats(h.sh_props).ok_or_else(|| {
            FormatError::Unsupported(format!(
                "compressed PLY has {} SH coefficients (expected 9, 24 or 45)",
                h.sh_props
            ))
        })?
    } else {
        0
    };

    let chunk_stride = h.chunk_floats * 4;
    let chunk_bytes = h
        .chunks
        .checked_mul(chunk_stride)
        .ok_or_else(|| FormatError::Limit("chunk section overflow".into()))?;
    let vertex_bytes = h
        .vertices
        .checked_mul(16)
        .ok_or_else(|| FormatError::Limit("vertex section overflow".into()))?;
    let sh_bytes = h
        .sh_count
        .checked_mul(h.sh_props)
        .ok_or_else(|| FormatError::Limit("sh section overflow".into()))?;
    let needed = chunk_bytes
        .checked_add(vertex_bytes)
        .and_then(|n| n.checked_add(sh_bytes))
        .ok_or_else(|| FormatError::Limit("compressed PLY size overflow".into()))?;
    let body = bytes
        .get(h.data_start..)
        .ok_or_else(|| FormatError::Invalid("truncated compressed PLY".into()))?;
    if body.len() < needed {
        return Err(FormatError::Invalid(format!(
            "compressed PLY truncated: need {needed} payload bytes, have {}",
            body.len()
        )));
    }
    if h.vertices > 0 && h.chunks < h.vertices.div_ceil(CHUNK_SIZE) {
        return Err(FormatError::Invalid(format!(
            "compressed PLY has {} chunks for {} vertices",
            h.chunks, h.vertices
        )));
    }

    let chunk_data = &body[..chunk_bytes];
    let vertex_data = &body[chunk_bytes..chunk_bytes + vertex_bytes];
    let sh_data = &body[chunk_bytes + vertex_bytes..needed];

    let mut out = Splats::empty(sh_degree);
    out.coords = Coords::Rdf;
    out.positions.reserve(h.vertices);
    out.scales.reserve(h.vertices);
    out.rotations.reserve(h.vertices);
    out.opacities.reserve(h.vertices);
    out.sh_dc.reserve(h.vertices);
    if sh_degree > 0 {
        out.sh_rest.reserve(h.vertices * h.sh_props);
    }

    for i in 0..h.vertices {
        let ci = (i / CHUNK_SIZE) * chunk_stride;
        let min_p = [
            f32_le(chunk_data, ci),
            f32_le(chunk_data, ci + 4),
            f32_le(chunk_data, ci + 8),
        ];
        let max_p = [
            f32_le(chunk_data, ci + 12),
            f32_le(chunk_data, ci + 16),
            f32_le(chunk_data, ci + 20),
        ];
        let min_s = [
            f32_le(chunk_data, ci + 24),
            f32_le(chunk_data, ci + 28),
            f32_le(chunk_data, ci + 32),
        ];
        let max_s = [
            f32_le(chunk_data, ci + 36),
            f32_le(chunk_data, ci + 40),
            f32_le(chunk_data, ci + 44),
        ];
        let (min_c, max_c) = if h.chunk_floats == 18 {
            (
                [
                    f32_le(chunk_data, ci + 48),
                    f32_le(chunk_data, ci + 52),
                    f32_le(chunk_data, ci + 56),
                ],
                [
                    f32_le(chunk_data, ci + 60),
                    f32_le(chunk_data, ci + 64),
                    f32_le(chunk_data, ci + 68),
                ],
            )
        } else {
            ([0.0; 3], [1.0; 3])
        };

        let vi = i * 16;
        let p_packed = u32_le(vertex_data, vi);
        let r_packed = u32_le(vertex_data, vi + 4);
        let s_packed = u32_le(vertex_data, vi + 8);
        let c_packed = u32_le(vertex_data, vi + 12);

        let pn = unpack_11_10_11(p_packed);
        out.positions.push([
            lerp(min_p[0], max_p[0], pn[0]),
            lerp(min_p[1], max_p[1], pn[1]),
            lerp(min_p[2], max_p[2], pn[2]),
        ]);
        out.rotations.push(unpack_quat(r_packed));
        let sn = unpack_11_10_11(s_packed);
        out.scales.push([
            lerp(min_s[0], max_s[0], sn[0]),
            lerp(min_s[1], max_s[1], sn[1]),
            lerp(min_s[2], max_s[2], sn[2]),
        ]);

        let r = lerp(min_c[0], max_c[0], unpack_unorm(c_packed >> 24, 8));
        let g = lerp(min_c[1], max_c[1], unpack_unorm(c_packed >> 16, 8));
        let b = lerp(min_c[2], max_c[2], unpack_unorm(c_packed >> 8, 8));
        let a = unpack_unorm(c_packed, 8);
        out.sh_dc
            .push([(r - 0.5) / SH_C0, (g - 0.5) / SH_C0, (b - 0.5) / SH_C0]);
        out.opacities.push(logit(a));

        if sh_degree > 0 {
            let si = i * h.sh_props;
            for &byte in &sh_data[si..si + h.sh_props] {
                out.sh_rest.push((f32::from(byte) / 255.0 - 0.5) * 8.0);
            }
        }
    }

    out.validate()?;
    Ok(out)
}

/// Encode [`Splats`] as a quantised-chunk `.compressed.ply` (RDF coordinates).
pub fn write(splats: &Splats) -> Result<Vec<u8>> {
    splats.validate()?;
    let s = splats.to_coords(Coords::Rdf);
    let n = s.len();
    let chunks = n.div_ceil(CHUNK_SIZE);
    let rest = s.rest_per_splat();

    let mut header = String::new();
    header.push_str("ply\nformat binary_little_endian 1.0\n");
    header.push_str(&format!("element chunk {chunks}\n"));
    for prop in [
        "min_x",
        "min_y",
        "min_z",
        "max_x",
        "max_y",
        "max_z",
        "min_scale_x",
        "min_scale_y",
        "min_scale_z",
        "max_scale_x",
        "max_scale_y",
        "max_scale_z",
        "min_r",
        "min_g",
        "min_b",
        "max_r",
        "max_g",
        "max_b",
    ] {
        header.push_str(&format!("property float {prop}\n"));
    }
    header.push_str(&format!("element vertex {n}\n"));
    for prop in [
        "packed_position",
        "packed_rotation",
        "packed_scale",
        "packed_color",
    ] {
        header.push_str(&format!("property uint {prop}\n"));
    }
    if rest > 0 {
        header.push_str(&format!("element sh {n}\n"));
        for k in 0..rest {
            header.push_str(&format!("property uchar f_rest_{k}\n"));
        }
    }
    header.push_str("end_header\n");

    let mut out = Vec::with_capacity(header.len() + chunks * 72 + n * (16 + rest));
    out.extend_from_slice(header.as_bytes());

    let mut chunk_bounds = Vec::with_capacity(chunks);
    for c in 0..chunks {
        let start = c * CHUNK_SIZE;
        let end = (start + CHUNK_SIZE).min(n);
        let mut min_p = [f32::INFINITY; 3];
        let mut max_p = [f32::NEG_INFINITY; 3];
        let mut min_s = [f32::INFINITY; 3];
        let mut max_s = [f32::NEG_INFINITY; 3];
        let mut min_c = [f32::INFINITY; 3];
        let mut max_c = [f32::NEG_INFINITY; 3];
        for i in start..end {
            for k in 0..3 {
                let p = s.positions[i][k];
                if p.is_finite() {
                    min_p[k] = min_p[k].min(p);
                    max_p[k] = max_p[k].max(p);
                }
                let sc = s.scales[i][k];
                if sc.is_finite() {
                    min_s[k] = min_s[k].min(sc);
                    max_s[k] = max_s[k].max(sc);
                }
                let rgb = 0.5 + SH_C0 * s.sh_dc[i][k];
                if rgb.is_finite() {
                    min_c[k] = min_c[k].min(rgb);
                    max_c[k] = max_c[k].max(rgb);
                }
            }
        }
        for arr in [
            &mut min_p, &mut max_p, &mut min_s, &mut max_s, &mut min_c, &mut max_c,
        ] {
            for v in arr.iter_mut() {
                if !v.is_finite() {
                    *v = 0.0;
                }
            }
        }
        for v in [min_p, max_p, min_s, max_s, min_c, max_c] {
            for coord in v {
                out.extend_from_slice(&coord.to_le_bytes());
            }
        }
        chunk_bounds.push((min_p, max_p, min_s, max_s, min_c, max_c));
    }

    for i in 0..n {
        let (min_p, max_p, min_s, max_s, min_c, max_c) = chunk_bounds[i / CHUNK_SIZE];
        let p = s.positions[i];
        let packed_p = pack_11_10_11(
            norm_in_range(p[0], min_p[0], max_p[0]),
            norm_in_range(p[1], min_p[1], max_p[1]),
            norm_in_range(p[2], min_p[2], max_p[2]),
        );
        let packed_r = pack_quat(s.rotations[i]);
        let sc = s.scales[i];
        let packed_s = pack_11_10_11(
            norm_in_range(sc[0], min_s[0], max_s[0]),
            norm_in_range(sc[1], min_s[1], max_s[1]),
            norm_in_range(sc[2], min_s[2], max_s[2]),
        );
        let rgb = [
            0.5 + SH_C0 * s.sh_dc[i][0],
            0.5 + SH_C0 * s.sh_dc[i][1],
            0.5 + SH_C0 * s.sh_dc[i][2],
        ];
        let r8 = pack_unorm(norm_in_range(rgb[0], min_c[0], max_c[0]), 8);
        let g8 = pack_unorm(norm_in_range(rgb[1], min_c[1], max_c[1]), 8);
        let b8 = pack_unorm(norm_in_range(rgb[2], min_c[2], max_c[2]), 8);
        let a8 = pack_unorm(sigmoid(s.opacities[i]), 8);
        let packed_c = (r8 << 24) | (g8 << 16) | (b8 << 8) | a8;

        out.extend_from_slice(&packed_p.to_le_bytes());
        out.extend_from_slice(&packed_r.to_le_bytes());
        out.extend_from_slice(&packed_s.to_le_bytes());
        out.extend_from_slice(&packed_c.to_le_bytes());
    }

    if rest > 0 {
        for &v in &s.sh_rest {
            let norm = (v / 8.0 + 0.5).clamp(0.0, 1.0);
            out.push(pack_unorm(norm, 8) as u8);
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::synth::synthetic;

    #[test]
    fn round_trip_preserves_positions_rotations_and_sh() {
        let s = synthetic(600, 3, 19);
        let bytes = write(&s).unwrap();
        assert!(is_compressed_ply(&bytes));
        // Compressed PLY should be much smaller than uncompressed PLY.
        let plain = crate::ply::write(&s).unwrap();
        assert!(bytes.len() < plain.len() / 2);

        let back = read(&bytes).unwrap();
        assert_eq!(back.len(), s.len());
        assert_eq!(back.sh_degree, 3);
        for i in 0..s.len() {
            for k in 0..3 {
                assert!(
                    (back.positions[i][k] - s.positions[i][k]).abs() < 0.05,
                    "pos[{i}][{k}]"
                );
                assert!(
                    (back.scales[i][k] - s.scales[i][k]).abs() < 0.05,
                    "scale[{i}][{k}]"
                );
            }
            let dot: f32 = (0..4)
                .map(|k| back.rotations[i][k] * s.rotations[i][k])
                .sum();
            assert!(dot.abs() > 0.995, "rot[{i}] dot={dot}");
        }
    }

    #[test]
    fn ply_read_auto_detects_compressed_ply() {
        let s = synthetic(50, 1, 7);
        let bytes = write(&s).unwrap();
        let via_ply = crate::ply::read(&bytes).unwrap();
        assert_eq!(via_ply.len(), 50);
        assert_eq!(via_ply.sh_degree, 1);
    }

    #[test]
    fn truncated_payload_is_rejected() {
        let s = synthetic(10, 0, 1);
        let mut bytes = write(&s).unwrap();
        bytes.truncate(bytes.len() - 4);
        assert!(read(&bytes).is_err());
    }
}
