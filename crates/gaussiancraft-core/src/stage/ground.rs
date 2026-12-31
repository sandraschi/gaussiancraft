//! Walking on a collider: a floor under the feet, walls that stop, steps that
//! can be climbed. Without a collider the floor is flat.

use std::collections::HashMap;
use std::path::Path;

use splat_view::glam::Vec3;

use super::figure::Model;
use crate::error::Result;

/// Triangles, listed by the square of ground they lie over.
pub struct Ground {
    triangles: Vec<[Vec3; 3]>,
    squares: HashMap<(i32, i32), Vec<u32>>,
    side: f32,
}

/// A step that can be climbed, as part of the eye height.
const STEP: f32 = 0.3;
/// Distance kept from walls, as part of the eye height.
const ELBOW: f32 = 0.18;
/// Longest way done at once, so a slow frame does not jump through a wall.
const STRIDE: f32 = 0.15;

impl Ground {
    pub fn load(glb: &Path) -> Result<Ground> {
        Ok(Ground::new(Model::load(glb)?.triangles()))
    }

    pub fn new(triangles: Vec<[Vec3; 3]>) -> Ground {
        let (lo, hi) = triangles
            .iter()
            .flatten()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), p| {
                (l.min(*p), h.max(*p))
            });
        let width = (hi - lo).x.max((hi - lo).z);
        let per_side = (triangles.len() as f32).sqrt().clamp(1.0, 512.0);
        let mut g = Ground {
            side: if width.is_finite() {
                (width / per_side).max(1e-4)
            } else {
                1.0
            },
            triangles,
            squares: HashMap::new(),
        };
        for (i, t) in g.triangles.iter().enumerate() {
            let lo = t[0].min(t[1]).min(t[2]);
            let hi = t[0].max(t[1]).max(t[2]);
            let ((x0, z0), (x1, z1)) = (g.square(lo), g.square(hi));
            for x in x0..=x1 {
                for z in z0..=z1 {
                    g.squares.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        g
    }

    fn square(&self, p: Vec3) -> (i32, i32) {
        (
            (p.x / self.side).floor() as i32,
            (p.z / self.side).floor() as i32,
        )
    }

    /// The highest surface under `from`.
    pub fn below(&self, from: Vec3) -> Option<f32> {
        self.squares
            .get(&self.square(from))?
            .iter()
            .filter_map(|i| meets(&self.triangles[*i as usize], from, Vec3::NEG_Y))
            .min_by(f32::total_cmp)
            .map(|d| from.y - d)
    }

    /// Distance to the first wall along a level way.
    fn wall(&self, from: Vec3, dir: Vec3, reach: f32) -> Option<f32> {
        let to = from + dir * reach;
        let ((x0, z0), (x1, z1)) = (self.square(from.min(to)), self.square(from.max(to)));
        let mut best: Option<f32> = None;
        for x in x0..=x1 {
            for z in z0..=z1 {
                for i in self.squares.get(&(x, z)).into_iter().flatten() {
                    let t = &self.triangles[*i as usize];
                    // Slopes are walked up, not bumped into.
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    if n.y.abs() > 0.6 {
                        continue;
                    }
                    if let Some(d) = meets(t, from, dir).filter(|d| *d <= reach) {
                        best = Some(best.map_or(d, |b| b.min(d)));
                    }
                }
            }
        }
        best
    }

    /// Where the eye is after wanting to go `way`, `tall` above the floor.
    /// Along a wall it slides; where there is no floor it stays in the air.
    pub fn walk(&self, eye: Vec3, way: Vec3, tall: f32) -> Vec3 {
        let mut at = eye;
        let level = Vec3::new(way.x, 0.0, way.z);
        let parts = (level.length() / (tall * STRIDE)).ceil().clamp(1.0, 200.0);
        for _ in 0..parts as u32 {
            let mut step = level / parts;
            for _ in 0..2 {
                let Some(stop) = self.blocked(at, step, tall) else {
                    break;
                };
                step -= stop * step.dot(stop);
            }
            if self.blocked(at, step, tall).is_none() {
                at += step;
            }
            at.y = self.stand(at, tall).unwrap_or(at.y);
        }
        at
    }

    /// Eye height above the floor here, if the floor is within a step.
    pub fn stand(&self, eye: Vec3, tall: f32) -> Option<f32> {
        let reach = Vec3::new(eye.x, eye.y - tall * (1.0 - STEP), eye.z);
        self.below(reach).map(|floor| floor + tall)
    }

    /// The normal of a wall in the way at knee, hip or chest height.
    fn blocked(&self, eye: Vec3, step: Vec3, tall: f32) -> Option<Vec3> {
        let dir = step.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        let reach = step.length() + tall * ELBOW;
        [0.65, 0.45, 0.15].into_iter().find_map(|down| {
            let from = eye - Vec3::Y * tall * down;
            let d = self.wall(from, dir, reach)?;
            self.normal_at(from + dir * d, dir)
        })
    }

    fn normal_at(&self, p: Vec3, dir: Vec3) -> Option<Vec3> {
        let back = p - dir * 0.01;
        self.squares
            .get(&self.square(p))?
            .iter()
            .filter_map(|i| {
                let t = &self.triangles[*i as usize];
                let d = meets(t, back, dir).filter(|d| *d < 0.02 + self.side * 0.01)?;
                let n = (t[1] - t[0]).cross(t[2] - t[0]);
                Some((d, Vec3::new(n.x, 0.0, n.z).normalize_or_zero()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, n)| n)
    }
}

/// Distance along the ray to the triangle, from either side.
fn meets(t: &[Vec3; 3], from: Vec3, dir: Vec3) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = from - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = dir.dot(q) / det;
    let d = e2.dot(q) / det;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.0 + 1e-5 && d >= 0.0).then_some(d)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn flat(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [[Vec3; 3]; 2] {
        [[a, b, c], [a, c, d]]
    }

    /// A 10 m room with a wall across x = 2 and, behind z = 2, a 0.3 m step.
    fn room() -> Ground {
        let v = Vec3::new;
        let mut t = Vec::new();
        t.extend(flat(
            v(-5., 0., -5.),
            v(5., 0., -5.),
            v(5., 0., 5.),
            v(-5., 0., 5.),
        ));
        t.extend(flat(
            v(2., 0., -5.),
            v(2., 3., -5.),
            v(2., 3., 5.),
            v(2., 0., 5.),
        ));
        t.extend(flat(
            v(-5., 0.3, 2.),
            v(1.9, 0.3, 2.),
            v(1.9, 0.3, 5.),
            v(-5., 0.3, 5.),
        ));
        t.extend(flat(
            v(-5., 0., 2.),
            v(1.9, 0., 2.),
            v(1.9, 0.3, 2.),
            v(-5., 0.3, 2.),
        ));
        Ground::new(t)
    }

    #[test]
    fn a_wall_stops_and_one_slides_along_it() {
        let g = room();
        let eye = Vec3::new(0.0, 1.6, 0.0);
        // One big stride straight at the wall does not pass it.
        let at = g.walk(eye, Vec3::X * 50.0, 1.6);
        assert!(at.x > 1.2 && at.x < 2.0, "{at}");
        let at = g.walk(at, Vec3::new(1.0, 0.0, -1.0), 1.6);
        assert!(at.x < 2.0 && at.z < -0.6, "slides: {at}");
    }

    #[test]
    fn feet_follow_the_floor() {
        let g = room();
        let up = g.walk(Vec3::new(-2.0, 1.6, 0.0), Vec3::Z * 3.0, 1.6);
        assert!((up.y - 1.9).abs() < 1e-3 && up.z > 2.5, "climbs: {up}");
        let down = g.walk(up, Vec3::Z * -3.0, 1.6);
        assert!((down.y - 1.6).abs() < 1e-3, "and down again: {down}");
        // Past the edge there is no floor: it keeps its height.
        let out = g.walk(Vec3::new(-4.5, 1.6, 0.0), Vec3::X * -3.0, 1.6);
        assert!(out.x < -6.0 && out.y == 1.6, "{out}");
    }
}
