//! Headless still rendering of splats on the GPU.
//!
//! Built on `wgpu-3dgs-viewer`. Scenes are handed over as an in-memory PLY
//! produced by our own codec, so editing and rendering share one data path.
//! The background is opaque black, or transparent on request.
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::unimplemented)]
#![deny(clippy::todo)]

pub mod framing;
pub mod objects;
pub mod path;

pub use framing::{Framing, Points};
pub use objects::{Extras, Item, Mesh, Picture, Sky, Style, Vertex, DEPTH_FORMAT};
/// The maths types of the renderer, so callers use the same ones.
pub use wgpu_3dgs_viewer::core::glam;

use std::fmt;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};

use splat_formats::{ply, Coords, Splats};
use wgpu::util::DeviceExt;
use wgpu_3dgs_viewer as gs;
use wgpu_3dgs_viewer::core::glam::{UVec2, Vec3};
use wgpu_3dgs_viewer::core::{
    BufferWrapper, GaussianDisplayMode, GaussianMaxStdDev, GaussianShDegree, Gaussians,
    GaussiansSource,
};

#[derive(Debug)]
pub enum ViewError {
    /// No usable GPU adapter. Callers (and tests) may treat this as "skip".
    NoGpu(String),
    Gpu(String),
    Input(String),
    Encode(String),
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViewError::NoGpu(m) => write!(f, "no GPU available: {m}"),
            ViewError::Gpu(m) => write!(f, "gpu error: {m}"),
            ViewError::Input(m) => write!(f, "invalid render input: {m}"),
            ViewError::Encode(m) => write!(f, "png encode error: {m}"),
        }
    }
}

impl std::error::Error for ViewError {}

#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub width: u32,
    pub height: u32,
    /// Orbit angle around the scene centre; 0 looks along +z (RDF front).
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub fov_deg: f32,
    /// Multiplies the auto-framed camera distance.
    pub distance_scale: f32,
    /// Splat size multiplier (1.0 = true size).
    pub gaussian_scale: f32,
    /// Target offset from scene centre in scene-radius units (viewer frame).
    pub pan: [f32; 3],
    /// Leave the background transparent (straight alpha) instead of black.
    pub transparent: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            width: 960,
            height: 540,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            fov_deg: 60.0,
            distance_scale: 1.0,
            gaussian_scale: 1.0,
            pan: [0.0; 3],
            transparent: false,
        }
    }
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Share of pixels that show something: neither black nor fully transparent.
    pub fn covered_fraction(&self) -> f32 {
        let total = self.rgba.len() / 4;
        if total == 0 {
            return 0.0;
        }
        let lit = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] != 0 && p[..3].iter().any(|v| *v != 0))
            .count();
        lit as f32 / total as f32
    }

    pub fn to_png(&self) -> Result<Vec<u8>, ViewError> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc
            .write_header()
            .map_err(|e| ViewError::Encode(e.to_string()))?;
        w.write_image_data(&self.rgba)
            .map_err(|e| ViewError::Encode(e.to_string()))?;
        w.finish().map_err(|e| ViewError::Encode(e.to_string()))?;
        Ok(out)
    }
}

/// Centre and robust radius (98th percentile distance) of finite positions,
/// in the viewer frame (RDF turned 180 degrees about Z: x and y negated).
fn frame_scene(s: &Splats) -> Option<(Vec3, f32)> {
    let pts: Vec<Vec3> = s
        .positions
        .iter()
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .map(|p| Vec3::new(-p[0], -p[1], p[2]))
        .collect();
    if pts.is_empty() {
        return None;
    }
    let step = (pts.len() / 200_000).max(1);
    let sample: Vec<Vec3> = pts.iter().step_by(step).copied().collect();
    let centre = sample.iter().fold(Vec3::ZERO, |a, p| a + *p) / sample.len() as f32;
    let mut d: Vec<f32> = sample.iter().map(|p| p.distance(centre)).collect();
    d.sort_by(|a, b| a.total_cmp(b));
    let idx = ((d.len() as f32 * 0.98) as usize).min(d.len() - 1);
    Some((centre, d[idx].max(1e-3)))
}

/// Orbit camera state shared by the headless render and the live viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub fov_deg: f32,
    pub distance_scale: f32,
    /// Target offset from scene centre in scene-radius units (viewer frame).
    pub pan: [f32; 3],
}

impl Default for View {
    fn default() -> Self {
        View {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            fov_deg: 60.0,
            distance_scale: 1.0,
            pan: [0.0; 3],
        }
    }
}

impl View {
    /// Pan the orbit target by a screen drag expressed as fractions of the
    /// viewport height (`dx_frac` right, `dy_frac` down). Dragging right moves
    /// the scene right (target shifts left); dragging down moves the scene down
    /// (target shifts up). Scales with `distance_scale` for 1:1 cursor feel.
    pub fn pan_screen(&mut self, dx_frac: f32, dy_frac: f32) {
        if !(dx_frac.is_finite() && dy_frac.is_finite()) {
            return;
        }
        let scale = if self.distance_scale.is_finite() && self.distance_scale > 0.0 {
            self.distance_scale
        } else {
            1.0
        };
        let mut camera = gs::Camera::new(0.1..10.0, self.fov_deg.clamp(10.0, 150.0).to_radians());
        camera.yaw_by(self.yaw_deg.to_radians());
        camera.pitch_by(self.pitch_deg.to_radians());
        let forward = camera.get_forward();
        let right = camera.get_right();
        let up = right.cross(forward).normalize_or_zero();
        // Visible height at target plane in scene-radius units: 2 * dist/r * tan(fov/2) = 2.2 * scale.
        let span = 2.2 * scale;
        let delta = (-right * dx_frac + up * dy_frac) * span;
        let next = Vec3::from_array(self.pan) + delta;
        if next.is_finite() {
            self.pan = next.to_array();
        }
    }

    /// Fly-mode translation along the camera's forward, right, and world-up axes,
    /// in scene-radius fractions scaled by `distance_scale`.
    pub fn fly_step(&mut self, forward_frac: f32, right_frac: f32, up_frac: f32) {
        if !(forward_frac.is_finite() && right_frac.is_finite() && up_frac.is_finite()) {
            return;
        }
        let scale = if self.distance_scale.is_finite() && self.distance_scale > 0.0 {
            self.distance_scale
        } else {
            1.0
        };
        let mut camera = gs::Camera::new(0.1..10.0, self.fov_deg.clamp(10.0, 150.0).to_radians());
        camera.yaw_by(self.yaw_deg.to_radians());
        camera.pitch_by(self.pitch_deg.to_radians());
        let delta = (camera.get_forward() * forward_frac
            + camera.get_right() * right_frac
            + Vec3::Y * up_frac)
            * scale;
        let next = Vec3::from_array(self.pan) + delta;
        if next.is_finite() {
            self.pan = next.to_array();
        }
    }
}

/// Splats the graphics card sorts at a time (`HISTO_BLOCK_KVS` in `wgpu-3dgs-viewer`).
const SORT_BLOCK: u32 = 3840;

/// A splat is drawn as two triangles.
const CORNERS: u32 = 6;

fn bytes(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|n| n.to_ne_bytes()).collect()
}

/// `Viewer::new` with a longer list of splat numbers. The sort reads and writes whole blocks;
/// past the end of the list, Metal hits the last splat instead of leaving the entry out.
fn new_viewer(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    gaussians: &Gaussians,
) -> Result<gs::Viewer, ViewError> {
    let err = |e: &dyn fmt::Display| ViewError::Gpu(format!("viewer: {e}"));
    let len = u32::try_from(gaussians.len()).map_err(|e| err(&e))?;
    let camera_buffer = gs::CameraBuffer::new(device);
    let model_transform_buffer = gs::core::ModelTransformBuffer::new(device);
    let gaussian_transform_buffer = gs::core::GaussianTransformBuffer::new(device);
    let gaussians_buffer = gs::core::GaussiansBuffer::new(device, gaussians);
    let indirect_args_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("draw arguments"),
        contents: &bytes(&[CORNERS, 0, 0, 0]),
        usage: gs::IndirectArgsBuffer::DEFAULT_USAGES | wgpu::BufferUsages::COPY_DST,
    });
    let indirect_args_buffer =
        gs::IndirectArgsBuffer::try_from(indirect_args_buffer).map_err(|e| err(&e))?;
    let radix_sort_indirect_args_buffer = gs::RadixSortIndirectArgsBuffer::new(device);
    let indirect_indices_buffer =
        gs::IndirectIndicesBuffer::from(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("splat numbers in drawing order"),
            size: u64::from(len.next_multiple_of(SORT_BLOCK)) * 4,
            usage: gs::IndirectIndicesBuffer::DEFAULT_USAGES | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    let gaussians_depth_buffer = gs::GaussiansDepthBuffer::new(device, len);
    let preprocessor = gs::Preprocessor::new(
        device,
        &camera_buffer,
        &model_transform_buffer,
        &gaussian_transform_buffer,
        &gaussians_buffer,
        &indirect_args_buffer,
        &radix_sort_indirect_args_buffer,
        &indirect_indices_buffer,
        &gaussians_depth_buffer,
    )
    .map_err(|e| err(&e))?;
    let radix_sorter =
        gs::RadixSorter::new(device, &gaussians_depth_buffer, &indirect_indices_buffer);
    let renderer = gs::Renderer::new(
        device,
        &gs::RendererCreateOptions {
            // Splats behind a solid object are hidden by it (see `objects`).
            depth_stencil: Some(objects::depth_state(false, wgpu::CompareFunction::Less)),
            ..gs::RendererCreateOptions::new(format)
        },
        &camera_buffer,
        &model_transform_buffer,
        &gaussian_transform_buffer,
        &gaussians_buffer,
        &indirect_indices_buffer,
    )
    .map_err(|e| err(&e))?;
    Ok(gs::Viewer {
        camera_buffer,
        model_transform_buffer,
        gaussian_transform_buffer,
        gaussians_buffer,
        indirect_args_buffer,
        radix_sort_indirect_args_buffer,
        indirect_indices_buffer,
        gaussians_depth_buffer,
        preprocessor,
        radix_sorter,
        renderer,
    })
}

/// A scene uploaded to the GPU. Used by the headless [`render`] and by the
/// egui viewport (which draws it inside egui's own render pass), so both
/// share one code path. The render pass needs a depth buffer of
/// [`DEPTH_FORMAT`], cleared to 1.
pub struct LiveScene {
    viewer: gs::Viewer,
    layer: objects::Layer,
    framing: Framing,
    count: usize,
    /// Where the processor sorts: the positions, and the view they were last sorted for.
    cpu_sort: Option<(Vec<Vec3>, Option<View>)>,
}

/// On a Mac the graphics card must not sort. A sort of more than one block makes every block
/// wait for the one before it, and Metal does not promise that this one ever gets its turn:
/// GitHub's Macs stalled from 3841 splats on.
const SORT_ON_CPU: bool = cfg!(target_os = "macos");

impl LiveScene {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        splats: &Splats,
        gaussian_scale: f32,
    ) -> Result<LiveScene, ViewError> {
        Self::with_sort(device, queue, format, splats, gaussian_scale, SORT_ON_CPU)
    }

    fn with_sort(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        splats: &Splats,
        gaussian_scale: f32,
        on_cpu: bool,
    ) -> Result<LiveScene, ViewError> {
        if splats.is_empty() {
            return Err(ViewError::Input("no splats to render".into()));
        }
        let splats = splats.to_coords(Coords::Rdf);
        let framing = Framing::of(&splats)
            .ok_or_else(|| ViewError::Input("no finite splat positions".into()))?;
        let ply_bytes = ply::write(&splats).map_err(|e| ViewError::Input(e.to_string()))?;
        let gaussians = Gaussians::read_from(&mut Cursor::new(ply_bytes), GaussiansSource::Ply)
            .map_err(|e| ViewError::Input(format!("viewer could not read the scene: {e}")))?;
        let mut viewer = new_viewer(device, format, &gaussians)?;
        viewer.update_model_transform(
            queue,
            Vec3::ZERO,
            gs::core::glam::Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI),
            Vec3::ONE,
        );
        let sh = GaussianShDegree::new(splats.sh_degree)
            .into_iter()
            .next()
            .ok_or_else(|| ViewError::Input("bad SH degree".into()))?;
        let sd = GaussianMaxStdDev::new(3.0)
            .into_iter()
            .next()
            .ok_or_else(|| ViewError::Gpu("bad max std dev".into()))?;
        viewer.update_gaussian_transform(
            queue,
            gaussian_scale,
            GaussianDisplayMode::Splat,
            sh,
            false,
            sd,
        );
        Ok(LiveScene {
            viewer,
            layer: objects::Layer::new(device, queue, format),
            framing,
            count: splats.len(),
            cpu_sort: on_cpu.then(|| {
                let turned = |p: &[f32; 3]| Vec3::new(-p[0], -p[1], p[2]);
                (splats.positions.iter().map(turned).collect(), None)
            }),
        })
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn framing(&self) -> Framing {
        self.framing
    }

    /// What to draw besides the splats, for the view given to [`LiveScene::set_view`].
    pub fn set_extras(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &View,
        size: [u32; 2],
        extras: &Extras,
    ) {
        let eye = self.framing.camera(view).pos;
        let view_proj = self.framing.view_proj(view, size);
        self.layer.update(device, queue, extras, view_proj, eye);
    }

    /// Point the camera for a target of `size` pixels.
    pub fn set_view(&mut self, queue: &wgpu::Queue, view: &View, size: [u32; 2]) {
        let camera = self.framing.camera(view);
        self.viewer
            .update_camera(queue, &camera, UVec2::new(size[0].max(1), size[1].max(1)));
        let stale = self.cpu_sort.as_mut().filter(|s| s.1 != Some(*view));
        if let Some((positions, sorted_for)) = stale {
            let order = far_to_near(positions, &camera);
            let count = u32::try_from(order.len()).unwrap_or(u32::MAX);
            queue.write_buffer(
                self.viewer.indirect_indices_buffer.buffer(),
                0,
                &bytes(&order),
            );
            queue.write_buffer(
                self.viewer.indirect_args_buffer.buffer(),
                0,
                &bytes(&[CORNERS, count, 0, 0]),
            );
            *sorted_for = Some(*view);
        }
    }

    /// Depth preprocessing and sorting. Records compute passes only, so it
    /// must run before the render pass that calls [`LiveScene::draw`].
    pub fn encode_compute(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.cpu_sort.is_some() {
            return;
        }
        self.viewer
            .preprocessor
            .preprocess(encoder, self.viewer.gaussians_buffer.len() as u32);
        self.viewer
            .radix_sorter
            .sort(encoder, &self.viewer.radix_sort_indirect_args_buffer);
    }

    /// Draw into an open render pass (blends over whatever is underneath).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.layer.draw_before(pass);
        self.viewer
            .renderer
            .render_with_pass(pass, &self.viewer.indirect_args_buffer);
        self.layer.draw_after(pass);
    }
}

/// The numbers of the splats between the near and far plane, the farthest first.
fn far_to_near(positions: &[Vec3], camera: &gs::Camera) -> Vec<u32> {
    let ahead = camera.get_forward();
    let mut order: Vec<(f32, u32)> = (0..)
        .zip(positions)
        .map(|(i, p)| ((*p - camera.pos).dot(ahead), i))
        .filter(|(depth, _)| (camera.z.start..=camera.z.end).contains(depth))
        .collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    order.into_iter().map(|(_, i)| i).collect()
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Set when the driver drops the device, for example after a driver update.
    lost: Arc<AtomicBool>,
}

/// The device all pictures share. Compiled shaders belong to a device, and compiling them
/// again for every picture took minutes on Windows machines without Vulkan. Opening devices
/// while others draw also crashed on Linux: the Vulkan loader (1.4.341) drops drivers without
/// a card from its lists while other threads read them.
struct SharedGpu(Mutex<Option<Arc<Gpu>>>);

static GPU: SharedGpu = SharedGpu(Mutex::new(None));

impl SharedGpu {
    fn get(&self) -> Result<Arc<Gpu>, ViewError> {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(gpu) = slot.as_ref().filter(|g| !g.lost.load(Ordering::Relaxed)) {
            return Ok(Arc::clone(gpu));
        }
        let gpu = Arc::new(open_gpu()?);
        *slot = Some(Arc::clone(&gpu));
        Ok(gpu)
    }
}

/// The strongest graphics card, with everything it can do switched on.
fn open_gpu() -> Result<Gpu, ViewError> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| ViewError::NoGpu(e.to_string()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("gaussiancraft render"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .map_err(|e| ViewError::Gpu(e.to_string()))?;
    let lost = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&lost);
    device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));
    Ok(Gpu {
        device,
        queue,
        lost,
    })
}

/// Render a sequence of camera views of one splat set, uploading the scene to
/// the GPU once and reusing the render target and readback buffer. Each picture
/// goes to `each` as soon as it is drawn: 360 large ones do not fit in memory.
pub fn render_sequence<E: From<ViewError>>(
    splats: &Splats,
    opts: &RenderOptions,
    views: &[View],
    each: impl FnMut(Image) -> Result<(), E>,
) -> Result<(), E> {
    sequence_with(splats, opts, views, SORT_ON_CPU, |_, _| None, each)
}

/// [`render_sequence`] with objects: `extras` gives them for each picture.
pub fn render_staged<E: From<ViewError>>(
    splats: &Splats,
    opts: &RenderOptions,
    views: &[View],
    extras: impl FnMut(usize, &Framing) -> Option<Extras>,
    each: impl FnMut(Image) -> Result<(), E>,
) -> Result<(), E> {
    sequence_with(splats, opts, views, SORT_ON_CPU, extras, each)
}

fn sequence_with<E: From<ViewError>>(
    splats: &Splats,
    opts: &RenderOptions,
    views: &[View],
    on_cpu: bool,
    mut extras: impl FnMut(usize, &Framing) -> Option<Extras>,
    mut each: impl FnMut(Image) -> Result<(), E>,
) -> Result<(), E> {
    if splats.is_empty() {
        return Err(ViewError::Input("no splats to render".into()).into());
    }
    if views.is_empty() || views.len() > path::MAX_FILM_FRAMES {
        return Err(ViewError::Input(format!(
            "sequence must have 1..={} views",
            path::MAX_FILM_FRAMES
        ))
        .into());
    }
    if !(16..=4096).contains(&opts.width) || !(16..=4096).contains(&opts.height) {
        return Err(ViewError::Input("width and height must be 16..=4096".into()).into());
    }
    if !(opts.gaussian_scale.is_finite() && opts.gaussian_scale > 0.0) {
        return Err(ViewError::Input("camera parameters out of range".into()).into());
    }
    for v in views {
        if !(v.fov_deg > 5.0 && v.fov_deg < 170.0)
            || !(v.distance_scale.is_finite() && v.distance_scale > 0.0)
            || !v.yaw_deg.is_finite()
            || !v.pitch_deg.is_finite()
            || !v.pan.iter().all(|c| c.is_finite())
        {
            return Err(ViewError::Input("camera parameters out of range".into()).into());
        }
    }
    let gpu = GPU.get()?;
    let (device, queue) = (&gpu.device, &gpu.queue);

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut scene =
        LiveScene::with_sort(device, queue, format, splats, opts.gaussian_scale, on_cpu)?;

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width: opts.width,
            height: opts.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let depth = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: texture.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default());
    let row_bytes = opts.width * 4;
    let padded = row_bytes.div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(padded) * u64::from(opts.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    for (i, cam) in views.iter().enumerate() {
        let size = [opts.width, opts.height];
        scene.set_view(queue, cam, size);
        if let Some(extras) = extras(i, &scene.framing) {
            scene.set_extras(device, queue, cam, size, &extras);
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("render"),
        });
        scene.encode_compute(&mut encoder);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gaussiancraft pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if opts.transparent {
                            wgpu::Color::TRANSPARENT
                        } else {
                            wgpu::Color::BLACK
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            scene.draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(opts.height),
                },
            },
            wgpu::Extent3d {
                width: opts.width,
                height: opts.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(std::iter::once(encoder.finish()));

        let (tx, rx) = mpsc::channel();
        readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| ViewError::Gpu(format!("poll: {e:?}")))?;
        rx.recv()
            .map_err(|e| ViewError::Gpu(e.to_string()))?
            .map_err(|e| ViewError::Gpu(format!("map: {e:?}")))?;
        let data = readback
            .slice(..)
            .get_mapped_range()
            .map_err(|e| ViewError::Gpu(format!("map range: {e:?}")))?;
        let mut rgba = Vec::with_capacity((row_bytes * opts.height) as usize);
        for row in data.chunks(padded as usize).take(opts.height as usize) {
            rgba.extend_from_slice(row.get(..row_bytes as usize).unwrap_or(row));
        }
        drop(data);
        readback.unmap();
        if opts.transparent {
            // Blending leaves colour times coverage; a PNG wants the plain colour.
            for p in rgba.as_chunks_mut::<4>().0 {
                let a = u32::from(p[3]);
                for c in p[..3].iter_mut().filter(|_| a > 0) {
                    *c = u8::try_from((u32::from(*c) * 255 + a / 2) / a).unwrap_or(255);
                }
            }
        }
        each(Image {
            width: opts.width,
            height: opts.height,
            rgba,
        })?;
    }
    Ok(())
}

pub fn render(splats: &Splats, opts: &RenderOptions) -> Result<Image, ViewError> {
    render_with(splats, opts, SORT_ON_CPU)
}

fn render_with(splats: &Splats, opts: &RenderOptions, on_cpu: bool) -> Result<Image, ViewError> {
    let view = View {
        yaw_deg: opts.yaw_deg,
        pitch_deg: opts.pitch_deg,
        fov_deg: opts.fov_deg,
        distance_scale: opts.distance_scale,
        pan: opts.pan,
    };
    let mut image = None;
    let none = |_: usize, _: &Framing| None;
    sequence_with(splats, opts, &[view], on_cpu, none, |i| {
        image = Some(i);
        Ok::<_, ViewError>(())
    })?;
    image.ok_or_else(|| ViewError::Gpu("empty render result".into()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use splat_formats::synth::synthetic;

    /// A dense cluster of opaque, reasonably large splats.
    fn blob() -> Splats {
        let mut s = synthetic(3000, 0, 5);
        for p in &mut s.positions {
            for v in p.iter_mut() {
                *v *= 0.2;
            }
        }
        s.scales.fill([-3.0; 3]);
        s.opacities.fill(4.0);
        s
    }

    /// The blob with every splat at a depth of its own. The graphics card numbers splats
    /// from many threads, so those at the same depth may be drawn in another order next time.
    fn layers() -> Splats {
        let mut s = blob();
        let ahead = gs::Camera::new(0.1..10.0, 1.0).get_forward();
        let n = s.positions.len() as f32;
        for (i, p) in s.positions.iter_mut().enumerate() {
            let at = Vec3::from_array(*p);
            let depth = (i as f32 / n - 0.5) * 0.4;
            *p = (at + ahead * (depth - at.dot(ahead))).to_array();
        }
        s
    }

    /// The colour in the middle of the blob with one red square `ahead` of the blob's
    /// centre (towards the eye), and the colour in the corner.
    fn with_square(ahead: f32, sky: Option<Sky>, light: [f32; 3]) -> Option<([u8; 4], [u8; 4])> {
        let opts = RenderOptions {
            width: 160,
            height: 120,
            ..RenderOptions::default()
        };
        let corner = |x: f32, y: f32| Vertex {
            pos: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
            color: [1.0; 4],
        };
        let square = Arc::new(Mesh {
            vertices: vec![
                corner(-0.1, -0.1),
                corner(0.1, -0.1),
                corner(0.1, 0.1),
                corner(-0.1, 0.1),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        });
        let mut image = None;
        let r = render_staged(
            &blob(),
            &opts,
            &[View::default()],
            |_, framing| {
                let at = objects::flip(framing.centre) + Vec3::Z * ahead;
                Some(Extras {
                    items: vec![Item {
                        key: 1,
                        mesh: Arc::clone(&square),
                        picture: None,
                        place: glam::Mat4::from_translation(at),
                        tint: [1.0, 0.0, 0.0, 1.0],
                        style: Style::Plain,
                    }],
                    sky: sky.clone(),
                    light,
                    seconds: 0.0,
                })
            },
            |i| {
                image = Some(i);
                Ok::<_, ViewError>(())
            },
        );
        match r {
            Ok(()) => {
                let px = image.unwrap().rgba.as_chunks::<4>().0.to_vec();
                Some((px[60 * 160 + 80], px[0]))
            }
            Err(ViewError::NoGpu(m)) => {
                eprintln!("skipped, no GPU: {m}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn an_object_covers_the_splats_behind_it_and_is_covered_by_those_in_front() {
        let Some((front, _)) = with_square(1.0, None, [1.0; 3]) else {
            return;
        };
        assert_eq!(front, [255, 0, 0, 255], "in front of the splats");
        let (behind, _) = with_square(-1.0, None, [1.0; 3]).unwrap();
        assert!(
            behind[1] > 20 || behind[2] > 20,
            "shows through: {behind:?}"
        );
    }

    #[test]
    fn the_sky_fills_what_is_empty_and_the_light_colours_everything() {
        let blue = Sky::Gradient {
            top: [0.0, 0.0, 1.0],
            bottom: [0.0, 0.0, 1.0],
        };
        let Some((_, corner)) = with_square(1.0, Some(blue.clone()), [1.0; 3]) else {
            return;
        };
        assert_eq!(corner, [0, 0, 255, 255]);
        let (square, corner) = with_square(1.0, Some(blue), [0.5; 3]).unwrap();
        assert!(square[0].abs_diff(128) < 3 && corner[2].abs_diff(128) < 3);
        // The left and the right half of a panorama differ, so a turn moves the seam.
        let half = |turn_deg| Sky::Panorama {
            picture: Arc::new(Picture {
                width: 4,
                height: 1,
                rgba: [[255, 0, 0, 255], [0, 255, 0, 255]]
                    .iter()
                    .flat_map(|c| [*c, *c])
                    .flatten()
                    .collect(),
            }),
            turn_deg,
        };
        let (_, a) = with_square(1.0, Some(half(90.0)), [1.0; 3]).unwrap();
        let (_, b) = with_square(1.0, Some(half(270.0)), [1.0; 3]).unwrap();
        assert!(a[0].abs_diff(b[0]) > 200, "{a:?} {b:?}");
    }

    #[test]
    fn framing_is_sane() {
        let (c, r) = frame_scene(&blob()).unwrap();
        assert!(c.length() < 0.5 && r > 0.05 && r < 3.0);
        assert!(frame_scene(&Splats::empty(0)).is_none());
    }

    #[test]
    fn pan_moves_target_perpendicular_to_view_and_scales_with_distance() {
        let mut a = View {
            yaw_deg: 30.0,
            pitch_deg: -20.0,
            distance_scale: 1.0,
            ..View::default()
        };
        a.pan_screen(0.25, -0.15);
        let va = Vec3::from_array(a.pan);
        assert!(va.length() > 0.1);
        let mut cam = gs::Camera::new(0.1..10.0, 1.0);
        cam.yaw_by(a.yaw_deg.to_radians());
        cam.pitch_by(a.pitch_deg.to_radians());
        // Pan lies in the camera's image plane (perpendicular to forward).
        assert!(va.dot(cam.get_forward()).abs() < 1e-4);

        let mut b = View {
            distance_scale: 2.0,
            ..a
        };
        b.pan = [0.0; 3];
        b.pan_screen(0.25, -0.15);
        let vb = Vec3::from_array(b.pan);
        assert!((vb.length() - 2.0 * va.length()).abs() < 1e-4);
    }

    #[test]
    fn fly_step_moves_along_forward_right_and_up() {
        let mut v = View::default();
        v.fly_step(0.5, 0.0, 0.0);
        // Default yaw=0, pitch=0 looks along +Z.
        assert!((v.pan[2] - 0.5).abs() < 1e-5);
        v.fly_step(0.0, 0.0, 0.25);
        assert!((v.pan[1] - 0.25).abs() < 1e-5);
    }

    #[test]
    fn rejects_bad_input() {
        let o = RenderOptions::default();
        assert!(matches!(
            render(&Splats::empty(0), &o),
            Err(ViewError::Input(_))
        ));
        let bad = RenderOptions {
            width: 5,
            ..RenderOptions::default()
        };
        assert!(matches!(render(&blob(), &bad), Err(ViewError::Input(_))));
    }

    /// Largest difference of a colour value when both are laid over black.
    fn apart(a: &Image, b: &Image) -> u32 {
        let over = |p: &[u8; 4], k: usize| u32::from(p[k]) * u32::from(p[3]) / 255;
        let (a, b) = (a.rgba.as_chunks::<4>().0, b.rgba.as_chunks::<4>().0);
        a.iter()
            .zip(b)
            .flat_map(|(p, q)| (0..3).map(move |k| over(p, k).abs_diff(over(q, k))))
            .max()
            .unwrap()
    }

    /// Laid over black, the transparent picture must look like the black one.
    #[test]
    fn a_transparent_render_is_the_same_picture_without_the_background() {
        let on_black = RenderOptions {
            width: 160,
            height: 120,
            ..RenderOptions::default()
        };
        let on_nothing = RenderOptions {
            transparent: true,
            ..on_black.clone()
        };
        let scene = layers();
        let (black, clear) = match (render(&scene, &on_black), render(&scene, &on_nothing)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(ViewError::NoGpu(m)), _) => return eprintln!("skipped, no GPU: {m}"),
            other => panic!("render failed: {:?} {:?}", other.0.err(), other.1.err()),
        };
        assert_eq!(clear.rgba[3], 0, "the corner is empty");
        assert_eq!(black.rgba[3], 255);
        let d = apart(&black, &clear);
        assert!(
            d <= 3,
            "{d} apart; the black one rendered again: {}",
            apart(&black, &render(&scene, &on_black).unwrap())
        );
    }

    /// Compiled shaders belong to the device. A new device per picture compiled them again
    /// each time, which took minutes on Windows machines without Vulkan.
    #[test]
    fn pictures_share_one_device() {
        let (first, second) = match (GPU.get(), GPU.get()) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(ViewError::NoGpu(m)), _) => return eprintln!("skipped, no GPU: {m}"),
            other => panic!("{:?} {:?}", other.0.err(), other.1.err()),
        };
        assert!(
            Arc::ptr_eq(&first, &second),
            "each picture opened its own device"
        );
    }

    /// Opens devices of its own, which can crash other tests (see `SharedGpu`). Alone:
    /// `cargo test -p splat-view --lib a_lost_device -- --ignored`.
    #[test]
    #[ignore = "opens more devices, run it alone"]
    fn a_lost_device_is_replaced() {
        let shared = SharedGpu(Mutex::new(None));
        let first = match shared.get() {
            Ok(g) => g,
            Err(ViewError::NoGpu(m)) => return eprintln!("skipped, no GPU: {m}"),
            Err(e) => panic!("{e}"),
        };
        first.device.destroy();
        let _ = first.device.poll(wgpu::PollType::wait_indefinitely());
        let second = shared.get().unwrap();
        assert!(!Arc::ptr_eq(&first, &second), "the lost device was reused");
    }

    /// The sort works in whole blocks. Entries past the end of the list of splat numbers
    /// would hit the last real one on macOS, which lost up to three splats per picture.
    #[test]
    fn the_list_of_splat_numbers_holds_whole_sort_blocks() {
        let gpu = match GPU.get() {
            Ok(g) => g,
            Err(ViewError::NoGpu(m)) => return eprintln!("skipped, no GPU: {m}"),
            Err(e) => panic!("{e}"),
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        for n in [1, 3000, SORT_BLOCK as usize, SORT_BLOCK as usize + 1] {
            let scene =
                LiveScene::new(&gpu.device, &gpu.queue, format, &synthetic(n, 0, 5), 1.0).unwrap();
            // The library rounds its own buffer of sort keys up, with room for four per splat.
            let keys = scene.viewer.gaussians_depth_buffer.buffer().size() / 4;
            let numbers = scene.viewer.indirect_indices_buffer.buffer().size();
            assert_eq!(numbers, keys, "{n} splats");
        }
    }

    /// The processor sorts on Macs; its picture must be the one the graphics card makes.
    /// One block only, because a Mac's graphics card stalls on more.
    #[test]
    fn sorting_on_the_processor_gives_the_same_picture() {
        for (yaw_deg, pitch_deg, distance_scale) in
            [(0.0, 0.0, 1.0), (140.0, 30.0, 1.0), (0.0, 0.0, 0.2)]
        {
            let opts = RenderOptions {
                width: 160,
                height: 120,
                yaw_deg,
                pitch_deg,
                distance_scale,
                ..RenderOptions::default()
            };
            let (card, processor) = match (
                render_with(&layers(), &opts, false),
                render_with(&layers(), &opts, true),
            ) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(ViewError::NoGpu(m)), _) => return eprintln!("skipped, no GPU: {m}"),
                other => panic!("render failed: {:?} {:?}", other.0.err(), other.1.err()),
            };
            assert!(card.covered_fraction() > 0.1);
            let d = apart(&card, &processor);
            assert!(
                d <= 3,
                "{d} apart at yaw {yaw_deg}, distance {distance_scale}"
            );
        }
    }

    /// Several sort blocks, which stalled on GitHub's Macs.
    #[test]
    fn a_scene_of_many_sort_blocks_is_drawn() {
        let mut big = synthetic(20_000, 0, 5);
        big.opacities.fill(4.0);
        for _ in 0..5 {
            match render(&big, &RenderOptions::default()) {
                Ok(p) => assert!(p.covered_fraction() > 0.01, "empty picture"),
                Err(ViewError::NoGpu(m)) => return eprintln!("skipped, no GPU: {m}"),
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn renders_something_or_skips_without_gpu() {
        let opts = RenderOptions {
            width: 320,
            height: 240,
            ..RenderOptions::default()
        };
        match render(&blob(), &opts) {
            Ok(img) => {
                assert_eq!(img.rgba.len(), 320 * 240 * 4);
                let cov = img.covered_fraction();
                assert!(cov > 0.02, "scene should cover some pixels, got {cov}");
                assert!(cov < 0.999, "scene should not fill every pixel, got {cov}");
                let png = img.to_png().unwrap();
                assert_eq!(&png[1..4], b"PNG");
            }
            Err(ViewError::NoGpu(m)) => eprintln!("skipped, no GPU: {m}"),
            Err(e) => panic!("render failed: {e}"),
        }
    }
}
