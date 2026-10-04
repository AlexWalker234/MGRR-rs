//! wgpu renderer for MGR:R models and stages.
//!
//! DEVIATION: the original game renders with Direct3D 9 and the compiled
//! shaders in `GameData/shader.dat`; this crate re-expresses the look with
//! wgpu (DX12 / Vulkan) and hand-written WGSL (`model.wgsl`). See
//! `docs/render.md` for the pipeline overview and the shader mapping table.
//!
//! Scope so far: models with GPU skinning (bone palette per WMB bone set,
//! matrices supplied by the caller via `GpuModel::set_skin`; bind pose by
//! default), placed instances with per-instance world transforms and frustum
//! culling (stages), one forward pass with MSAA, reversed-Z depth, linear fog,
//! block-compressed textures uploaded as-is when the adapter supports BC
//! (CPU-decoded otherwise).

pub mod camera;
pub mod fx;
pub mod material;
pub mod model;
pub mod ui;

pub use camera::{FlyCamera, Frustum, OrbitCamera, ViewParams};
pub use model::{GpuModel, ModelStats, TextureLibrary};

use anyhow::{anyhow, Result};
use glam::{Mat4, Vec3};
use material::PipelineKind;
use std::collections::HashMap;
use std::sync::Mutex;

/// Colour format of the offscreen capture target.
pub const CAPTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Instance, adapter, device and queue.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// BC1-BC7 textures can be sampled directly.
    pub bc: bool,
}

/// Creates a window surface from the instance (used by `Gpu::new`).
pub type SurfaceFactory<'a, 'w> = &'a dyn Fn(&wgpu::Instance) -> Result<wgpu::Surface<'w>>;

impl Gpu {
    /// Creates a device on the high-performance adapter. Backends: DX12 and
    /// Vulkan (override with `WGPU_BACKEND`). `make_surface` lets a windowed
    /// caller create its surface from the instance before the adapter is
    /// chosen, so the adapter can present to it.
    pub fn new<'w>(make_surface: Option<SurfaceFactory<'_, 'w>>) -> Result<(Self, Option<wgpu::Surface<'w>>)> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        let desc = desc.with_env();
        let instance = wgpu::Instance::new(desc);
        let surface = match make_surface {
            Some(f) => Some(f(&instance)?),
            None => None,
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface.as_ref(),
            ..Default::default()
        }))
        .map_err(|e| anyhow!("no GPU adapter: {e}"))?;
        let info = adapter.get_info();
        log::info!("adapter: {} ({:?})", info.name, info.backend);
        // `MGRR_NO_BC=1` forces the CPU-decode fallback (for testing it).
        let bc = adapter.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
            && std::env::var_os("MGRR_NO_BC").is_none();
        let mut required_features = wgpu::Features::empty();
        if bc {
            required_features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("mgrr"),
            required_features,
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))?;
        Ok((Gpu { instance, adapter, device, queue, bc }, surface))
    }

    pub fn adapter_name(&self) -> String {
        let i = self.adapter.get_info();
        format!("{} ({:?})", i.name, i.backend)
    }
}

/// Uniform block shared by every draw (`Frame` in model.wgsl).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    key_dir: [f32; 4],
    key_color: [f32; 4],
    fill_dir: [f32; 4],
    fill_color: [f32; 4],
    ambient_sky: [f32; 4],
    ambient_ground: [f32; 4],
    options: [f32; 4],
    fog_color: [f32; 4],
    fog_params: [f32; 4],
    bg_top: [f32; 4],
    bg_bottom: [f32; 4],
}

/// Per-instance transforms (`Object` in model.wgsl, bind group 3).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ObjectData {
    world: [[f32; 4]; 4],
    /// Inverse-transpose of the world matrix (normals).
    normal: [[f32; 4]; 4],
}

/// What to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebugView {
    #[default]
    Lit,
    Albedo,
    Normals,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RenderOptions {
    pub debug: DebugView,
    /// Flip the green channel of normal maps.
    pub flip_normal_green: bool,
    /// Scene time in seconds (animated water).
    pub time: f32,
}

/// Lights, fog and background for one frame. Colours are linear RGB.
///
/// DEVIATION: the game has 8 directional lights per area with apply masks,
/// SH light probes (`.gil`), shadow maps and per-group scales (`.gad`
/// `light` block); this is one key + one fill + hemisphere ambient.
#[derive(Debug, Clone, Copy)]
pub struct Lighting {
    /// Direction *towards* the light (normalised).
    pub key_dir: Vec3,
    pub key_color: Vec3,
    pub fill_dir: Vec3,
    pub fill_color: Vec3,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    /// Linear distance fog; disabled when `fog_far <= fog_near`.
    pub fog_color: Vec3,
    pub fog_near: f32,
    pub fog_far: f32,
    /// Maximum fog amount (0..1).
    pub fog_max: f32,
    /// Background gradient (top, bottom), linear.
    pub bg_top: Vec3,
    pub bg_bottom: Vec3,
}

impl Lighting {
    /// The model viewer's rig: lights follow the camera so turntables stay
    /// evenly lit (key from the upper right of the viewer, cool fill from the
    /// left), dark grey background, no fog.
    pub fn camera_rig(view: &ViewParams) -> Self {
        let fwd = view.forward();
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(fwd);
        let srgb = |c: f32| c.powf(2.2);
        Lighting {
            key_dir: (-fwd * 0.75 + right * 0.55 + up * 0.65).normalize(),
            key_color: Vec3::new(1.05, 1.0, 0.95),
            fill_dir: (-fwd * 0.2 - right * 0.8 - up * 0.1).normalize(),
            fill_color: Vec3::new(0.22, 0.25, 0.30),
            ambient_sky: Vec3::new(0.30, 0.31, 0.33),
            ambient_ground: Vec3::new(0.12, 0.11, 0.10),
            fog_color: Vec3::ZERO,
            fog_near: 0.0,
            fog_far: 0.0,
            fog_max: 0.0,
            bg_top: Vec3::new(srgb(0.24), srgb(0.24), srgb(0.25)),
            bg_bottom: Vec3::new(srgb(0.07), srgb(0.07), srgb(0.075)),
        }
    }
}

/// One placed model for `Renderer::render_scene`.
pub struct Instance<'a> {
    pub model: &'a GpuModel,
    /// Model → world.
    pub transform: Mat4,
    /// Skip draws outside the view frustum.
    pub cull: bool,
}

/// Draw/cull counters of the last `render_scene`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SceneStats {
    pub instances: usize,
    pub instances_culled: usize,
    pub draws: usize,
    pub draws_culled: usize,
}

/// Colour (MSAA) + depth attachments for one output size.
pub struct RenderTargets {
    pub width: u32,
    pub height: u32,
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

impl RenderTargets {
    /// The (multisampled when MSAA) depth buffer, sampleable.
    pub fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth
    }
}

struct ObjectBuffer {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    capacity: usize,
}

/// Pipelines, layouts and shared resources for drawing models.
pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub sample_count: u32,
    pub bc: bool,
    material_layout: wgpu::BindGroupLayout,
    skin_layout: wgpu::BindGroupLayout,
    object_layout: wgpu::BindGroupLayout,
    pipelines: HashMap<PipelineKind, wgpu::RenderPipeline>,
    background: wgpu::RenderPipeline,
    frame_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    objects: Mutex<ObjectBuffer>,
    last_stats: Mutex<SceneStats>,
    pub(crate) sampler: wgpu::Sampler,
}

/// Most instances one frame can draw (`first_instance` packs the object
/// index in its upper 16 bits).
pub const MAX_INSTANCES: usize = 0xFFFF;

impl Renderer {
    /// `format` is the colour format of the final output (surface or
    /// capture texture); `sample_count` 1 or 4.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, sample_count: u32) -> Self {
        let device = gpu.device.clone();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("model.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("model.wgsl").into()),
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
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
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let storage_layout = |label| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            })
        };
        // Group 2: the model's bone palette; group 3: instance transforms.
        let skin_layout = storage_layout("skin");
        let object_layout = storage_layout("objects");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("model"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout), Some(&skin_layout), Some(&object_layout)],
            immediate_size: 0,
        });
        let multisample = wgpu::MultisampleState { count: sample_count, mask: !0, alpha_to_coverage_enabled: false };
        let vertex_layout = model::GpuVertex::layout();
        let make = |kind: PipelineKind| {
            let (cull, blend, depth_write) = match kind {
                PipelineKind::Opaque => (Some(wgpu::Face::Back), None, true),
                PipelineKind::Cutout | PipelineKind::Water => (None, None, true),
                PipelineKind::Blend => (None, Some(wgpu::BlendState::ALPHA_BLENDING), false),
            };
            let fs = if kind == PipelineKind::Water { "fs_water" } else { "fs_main" };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("model {kind:?}")),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    // WMB4 front faces are clockwise when the data is viewed
                    // right-handed (Y up, +Z forward, the character's left
                    // arm at +X): cross(b-a, c-a) opposes the vertex normals
                    // for 99.8% of pl0100's triangles.
                    front_face: wgpu::FrontFace::Cw,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    // Reversed-Z (camera.rs): nearer = larger depth.
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                // Cutouts (foliage, fences, hair) use alpha-to-coverage with MSAA.
                multisample: wgpu::MultisampleState {
                    alpha_to_coverage_enabled: kind == PipelineKind::Cutout && sample_count > 1,
                    ..multisample
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = [PipelineKind::Opaque, PipelineKind::Cutout, PipelineKind::Water, PipelineKind::Blend]
            .into_iter()
            .map(|k| (k, make(k)))
            .collect();
        let bg_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("background"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let background = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("background"),
            layout: Some(&bg_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("bg_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("bg_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("material"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let objects = Mutex::new(Self::object_buffer(&device, &object_layout, 64));
        Renderer {
            device,
            queue: gpu.queue.clone(),
            format,
            sample_count,
            bc: gpu.bc,
            material_layout,
            skin_layout,
            object_layout,
            pipelines,
            background,
            frame_buffer,
            frame_group,
            objects,
            last_stats: Mutex::new(SceneStats::default()),
            sampler,
        }
    }

    fn object_buffer(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, capacity: usize) -> ObjectBuffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("objects"),
            size: (capacity * std::mem::size_of::<ObjectData>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("objects"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        ObjectBuffer { buffer, bind_group, capacity }
    }

    pub(crate) fn material_layout(&self) -> &wgpu::BindGroupLayout {
        &self.material_layout
    }

    pub(crate) fn skin_layout(&self) -> &wgpu::BindGroupLayout {
        &self.skin_layout
    }

    pub fn create_targets(&self, width: u32, height: u32) -> RenderTargets {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let tex = |label, format, samples, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let msaa = (self.sample_count > 1)
            .then(|| tex("msaa colour", self.format, self.sample_count, rt).create_view(&Default::default()));
        // The effects pass samples the scene depth (soft particles).
        let depth = tex("depth", DEPTH_FORMAT, self.sample_count, rt | wgpu::TextureUsages::TEXTURE_BINDING)
            .create_view(&Default::default());
        RenderTargets { width, height, msaa, depth }
    }

    /// Records one frame of a single model at the origin, lit by the
    /// camera-following viewer rig (the model viewer's path).
    pub fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        targets: &RenderTargets,
        model: &GpuModel,
        camera: &OrbitCamera,
        options: &RenderOptions,
    ) {
        let aspect = targets.width as f32 / targets.height.max(1) as f32;
        let view = camera.view_params(aspect);
        let lighting = Lighting::camera_rig(&view);
        let inst = [Instance { model, transform: Mat4::IDENTITY, cull: false }];
        self.render_scene(encoder, output, targets, &view, &lighting, &inst, options);
    }

    /// Counters of the last `render_scene` call.
    pub fn last_stats(&self) -> SceneStats {
        *self.last_stats.lock().unwrap()
    }

    /// Records one frame: background gradient, then every visible draw of
    /// every instance (opaque, cutout, then blended), frustum-culled per
    /// instance and per draw where `Instance::cull` is set.
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        targets: &RenderTargets,
        view: &ViewParams,
        lighting: &Lighting,
        instances: &[Instance],
        options: &RenderOptions,
    ) {
        self.render_scene_fx(encoder, output, targets, view, lighting, instances, options, None);
    }

    /// `render_scene` plus an effects pass (`fx::FxPass::prepare` must have
    /// been called with the same list) drawn after the blended models.
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene_fx(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        targets: &RenderTargets,
        view: &ViewParams,
        lighting: &Lighting,
        instances: &[Instance],
        options: &RenderOptions,
        fx: Option<(&fx::FxPass, &fx::FxDrawList)>,
    ) {
        let view_proj = view.view_proj();
        self.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame_uniform(view_proj, view.eye, lighting, options, self.sample_count > 1)));

        // Culling and per-instance transforms.
        let frustum = Frustum::from_view_proj(view_proj);
        let mut stats = SceneStats::default();
        let mut objects = Vec::with_capacity(instances.len());
        // (instance, per-draw in-frustum mask) for every instance not culled whole;
        // the object index of entry k is k.
        let mut kept: Vec<(&Instance, Vec<bool>)> = Vec::with_capacity(instances.len());
        for inst in instances.iter().take(MAX_INSTANCES) {
            stats.instances += 1;
            let mask = if inst.cull {
                let m = &inst.transform;
                let whole = inst.model.bounds().is_none_or(|(lo, hi)| {
                    let (c, e) = camera::transform_aabb(m, lo, hi);
                    frustum.intersects_aabb(c, e)
                });
                if !whole {
                    stats.instances_culled += 1;
                    continue;
                }
                inst.model
                    .draw_bounds()
                    .iter()
                    .map(|&(lo, hi)| {
                        let (c, e) = camera::transform_aabb(m, lo, hi);
                        frustum.intersects_aabb(c, e)
                    })
                    .collect()
            } else {
                vec![true; inst.model.draws.len()]
            };
            for (d, &v) in inst.model.draws.iter().zip(&mask) {
                if d.visible {
                    if v {
                        stats.draws += 1;
                    } else {
                        stats.draws_culled += 1;
                    }
                }
            }
            let nrm = inst.transform.inverse().transpose();
            objects.push(ObjectData { world: inst.transform.to_cols_array_2d(), normal: nrm.to_cols_array_2d() });
            kept.push((inst, mask));
        }
        *self.last_stats.lock().unwrap() = stats;

        let mut ob = self.objects.lock().unwrap();
        if objects.len() > ob.capacity {
            *ob = Self::object_buffer(&self.device, &self.object_layout, objects.len().next_power_of_two());
        }
        if !objects.is_empty() {
            self.queue.write_buffer(&ob.buffer, 0, bytemuck::cast_slice(&objects));
        }

        let (color, resolve) = match &targets.msaa {
            Some(m) => (m, Some(output)),
            None => (output, None),
        };
        let with_fx = fx.is_some_and(|(_, l)| !l.is_empty());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("main"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                // Reversed-Z: clear to the far value 0.
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: if with_fx { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_pipeline(&self.background);
        pass.draw(0..3, 0..1);
        pass.set_bind_group(3, &ob.bind_group, &[]);
        for kind in [PipelineKind::Opaque, PipelineKind::Cutout, PipelineKind::Water, PipelineKind::Blend] {
            pass.set_pipeline(&self.pipelines[&kind]);
            for (obj, (inst, mask)) in kept.iter().enumerate() {
                inst.model.draw_object(&mut pass, kind, obj as u32, mask);
            }
        }
        drop(pass);
        // Effects: a second pass with read-only depth, which the particle
        // shader also samples for its soft fade.
        if let (true, Some((fx_pass, list))) = (with_fx, fx) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("effects"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            fx_pass.record(&mut pass, list);
        }
    }
}

fn frame_uniform(view_proj: Mat4, eye: Vec3, l: &Lighting, options: &RenderOptions, a2c: bool) -> FrameUniform {
    let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
    let fog_on = l.fog_far > l.fog_near && l.fog_max > 0.0;
    FrameUniform {
        view_proj: view_proj.to_cols_array_2d(),
        camera_pos: v4(eye, 1.0),
        key_dir: v4(l.key_dir, 0.0),
        key_color: v4(l.key_color, 0.0),
        fill_dir: v4(l.fill_dir, 0.0),
        fill_color: v4(l.fill_color, 0.0),
        ambient_sky: v4(l.ambient_sky, 0.0),
        ambient_ground: v4(l.ambient_ground, 0.0),
        options: [
            match options.debug {
                DebugView::Lit => 0.0,
                DebugView::Albedo => 1.0,
                DebugView::Normals => 2.0,
            },
            if options.flip_normal_green { 1.0 } else { 0.0 },
            if a2c { 1.0 } else { 0.0 },
            options.time,
        ],
        fog_color: v4(l.fog_color, if fog_on { 1.0 } else { 0.0 }),
        fog_params: [l.fog_near, l.fog_far.max(l.fog_near + 1e-3), l.fog_max, 0.0],
        bg_top: v4(l.bg_top, 0.0),
        bg_bottom: v4(l.bg_bottom, 0.0),
    }
}

/// Renders one model frame offscreen (viewer rig) and returns tightly packed RGBA8 (sRGB).
pub fn capture_frame(
    renderer: &Renderer,
    targets: &RenderTargets,
    model: &GpuModel,
    camera: &OrbitCamera,
    options: &RenderOptions,
) -> Result<Vec<u8>> {
    capture_with(renderer, targets, |enc, view| renderer.render(enc, view, targets, model, camera, options))
}

/// Renders a scene frame offscreen and returns tightly packed RGBA8 (sRGB).
pub fn capture_scene(
    renderer: &Renderer,
    targets: &RenderTargets,
    view: &ViewParams,
    lighting: &Lighting,
    instances: &[Instance],
    options: &RenderOptions,
) -> Result<Vec<u8>> {
    capture_with(renderer, targets, |enc, out| {
        renderer.render_scene(enc, out, targets, view, lighting, instances, options)
    })
}

/// `capture_scene` with an effects pass (see `Renderer::render_scene_fx`).
#[allow(clippy::too_many_arguments)]
pub fn capture_scene_fx(
    renderer: &Renderer,
    targets: &RenderTargets,
    view: &ViewParams,
    lighting: &Lighting,
    instances: &[Instance],
    options: &RenderOptions,
    fx: Option<(&fx::FxPass, &fx::FxDrawList)>,
) -> Result<Vec<u8>> {
    capture_with(renderer, targets, |enc, out| {
        renderer.render_scene_fx(enc, out, targets, view, lighting, instances, options, fx)
    })
}

fn capture_with(
    renderer: &Renderer,
    targets: &RenderTargets,
    record: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
) -> Result<Vec<u8>> {
    capture_views(renderer, targets.width, targets.height, |enc, srgb, _| record(enc, srgb))
}

/// Renders a `width` x `height` frame offscreen and returns tightly packed
/// RGBA8 (sRGB). `record` gets two views of the same texture: the sRGB one
/// (3D passes) and its non-sRGB variant (the gamma-space UI pass, `ui.rs`).
pub fn capture_views(
    renderer: &Renderer,
    w: u32,
    h: u32,
    record: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView, &wgpu::TextureView),
) -> Result<Vec<u8>> {
    assert_eq!(renderer.format, CAPTURE_FORMAT, "capture needs a renderer created with CAPTURE_FORMAT");
    let device = &renderer.device;
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[CAPTURE_FORMAT.remove_srgb_suffix()],
    });
    let padded = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: padded as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    let unorm = output.create_view(&wgpu::TextureViewDescriptor {
        format: Some(CAPTURE_FORMAT.remove_srgb_suffix()),
        ..Default::default()
    });
    record(&mut enc, &output.create_view(&Default::default()), &unorm);
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    renderer.queue.submit([enc.finish()]);
    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let data = slice.get_mapped_range()?;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in data.chunks(padded as usize).take(h as usize) {
        out.extend_from_slice(&row[..(w * 4) as usize]);
    }
    drop(data);
    readback.unmap();
    Ok(out)
}
