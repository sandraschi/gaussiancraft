//! Real spherical harmonics rotation (bands l = 1, 2, 3) for 3DGS splats.
//!
//! Uses the exact 3DGS Condon-Shortley real SH basis (matching PLY, SPZ and
//! `wgpu-3dgs-viewer`). For each band `l`, the orthogonal `(2l+1) x (2l+1)`
//! rotation matrix `M_l(q)` is constructed in `f64` from the basis evaluated at
//! `2l+1` fixed unit directions `u_j` and their rotated images `R(q) u_j`:
//! `M_l = A * P^{-1}`, where column `j` of `P` is `B_l(u_j)` and column `j` of
//! `A` is `B_l(R(q) u_j)`. Because `B_l` is an orthonormal basis on S^2,
//! `M_l(q)` is orthogonal and satisfies `c'^T B_l(R d) = c^T B_l(d)` for every
//! unit direction `d` when `c' = M_l c`.

const SH_C1: f64 = 0.488_602_511_902_919_9;
const SH_C2: [f64; 5] = [
    1.092_548_430_592_079_2,
    -1.092_548_430_592_079_2,
    0.315_391_565_252_520_05,
    -1.092_548_430_592_079_2,
    0.546_274_215_296_039_6,
];
const SH_C3: [f64; 7] = [
    -0.590_043_589_926_643_5,
    2.890_611_442_640_554,
    -0.457_045_799_464_465_8,
    0.373_176_332_590_115_4,
    -0.457_045_799_464_465_8,
    1.445_305_721_320_277,
    -0.590_043_589_926_643_5,
];

fn eval_band1(d: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = d;
    [-SH_C1 * y, SH_C1 * z, -SH_C1 * x]
}

fn eval_band2(d: [f64; 3]) -> [f64; 5] {
    let [x, y, z] = d;
    let (xx, yy, zz) = (x * x, y * y, z * z);
    [
        SH_C2[0] * x * y,
        SH_C2[1] * y * z,
        SH_C2[2] * (2.0 * zz - xx - yy),
        SH_C2[3] * x * z,
        SH_C2[4] * (xx - yy),
    ]
}

fn eval_band3(d: [f64; 3]) -> [f64; 7] {
    let [x, y, z] = d;
    let (xx, yy, zz) = (x * x, y * y, z * z);
    [
        SH_C3[0] * y * (3.0 * xx - yy),
        SH_C3[1] * x * y * z,
        SH_C3[2] * y * (4.0 * zz - xx - yy),
        SH_C3[3] * z * (2.0 * zz - 3.0 * xx - 3.0 * yy),
        SH_C3[4] * x * (4.0 * zz - xx - yy),
        SH_C3[5] * z * (xx - yy),
        SH_C3[6] * x * (xx - 3.0 * yy),
    ]
}

fn norm3(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

fn qmul64(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn qrot64(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let conj = [q[0], -q[1], -q[2], -q[3]];
    let r = qmul64(qmul64(q, [0.0, v[0], v[1], v[2]]), conj);
    [r[1], r[2], r[3]]
}

/// Invert a small `N x N` matrix via Gauss-Jordan elimination with partial pivoting.
/// Returns `None` only if singular (which cannot happen for our fixed sample directions).
fn invert<const N: usize>(mut m: [[f64; N]; N]) -> Option<[[f64; N]; N]> {
    let mut inv = [[0.0f64; N]; N];
    for (i, row) in inv.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for col in 0..N {
        let mut pivot = col;
        let mut best = m[col][col].abs();
        for (r, row) in m.iter().enumerate().skip(col + 1) {
            let v = row[col].abs();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if best < 1e-12 {
            return None;
        }
        if pivot != col {
            m.swap(col, pivot);
            inv.swap(col, pivot);
        }
        let diag = m[col][col];
        for j in 0..N {
            m[col][j] /= diag;
            inv[col][j] /= diag;
        }
        for r in 0..N {
            if r == col {
                continue;
            }
            let f = m[r][col];
            if f == 0.0 {
                continue;
            }
            for j in 0..N {
                m[r][j] -= f * m[col][j];
                inv[r][j] -= f * inv[col][j];
            }
        }
    }
    Some(inv)
}

/// Build the `N x N` SH band rotation matrix `M = A * P^{-1}` in `f32`.
fn build_band<const N: usize>(
    q: [f64; 4],
    dirs: &[[f64; 3]; N],
    eval: fn([f64; 3]) -> [f64; N],
) -> [[f32; N]; N] {
    let mut p = [[0.0f64; N]; N];
    let mut a = [[0.0f64; N]; N];
    for (j, &raw) in dirs.iter().enumerate() {
        let u = norm3(raw);
        let ru = qrot64(q, u);
        let bu = eval(u);
        let bru = eval(ru);
        for i in 0..N {
            p[i][j] = bu[i];
            a[i][j] = bru[i];
        }
    }
    let Some(pinv) = invert(p) else {
        // Unreachable for our fixed well-conditioned directions; identity fallback.
        let mut id = [[0.0f32; N]; N];
        for (i, row) in id.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        return id;
    };
    let mut out = [[0.0f32; N]; N];
    for i in 0..N {
        for j in 0..N {
            let mut sum = 0.0f64;
            for k in 0..N {
                sum += a[i][k] * pinv[k][j];
            }
            out[i][j] = sum as f32;
        }
    }
    out
}

const DIRS_1: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

const DIRS_2: [[f64; 3]; 5] = [
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 1.0],
    [1.0, 0.0, 1.0],
];

// Seven general-position directions on the sphere so the 7x7 band l = 3 basis
// matrix is well-conditioned and invertible.
const DIRS_3: [[f64; 3]; 7] = [
    [1.0, 0.2, 0.3],
    [-0.2, 1.0, 0.4],
    [0.3, -0.4, 1.0],
    [0.8, 0.7, -0.5],
    [-0.9, 0.5, 0.6],
    [0.5, -0.8, -0.7],
    [-0.6, -0.7, 0.8],
];

/// Precomputed real SH band rotation matrices for one unit quaternion.
#[derive(Clone, Debug)]
pub struct ShRotation {
    m1: [[f32; 3]; 3],
    m2: Option<[[f32; 5]; 5]>,
    m3: Option<[[f32; 7]; 7]>,
}

impl ShRotation {
    /// Build rotation matrices for up to `degree` (1..=3) from a unit quaternion `(w, x, y, z)`.
    pub fn from_quat(q: [f32; 4], degree: u8) -> Self {
        let q64 = [q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64];
        let n = (q64[0] * q64[0] + q64[1] * q64[1] + q64[2] * q64[2] + q64[3] * q64[3]).sqrt();
        let q64 = [q64[0] / n, q64[1] / n, q64[2] / n, q64[3] / n];
        let m1 = build_band(q64, &DIRS_1, eval_band1);
        let m2 = (degree >= 2).then(|| build_band(q64, &DIRS_2, eval_band2));
        let m3 = (degree >= 3).then(|| build_band(q64, &DIRS_3, eval_band3));
        ShRotation { m1, m2, m3 }
    }

    /// Rotate one channel's `sh_rest` coefficients in place (`len` is 3, 8 or 15).
    pub fn apply_channel(&self, ch: &mut [f32]) {
        if ch.len() >= 3 {
            let src = [ch[0], ch[1], ch[2]];
            for (dst, row) in ch[..3].iter_mut().zip(&self.m1) {
                *dst = row[0] * src[0] + row[1] * src[1] + row[2] * src[2];
            }
        }
        if let Some(m2) = &self.m2 {
            if ch.len() >= 8 {
                let src = [ch[3], ch[4], ch[5], ch[6], ch[7]];
                for (dst, row) in ch[3..8].iter_mut().zip(m2) {
                    *dst = row[0] * src[0]
                        + row[1] * src[1]
                        + row[2] * src[2]
                        + row[3] * src[3]
                        + row[4] * src[4];
                }
            }
        }
        if let Some(m3) = &self.m3 {
            if ch.len() >= 15 {
                let src = [ch[8], ch[9], ch[10], ch[11], ch[12], ch[13], ch[14]];
                for (dst, row) in ch[8..15].iter_mut().zip(m3) {
                    *dst = row[0] * src[0]
                        + row[1] * src[1]
                        + row[2] * src[2]
                        + row[3] * src[3]
                        + row[4] * src[4]
                        + row[5] * src[5]
                        + row[6] * src[6];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::quat_axis_angle;

    fn eval_all(ch: &[f32; 15], d: [f64; 3]) -> f64 {
        let b1 = eval_band1(d);
        let b2 = eval_band2(d);
        let b3 = eval_band3(d);
        let mut s = 0.0;
        for i in 0..3 {
            s += ch[i] as f64 * b1[i];
        }
        for i in 0..5 {
            s += ch[3 + i] as f64 * b2[i];
        }
        for i in 0..7 {
            s += ch[8 + i] as f64 * b3[i];
        }
        s
    }

    #[test]
    fn half_turn_about_x_matches_spz_sh_flip() {
        // Rotating 180 degrees about X maps (x, y, z) -> (x, -y, -z), which is
        // the exact RDF <-> RUB flip in splat-formats::model::SH_FLIP.
        const EXPECTED: [f32; 15] = [
            -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0,
        ];
        let q = quat_axis_angle([1.0, 0.0, 0.0], 180.0).unwrap();
        let rot = ShRotation::from_quat(q, 3);
        let mut ch = [1.0f32; 15];
        rot.apply_channel(&mut ch);
        for (i, (&got, &want)) in ch.iter().zip(&EXPECTED).enumerate() {
            assert!(
                (got - want).abs() < 1e-5,
                "coeff {i}: got {got}, want {want}"
            );
        }
    }

    #[test]
    fn rotated_sh_preserves_directional_evaluation() {
        let q = quat_axis_angle([0.3, -0.7, 0.6], 113.0).unwrap();
        let q64 = [q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64];
        let rot = ShRotation::from_quat(q, 3);
        let orig: [f32; 15] = [
            0.2, -0.5, 0.7, 0.1, -0.3, 0.4, -0.2, 0.6, -0.15, 0.25, -0.35, 0.45, -0.05, 0.55, -0.65,
        ];
        let mut rotated = orig;
        rot.apply_channel(&mut rotated);

        for raw in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.4, -0.8, 0.3],
            [-0.6, 0.2, -0.7],
            [0.9, 0.1, -0.4],
        ] {
            let d = norm3(raw);
            let rd = qrot64(q64, d);
            let before = eval_all(&orig, d);
            let after = eval_all(&rotated, rd);
            assert!(
                (before - after).abs() < 1e-4,
                "dir {d:?}: before={before}, after={after}"
            );
        }
    }

    #[test]
    fn rotation_and_inverse_restore_sh_coeffs() {
        let q = quat_axis_angle([0.5, 1.0, -0.4], 67.0).unwrap();
        let qi = quat_axis_angle([0.5, 1.0, -0.4], -67.0).unwrap();
        let r1 = ShRotation::from_quat(q, 3);
        let r2 = ShRotation::from_quat(qi, 3);
        let orig: [f32; 15] = [
            0.3, -0.2, 0.8, -0.4, 0.1, 0.5, -0.6, 0.2, 0.7, -0.1, 0.4, -0.3, 0.2, -0.5, 0.6,
        ];
        let mut ch = orig;
        r1.apply_channel(&mut ch);
        r2.apply_channel(&mut ch);
        for (i, (&got, &want)) in ch.iter().zip(&orig).enumerate() {
            assert!(
                (got - want).abs() < 1e-4,
                "coeff {i}: got {got}, want {want}"
            );
        }
    }

    #[test]
    fn band_matrices_are_orthogonal() {
        let q = quat_axis_angle([0.7, -0.3, 0.5], 83.0).unwrap();
        let rot = ShRotation::from_quat(q, 3);
        let check = |rows: &[&[f32]]| {
            let n = rows.len();
            for i in 0..n {
                for j in 0..n {
                    let dot: f32 = (0..n).map(|k| rows[i][k] * rows[j][k]).sum();
                    let want = if i == j { 1.0 } else { 0.0 };
                    assert!((dot - want).abs() < 1e-4, "({i},{j}): {dot} vs {want}");
                }
            }
        };
        let r1: Vec<&[f32]> = rot.m1.iter().map(|r| r.as_slice()).collect();
        check(&r1);
        let m2 = rot.m2.unwrap();
        let r2: Vec<&[f32]> = m2.iter().map(|r| r.as_slice()).collect();
        check(&r2);
        let m3 = rot.m3.unwrap();
        let r3: Vec<&[f32]> = m3.iter().map(|r| r.as_slice()).collect();
        check(&r3);
    }
}
