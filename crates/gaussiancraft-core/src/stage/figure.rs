//! Models from .glb files: meshes, pictures, bones and movements, posed on the
//! processor. Everything must be inside the one file.

use std::path::Path;
use std::sync::Arc;

use gltf::animation::util::ReadOutputs;
use gltf::animation::Interpolation;
use splat_view::glam::{Mat4, Quat, Vec3, Vec4};
use splat_view::{Mesh, Picture, Vertex};

use crate::error::{Error, Result};

const MAX_BYTES: u64 = 300 * 1024 * 1024;
const MAX_CORNERS: usize = 3_000_000;
/// Larger pictures are made smaller.
const MAX_SIDE: u32 = 4096;

/// A picture file, at most [`MAX_SIDE`] wide and high.
pub fn load_picture(path: &Path) -> Result<Picture> {
    let bytes = std::fs::read(path)?;
    decode(&bytes).map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
}

fn decode(bytes: &[u8]) -> std::result::Result<Picture, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(32_768);
    limits.max_image_height = Some(32_768);
    reader.limits(limits);
    let mut img = reader.decode().map_err(|e| e.to_string())?;
    if img.width() > MAX_SIDE || img.height() > MAX_SIDE {
        img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    let img = img.to_rgba8();
    Ok(Picture {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}

struct Part {
    node: usize,
    skin: Option<usize>,
    corners: Vec<Vertex>,
    bones: Vec<([u16; 4], [f32; 4])>,
    indices: Vec<u32>,
    picture: Option<usize>,
}

struct Node {
    parent: Option<usize>,
    rest: (Vec3, Quat, Vec3),
}

struct Skin {
    joints: Vec<usize>,
    back: Vec<Mat4>,
}

enum Track {
    Move(Vec<Vec3>),
    Turn(Vec<Quat>),
    Grow(Vec<Vec3>),
}

struct Channel {
    node: usize,
    times: Vec<f32>,
    step: bool,
    track: Track,
}

struct Motion {
    name: String,
    seconds: f32,
    channels: Vec<Channel>,
}

pub struct Model {
    parts: Vec<Part>,
    nodes: Vec<Node>,
    /// Parents before children.
    order: Vec<usize>,
    skins: Vec<Skin>,
    motions: Vec<Motion>,
    pictures: Vec<Option<Arc<Picture>>>,
    /// Lowest middle point and height at rest.
    foot: Vec3,
    height: f32,
}

impl Model {
    pub fn load(path: &Path) -> Result<Model> {
        if std::fs::metadata(path)?.len() > MAX_BYTES {
            return Err(Error::Invalid("the model is larger than 300 MB".into()));
        }
        Model::read(&std::fs::read(path)?)
            .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))
    }

    fn read(bytes: &[u8]) -> std::result::Result<Model, String> {
        let gltf::Gltf { document, blob } =
            gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = blob.ok_or("not a .glb with its data inside")?;
        let data = |b: gltf::Buffer<'_>| match b.source() {
            gltf::buffer::Source::Bin => Some(blob.as_slice()),
            gltf::buffer::Source::Uri(_) => None,
        };
        let mut nodes: Vec<Node> = document
            .nodes()
            .map(|n| {
                let (t, r, s) = n.transform().decomposed();
                Node {
                    parent: None,
                    rest: (t.into(), Quat::from_array(r), s.into()),
                }
            })
            .collect();
        for n in document.nodes() {
            for c in n.children() {
                nodes[c.index()].parent = Some(n.index());
            }
        }
        let order = parents_first(&nodes)?;
        let mut parts = Vec::new();
        let mut corners = 0;
        for n in document.nodes() {
            let Some(mesh) = n.mesh() else { continue };
            for p in mesh.primitives() {
                if p.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let part = read_part(&p, n.index(), n.skin().map(|s| s.index()), data)?;
                corners += part.corners.len();
                if corners > MAX_CORNERS {
                    return Err("the model has more than 3 million corners".into());
                }
                parts.push(part);
            }
        }
        if parts.is_empty() {
            return Err("no triangles in this model".into());
        }
        let skins = document
            .skins()
            .map(|s| {
                let joints: Vec<usize> = s.joints().map(|j| j.index()).collect();
                let mut back: Vec<Mat4> = s
                    .reader(data)
                    .read_inverse_bind_matrices()
                    .map(|m| m.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                    .unwrap_or_default();
                back.resize(joints.len(), Mat4::IDENTITY);
                Skin { joints, back }
            })
            .collect();
        let pictures = document
            .images()
            .map(|i| match i.source() {
                gltf::image::Source::View { view, .. } => blob
                    .get(view.offset()..view.offset().saturating_add(view.length()))
                    .and_then(|b| decode(b).ok())
                    .map(Arc::new),
                gltf::image::Source::Uri { .. } => None,
            })
            .collect();
        let motions = document
            .animations()
            .enumerate()
            .map(|(i, a)| read_motion(i, &a, data))
            .collect();
        let mut model = Model {
            parts,
            nodes,
            order,
            skins,
            motions,
            pictures,
            foot: Vec3::ZERO,
            height: 1.0,
        };
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for mesh in model.posed(None, 0.0, Mat4::IDENTITY) {
            for v in &mesh.vertices {
                let p = Vec3::from_array(v.pos);
                (lo, hi) = (lo.min(p), hi.max(p));
            }
        }
        if !(lo.is_finite() && hi.is_finite()) {
            return Err("the model has no size".into());
        }
        model.foot = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
        model.height = (hi - lo).y.max((hi - lo).max_element() * 0.01).max(1e-6);
        Ok(model)
    }

    pub fn motions(&self) -> Vec<&str> {
        self.motions.iter().map(|m| m.name.as_str()).collect()
    }

    /// Whether it looks different from moment to moment.
    pub fn moves(&self) -> bool {
        !self.motions.is_empty()
    }

    /// The picture of each mesh that [`Model::at`] returns.
    pub fn pictures(&self) -> impl Iterator<Item = Option<Arc<Picture>>> + '_ {
        self.parts
            .iter()
            .map(|p| p.picture.and_then(|i| self.pictures.get(i)?.clone()))
    }

    /// The model `height` high with its feet on the origin, at a moment of a
    /// movement: the named one, else one called idle, else the first.
    pub fn at(&self, motion: Option<&str>, seconds: f32, height: f32) -> Vec<Mesh> {
        let named = |name: &str| {
            let name = name.to_lowercase();
            self.motions
                .iter()
                .find(|m| m.name.to_lowercase().contains(&name))
        };
        let motion = motion
            .and_then(named)
            .or_else(|| named("idle"))
            .or(self.motions.first());
        let fit = Mat4::from_scale(Vec3::splat(height / self.height))
            * Mat4::from_translation(-self.foot);
        self.posed(motion, seconds, fit)
    }

    fn posed(&self, motion: Option<&Motion>, seconds: f32, fit: Mat4) -> Vec<Mesh> {
        let mut own: Vec<(Vec3, Quat, Vec3)> = self.nodes.iter().map(|n| n.rest).collect();
        if let Some(m) = motion {
            let t = if m.seconds > 0.0 {
                seconds.rem_euclid(m.seconds)
            } else {
                0.0
            };
            for c in &m.channels {
                let Some((i, k)) = c.when(t) else { continue };
                let Some(n) = own.get_mut(c.node) else {
                    continue;
                };
                let j = i + 1;
                match &c.track {
                    Track::Move(v) => n.0 = v[i].lerp(*v.get(j).unwrap_or(&v[i]), k),
                    Track::Turn(v) => n.1 = v[i].slerp(*v.get(j).unwrap_or(&v[i]), k),
                    Track::Grow(v) => n.2 = v[i].lerp(*v.get(j).unwrap_or(&v[i]), k),
                }
            }
        }
        let mut world = vec![Mat4::IDENTITY; self.nodes.len()];
        for &i in &self.order {
            let (t, r, s) = own[i];
            let here = Mat4::from_scale_rotation_translation(s, r, t);
            world[i] = self.nodes[i].parent.map_or(here, |p| world[p] * here);
        }
        self.parts
            .iter()
            .map(|part| {
                let skin = part.skin.and_then(|s| self.skins.get(s));
                let bones: Option<Vec<Mat4>> = skin.map(|s| {
                    s.joints
                        .iter()
                        .zip(&s.back)
                        .map(|(j, back)| fit * world[*j] * *back)
                        .collect()
                });
                let still = fit * world[part.node];
                let vertices = part
                    .corners
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let m = match (&bones, part.bones.get(i)) {
                            (Some(b), Some((joints, weights))) => mixed(b, joints, weights),
                            _ => still,
                        };
                        let n = m.transform_vector3(v.normal.into()).normalize_or_zero();
                        Vertex {
                            pos: m.transform_point3(v.pos.into()).to_array(),
                            normal: n.to_array(),
                            ..*v
                        }
                    })
                    .collect();
                Mesh {
                    vertices,
                    indices: part.indices.clone(),
                }
            })
            .collect()
    }

    /// Every triangle where the file puts it, for walking on a collider.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        let mut out = Vec::new();
        for m in self.posed(None, 0.0, Mat4::IDENTITY) {
            for t in m.indices.as_chunks::<3>().0 {
                let corner = |i: u32| m.vertices.get(i as usize).map(|v| Vec3::from_array(v.pos));
                if let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) {
                    if a.is_finite() && b.is_finite() && c.is_finite() {
                        out.push([a, b, c]);
                    }
                }
            }
        }
        out
    }
}

fn mixed(bones: &[Mat4], joints: &[u16; 4], weights: &[f32; 4]) -> Mat4 {
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return Mat4::IDENTITY;
    }
    let mut m = Mat4::from_cols(Vec4::ZERO, Vec4::ZERO, Vec4::ZERO, Vec4::ZERO);
    for (j, w) in joints.iter().zip(weights) {
        if let Some(b) = bones.get(*j as usize) {
            m += *b * (w / total);
        }
    }
    m
}

impl Channel {
    /// The key before `t` and how far it is to the next one (0..1).
    fn when(&self, t: f32) -> Option<(usize, f32)> {
        let n = match &self.track {
            Track::Move(v) | Track::Grow(v) => v.len(),
            Track::Turn(v) => v.len(),
        }
        .min(self.times.len());
        let times = self.times.get(..n)?;
        let i = times.partition_point(|x| *x <= t).saturating_sub(1);
        let from = *times.get(i)?;
        let Some(to) = times.get(i + 1).filter(|_| !self.step) else {
            return Some((i, 0.0));
        };
        Some((i, ((t - from) / (to - from).max(1e-6)).clamp(0.0, 1.0)))
    }
}

fn parents_first(nodes: &[Node]) -> std::result::Result<Vec<usize>, String> {
    let mut order = Vec::with_capacity(nodes.len());
    let mut done = vec![false; nodes.len()];
    for start in 0..nodes.len() {
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(i) = at.filter(|i| !done[*i]) {
            if chain.len() > nodes.len() {
                return Err("the model's parts contain each other".into());
            }
            chain.push(i);
            at = nodes[i].parent;
        }
        for i in chain.into_iter().rev() {
            done[i] = true;
            order.push(i);
        }
    }
    Ok(order)
}

fn read_part<'a, 's, F>(
    p: &'a gltf::Primitive<'a>,
    node: usize,
    skin: Option<usize>,
    data: F,
) -> std::result::Result<Part, String>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let r = p.reader(data);
    let at: Vec<[f32; 3]> = r
        .read_positions()
        .ok_or("a part has no readable positions")?
        .collect();
    let n = at.len();
    let indices: Vec<u32> = r
        .read_indices()
        .map_or_else(|| (0..n as u32).collect(), |i| i.into_u32().collect());
    if indices.iter().any(|i| *i as usize >= n) {
        return Err("a triangle points past the last corner".into());
    }
    let normals: Vec<[f32; 3]> = r
        .read_normals()
        .map(Iterator::collect)
        .filter(|v: &Vec<_>| v.len() == n)
        .unwrap_or_else(|| flat_normals(&at, &indices));
    let look = p.material().pbr_metallic_roughness();
    let base = look.base_color_factor();
    let set = look.base_color_texture().map_or(0, |t| t.tex_coord());
    let uvs: Vec<[f32; 2]> = r
        .read_tex_coords(set)
        .map(|t| t.into_f32().collect())
        .unwrap_or_default();
    let colours: Vec<[f32; 4]> = r
        .read_colors(0)
        .map(|c| c.into_rgba_f32().collect())
        .unwrap_or_default();
    // glTF colours are linear light; the picture is drawn with screen values.
    let screen = |v: f32| v.clamp(0.0, 1.0).powf(1.0 / 2.2);
    let corners = (0..n)
        .map(|i| {
            let c = colours.get(i).copied().unwrap_or([1.0; 4]);
            Vertex {
                pos: at[i],
                normal: normals[i],
                uv: uvs.get(i).copied().unwrap_or_default(),
                color: [
                    screen(c[0] * base[0]),
                    screen(c[1] * base[1]),
                    screen(c[2] * base[2]),
                    c[3] * base[3],
                ],
            }
        })
        .collect();
    let bones = match (r.read_joints(0), r.read_weights(0)) {
        (Some(j), Some(w)) => j.into_u16().zip(w.into_f32()).collect(),
        _ => Vec::new(),
    };
    Ok(Part {
        node,
        skin,
        corners,
        bones,
        indices,
        picture: look
            .base_color_texture()
            .map(|t| t.texture().source().index()),
    })
}

fn flat_normals(at: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut out = vec![Vec3::ZERO; at.len()];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from_array(at[i as usize]));
        let n = (b - a).cross(c - a);
        for i in t {
            out[*i as usize] += n;
        }
    }
    out.iter()
        .map(|n| n.normalize_or(Vec3::Y).to_array())
        .collect()
}

fn read_motion<'a, 's, F>(i: usize, a: &'a gltf::Animation<'a>, data: F) -> Motion
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let channels: Vec<Channel> = a
        .channels()
        .filter_map(|c| {
            let r = c.reader(data.clone());
            let times: Vec<f32> = r.read_inputs()?.collect();
            // A curve stores a slope before and after each value.
            let curve = c.sampler().interpolation() == Interpolation::CubicSpline;
            fn values<T>(all: impl Iterator<Item = T>, curve: bool) -> Vec<T> {
                if curve {
                    all.skip(1).step_by(3).collect()
                } else {
                    all.collect()
                }
            }
            let track = match r.read_outputs()? {
                ReadOutputs::Translations(v) => Track::Move(values(v.map(Vec3::from), curve)),
                ReadOutputs::Scales(v) => Track::Grow(values(v.map(Vec3::from), curve)),
                ReadOutputs::Rotations(v) => Track::Turn(values(
                    v.into_f32().map(|q| Quat::from_array(q).normalize()),
                    curve,
                )),
                ReadOutputs::MorphTargetWeights(_) => return None,
            };
            Some(Channel {
                node: c.target().node().index(),
                times,
                step: c.sampler().interpolation() == Interpolation::Step,
                track,
            })
        })
        .collect();
    Motion {
        name: a
            .name()
            .map_or_else(|| format!("motion {}", i + 1), str::to_string),
        seconds: channels
            .iter()
            .filter_map(|c| c.times.last())
            .fold(0.0, |a, b| a.max(*b)),
        channels,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use serde_json::json;

    /// A .glb of one triangle hung on a bone that moves 2 up within one second.
    pub(crate) fn moving_glb() -> Vec<u8> {
        let floats: Vec<f32> = [
            // corners, weights, times, places of the bone
            vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0, 0.0].repeat(3),
            vec![0.0, 1.0],
            vec![0.0, 0.0, 0.0, 0.0, 2.0, 0.0],
        ]
        .concat();
        let mut bin: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        bin.extend([0u8; 12]); // bones of the corners
        let view = |o: usize, l: usize| json!({"buffer": 0, "byteOffset": o, "byteLength": l});
        let doc = json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0, 1]}],
            "nodes": [{"mesh": 0, "skin": 0}, {"name": "bone"}],
            "skins": [{"joints": [1]}],
            "meshes": [{"primitives": [{"attributes":
                {"POSITION": 0, "WEIGHTS_0": 1, "JOINTS_0": 4}}]}],
            "animations": [{"name": "Lift", "channels":
                [{"sampler": 0, "target": {"node": 1, "path": "translation"}}],
                "samplers": [{"input": 2, "output": 3}]}],
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [view(0, 36), view(36, 48), view(84, 8), view(92, 24), view(116, 12)],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                 "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
                {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC4"},
                {"bufferView": 2, "componentType": 5126, "count": 2, "type": "SCALAR",
                 "min": [0.0], "max": [1.0]},
                {"bufferView": 3, "componentType": 5126, "count": 2, "type": "VEC3"},
                {"bufferView": 4, "componentType": 5121, "count": 3, "type": "VEC4"},
            ],
        });
        glb(&doc, &bin)
    }

    pub(crate) fn glb(doc: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
        let mut text = doc.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut bin = bin.to_vec();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let total = 12 + 8 + text.len() + 8 + bin.len();
        let mut out = b"glTF".to_vec();
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        for (kind, body) in [(0x4E4F_534Au32, &text), (0x004E_4942, &bin)] {
            out.extend((body.len() as u32).to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(body.iter());
        }
        out
    }

    #[test]
    fn a_model_is_scaled_to_the_height_and_its_bones_move_it() {
        let m = Model::read(&moving_glb()).unwrap();
        assert_eq!(m.motions(), ["Lift"]);
        let low = |meshes: &[Mesh]| {
            let ys = meshes[0].vertices.iter().map(|v| v.pos[1]);
            ys.fold(f32::INFINITY, f32::min)
        };
        // One high in the file, asked for 3: the way up is three times as long too.
        assert!(low(&m.at(None, 0.0, 3.0)).abs() < 1e-4);
        assert!((low(&m.at(None, 0.5, 3.0)) - 3.0).abs() < 1e-3);
        assert!(
            (low(&m.at(Some("lift"), 1.5, 3.0)) - 3.0).abs() < 1e-3,
            "again"
        );
    }

    #[test]
    fn broken_models_are_errors() {
        let whole = moving_glb();
        assert!(Model::read(b"glTF").is_err());
        for cut in [20, 200, whole.len() / 2, whole.len() - 8] {
            assert!(Model::read(&whole[..cut]).is_err(), "cut at {cut}");
        }
        // Parts that contain each other must not hang the reader.
        let doc = json!({"asset": {"version": "2.0"},
                         "nodes": [{"children": [1]}, {"children": [0]}]});
        assert!(Model::read(&glb(&doc, &[0; 4])).is_err());
    }
}
