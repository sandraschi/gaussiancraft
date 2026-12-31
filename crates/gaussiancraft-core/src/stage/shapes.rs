//! Meshes made by code: boards, frames, rings, the built-in figure, weather.

use std::f32::consts::{PI, TAU};

use splat_view::glam::{Mat4, Quat, Vec3};
use splat_view::{Mesh, Vertex};

use super::model::Weather;

type Colour = [f32; 4];

pub const WHITE: Colour = [1.0; 4];

fn vertex(pos: Vec3, normal: Vec3, uv: [f32; 2], color: Colour) -> Vertex {
    Vertex {
        pos: pos.to_array(),
        normal: normal.to_array(),
        uv,
        color,
    }
}

/// An upright board around the origin, front towards +Z.
pub fn board(width: f32, height: f32) -> Mesh {
    let (w, h) = (width * 0.5, height * 0.5);
    let corner =
        |x: f32, y: f32, u: f32, v: f32| vertex(Vec3::new(x, y, 0.0), Vec3::Z, [u, v], WHITE);
    Mesh {
        vertices: vec![
            corner(-w, -h, 0.0, 1.0),
            corner(w, -h, 1.0, 1.0),
            corner(w, h, 1.0, 0.0),
            corner(-w, h, 0.0, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn add(into: &mut Mesh, part: Mesh) {
    let first = into.vertices.len() as u32;
    into.vertices.extend(part.vertices);
    into.indices.extend(part.indices.iter().map(|i| i + first));
}

pub fn block(min: Vec3, max: Vec3, color: Colour) -> Mesh {
    let mut m = Mesh::default();
    let (mid, half) = ((min + max) * 0.5, (max - min) * 0.5);
    for n in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
        let a = Vec3::new(n.y.abs(), n.z.abs(), n.x.abs());
        let b = n.cross(a);
        let first = m.vertices.len() as u32;
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.vertices
                .push(vertex(mid + (n + a * s + b * t) * half, n, [0.0; 2], color));
        }
        m.indices
            .extend([0, 1, 2, 0, 2, 3].iter().map(|i| i + first));
    }
    m
}

/// A grid of corners `across` by `down`, joined to a surface.
fn sheet(across: u32, down: u32, at: impl Fn(f32, f32) -> Vertex) -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=down {
        for i in 0..=across {
            m.vertices
                .push(at(i as f32 / across as f32, j as f32 / down as f32));
        }
    }
    for j in 0..down {
        for i in 0..across {
            let a = j * (across + 1) + i;
            let b = a + across + 1;
            m.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

pub fn ball(centre: Vec3, radius: Vec3, color: Colour) -> Mesh {
    sheet(16, 10, |u, v| {
        let (a, b) = (u * TAU, v * PI);
        let n = Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
        vertex(
            centre + n * radius,
            (n / radius).normalize_or_zero(),
            [0.0; 2],
            color,
        )
    })
}

/// A round bar with round ends.
pub fn limb(from: Vec3, to: Vec3, radius: f32, color: Colour) -> Mesh {
    let along = (to - from).normalize_or(Vec3::Y);
    let turn = Quat::from_rotation_arc(Vec3::Y, along);
    sheet(12, 10, |u, v| {
        let (a, b) = (u * TAU, v * PI);
        let n = turn * Vec3::new(b.sin() * a.cos(), -b.cos(), b.sin() * a.sin());
        let end = if v < 0.5 { from } else { to };
        vertex(end + n * radius, n, [0.0; 2], color)
    })
}

/// A ring standing on the origin, front towards +Z.
pub fn ring(height: f32, color: Colour) -> Mesh {
    let (r, thick) = (height * 0.47, height * 0.03);
    sheet(48, 10, |u, v| {
        let (a, b) = (u * TAU, v * TAU);
        let out = Vec3::new(a.cos(), a.sin(), 0.0);
        let n = out * b.cos() + Vec3::Z * b.sin();
        let middle = Vec3::Y * height * 0.5;
        vertex(middle + out * r + n * thick, n, [0.0; 2], color)
    })
}

/// The surface inside [`ring`].
pub fn disc(height: f32) -> Mesh {
    let r = height * 0.46;
    let middle = Vec3::Y * height * 0.5;
    sheet(48, 1, |u, v| {
        let out = Vec3::new((u * TAU).cos(), (u * TAU).sin(), 0.0) * v;
        let uv = [0.5 + 0.5 * out.x, 0.5 - 0.5 * out.y];
        vertex(middle + out * r, Vec3::Z, uv, WHITE)
    })
}

/// A pin that marks a note: a stem with a ball on top.
pub fn pin(height: f32) -> Mesh {
    let mut m = limb(
        Vec3::ZERO,
        Vec3::Y * height * 0.7,
        height * 0.04,
        [0.75, 0.75, 0.78, 1.0],
    );
    add(
        &mut m,
        ball(
            Vec3::Y * height * 0.82,
            Vec3::splat(height * 0.18),
            [0.95, 0.65, 0.1, 1.0],
        ),
    );
    m
}

/// A small loudspeaker box.
pub fn speaker(size: f32) -> Mesh {
    let h = size * 0.5;
    let mut m = block(
        Vec3::new(-h * 0.7, -h, -h * 0.6),
        Vec3::new(h * 0.7, h, h * 0.6),
        [0.16, 0.16, 0.18, 1.0],
    );
    for (y, r) in [(-0.3, 0.45), (0.5, 0.25)] {
        add(
            &mut m,
            ball(
                Vec3::new(0.0, h * y, h * 0.6),
                Vec3::new(h * r, h * r, h * 0.12),
                [0.6, 0.62, 0.66, 1.0],
            ),
        );
    }
    m
}

/// The figure used when no model is given: a simple person that breathes and
/// waves now and then. Feet on the origin, face towards +Z.
pub fn person(height: f32, seconds: f32) -> Mesh {
    const SKIN: Colour = [0.93, 0.76, 0.62, 1.0];
    const COAT: Colour = [0.2, 0.42, 0.62, 1.0];
    const LEGS: Colour = [0.2, 0.21, 0.28, 1.0];
    let breath = (seconds * 1.6).sin() * 0.006;
    // Waves for three seconds out of every twelve.
    let wave = ((seconds % 12.0) / 3.0).min(1.0);
    let lift = (wave * PI).sin();
    let shake = (seconds * 9.0).sin() * 0.12 * lift;
    let shoulder = |side: f32| Vec3::new(0.17 * side, 1.38 + breath, 0.0);
    let mut m = Mesh::default();
    for side in [-1.0, 1.0] {
        let hip = Vec3::new(0.085 * side, 0.86, 0.0);
        let foot = Vec3::new(0.095 * side, 0.06, 0.0);
        add(&mut m, limb(hip, foot, 0.07, LEGS));
        add(
            &mut m,
            limb(foot, foot + Vec3::new(0.0, -0.01, 0.11), 0.05, LEGS),
        );
        let (elbow, hand) = if side > 0.0 {
            let down = (Vec3::new(0.05, -0.27, 0.0), Vec3::new(0.0, -0.25, 0.04));
            let up = (
                Vec3::new(0.2, 0.1, 0.03),
                Vec3::new(0.05 + shake, 0.26, 0.05),
            );
            (down.0.lerp(up.0, lift), down.1.lerp(up.1, lift))
        } else {
            (Vec3::new(-0.05, -0.27, 0.0), Vec3::new(0.0, -0.25, 0.04))
        };
        let (a, b) = (shoulder(side), shoulder(side) + elbow);
        add(&mut m, limb(a, b, 0.048, COAT));
        add(&mut m, limb(b, b + hand, 0.042, COAT));
        add(&mut m, ball(b + hand * 1.18, Vec3::splat(0.05), SKIN));
    }
    add(
        &mut m,
        ball(
            Vec3::new(0.0, 1.14 + breath * 0.5, 0.0),
            Vec3::new(0.19, 0.33, 0.12),
            COAT,
        ),
    );
    add(
        &mut m,
        limb(
            Vec3::new(0.0, 1.4 + breath, 0.0),
            Vec3::new(0.0, 1.5 + breath, 0.0),
            0.05,
            SKIN,
        ),
    );
    let head = Vec3::new(0.0, 1.62 + breath, 0.0);
    add(&mut m, ball(head, Vec3::new(0.095, 0.12, 0.105), SKIN));
    add(
        &mut m,
        ball(
            head + Vec3::new(0.0, 0.035, -0.02),
            Vec3::new(0.105, 0.115, 0.105),
            [0.25, 0.16, 0.1, 1.0],
        ),
    );
    for side in [-1.0, 1.0] {
        add(
            &mut m,
            ball(
                head + Vec3::new(0.035 * side, 0.01, 0.098),
                Vec3::splat(0.012),
                [0.1, 0.1, 0.12, 1.0],
            ),
        );
    }
    // The body above is 1.77 m high.
    let k = height / 1.77;
    for v in &mut m.vertices {
        v.pos = v.pos.map(|x| x * k);
    }
    m
}

/// Repeatable number in 0..1 for a particle.
fn chance(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}

/// The weather around the eye at a moment: soft dots in a box that moves with
/// the viewer. The same moment always gives the same picture, so films work.
pub fn weather(
    kind: Weather,
    seconds: f32,
    eye: Vec3,
    right: Vec3,
    ahead: Vec3,
    scale: f32,
) -> Mesh {
    struct Look {
        count: u32,
        size: [f32; 2],
        speed: Vec3,
        sway: f32,
        color: Colour,
    }
    let look = match kind {
        Weather::Snow => Look {
            count: 900,
            size: [0.018, 0.018],
            speed: Vec3::new(0.15, -0.7, 0.05),
            sway: 0.25,
            color: [1.0, 1.0, 1.0, 0.9],
        },
        Weather::Rain => Look {
            count: 1100,
            size: [0.004, 0.16],
            speed: Vec3::new(0.3, -8.0, 0.0),
            sway: 0.0,
            color: [0.75, 0.82, 0.95, 0.45],
        },
        Weather::Embers => Look {
            count: 260,
            size: [0.012, 0.012],
            speed: Vec3::new(0.1, 0.5, 0.1),
            sway: 0.35,
            color: [1.0, 0.5, 0.12, 0.95],
        },
        Weather::Fireflies => Look {
            count: 90,
            size: [0.025, 0.025],
            speed: Vec3::ZERO,
            sway: 0.7,
            color: [0.85, 1.0, 0.35, 1.0],
        },
        Weather::Dust => Look {
            count: 400,
            size: [0.006, 0.006],
            speed: Vec3::new(0.04, 0.01, 0.02),
            sway: 0.15,
            color: [1.0, 0.95, 0.82, 0.5],
        },
    };
    let size = Vec3::new(10.0, 6.0, 10.0);
    let from = eye / scale;
    let up = right.cross(ahead).normalize_or(Vec3::Y);
    let up = if kind == Weather::Rain { Vec3::Y } else { up };
    let mut m = Mesh::default();
    for i in 0..look.count {
        let at = Vec3::new(chance(i, 1), chance(i, 2), chance(i, 3)) * size;
        let phase = chance(i, 4) * TAU;
        let sway = Vec3::new(
            (seconds * 0.9 + phase).sin(),
            (seconds * 0.7 + phase * 2.0).sin() * 0.4,
            (seconds * 0.8 + phase * 3.0).cos(),
        ) * look.sway;
        let moved = at + look.speed * (seconds * (0.7 + 0.6 * chance(i, 5))) + sway - from;
        let p = moved - (moved / size).floor() * size - size * 0.5;
        // Nothing right before the eye.
        if p.length() < 0.5 {
            continue;
        }
        let mut color = look.color;
        if matches!(kind, Weather::Fireflies | Weather::Embers) {
            color[3] *= 0.25 + 0.75 * (seconds * 2.0 + phase).sin().max(0.0);
        }
        let centre = (from + p) * scale;
        let grow = scale * (0.6 + 0.8 * chance(i, 6));
        let (a, b) = (right * look.size[0] * grow, up * look.size[1] * grow);
        let first = m.vertices.len() as u32;
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let uv = [0.5 + 0.5 * s, 0.5 - 0.5 * t];
            m.vertices
                .push(vertex(centre + a * s + b * t, -ahead, uv, color));
        }
        m.indices
            .extend([0, 1, 2, 0, 2, 3].iter().map(|k| k + first));
    }
    m
}

/// Position, turn around the vertical and tilt as one matrix.
pub fn placed(position: Vec3, turn_deg: f32, tilt_deg: f32) -> Mat4 {
    Mat4::from_translation(position)
        * Mat4::from_rotation_y(turn_deg.to_radians())
        * Mat4::from_rotation_x(tilt_deg.to_radians())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn bounds(m: &Mesh) -> (Vec3, Vec3) {
        m.vertices
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v.pos.into()), hi.max(v.pos.into()))
            })
    }

    #[test]
    fn the_built_in_figure_has_the_height_asked_for_and_stands_on_its_place() {
        // At other moments it lifts a hand above its head.
        for seconds in [0.0, 5.0, 7.3] {
            let (lo, hi) = bounds(&person(2.0, seconds));
            assert!(lo.y.abs() < 0.05 && (hi.y - 2.0).abs() < 0.08, "{lo} {hi}");
        }
        assert_ne!(person(1.7, 0.0), person(1.7, 1.5), "it moves");
    }

    #[test]
    fn weather_stays_around_the_eye_wherever_it_goes() {
        for kind in Weather::ALL {
            for eye in [Vec3::ZERO, Vec3::new(500.0, 3.0, -80.0)] {
                let m = weather(kind, 12.5, eye, Vec3::X, Vec3::NEG_Z, 1.0);
                assert!(!m.indices.is_empty());
                let (lo, hi) = bounds(&m);
                assert!((lo - eye).abs().max_element() < 5.3, "{kind:?} {lo}");
                assert!((hi - eye).abs().max_element() < 5.3, "{kind:?} {hi}");
            }
        }
    }
}
