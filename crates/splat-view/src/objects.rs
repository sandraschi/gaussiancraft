//! Solid objects drawn among the splats: meshes with a picture on them, a sky
//! behind everything and a colour of light over everything.
//!
//! Objects are drawn first and leave their depth; the splats are then tested
//! against it, so splats in front cover an object and those behind it vanish.
//!
//! Places are in the stage frame: metres of the file, Y up, looking along -Z at
//! yaw 0. That is glTF's frame, so a collider GLB fits without turning.

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::util::DeviceExt;

use crate::glam::{Mat4, Vec3};

/// Depth format of every render pass a scene is drawn into.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Stage frame to viewer frame and back (half a turn around the vertical).
pub fn flip(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, -p.z)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Tightly packed RGBA8.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    fn is_whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.rgba.len() as u64 == u64::from(self.width) * u64::from(self.height) * 4
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Shaded by a light above and one at the eye.
    Lit,
    /// The picture as it is.
    Plain,
    /// The moving surface of a portal.
    Swirl,
    /// A soft dot, blended over the splats.
    Glow,
}

/// One object. `key` stays the same from frame to frame; a mesh or picture is
/// uploaded again only when its `Arc` is another one.
#[derive(Clone, Debug)]
pub struct Item {
    pub key: u64,
    pub mesh: Arc<Mesh>,
    pub picture: Option<Arc<Picture>>,
    pub place: Mat4,
    pub tint: [f32; 4],
    pub style: Style,
}

#[derive(Clone, Debug)]
pub enum Sky {
    Gradient {
        top: [f32; 3],
        bottom: [f32; 3],
    },
    /// A picture of the whole surroundings, twice as wide as high.
    Panorama {
        picture: Arc<Picture>,
        turn_deg: f32,
    },
}

/// Everything drawn besides the splats.
#[derive(Clone, Debug)]
pub struct Extras {
    pub items: Vec<Item>,
    pub sky: Option<Sky>,
    /// Multiplies every colour of the picture; white changes nothing.
    pub light: [f32; 3],
    /// Drives moving surfaces.
    pub seconds: f32,
}

impl Default for Extras {
    fn default() -> Self {
        Extras {
            items: Vec::new(),
            sky: None,
            light: [1.0; 3],
            seconds: 0.0,
        }
    }
}

fn bytes(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(f32::to_ne_bytes).collect()
}

fn vertex_bytes(mesh: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(mesh.vertices.len() * 48);
    for v in &mesh.vertices {
        for x in v.pos.iter().chain(&v.normal).chain(&v.uv).chain(&v.color) {
            out.extend_from_slice(&x.to_ne_bytes());
        }
    }
    out
}

struct Uploaded {
    mesh: Arc<Mesh>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    picture: Option<Arc<Picture>>,
    texture: Option<wgpu::Texture>,
    bound: wgpu::BindGroup,
    instance: wgpu::Buffer,
    glows: bool,
    seen: bool,
}

/// The objects of one scene on the graphics card.
pub(crate) struct Layer {
    globals: wgpu::Buffer,
    globals_bound: wgpu::BindGroup,
    picture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::BindGroup,
    solid: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    uploaded: HashMap<u64, Uploaded>,
    order: Vec<u64>,
    panorama: Option<(Arc<Picture>, wgpu::BindGroup)>,
    has_sky: bool,
    has_light: bool,
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, picture: &Picture) -> Option<wgpu::Texture> {
    let limit = device.limits().max_texture_dimension_2d;
    if !picture.is_whole() || picture.width > limit || picture.height > limit {
        return None;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("object picture"),
        size: extent(picture),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    fill(queue, &texture, picture);
    Some(texture)
}

fn extent(p: &Picture) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: p.width,
        height: p.height,
        depth_or_array_layers: 1,
    }
}

fn fill(queue: &wgpu::Queue, texture: &wgpu::Texture, picture: &Picture) {
    queue.write_texture(
        texture.as_image_copy(),
        &picture.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(picture.width * 4),
            rows_per_image: Some(picture.height),
        },
        extent(picture),
    );
}

impl Layer {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Layer {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("objects"),
            source: wgpu::ShaderSource::Wgsl(include_str!("objects.wgsl").into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("object globals"),
            size: (16 + 16 + 5 * 4) * 4,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("object globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("object picture"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blank = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("white"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[255; 4],
        );
        let white = bind(device, &picture_layout, &sampler, &blank);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("objects"),
            bind_group_layouts: &[Some(&globals_layout), Some(&picture_layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str,
                        entry: (&str, &str),
                        blend: Option<wgpu::BlendState>,
                        depth: (bool, wgpu::CompareFunction)| {
            const CORNER: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
            const PLACE: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
            let buffers = [
                Some(wgpu::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &CORNER,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 96,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &PLACE,
                }),
            ];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entry.0),
                    buffers: if entry.0 == "object_vertex" {
                        &buffers
                    } else {
                        &[]
                    },
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry.1),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(depth_state(depth.0, depth.1)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::CompareFunction::{Always, Less};
        let multiply = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let object = ("object_vertex", "object_fragment");
        Layer {
            solid: pipeline("objects", object, None, (true, Less)),
            glow: pipeline(
                "glow",
                object,
                Some(wgpu::BlendState::ALPHA_BLENDING),
                (false, Less),
            ),
            sky: pipeline(
                "sky",
                ("screen_vertex", "sky_fragment"),
                None,
                (false, Always),
            ),
            light: pipeline(
                "light",
                ("screen_vertex", "light_fragment"),
                Some(multiply),
                (false, Always),
            ),
            globals,
            globals_bound,
            picture_layout,
            sampler,
            white,
            uploaded: HashMap::new(),
            order: Vec::new(),
            panorama: None,
            has_sky: false,
            has_light: false,
        }
    }

    /// Bring the graphics card up to date for the next [`Layer::draw_before`].
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        extras: &Extras,
        view_proj: Mat4,
        eye: Vec3,
    ) {
        self.has_light = extras.light != [1.0; 3];
        self.has_sky = extras.sky.is_some();
        let (mut top, mut bottom, mut kind, mut turn) = ([0.0; 3], [0.0; 3], 0.0, 0.0);
        match &extras.sky {
            None => self.panorama = None,
            Some(Sky::Gradient { top: t, bottom: b }) => {
                (top, bottom, kind) = (*t, *b, 1.0);
                self.panorama = None;
            }
            Some(Sky::Panorama { picture, turn_deg }) => {
                (kind, turn) = (2.0, turn_deg.to_radians());
                let known = self.panorama.as_ref();
                if !known.is_some_and(|(p, _)| Arc::ptr_eq(p, picture)) {
                    self.panorama = upload(device, queue, picture).map(|t| {
                        let bound = bind(device, &self.picture_layout, &self.sampler, &t);
                        (Arc::clone(picture), bound)
                    });
                }
                self.has_sky = self.panorama.is_some();
            }
        }
        let four = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
        let globals = view_proj
            .to_cols_array()
            .into_iter()
            .chain(view_proj.inverse().to_cols_array())
            .chain(four(eye.to_array()))
            .chain(four(top))
            .chain(four(bottom))
            .chain(four(extras.light))
            .chain([extras.seconds, kind, turn, 0.0]);
        queue.write_buffer(&self.globals, 0, &bytes(globals));

        for u in self.uploaded.values_mut() {
            u.seen = false;
        }
        self.order.clear();
        let turned = Mat4::from_scale(Vec3::new(-1.0, 1.0, -1.0));
        for item in &extras.items {
            if item.mesh.indices.is_empty() || !item.place.is_finite() {
                continue;
            }
            let style = match item.style {
                Style::Lit => 0.0,
                Style::Plain => 1.0,
                Style::Swirl => 2.0,
                Style::Glow => 3.0,
            };
            let instance = bytes(
                (turned * item.place)
                    .to_cols_array()
                    .into_iter()
                    .chain(item.tint)
                    .chain([style, 0.0, 0.0, 0.0]),
            );
            let u = match self.uploaded.remove(&item.key) {
                Some(mut u) => {
                    self.refresh(device, queue, &mut u, item);
                    queue.write_buffer(&u.instance, 0, &instance);
                    u
                }
                None => self.first_upload(device, queue, item, &instance),
            };
            self.uploaded.insert(item.key, u);
            self.order.push(item.key);
        }
        self.uploaded.retain(|_, u| u.seen);
    }

    fn first_upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        item: &Item,
        instance: &[u8],
    ) -> Uploaded {
        let (vertices, indices, count) = mesh_buffers(device, &item.mesh);
        let texture = item.picture.as_ref().and_then(|p| upload(device, queue, p));
        Uploaded {
            mesh: Arc::clone(&item.mesh),
            vertices,
            indices,
            count,
            bound: self.bound(device, texture.as_ref()),
            picture: item.picture.clone(),
            texture,
            instance: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object place"),
                contents: instance,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            }),
            glows: item.style == Style::Glow,
            seen: true,
        }
    }

    fn refresh(&self, device: &wgpu::Device, queue: &wgpu::Queue, u: &mut Uploaded, item: &Item) {
        u.seen = true;
        u.glows = item.style == Style::Glow;
        if !Arc::ptr_eq(&u.mesh, &item.mesh) {
            // A moving figure keeps its corners' number and order.
            if u.mesh.vertices.len() == item.mesh.vertices.len()
                && u.mesh.indices == item.mesh.indices
            {
                queue.write_buffer(&u.vertices, 0, &vertex_bytes(&item.mesh));
            } else {
                (u.vertices, u.indices, u.count) = mesh_buffers(device, &item.mesh);
            }
            u.mesh = Arc::clone(&item.mesh);
        }
        let same = match (&u.picture, &item.picture) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return;
        }
        // The next picture of a film goes into the texture of the last one.
        let fits = u.texture.as_ref().zip(item.picture.as_ref());
        match fits.filter(|(t, p)| p.is_whole() && t.size() == extent(p)) {
            Some((t, p)) => fill(queue, t, p),
            None => {
                u.texture = item.picture.as_ref().and_then(|p| upload(device, queue, p));
                u.bound = self.bound(device, u.texture.as_ref());
            }
        }
        u.picture = item.picture.clone();
    }

    fn bound(&self, device: &wgpu::Device, texture: Option<&wgpu::Texture>) -> wgpu::BindGroup {
        texture.map_or_else(
            || self.white.clone(),
            |t| bind(device, &self.picture_layout, &self.sampler, t),
        )
    }

    /// Sky and solid objects: before the splats.
    pub(crate) fn draw_before(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.has_sky {
            pass.set_pipeline(&self.sky);
            pass.set_bind_group(0, &self.globals_bound, &[]);
            let bound = self.panorama.as_ref().map_or(&self.white, |(_, b)| b);
            pass.set_bind_group(1, bound, &[]);
            pass.draw(0..3, 0..1);
        }
        self.draw_items(pass, &self.solid, false);
    }

    /// Glowing dots and the light: after the splats.
    pub(crate) fn draw_after(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_items(pass, &self.glow, true);
        if self.has_light {
            pass.set_pipeline(&self.light);
            pass.set_bind_group(0, &self.globals_bound, &[]);
            pass.set_bind_group(1, &self.white, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw_items(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        glows: bool,
    ) {
        let mut first = true;
        for u in self.order.iter().filter_map(|k| self.uploaded.get(k)) {
            if u.glows != glows {
                continue;
            }
            if std::mem::take(&mut first) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.globals_bound, &[]);
            }
            pass.set_bind_group(1, &u.bound, &[]);
            pass.set_vertex_buffer(0, u.vertices.slice(..));
            pass.set_vertex_buffer(1, u.instance.slice(..));
            pass.set_index_buffer(u.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..u.count, 0, 0..1);
        }
    }
}

pub(crate) fn depth_state(writes: bool, compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(writes),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("object picture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn mesh_buffers(device: &wgpu::Device, mesh: &Mesh) -> (wgpu::Buffer, wgpu::Buffer, u32) {
    // An index past the last corner would read another object's memory.
    let n = mesh.vertices.len() as u32;
    let sound = mesh.indices.iter().all(|i| *i < n);
    let indices: Vec<u8> = mesh
        .indices
        .iter()
        .flat_map(|i| if sound { *i } else { 0 }.to_ne_bytes())
        .collect();
    let make = |label, contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        })
    };
    (
        make(
            "object corners",
            &vertex_bytes(mesh),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        ),
        make("object triangles", &indices, wgpu::BufferUsages::INDEX),
        mesh.indices.len() as u32,
    )
}
