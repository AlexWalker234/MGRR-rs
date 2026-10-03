//! wgpu renderer for MGR:R models.
//!
//! DEVIATION: the original game renders with Direct3D 9 and the compiled
//! shaders in `GameData/shader.dat`; this crate re-expresses the look with
//! wgpu (DX12 / Vulkan) and hand-written WGSL (`model.wgsl`). See
//! `docs/render.md` for the pipeline overview and the shader mapping table.
//!
//! Scope so far: models with GPU skinning (bone palette per WMB bone set,
//! matrices supplied by the caller via `GpuModel::set_skin`; bind pose by
//! default), one forward pass with MSAA, block-compressed textures uploaded
//! as-is when the adapter supports BC (CPU-decoded otherwise).

pub mod camera;
pub mod material;
pub mod model;

pub use camera::OrbitCamera;
pub use model::{GpuModel, ModelStats};

use anyhow::{anyhow, Result};
use glam::{Mat4, Vec3};
use material::PipelineKind;
use std::collections::HashMap;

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
}

/// Colour (MSAA) + depth attachments for one output size.
pub struct RenderTargets {
    pub width: u32,
    pub height: u32,
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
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
    pipelines: HashMap<PipelineKind, wgpu::RenderPipeline>,
    background: wgpu::RenderPipeline,
    frame_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    pub(crate) sampler: wgpu::Sampler,
}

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
        // Group 2: the model's bone palette (read in the vertex shader).
        let skin_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skin"),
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
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("model"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout), Some(&skin_layout)],
            immediate_size: 0,
        });
        let multisample = wgpu::MultisampleState { count: sample_count, mask: !0, alpha_to_coverage_enabled: false };
        let vertex_layout = model::GpuVertex::layout();
        let make = |kind: PipelineKind| {
            let (cull, blend, depth_write) = match kind {
                PipelineKind::Opaque => (Some(wgpu::Face::Back), None, true),
                PipelineKind::Cutout => (None, None, true),
                PipelineKind::Blend => (None, Some(wgpu::BlendState::ALPHA_BLENDING), false),
            };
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
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample,
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = [PipelineKind::Opaque, PipelineKind::Cutout, PipelineKind::Blend]
            .into_iter()
            .map(|k| (k, make(k)))
            .collect();
        let bg_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("background"),
            bind_group_layouts: &[],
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
        Renderer {
            device,
            queue: gpu.queue.clone(),
            format,
            sample_count,
            bc: gpu.bc,
            material_layout,
            skin_layout,
            pipelines,
            background,
            frame_buffer,
            frame_group,
            sampler,
        }
    }

    pub(crate) fn material_layout(&self) -> &wgpu::BindGroupLayout {
        &self.material_layout
    }

    pub(crate) fn skin_layout(&self) -> &wgpu::BindGroupLayout {
        &self.skin_layout
    }

    pub fn create_targets(&self, width: u32, height: u32) -> RenderTargets {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let tex = |label, format, samples| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let msaa = (self.sample_count > 1)
            .then(|| tex("msaa colour", self.format, self.sample_count).create_view(&Default::default()));
        let depth = tex("depth", DEPTH_FORMAT, self.sample_count).create_view(&Default::default());
        RenderTargets { width, height, msaa, depth }
    }

    /// Records one frame: background gradient, then every visible draw of
    /// `model` (opaque, cutout, then blended).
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
        let view_proj = camera.proj(aspect) * camera.view();
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame_uniform(view_proj, camera, options)));

        let (view, resolve) = match &targets.msaa {
            Some(m) => (m, Some(output)),
            None => (output, None),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("main"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.background);
        pass.draw(0..3, 0..1);
        pass.set_bind_group(0, &self.frame_group, &[]);
        for kind in [PipelineKind::Opaque, PipelineKind::Cutout, PipelineKind::Blend] {
            pass.set_pipeline(&self.pipelines[&kind]);
            model.draw(&mut pass, kind);
        }
    }
}

fn frame_uniform(view_proj: Mat4, camera: &OrbitCamera, options: &RenderOptions) -> FrameUniform {
    // Lights follow the camera so turntables stay evenly lit: key from the
    // upper right of the viewer, cool fill from the left.
    let eye = camera.eye();
    let fwd = (camera.target - eye).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let key = (-fwd * 0.75 + right * 0.55 + up * 0.65).normalize();
    let fill = (-fwd * 0.2 - right * 0.8 - up * 0.1).normalize();
    let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
    FrameUniform {
        view_proj: view_proj.to_cols_array_2d(),
        camera_pos: v4(eye, 1.0),
        key_dir: v4(key, 0.0),
        key_color: [1.05, 1.0, 0.95, 0.0],
        fill_dir: v4(fill, 0.0),
        fill_color: [0.22, 0.25, 0.30, 0.0],
        ambient_sky: [0.30, 0.31, 0.33, 0.0],
        ambient_ground: [0.12, 0.11, 0.10, 0.0],
        options: [
            match options.debug {
                DebugView::Lit => 0.0,
                DebugView::Albedo => 1.0,
                DebugView::Normals => 2.0,
            },
            if options.flip_normal_green { 1.0 } else { 0.0 },
            0.0,
            0.0,
        ],
    }
}

/// Renders one frame offscreen and returns tightly packed RGBA8 (sRGB).
pub fn capture_frame(
    renderer: &Renderer,
    targets: &RenderTargets,
    model: &GpuModel,
    camera: &OrbitCamera,
    options: &RenderOptions,
) -> Result<Vec<u8>> {
    assert_eq!(renderer.format, CAPTURE_FORMAT, "capture needs a renderer created with CAPTURE_FORMAT");
    let device = &renderer.device;
    let (w, h) = (targets.width, targets.height);
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let padded = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: padded as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    renderer.render(&mut enc, &output.create_view(&Default::default()), targets, model, camera, options);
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
