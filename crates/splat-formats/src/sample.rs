//! The sample scene: a lighthouse on a small island, made by this code.
//!
//! Our own work, no photo, scan or model behind it. The same numbers come out
//! every time. Built with y up and turned to the PLY frame (RDF) at the end.

use crate::model::{Coords, Splats};
use crate::synth::Rng;

type V3 = [f32; 3];

const SAND: V3 = [0.86, 0.76, 0.55];
const GRASS: V3 = [0.33, 0.55, 0.24];
const ROCK: V3 = [0.48, 0.45, 0.42];
const WHITE: V3 = [0.95, 0.94, 0.90];
const RED: V3 = [0.80, 0.17, 0.14];
const DARK: V3 = [0.17, 0.18, 0.21];
const GLOW: V3 = [1.0, 0.86, 0.45];

/// Where the lighthouse stands.
const TOWER: [f32; 2] = [-0.55, -0.25];
const TOWER_HEIGHT: f32 = 2.4;

fn mix(a: V3, b: V3, t: f32) -> V3 {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn unit(v: V3) -> V3 {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.map(|x| x / n)
}

/// Height of the island above the sea; negative outside it.
fn ground(x: f32, z: f32) -> f32 {
    let angle = z.atan2(x);
    let shore = 2.35 + 0.22 * (3.0 * angle + 0.6).sin() + 0.12 * (5.0 * angle).cos();
    let t = 1.0 - (x * x + z * z).sqrt() / shore;
    if t <= 0.0 {
        return t;
    }
    let dome = 1.0 - (1.0 - t).powi(3);
    0.85 * dome * t.sqrt() + 0.03 * (7.0 * x).sin() * (6.0 * z).cos() * t
}

struct Scene {
    splats: Splats,
    rng: Rng,
}

impl Scene {
    /// A flat, round splat at `p` facing `normal`, shaded by one fixed sun.
    fn put(&mut self, p: V3, normal: V3, size: f32, color: V3, alpha: f32) {
        let n = unit(normal);
        let sun = unit([0.5, 0.75, 0.55]);
        let facing = n.iter().zip(sun).map(|(a, b)| a * b).sum::<f32>();
        let grain = self.rng.range(0.94, 1.06);
        let light = (0.58 + 0.46 * facing.max(0.0)) * grain;
        self.raw(
            p,
            n,
            [size, size, size * 0.12],
            color.map(|c| c * light),
            alpha,
        );
    }

    fn raw(&mut self, p: V3, n: V3, scale: V3, color: V3, alpha: f32) {
        let s = &mut self.splats;
        s.positions.push([p[0], -p[1], -p[2]]);
        s.scales.push(scale.map(f32::ln));
        // The rotation that turns the thin axis (z) to the normal.
        let n = [n[0], -n[1], -n[2]];
        let q = if n[2] < -0.9999 {
            [0.0, 1.0, 0.0, 0.0]
        } else {
            let w = 1.0 + n[2];
            let len = (w * w + n[0] * n[0] + n[1] * n[1]).sqrt();
            [w / len, -n[1] / len, n[0] / len, 0.0]
        };
        s.rotations.push(q);
        s.opacities.push((alpha / (1.0 - alpha)).ln());
        s.sh_dc
            .push(color.map(|c| (c.clamp(0.0, 1.0) - 0.5) / 0.282_094_8));
    }

    /// The side of a cone or cylinder standing at `base`.
    fn cone(
        &mut self,
        base: V3,
        radii: [f32; 2],
        height: f32,
        n: usize,
        size: f32,
        color: impl Fn(f32) -> V3,
    ) {
        let slope = (radii[0] - radii[1]) / height;
        for _ in 0..n {
            // More splats where the cone is wide, so it is covered evenly.
            let mut t = self.rng.range(0.0, 1.0);
            let widest = radii[0].max(radii[1]);
            while self.rng.range(0.0, widest) > radii[0] + (radii[1] - radii[0]) * t {
                t = self.rng.range(0.0, 1.0);
            }
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = radii[0] + (radii[1] - radii[0]) * t;
            let p = [
                base[0] + r * a.cos(),
                base[1] + t * height,
                base[2] + r * a.sin(),
            ];
            self.put(p, [a.cos(), slope, a.sin()], size, color(t), 0.97);
        }
    }

    fn disc(&mut self, centre: V3, radius: f32, n: usize, size: f32, color: V3) {
        for _ in 0..n {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = radius * self.rng.range(0.0, 1.0).sqrt();
            let p = [centre[0] + r * a.cos(), centre[1], centre[2] + r * a.sin()];
            self.put(p, [0.0, 1.0, 0.0], size, color, 0.97);
        }
    }

    /// A flat four-cornered face `o + s*u + t*v`.
    fn face(&mut self, o: V3, u: V3, v: V3, n: usize, size: f32, color: impl Fn(f32, f32) -> V3) {
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for _ in 0..n {
            let (s, t) = (self.rng.range(0.0, 1.0), self.rng.range(0.0, 1.0));
            let p = [0, 1, 2].map(|k| o[k] + s * u[k] + t * v[k]);
            self.put(p, normal, size, color(s, t), 0.97);
        }
    }

    fn sea(&mut self) {
        for _ in 0..14_000 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = 4.0 * self.rng.range(0.0, 1.0).sqrt();
            let (x, z) = (r * a.cos(), r * a.sin());
            let depth = -ground(x, z);
            if depth < -0.03 {
                continue;
            }
            let wave = (2.3 * x + 1.1 * z).sin() + 0.6 * (3.7 * z - 1.9 * x).sin();
            let mut color = mix([0.24, 0.66, 0.66], [0.05, 0.25, 0.46], depth * 1.5);
            color = mix(color, [0.62, 0.82, 0.88], (wave - 0.9) * 0.7);
            if depth < 0.05 {
                color = mix(WHITE, color, self.rng.range(0.1, 0.8));
            }
            let normal = [0.12 * (2.3 * x + 1.1 * z).cos(), 1.0, 0.0];
            // The sea thins out towards its rim instead of ending in an edge.
            let alpha = 0.95 * (1.0 - ((r - 3.0) / 1.0).clamp(0.0, 0.97));
            self.put([x, 0.02 * wave, z], normal, 0.06, color, alpha);
        }
    }

    fn island(&mut self) {
        for _ in 0..22_000 {
            let (x, z) = (self.rng.range(-2.8, 2.8), self.rng.range(-2.8, 2.8));
            let h = ground(x, z);
            if h < 0.0 {
                continue;
            }
            let e = 0.02;
            let slope = [
                (ground(x - e, z) - ground(x + e, z)) / (2.0 * e),
                1.0,
                (ground(x, z - e) - ground(x, z + e)) / (2.0 * e),
            ];
            let patch = 0.5 + 0.5 * (4.1 * x + 1.3).sin() * (3.3 * z).cos();
            let green = mix(GRASS, [0.47, 0.62, 0.27], patch);
            let mut color = mix(SAND, green, (h - 0.24) * 9.0);
            if self.rng.range(0.0, 1.0) < 0.05 {
                color = mix(color, ROCK, 0.7);
            }
            self.put([x, h, z], slope, 0.038, color, 0.97);
        }
    }

    fn lighthouse(&mut self) {
        let [x, z] = TOWER;
        let foot = ground(x, z) - 0.05;
        self.cone([x, foot, z], [0.50, 0.46], 0.16, 1_500, 0.02, |_| ROCK);
        self.disc([x, foot + 0.16, z], 0.46, 700, 0.02, ROCK);
        let stripes = |t: f32| {
            if ((t * 5.0) as u32).is_multiple_of(2) {
                RED
            } else {
                WHITE
            }
        };
        self.cone(
            [x, foot + 0.16, z],
            [0.38, 0.25],
            TOWER_HEIGHT,
            9_000,
            0.017,
            stripes,
        );
        let top = foot + 0.16 + TOWER_HEIGHT;
        self.disc([x, top, z], 0.38, 900, 0.018, DARK);
        self.cone([x, top, z], [0.38, 0.38], 0.05, 500, 0.014, |_| DARK);
        self.cone([x, top + 0.17, z], [0.37, 0.37], 0.012, 350, 0.008, |_| {
            WHITE
        });
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            let post = [x + 0.37 * a.cos(), top + 0.04, z + 0.37 * a.sin()];
            self.cone(post, [0.006, 0.006], 0.14, 14, 0.008, |_| WHITE);
        }
        for _ in 0..900 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let y = self.rng.range(0.03, 0.36);
            let p = [x + 0.19 * a.cos(), top + y, z + 0.19 * a.sin()];
            let bar = (a * 8.0 / std::f32::consts::TAU).fract() < 0.12;
            let color = if bar { DARK } else { GLOW };
            self.raw(p, [a.cos(), 0.0, a.sin()], [0.02, 0.02, 0.003], color, 0.95);
        }
        self.cone([x, top + 0.36, z], [0.29, 0.02], 0.27, 1_500, 0.015, |_| {
            RED
        });
        for size in [0.10, 0.17, 0.26] {
            let lamp = [x, top + 0.2, z];
            self.raw(lamp, [0.0, 0.0, 1.0], [size; 3], GLOW, 0.13);
        }
        let door = [x + 0.02, foot + 0.18, z + 0.385];
        let up = [0.0, 0.32, -0.018];
        self.face(
            [door[0] - 0.08, door[1], door[2]],
            [0.16, 0.0, 0.0],
            up,
            350,
            0.011,
            |_, _| DARK,
        );
    }

    fn house(&mut self) {
        let (x, z) = (0.35, 0.05);
        let (w, d, h) = (0.66, 0.46, 0.34);
        let y = ground(x + w / 2.0, z + d / 2.0) - 0.06;
        let front = |s: f32, t: f32| {
            let pane = |a: f32| (a..a + 0.18).contains(&s) && (0.40..0.76).contains(&t);
            if (0.42..0.58).contains(&s) && t < 0.68 {
                [0.24, 0.36, 0.52]
            } else if pane(0.12) || pane(0.70) {
                [1.0, 0.82, 0.42]
            } else {
                WHITE
            }
        };
        let plain = |_: f32, _: f32| WHITE;
        let (side, up) = ([0.0, 0.0, -d], [0.0, h, 0.0]);
        self.face([x, y, z + d], [w, 0.0, 0.0], up, 1_500, 0.013, front);
        self.face([x + w, y, z], [-w, 0.0, 0.0], up, 900, 0.016, plain);
        self.face([x + w, y, z + d], side, up, 700, 0.015, plain);
        self.face([x, y, z], [0.0, 0.0, d], up, 700, 0.015, plain);
        // The roof runs along the house; both gables are triangles.
        let ridge = h + 0.24;
        let tile =
            |_: f32, t: f32| mix(RED, DARK, if (t * 9.0).fract() < 0.2 { 0.6 } else { 0.25 });
        let (over, eave) = (0.05, h - 0.03);
        self.face(
            [x - over, y + eave, z + d + 0.05],
            [w + 2.0 * over, 0.0, 0.0],
            [0.0, ridge - eave, -d / 2.0 - 0.05],
            1_700,
            0.015,
            tile,
        );
        self.face(
            [x + w + over, y + eave, z - 0.05],
            [-w - 2.0 * over, 0.0, 0.0],
            [0.0, ridge - eave, d / 2.0 + 0.05],
            1_700,
            0.015,
            tile,
        );
        for (gx, nx) in [(x, -1.0), (x + w, 1.0)] {
            for _ in 0..450 {
                let t = self.rng.range(0.0, 1.0);
                let half = d / 2.0 * (1.0 - t);
                let off = self.rng.range(-1.0, 1.0) * half;
                let p = [gx, y + h + t * (ridge - h), z + d / 2.0 + off];
                self.put(p, [nx, 0.0, 0.0], 0.013, WHITE, 0.97);
            }
        }
        self.cone(
            [x + 0.5, y + h + 0.05, z + 0.13],
            [0.045, 0.045],
            0.26,
            320,
            0.012,
            |_| ROCK,
        );
    }

    fn tree(&mut self, x: f32, z: f32, tall: f32) {
        let y = ground(x, z) - 0.02;
        self.cone([x, y, z], [0.035, 0.03], tall * 0.25, 140, 0.013, |_| {
            [0.36, 0.25, 0.17]
        });
        for (i, wide) in [0.24f32, 0.19, 0.13].into_iter().enumerate() {
            let level = y + tall * (0.18 + 0.24 * i as f32);
            self.cone(
                [x, level, z],
                [wide * tall * 1.2, 0.01],
                tall * 0.36,
                750,
                0.021,
                |t| mix([0.08, 0.26, 0.17], [0.22, 0.46, 0.25], t),
            );
        }
    }

    fn boat(&mut self) {
        let (x, z) = (2.75, 1.55);
        for _ in 0..1_300 {
            let s = self.rng.range(-1.0, 1.0);
            let a = self.rng.range(0.0, std::f32::consts::PI);
            let half = 0.15 * (1.0 - s * s).sqrt();
            let p = [
                x + 0.42 * s,
                0.13 + 0.05 * s * s - 0.13 * a.sin(),
                z + half * a.cos(),
            ];
            let color = if a.sin() < 0.45 {
                WHITE
            } else {
                [0.16, 0.33, 0.55]
            };
            self.put(p, [0.3 * s, 0.1, a.cos()], 0.016, color, 0.97);
        }
        self.cone([x, 0.05, z], [0.012, 0.01], 0.95, 200, 0.010, |_| {
            [0.45, 0.31, 0.20]
        });
        for (wide, tall, side) in [(0.42f32, 0.80f32, -1.0f32), (0.27, 0.62, 1.0)] {
            for _ in 0..800 {
                let t = 1.0 - self.rng.range(0.0, 1.0).sqrt();
                let s = self.rng.range(0.05, 1.0) * (1.0 - t);
                let bulge = 0.06 * (s * std::f32::consts::PI).sin();
                let p = [x + side * wide * s, 0.2 + tall * t, z + bulge];
                let color = if side > 0.0 {
                    mix(RED, WHITE, 0.15)
                } else {
                    WHITE
                };
                self.put(p, [0.1 * side, 0.1, 1.0], 0.016, color, 0.97);
            }
        }
    }
}

/// The lighthouse scene, always the same.
pub fn lighthouse() -> Splats {
    let mut splats = Splats::empty(0);
    splats.coords = Coords::Rdf;
    let mut scene = Scene {
        splats,
        rng: Rng(0x5eed_1161_7405),
    };
    scene.sea();
    scene.island();
    scene.lighthouse();
    scene.house();
    for (x, z, tall) in [
        (-1.35, 0.55, 0.62),
        (-1.05, 0.95, 0.50),
        (1.35, -0.45, 0.66),
        (0.95, -0.95, 0.74),
        (0.45, -1.25, 0.58),
        (-1.35, -0.75, 0.55),
    ] {
        scene.tree(x, z, tall);
    }
    scene.boat();
    scene.splats
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_sample_is_small_sound_and_always_the_same() {
        let s = lighthouse();
        s.validate().unwrap();
        assert!(s.first_non_finite().is_none());
        let bytes = crate::spz::write(&s).unwrap();
        assert!(bytes.len() < 2_000_000, "{} bytes", bytes.len());
        assert_eq!(
            crate::ply::write(&s).unwrap(),
            crate::ply::write(&lighthouse()).unwrap()
        );
        let highest = s.positions.iter().map(|p| -p[1]).fold(0.0, f32::max);
        assert!(highest > TOWER_HEIGHT, "the tower stands upright");
    }
}
