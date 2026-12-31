//! Where a [`View`] stands and what it sees, without a graphics card: used to
//! place things, walk, measure and write labels over the picture.
//!
//! Points go in and come out in the stage frame (Y up, see [`crate::objects`]).

use std::sync::Arc;

use splat_formats::{Coords, Splats};
use wgpu_3dgs_viewer::{self as gs, CameraTrait};

use crate::glam::{Mat4, Vec3};
use crate::objects::flip;
use crate::{frame_scene, View};

/// Centre and size of a scene, in the viewer frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    pub(crate) centre: Vec3,
    pub(crate) radius: f32,
}

/// How close to its eye point a walking view turns, as `distance_scale`.
const WALK_SCALE: f32 = 0.02;
/// How far ahead a view turns after walking.
const ORBIT_SCALE: f32 = 0.4;

impl Framing {
    pub fn of(splats: &Splats) -> Option<Framing> {
        let (centre, radius) = frame_scene(&splats.to_coords(Coords::Rdf))?;
        Some(Framing { centre, radius })
    }

    /// Distance from the centre within which nearly all splats lie.
    pub fn radius(&self) -> f32 {
        self.radius
    }

    fn distance(&self, view: &View) -> f32 {
        let fov = view.fov_deg.clamp(10.0, 150.0).to_radians();
        let scale = if view.distance_scale.is_finite() && view.distance_scale > 0.0 {
            view.distance_scale
        } else {
            1.0
        };
        self.radius / (fov * 0.5).tan() * 1.1 * scale
    }

    pub(crate) fn camera(&self, view: &View) -> gs::Camera {
        let dist = self.distance(view);
        let mut camera = gs::Camera::new(
            (dist * 0.01).max(0.01)..(dist * 20.0 + self.radius * 10.0),
            view.fov_deg.clamp(10.0, 150.0).to_radians(),
        );
        camera.yaw_by(view.yaw_deg.to_radians());
        camera.pitch_by(view.pitch_deg.to_radians());
        let pan = Vec3::from_array(view.pan);
        let pan = if pan.is_finite() {
            pan * self.radius
        } else {
            Vec3::ZERO
        };
        camera.pos = self.centre + pan - camera.get_forward() * dist;
        camera
    }

    pub(crate) fn view_proj(&self, view: &View, size: [u32; 2]) -> Mat4 {
        let camera = self.camera(view);
        let aspect = size[0].max(1) as f32 / size[1].max(1) as f32;
        camera.projection(aspect) * camera.view()
    }

    /// Where the eye is.
    pub fn eye(&self, view: &View) -> Vec3 {
        flip(self.camera(view).pos)
    }

    pub fn forward(&self, view: &View) -> Vec3 {
        flip(self.camera(view).get_forward())
    }

    pub fn right(&self, view: &View) -> Vec3 {
        flip(self.camera(view).get_right())
    }

    /// The same direction seen from `eye`, turning on the spot.
    pub fn look_from(&self, view: &View, eye: Vec3) -> View {
        self.seen_from(view, eye, WALK_SCALE)
    }

    /// The same picture, turning around a place ahead again.
    pub fn orbit_from(&self, view: &View, eye: Vec3) -> View {
        self.seen_from(view, eye, ORBIT_SCALE)
    }

    fn seen_from(&self, view: &View, eye: Vec3, distance_scale: f32) -> View {
        let mut v = View {
            distance_scale,
            pan: [0.0; 3],
            ..*view
        };
        let target = flip(eye) + self.camera(&v).get_forward() * self.distance(&v);
        v.pan = ((target - self.centre) / self.radius).to_array();
        v
    }

    /// Place in the picture (0..1 from the top left) and distance ahead;
    /// `None` for a point behind the eye.
    pub fn project(&self, view: &View, size: [u32; 2], point: Vec3) -> Option<([f32; 2], f32)> {
        let clip = self.view_proj(view, size) * flip(point).extend(1.0);
        (clip.w > 1e-4).then(|| {
            let (x, y) = (clip.x / clip.w, clip.y / clip.w);
            ([x * 0.5 + 0.5, 0.5 - y * 0.5], clip.w)
        })
    }

    /// Eye and direction through a place in the picture (0..1 from the top left).
    pub fn ray(&self, view: &View, size: [u32; 2], at: [f32; 2]) -> (Vec3, Vec3) {
        let ndc = Vec3::new(at[0] * 2.0 - 1.0, 1.0 - at[1] * 2.0, 0.5);
        let back = self.view_proj(view, size).inverse();
        let eye = self.camera(view).pos;
        let dir = (back.project_point3(ndc) - eye).normalize_or_zero();
        (flip(eye), flip(dir))
    }
}

/// The places of the clearly visible splats, to find what was clicked.
#[derive(Clone, Default)]
pub struct Points(Arc<Vec<Vec3>>);

impl Points {
    pub fn of(splats: &Splats) -> Points {
        let s = splats.to_coords(Coords::Rdf);
        let seen = s
            .positions
            .iter()
            .zip(&s.opacities)
            // Opacity is stored before the sigmoid: 0 is half covered.
            .filter(|(p, o)| **o > 0.0 && p.iter().all(|v| v.is_finite()))
            .map(|(p, _)| Vec3::new(p[0], -p[1], -p[2]));
        Points(Arc::new(seen.collect()))
    }

    /// The surface a ray meets: the nearest splats close to the ray, skipping
    /// the first few so a single stray splat in the air does not count.
    pub fn hit(&self, eye: Vec3, dir: Vec3) -> Option<Vec3> {
        const NEAR_RAY: f32 = 0.008;
        const STRAYS: usize = 3;
        let mut depths: Vec<f32> = self
            .0
            .iter()
            .filter_map(|p| {
                let to = *p - eye;
                let ahead = to.dot(dir);
                let off = (to - dir * ahead).length();
                (ahead > 0.02 && off < ahead * NEAR_RAY).then_some(ahead)
            })
            .collect();
        depths.sort_unstable_by(f32::total_cmp);
        let depth = depths.get(STRAYS).or(depths.last())?;
        Some(eye + dir * *depth)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use splat_formats::synth::synthetic;

    const SIZE: [u32; 2] = [640, 360];

    fn frame() -> Framing {
        Framing::of(&synthetic(500, 0, 1)).unwrap()
    }

    fn view() -> View {
        View {
            yaw_deg: 40.0,
            pitch_deg: -15.0,
            pan: [0.3, 0.1, -0.2],
            ..View::default()
        }
    }

    #[test]
    fn a_ray_through_a_projected_point_meets_the_point() {
        let (f, v) = (frame(), view());
        let p = f.eye(&v) + f.forward(&v) * 3.0 + f.right(&v) * 0.7 + Vec3::Y * 0.4;
        let (at, _) = f.project(&v, SIZE, p).unwrap();
        assert!(
            at[0] > 0.5 && at[1] < 0.5,
            "right of and above the middle: {at:?}"
        );
        let (eye, dir) = f.ray(&v, SIZE, at);
        let off = (p - eye).cross(dir).length();
        assert!(off < 0.01, "misses by {off}");
        assert!(f.project(&v, SIZE, f.eye(&v) - f.forward(&v)).is_none());
    }

    #[test]
    fn standing_somewhere_keeps_the_place_while_turning() {
        let f = frame();
        let eye = Vec3::new(1.0, 1.6, -2.0);
        for yaw_deg in [0.0, 95.0, 260.0] {
            let v = f.look_from(&View { yaw_deg, ..view() }, eye);
            assert!((f.eye(&v) - eye).length() < 1e-3, "{:?}", f.eye(&v));
            assert_eq!(v.yaw_deg, yaw_deg);
        }
    }

    #[test]
    fn a_click_finds_the_surface_and_not_a_stray_splat_before_it() {
        let mut s = synthetic(200, 0, 1);
        s.opacities.fill(3.0);
        // A wall 5 m ahead of the origin and one stray splat 1 m ahead (RDF: front is +z).
        for (i, p) in s.positions.iter_mut().enumerate() {
            let k = i as f32 / 200.0 - 0.5;
            *p = [k * 0.05, 0.0, 5.0];
        }
        s.positions[0] = [0.0, 0.0, 1.0];
        let hit = Points::of(&s).hit(Vec3::ZERO, Vec3::NEG_Z).unwrap();
        assert!((hit - Vec3::new(0.0, 0.0, -5.0)).length() < 0.05, "{hit}");
        assert!(Points::of(&s).hit(Vec3::ZERO, Vec3::Y).is_none());
    }
}
