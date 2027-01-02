//! Pure edit operations on [`Splats`]. No I/O, no globals.
//!
//! All operations assume the data is in the frame the caller chose (the core
//! crate converts to RDF before calling). Every function returns a new set.
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::unimplemented)]
#![deny(clippy::todo)]

pub mod color;
pub mod decimate;
pub mod mesh;
pub mod recolor;
pub mod sh_rot;
pub mod surface;

use std::collections::HashMap;

use splat_formats::{rest_coeffs, Coords, FormatError, Result, Splats};

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

fn logit(p: f32) -> f32 {
    let p = p.clamp(1e-6, 1.0 - 1e-6);
    (p / (1.0 - p)).ln()
}

/// Keep the splats at `idx`, in that order.
pub fn take(s: &Splats, idx: &[usize]) -> Splats {
    let rest = s.rest_per_splat();
    let mut out = Splats::empty(s.sh_degree);
    out.antialiased = s.antialiased;
    out.coords = s.coords;
    for &i in idx {
        if i >= s.len() {
            continue;
        }
        out.positions.push(s.positions[i]);
        out.scales.push(s.scales[i]);
        out.rotations.push(s.rotations[i]);
        out.opacities.push(s.opacities[i]);
        out.sh_dc.push(s.sh_dc[i]);
        out.sh_rest
            .extend_from_slice(&s.sh_rest[i * rest..(i + 1) * rest]);
    }
    out
}

/// Spatial mask used to restrict an edit (`color`, `opacity`) to part of a scene.
#[derive(Clone, Copy, Debug)]
pub enum Region {
    Box { min: [f32; 3], max: [f32; 3] },
    Sphere { center: [f32; 3], radius: f32 },
}

impl Region {
    pub fn validate(&self) -> Result<()> {
        match *self {
            Region::Box { min, max } => {
                for k in 0..3 {
                    if !(min[k].is_finite() && max[k].is_finite()) || min[k] > max[k] {
                        return Err(FormatError::Invalid(
                            "region box needs finite min <= max on every axis".into(),
                        ));
                    }
                }
                Ok(())
            }
            Region::Sphere { center, radius } => {
                if !center.iter().all(|v| v.is_finite()) || !(radius.is_finite() && radius > 0.0) {
                    return Err(FormatError::Invalid(
                        "region sphere needs finite center and positive radius".into(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn contains(&self, p: [f32; 3]) -> bool {
        if !p.iter().all(|v| v.is_finite()) {
            return false;
        }
        match *self {
            Region::Box { min, max } => (0..3).all(|k| p[k] >= min[k] && p[k] <= max[k]),
            Region::Sphere { center, radius } => {
                let dx = p[0] - center[0];
                let dy = p[1] - center[1];
                let dz = p[2] - center[2];
                dx * dx + dy * dy + dz * dz <= radius * radius
            }
        }
    }
}

/// Keep splats whose position is inside (or, with `invert`, outside) the box.
/// Splats with a non-finite position are always dropped.
pub fn crop_aabb(s: &Splats, min: [f32; 3], max: [f32; 3], invert: bool) -> Result<Splats> {
    for k in 0..3 {
        if !(min[k].is_finite() && max[k].is_finite()) || min[k] > max[k] {
            return Err(FormatError::Invalid(
                "crop box needs finite min <= max on every axis".into(),
            ));
        }
    }
    let idx: Vec<usize> = s
        .positions
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if !p.iter().all(|v| v.is_finite()) {
                return false;
            }
            let inside = (0..3).all(|k| p[k] >= min[k] && p[k] <= max[k]);
            inside != invert
        })
        .map(|(i, _)| i)
        .collect();
    Ok(take(s, &idx))
}

/// Keep splats inside (or, with `invert`, outside) a sphere.
/// Splats with a non-finite position are always dropped.
pub fn crop_sphere(s: &Splats, center: [f32; 3], radius: f32, invert: bool) -> Result<Splats> {
    if !center.iter().all(|v| v.is_finite()) || !(radius.is_finite() && radius > 0.0) {
        return Err(FormatError::Invalid(
            "crop sphere needs finite center and positive radius".into(),
        ));
    }
    let r2 = f64::from(radius) * f64::from(radius);
    let idx: Vec<usize> = s
        .positions
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if !p.iter().all(|v| v.is_finite()) {
                return false;
            }
            let dx = f64::from(p[0]) - f64::from(center[0]);
            let dy = f64::from(p[1]) - f64::from(center[1]);
            let dz = f64::from(p[2]) - f64::from(center[2]);
            let inside = dx * dx + dy * dy + dz * dz <= r2;
            inside != invert
        })
        .map(|(i, _)| i)
        .collect();
    Ok(take(s, &idx))
}

/// Keep splats on the positive side `dot(p - point, normal) >= 0` of a plane
/// (or the negative side when `invert` is true). Non-finite positions are dropped.
pub fn crop_plane(s: &Splats, point: [f32; 3], normal: [f32; 3], invert: bool) -> Result<Splats> {
    let n2 = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
    if !point.iter().all(|v| v.is_finite()) || !(n2.is_finite() && n2 > 1e-12) {
        return Err(FormatError::Invalid(
            "crop plane needs finite point and non-zero finite normal".into(),
        ));
    }
    let idx: Vec<usize> = s
        .positions
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if !p.iter().all(|v| v.is_finite()) {
                return false;
            }
            let d = (p[0] - point[0]) * normal[0]
                + (p[1] - point[1]) * normal[1]
                + (p[2] - point[2]) * normal[2];
            let keep_pos = d >= 0.0;
            keep_pos != invert
        })
        .map(|(i, _)| i)
        .collect();
    Ok(take(s, &idx))
}

#[derive(Clone, Copy, Debug)]
pub struct Prune {
    /// Drop splats whose opacity (0..1) is below this.
    pub min_opacity: Option<f32>,
    /// Drop splats whose largest linear scale exceeds this.
    pub max_scale: Option<f32>,
    pub drop_non_finite: bool,
    /// Drop isolated floaters with fewer than `min_neighbors` other splats within this radius.
    pub floater_radius: Option<f32>,
    /// Minimum neighbor count required within `floater_radius` (defaults to 2 when radius is set).
    pub min_neighbors: Option<usize>,
}

fn cell_of(p: [f32; 3], inv_r: f64) -> Option<(i64, i64, i64)> {
    let x = (f64::from(p[0]) * inv_r).floor();
    let y = (f64::from(p[1]) * inv_r).floor();
    let z = (f64::from(p[2]) * inv_r).floor();
    let limit = (i64::MAX / 2) as f64;
    if !(x.is_finite() && y.is_finite() && z.is_finite())
        || x.abs() > limit
        || y.abs() > limit
        || z.abs() > limit
    {
        return None;
    }
    Some((x as i64, y as i64, z as i64))
}

fn keep_by_neighbors(
    s: &Splats,
    candidates: &[usize],
    radius: f32,
    min_neighbors: usize,
) -> Vec<usize> {
    let inv_r = 1.0 / f64::from(radius);
    let r2 = f64::from(radius) * f64::from(radius);
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::with_capacity(candidates.len());
    for &i in candidates {
        if let Some(c) = cell_of(s.positions[i], inv_r) {
            grid.entry(c).or_default().push(i);
        }
    }
    let mut kept = Vec::with_capacity(candidates.len());
    for &i in candidates {
        let Some((cx, cy, cz)) = cell_of(s.positions[i], inv_r) else {
            continue;
        };
        let pi = s.positions[i];
        let mut found = 0usize;
        'cells: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(bucket) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &j in bucket {
                            if j == i {
                                continue;
                            }
                            let pj = s.positions[j];
                            let ddx = f64::from(pi[0]) - f64::from(pj[0]);
                            let ddy = f64::from(pi[1]) - f64::from(pj[1]);
                            let ddz = f64::from(pi[2]) - f64::from(pj[2]);
                            if ddx * ddx + ddy * ddy + ddz * ddz <= r2 {
                                found += 1;
                                if found >= min_neighbors {
                                    break 'cells;
                                }
                            }
                        }
                    }
                }
            }
        }
        if found >= min_neighbors {
            kept.push(i);
        }
    }
    kept
}

pub fn prune(s: &Splats, p: &Prune) -> Result<Splats> {
    if let Some(m) = p.min_opacity {
        if !(0.0..1.0).contains(&m) {
            return Err(FormatError::Invalid("min_opacity must be in [0, 1)".into()));
        }
    }
    if let Some(m) = p.max_scale {
        if !(m.is_finite() && m > 0.0) {
            return Err(FormatError::Invalid("max_scale must be positive".into()));
        }
    }
    if let Some(r) = p.floater_radius {
        if !(r.is_finite() && r > 0.0) {
            return Err(FormatError::Invalid(
                "floater_radius must be positive".into(),
            ));
        }
    }
    if p.min_neighbors.is_some() && p.floater_radius.is_none() {
        return Err(FormatError::Invalid(
            "min_neighbors requires floater_radius".into(),
        ));
    }
    if let Some(n) = p.min_neighbors {
        if n == 0 {
            return Err(FormatError::Invalid(
                "min_neighbors must be at least 1".into(),
            ));
        }
    }
    let idx: Vec<usize> = (0..s.len())
        .filter(|&i| {
            if !s.is_finite_at(i) {
                return !p.drop_non_finite;
            }
            if let Some(m) = p.min_opacity {
                if sigmoid(s.opacities[i]) < m {
                    return false;
                }
            }
            if let Some(m) = p.max_scale {
                let big = s.scales[i].iter().map(|v| v.exp()).fold(0.0f32, f32::max);
                if big > m {
                    return false;
                }
            }
            true
        })
        .collect();
    let idx = match p.floater_radius {
        Some(r) => keep_by_neighbors(s, &idx, r, p.min_neighbors.unwrap_or(2)),
        None => idx,
    };
    Ok(take(s, &idx))
}

/// Multiply every splat's linear opacity (`sigmoid(o)`) by `factor`, clamped to `(0, 1)`.
pub fn scale_opacity(s: &Splats, factor: f32) -> Result<Splats> {
    scale_opacity_in_region(s, factor, None)
}

/// Multiply linear opacity by `factor` for splats inside `region` (or all splats when `None`).
pub fn scale_opacity_in_region(s: &Splats, factor: f32, region: Option<Region>) -> Result<Splats> {
    if !(factor.is_finite() && factor > 0.0) {
        return Err(FormatError::Invalid(
            "opacity scale must be a finite positive number".into(),
        ));
    }
    if let Some(r) = region {
        r.validate()?;
    }
    let mut out = s.clone();
    for (i, o) in out.opacities.iter_mut().enumerate() {
        if let Some(r) = region {
            if !r.contains(out.positions[i]) {
                continue;
            }
        }
        if o.is_finite() {
            *o = logit(sigmoid(*o) * factor);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub translate: [f32; 3],
    /// Uniform scale, applied before rotation and translation.
    pub scale: f32,
    /// Rotation as (w, x, y, z); need not be normalised.
    pub rotate: Option<[f32; 4]>,
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            translate: [0.0; 3],
            scale: 1.0,
            rotate: None,
        }
    }
}

/// Quaternion from an axis and an angle in degrees.
pub fn quat_axis_angle(axis: [f32; 3], degrees: f32) -> Result<[f32; 4]> {
    let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if !(n.is_finite() && n > 1e-6) || !degrees.is_finite() {
        return Err(FormatError::Invalid(
            "rotation needs a non-zero finite axis and finite angle".into(),
        ));
    }
    let h = degrees.to_radians() * 0.5;
    let s = h.sin() / n;
    Ok([h.cos(), axis[0] * s, axis[1] * s, axis[2] * s])
}

fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn qrot(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let conj = [q[0], -q[1], -q[2], -q[3]];
    let r = qmul(qmul(q, [0.0, v[0], v[1], v[2]]), conj);
    [r[1], r[2], r[3]]
}

pub fn transform(s: &Splats, t: &Transform) -> Result<Splats> {
    if !(t.scale.is_finite() && t.scale > 0.0) || !t.translate.iter().all(|v| v.is_finite()) {
        return Err(FormatError::Invalid(
            "transform needs finite translate and scale > 0".into(),
        ));
    }
    let rot = match t.rotate {
        None => None,
        Some(q) => {
            let n = q.iter().map(|v| v * v).sum::<f32>().sqrt();
            if !(n.is_finite() && n > 1e-6) {
                return Err(FormatError::Invalid("rotation quaternion is zero".into()));
            }
            let q = [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
            // Identity (either sign of w) needs no rotation.
            if q[0].abs() > 0.999_999 {
                None
            } else {
                Some(q)
            }
        }
    };
    let mut out = s.clone();
    let ln_s = t.scale.ln();
    for p in &mut out.positions {
        let mut v = [p[0] * t.scale, p[1] * t.scale, p[2] * t.scale];
        if let Some(q) = rot {
            v = qrot(q, v);
        }
        *p = [
            v[0] + t.translate[0],
            v[1] + t.translate[1],
            v[2] + t.translate[2],
        ];
    }
    for sc in &mut out.scales {
        for v in sc.iter_mut() {
            *v += ln_s;
        }
    }
    if let Some(q) = rot {
        for r in &mut out.rotations {
            let mut m = qmul(q, *r);
            let n = m.iter().map(|v| v * v).sum::<f32>().sqrt();
            if n > 0.0 && n.is_finite() {
                for v in &mut m {
                    *v /= n;
                }
            }
            *r = m;
        }
        if out.sh_degree > 0 {
            let sh_rot = sh_rot::ShRotation::from_quat(q, out.sh_degree);
            let rest = rest_coeffs(out.sh_degree);
            for ch in out.sh_rest.chunks_exact_mut(rest) {
                sh_rot.apply_channel(ch);
            }
        }
    }
    Ok(out)
}

/// Alignment mode for [`center`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CenterMode {
    /// Bounding-box centre moved to `(0, 0, 0)`.
    Origin,
    /// X and Z centred on 0; bottom of the bounding box rests on `Y = 0`
    /// (`max_y = 0` in RDF where Y points down, `min_y = 0` in RUB where Y points up).
    Ground,
}

fn finite_bbox(s: &Splats) -> Result<([f32; 3], [f32; 3])> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for p in &s.positions {
        if p.iter().all(|v| v.is_finite()) {
            any = true;
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
    }
    if !any {
        return Err(FormatError::Invalid("no finite splat positions".into()));
    }
    Ok((min, max))
}

/// Shift the scene to the origin or onto the ground plane `Y = 0`.
pub fn center(s: &Splats, mode: CenterMode) -> Result<Splats> {
    let (min, max) = finite_bbox(s)?;
    let mid_x = (min[0] + max[0]) * 0.5;
    let mid_y = (min[1] + max[1]) * 0.5;
    let mid_z = (min[2] + max[2]) * 0.5;
    let dy = match (mode, s.coords) {
        (CenterMode::Origin, _) => -mid_y,
        (CenterMode::Ground, Coords::Rdf) => -max[1],
        (CenterMode::Ground, Coords::Rub) => -min[1],
    };
    transform(
        s,
        &Transform {
            translate: [-mid_x, dy, -mid_z],
            ..Transform::default()
        },
    )
}

/// Uniformly scale the scene so its longest axis (or `axis`: `0=x, 1=y, 2=z`)
/// measures `target_size` units (for example millimetres for 3D printing).
pub fn scale_to_size(s: &Splats, target_size: f32, axis: Option<usize>) -> Result<Splats> {
    if !(target_size.is_finite() && target_size > 0.0) {
        return Err(FormatError::Invalid(
            "target_size must be a finite positive number".into(),
        ));
    }
    let (min, max) = finite_bbox(s)?;
    let ext = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let current = match axis {
        Some(k) if k < 3 => ext[k],
        Some(_) => return Err(FormatError::Invalid("axis must be 0, 1 or 2".into())),
        None => ext[0].max(ext[1]).max(ext[2]),
    };
    if !(current.is_finite() && current > 1e-6) {
        return Err(FormatError::Invalid(
            "scene has zero extent on the chosen axis".into(),
        ));
    }
    let factor = target_size / current;
    transform(
        s,
        &Transform {
            scale: factor,
            ..Transform::default()
        },
    )
}

/// Truncate spherical harmonics to `degree` (0..=current).
pub fn reduce_sh(s: &Splats, degree: u8) -> Result<Splats> {
    if degree > s.sh_degree {
        return Err(FormatError::Invalid(format!(
            "cannot raise SH degree from {} to {degree}",
            s.sh_degree
        )));
    }
    if degree == s.sh_degree {
        return Ok(s.clone());
    }
    let old = rest_coeffs(s.sh_degree);
    let new = rest_coeffs(degree);
    let mut out = s.clone();
    out.sh_degree = degree;
    out.sh_rest = Vec::with_capacity(s.len() * 3 * new);
    for chunk in s.sh_rest.chunks_exact(3 * old.max(1)) {
        for c in 0..3 {
            out.sh_rest
                .extend_from_slice(&chunk[c * old..c * old + new]);
        }
    }
    if old == 0 {
        out.sh_rest.clear();
    }
    Ok(out)
}

/// Concatenate sets. Frames are unified to the first set's frame. If SH
/// degrees differ, all are reduced to the lowest. Returns the merged set.
pub fn merge(parts: &[Splats]) -> Result<Splats> {
    let first = parts
        .first()
        .ok_or_else(|| FormatError::Invalid("merge needs at least one input".into()))?;
    if parts.iter().any(|p| p.antialiased != first.antialiased) {
        return Err(FormatError::Invalid(
            "cannot merge antialiased and non-antialiased splats".into(),
        ));
    }
    let degree = parts.iter().map(|p| p.sh_degree).min().unwrap_or(0);
    let mut out = Splats::empty(degree);
    out.antialiased = first.antialiased;
    out.coords = first.coords;
    for p in parts {
        let p = reduce_sh(&p.to_coords(first.coords), degree)?;
        out.positions.extend(p.positions);
        out.scales.extend(p.scales);
        out.rotations.extend(p.rotations);
        out.opacities.extend(p.opacities);
        out.sh_dc.extend(p.sh_dc);
        out.sh_rest.extend(p.sh_rest);
    }
    out.validate()?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use splat_formats::synth::synthetic;
    use splat_formats::Coords;

    #[test]
    fn crop_inside_and_inverse_partition() {
        let s = synthetic(1000, 1, 3);
        let a = crop_aabb(&s, [-2.0; 3], [2.0; 3], false).unwrap();
        let b = crop_aabb(&s, [-2.0; 3], [2.0; 3], true).unwrap();
        assert_eq!(a.len() + b.len(), 1000);
        assert!(!a.is_empty() && !b.is_empty());
        assert!(a.positions.iter().all(|p| p.iter().all(|v| v.abs() <= 2.0)));
        a.validate().unwrap();
        assert!(crop_aabb(&s, [1.0; 3], [0.0; 3], false).is_err());
    }

    #[test]
    fn prune_by_opacity_and_scale() {
        let s = synthetic(1000, 0, 4);
        let p = prune(
            &s,
            &Prune {
                min_opacity: Some(0.5),
                max_scale: None,
                drop_non_finite: true,
                floater_radius: None,
                min_neighbors: None,
            },
        )
        .unwrap();
        assert!(p.len() < 1000 && !p.is_empty());
        assert!(p.opacities.iter().all(|o| sigmoid(*o) >= 0.5));
        let q = prune(
            &s,
            &Prune {
                min_opacity: None,
                max_scale: Some(0.01),
                drop_non_finite: true,
                floater_radius: None,
                min_neighbors: None,
            },
        )
        .unwrap();
        assert!(q.scales.iter().all(|sc| sc.iter().all(|v| v.exp() <= 0.01)));
    }

    #[test]
    fn prune_drops_non_finite() {
        let mut s = synthetic(10, 0, 1);
        s.positions[2][0] = f32::NAN;
        let p = Prune {
            min_opacity: None,
            max_scale: None,
            drop_non_finite: true,
            floater_radius: None,
            min_neighbors: None,
        };
        assert_eq!(prune(&s, &p).unwrap().len(), 9);
    }

    #[test]
    fn prune_drops_isolated_floaters_and_keeps_cluster() {
        let mut s = synthetic(12, 0, 3);
        // 10 splats tight around origin; 2 isolated floaters far away.
        for (i, pos) in s.positions.iter_mut().enumerate().take(10) {
            *pos = [i as f32 * 0.02, 0.0, 0.0];
        }
        s.positions[10] = [10.0, 0.0, 0.0];
        s.positions[11] = [-10.0, 5.0, 0.0];
        let out = prune(
            &s,
            &Prune {
                min_opacity: None,
                max_scale: None,
                drop_non_finite: true,
                floater_radius: Some(0.1),
                min_neighbors: Some(2),
            },
        )
        .unwrap();
        assert_eq!(out.len(), 10);
        assert!(out.positions.iter().all(|p| p[0].abs() < 1.0));
        // min_neighbors without floater_radius is rejected.
        assert!(prune(
            &s,
            &Prune {
                min_opacity: None,
                max_scale: None,
                drop_non_finite: true,
                floater_radius: None,
                min_neighbors: Some(2),
            }
        )
        .is_err());
    }

    #[test]
    fn scale_opacity_adjusts_linear_alpha() {
        let mut s = synthetic(4, 0, 7);
        s.opacities = vec![0.0; 4]; // sigmoid(0.0) == 0.5
        let dimmer = scale_opacity(&s, 0.5).unwrap();
        for o in &dimmer.opacities {
            assert!((sigmoid(*o) - 0.25).abs() < 1e-4);
        }
        let brighter = scale_opacity(&s, 1.6).unwrap();
        for o in &brighter.opacities {
            assert!((sigmoid(*o) - 0.8).abs() < 1e-4);
        }
        assert!(scale_opacity(&s, 0.0).is_err());
        assert!(scale_opacity(&s, -1.0).is_err());
    }

    #[test]
    fn crop_sphere_and_plane_partition_cleanly() {
        let s = synthetic(500, 1, 11);
        let inside = crop_sphere(&s, [0.0; 3], 2.5, false).unwrap();
        let outside = crop_sphere(&s, [0.0; 3], 2.5, true).unwrap();
        assert_eq!(inside.len() + outside.len(), 500);
        assert!(!inside.is_empty() && !outside.is_empty());
        assert!(crop_sphere(&s, [0.0; 3], 0.0, false).is_err());

        let pos = crop_plane(&s, [0.0; 3], [0.0, 1.0, 0.0], false).unwrap();
        let neg = crop_plane(&s, [0.0; 3], [0.0, 1.0, 0.0], true).unwrap();
        assert_eq!(pos.len() + neg.len(), 500);
        assert!(pos.positions.iter().all(|p| p[1] >= 0.0));
        assert!(neg.positions.iter().all(|p| p[1] < 0.0));
        assert!(crop_plane(&s, [0.0; 3], [0.0; 3], false).is_err());
    }

    #[test]
    fn region_opacity_modifies_only_matching_splats() {
        let mut s = synthetic(2, 0, 9);
        s.positions[0] = [0.0, 0.0, 0.0];
        s.positions[1] = [10.0, 0.0, 0.0];
        s.opacities = vec![0.0, 0.0];
        let r = Region::Sphere {
            center: [0.0; 3],
            radius: 1.0,
        };
        let out = scale_opacity_in_region(&s, 0.5, Some(r)).unwrap();
        assert!((sigmoid(out.opacities[0]) - 0.25).abs() < 1e-4);
        assert!((sigmoid(out.opacities[1]) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn center_origin_and_ground_and_scale_to_size() {
        let mut s = synthetic(4, 0, 3);
        s.coords = Coords::Rdf;
        s.positions = vec![
            [10.0, 2.0, -4.0],
            [14.0, 2.0, -4.0],
            [10.0, 8.0, -4.0],
            [10.0, 2.0, 0.0],
        ];
        let o = center(&s, CenterMode::Origin).unwrap();
        let (omin, omax) = finite_bbox(&o).unwrap();
        for k in 0..3 {
            assert!(((omin[k] + omax[k]) * 0.5).abs() < 1e-5);
        }
        let g = center(&s, CenterMode::Ground).unwrap();
        let (_, gmax) = finite_bbox(&g).unwrap();
        // In RDF, Y points down so the bottom sits at max_y == 0.
        assert!(gmax[1].abs() < 1e-5);

        // Longest axis is Y (8 - 2 = 6). Scaling to 120 makes Y extent 120.
        let mm = scale_to_size(&s, 120.0, None).unwrap();
        let (mmin, mmax) = finite_bbox(&mm).unwrap();
        assert!(((mmax[1] - mmin[1]) - 120.0).abs() < 1e-3);
        assert!(((mmax[0] - mmin[0]) - 80.0).abs() < 1e-3);
        assert!(scale_to_size(&s, 0.0, None).is_err());
    }

    #[test]
    fn translate_and_scale() {
        let s = synthetic(50, 3, 6);
        let t = Transform {
            translate: [1.0, 2.0, 3.0],
            scale: 2.0,
            rotate: None,
        };
        let o = transform(&s, &t).unwrap();
        for i in 0..50 {
            assert!((o.positions[i][0] - (s.positions[i][0] * 2.0 + 1.0)).abs() < 1e-5);
            assert!((o.scales[i][1] - (s.scales[i][1] + 2.0f32.ln())).abs() < 1e-5);
        }
        assert_eq!(o.sh_rest, s.sh_rest);
        assert!(transform(&s, &Transform { scale: 0.0, ..t }).is_err());
    }

    #[test]
    fn rotate_then_inverse_restores() {
        let s = synthetic(200, 0, 8);
        let q = quat_axis_angle([0.3, 1.0, -0.2], 73.0).unwrap();
        let qi = quat_axis_angle([0.3, 1.0, -0.2], -73.0).unwrap();
        let a = transform(
            &s,
            &Transform {
                rotate: Some(q),
                ..Transform::default()
            },
        )
        .unwrap();
        let b = transform(
            &a,
            &Transform {
                rotate: Some(qi),
                ..Transform::default()
            },
        )
        .unwrap();
        for i in 0..200 {
            for k in 0..3 {
                assert!((b.positions[i][k] - s.positions[i][k]).abs() < 1e-4);
            }
            let dot: f32 = (0..4).map(|k| b.rotations[i][k] * s.rotations[i][k]).sum();
            assert!(dot.abs() > 0.9999);
        }
    }

    #[test]
    fn ninety_degrees_about_z_maps_x_to_y() {
        let mut s = synthetic(1, 0, 1);
        s.positions[0] = [1.0, 0.0, 0.0];
        let q = quat_axis_angle([0.0, 0.0, 1.0], 90.0).unwrap();
        let o = transform(
            &s,
            &Transform {
                rotate: Some(q),
                ..Transform::default()
            },
        )
        .unwrap();
        assert!((o.positions[0][1] - 1.0).abs() < 1e-5 && o.positions[0][0].abs() < 1e-5);
    }

    #[test]
    fn rotation_with_sh_rotates_and_inverts_cleanly() {
        for deg in 1..=3 {
            let s = synthetic(20, deg, 2 + deg as u64);
            let q = quat_axis_angle([0.3, 1.0, -0.2], 47.0).unwrap();
            let qi = quat_axis_angle([0.3, 1.0, -0.2], -47.0).unwrap();
            let a = transform(
                &s,
                &Transform {
                    rotate: Some(q),
                    ..Transform::default()
                },
            )
            .unwrap();
            assert_eq!(a.sh_degree, deg);
            assert_ne!(a.sh_rest, s.sh_rest);
            let b = transform(
                &a,
                &Transform {
                    rotate: Some(qi),
                    ..Transform::default()
                },
            )
            .unwrap();
            for (got, want) in b.sh_rest.iter().zip(&s.sh_rest) {
                assert!((got - want).abs() < 1e-4, "deg {deg}: {got} vs {want}");
            }
        }
    }

    #[test]
    fn reduce_sh_keeps_leading_coefficients_per_channel() {
        let s = synthetic(20, 3, 12);
        let r = reduce_sh(&s, 1).unwrap();
        assert_eq!(r.sh_degree, 1);
        r.validate().unwrap();
        for i in 0..20 {
            for c in 0..3 {
                for j in 0..3 {
                    assert_eq!(r.sh_rest[i * 9 + c * 3 + j], s.sh_rest[i * 45 + c * 15 + j]);
                }
            }
        }
        assert!(reduce_sh(&r, 2).is_err());
        assert_eq!(reduce_sh(&s, 0).unwrap().sh_rest.len(), 0);
    }

    #[test]
    fn merge_unifies_degree_and_frame() {
        let a = synthetic(30, 3, 1);
        let b = synthetic(20, 1, 2).to_coords(Coords::Rub);
        let m = merge(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(m.len(), 50);
        assert_eq!(m.sh_degree, 1);
        assert_eq!(m.coords, Coords::Rdf);
        // b's positions were converted back into the first set's frame
        assert_eq!(m.positions[30], synthetic(20, 1, 2).positions[0]);
        assert!(merge(&[]).is_err());
    }
}
