//! Particle and ribbon pass (effects, sword trails).
//!
//! Sprites are drawn as instanced camera-facing quads (one instance per
//! particle, six vertices generated in the vertex shader), ribbons as
//! plain triangle lists. Both test depth (reversed-Z) without writing it,
//! after the scene's opaque/cutout/water/blend draws, inside the same pass.
//! The caller builds an `FxDrawList` (batches already in draw order:
//! alpha-blended back to front, then additive) and calls
//! `FxPass::prepare` before `Renderer::render_scene_fx`.

use crate::camera::ViewParams;
use crate::model::{upload_dds, ModelStats};
use crate::{Lighting, RenderTargets, Renderer, DEPTH_FORMAT};
use mgrr_formats::dds::Dds;
use std::collections::HashMap;
use std::ops::Range;

/// One particle (instance data, 48 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSprite {
    pub position: [f32; 3],
    /// In-plane rotation, radians.
    pub rotation: f32,
    /// Width, height (metres).
    pub size: [f32; 2],
    /// Pivot in UV units.
    pub pivot: [f32; 2],
    /// Linear RGBA tint.
    pub color: [f32; 4],
}

/// One ribbon vertex (36 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuRibbonVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FxBlend {
    Additive,
    Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxKind {
    Sprites,
    Ribbon,
}

/// A run of sprites or ribbon vertices sharing texture + blend.
#[derive(Debug, Clone)]
pub struct FxBatch {
    pub kind: FxKind,
    pub blend: FxBlend,
    /// From `FxPass::texture_group`.
    pub group: usize,
    /// Instance range (sprites) or vertex range (ribbons).
    pub range: Range<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct FxDrawList {
    pub sprites: Vec<GpuSprite>,
    pub ribbon_vertices: Vec<GpuRibbonVertex>,
    pub batches: Vec<FxBatch>,
}

impl FxDrawList {
    pub fn clear(&mut self) {
        self.sprites.clear();
        self.ribbon_vertices.clear();
        self.batches.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FxUniform {
    view_proj: [[f32; 4]; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_pos: [f32; 4],
    fog_color: [f32; 4],
    fog_params: [f32; 4],
    depth_params: [f32; 4],
}

struct DynBuffer {
    buffer: wgpu::Buffer,
    capacity: u64,
}

impl DynBuffer {
    fn new(device: &wgpu::Device, label: &str, capacity: u64) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        DynBuffer { buffer, capacity }
    }

    fn write(&mut self, r: &Renderer, label: &str, data: &[u8]) {
        if data.len() as u64 > self.capacity {
            *self = DynBuffer::new(&r.device, label, (data.len() as u64).next_power_of_two());
        }
        if !data.is_empty() {
            r.queue.write_buffer(&self.buffer, 0, data);
        }
    }
}

pub struct FxPass {
    sprite: HashMap<FxBlend, wgpu::RenderPipeline>,
    ribbon: HashMap<FxBlend, wgpu::RenderPipeline>,
    uniform: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    depth_group: Option<wgpu::BindGroup>,
    sampler: wgpu::Sampler,
    sprites: DynBuffer,
    ribbons: DynBuffer,
    /// Uploaded texture frames by key (`None` = failed to decode).
    views: HashMap<u64, Option<wgpu::TextureView>>,
    white: wgpu::TextureView,
    groups: Vec<wgpu::BindGroup>,
    group_of: HashMap<(u64, Option<u64>), usize>,
}

impl FxPass {
    pub fn new(r: &Renderer) -> FxPass {
        let device = &r.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fx.wgsl"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("fx.wgsl")
                    .replace(
                        "DEPTH_TEXTURE_TYPE",
                        if r.sample_count > 1 { "texture_depth_multisampled_2d" } else { "texture_depth_2d" },
                    )
                    .into(),
            ),
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx frame"),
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
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx texture"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx scene depth"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: r.sample_count > 1,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fx"),
            bind_group_layouts: &[Some(&frame_layout), Some(&tex_layout), Some(&depth_layout)],
            immediate_size: 0,
        });
        const SPRITE_ATTRS: [wgpu::VertexAttribute; 5] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x2, 3 => Float32x2, 4 => Float32x4];
        const RIBBON_ATTRS: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];
        let sprite_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuSprite>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &SPRITE_ATTRS,
        };
        let ribbon_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuRibbonVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &RIBBON_ATTRS,
        };
        let make = |vs: &str, buffer: &wgpu::VertexBufferLayout, blend: FxBlend| {
            let (fs, state) = match blend {
                FxBlend::Additive => (
                    "fs_add",
                    wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    },
                ),
                FxBlend::Alpha => ("fs_alpha", wgpu::BlendState::ALPHA_BLENDING),
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("fx {vs} {blend:?}")),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(buffer.clone())],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: r.sample_count, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: r.format,
                        blend: Some(state),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let blends = [FxBlend::Additive, FxBlend::Alpha];
        let sprite = blends.iter().map(|&b| (b, make("vs_sprite", &sprite_layout, b))).collect();
        let ribbon = blends.iter().map(|&b| (b, make("vs_ribbon", &ribbon_layout, b))).collect();
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fx frame"),
            size: std::mem::size_of::<FxUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fx frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fx"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let white = crate::model::solid_texture(r, [255, 255, 255, 255], true);
        FxPass {
            sprite,
            ribbon,
            uniform,
            frame_group,
            tex_layout,
            depth_layout,
            depth_group: None,
            sampler,
            sprites: DynBuffer::new(device, "fx sprites", 1 << 16),
            ribbons: DynBuffer::new(device, "fx ribbons", 1 << 16),
            views: HashMap::new(),
            white,
            groups: Vec::new(),
            group_of: HashMap::new(),
        }
    }

    fn view(&mut self, r: &Renderer, key: u64, load: &mut dyn FnMut(u64) -> Option<Vec<u8>>) -> Option<wgpu::TextureView> {
        if let Some(v) = self.views.get(&key) {
            return v.clone();
        }
        let v = load(key).and_then(|bytes| {
            let dds = Dds::parse(&bytes).ok()?;
            upload_dds(r, &dds, true, &mut ModelStats::default())
        });
        if v.is_none() {
            log::warn!("fx texture {key:#x} could not be loaded");
        }
        self.views.insert(key, v.clone());
        v
    }

    /// Bind group for (texture, optional mask texture); `load` returns the
    /// DDS bytes of a texture key the first time it is needed.
    pub fn texture_group(
        &mut self,
        r: &Renderer,
        texture: u64,
        mask: Option<u64>,
        load: &mut dyn FnMut(u64) -> Option<Vec<u8>>,
    ) -> Option<usize> {
        if let Some(&g) = self.group_of.get(&(texture, mask)) {
            return Some(g);
        }
        let t = self.view(r, texture, load)?;
        let m = match mask {
            Some(k) => self.view(r, k, load).unwrap_or_else(|| self.white.clone()),
            None => self.white.clone(),
        };
        let group = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fx texture"),
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&t) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&m) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        self.groups.push(group);
        let g = self.groups.len() - 1;
        self.group_of.insert((texture, mask), g);
        Some(g)
    }

    /// Uploads the frame uniform and the list's buffers.
    pub fn prepare(&mut self, r: &Renderer, targets: &RenderTargets, view: &ViewParams, lighting: &Lighting, list: &FxDrawList) {
        self.depth_group = Some(r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fx scene depth"),
            layout: &self.depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(targets.depth_view()),
            }],
        }));
        let v = view.view;
        // Camera right / up in world space = first two rows of the view rotation.
        let right = glam::Vec3::new(v.x_axis.x, v.y_axis.x, v.z_axis.x);
        let up = glam::Vec3::new(v.x_axis.y, v.y_axis.y, v.z_axis.y);
        let fog_on = lighting.fog_far > lighting.fog_near && lighting.fog_max > 0.0;
        let c = lighting.fog_color;
        let u = FxUniform {
            view_proj: view.view_proj().to_cols_array_2d(),
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            cam_pos: [view.eye.x, view.eye.y, view.eye.z, 1.0],
            fog_color: [c.x, c.y, c.z, if fog_on { 1.0 } else { 0.0 }],
            fog_params: [lighting.fog_near, lighting.fog_far.max(lighting.fog_near + 1e-3), lighting.fog_max, 0.0],
            // Reversed infinite projection: clip.z = near (w_axis.z of the projection).
            depth_params: [view.proj.w_axis.z, 0.0, 0.0, 0.0],
        };
        r.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        self.sprites.write(r, "fx sprites", bytemuck::cast_slice(&list.sprites));
        self.ribbons.write(r, "fx ribbons", bytemuck::cast_slice(&list.ribbon_vertices));
    }

    /// Records the list's batches (call inside the scene pass, after `prepare`).
    pub(crate) fn record<'p>(&'p self, pass: &mut wgpu::RenderPass<'p>, list: &FxDrawList) {
        let Some(depth) = &self.depth_group else { return };
        if list.batches.is_empty() {
            return;
        }
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(2, depth, &[]);
        for b in &list.batches {
            let Some(group) = self.groups.get(b.group) else { continue };
            pass.set_bind_group(1, group, &[]);
            match b.kind {
                FxKind::Sprites => {
                    pass.set_pipeline(&self.sprite[&b.blend]);
                    pass.set_vertex_buffer(0, self.sprites.buffer.slice(..));
                    pass.draw(0..6, b.range.clone());
                }
                FxKind::Ribbon => {
                    pass.set_pipeline(&self.ribbon[&b.blend]);
                    pass.set_vertex_buffer(0, self.ribbons.buffer.slice(..));
                    pass.draw(b.range.clone(), 0..1);
                }
            }
        }
    }
}
