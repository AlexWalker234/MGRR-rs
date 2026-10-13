//! 2D UI pass: textured, coloured quads in the game's 1280x720 layout space.
//!
//! The game draws every UI primitive (`cUIPrimWork`, `0x00CCBA80`) as
//! screen-space quads in a 1280x720 virtual screen with D3D9 blend states
//! picked per primitive: alpha (SRCALPHA, INVSRCALPHA), additive (SRCALPHA,
//! ONE), subtractive (reverse-subtract) or opaque. `uibaseshader.pso`
//! reinterprets the texture per primitive (RGBA / luminance-as-alpha /
//! alpha-only) and multiplies the vertex colour. We do the same with one
//! WGSL shader (`ui.wgsl`); the 1280x720 space is scaled uniformly to the
//! output and centred (letter/pillar-boxed for other aspect ratios).
//!
//! DEVIATION: D3D9 blends in gamma space; we keep that by rendering into a
//! non-sRGB view of the (sRGB) target, so colours and blending match the
//! game's 8-bit maths rather than linear-light blending.

use crate::model::{upload_dds, ModelStats};
use crate::Renderer;
use mgrr_formats::dds::Dds;
use std::collections::HashMap;
use std::ops::Range;

/// The layout space every UID is authored in.
pub const UI_WIDTH: f32 = 1280.0;
pub const UI_HEIGHT: f32 = 720.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVertex {
    /// Layout pixels (0..1280, 0..720, y down).
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    /// Straight-alpha RGBA in the game's gamma space.
    pub color: [f32; 4],
    /// `UiTexMode` as f32.
    pub mode: f32,
    /// Texture coordinate of the red channel (`uicustomobj*`: `uv` plus the
    /// node's red offset, `g_RedOffset`); `uv` for the base program.
    pub uv_red: [f32; 2],
}

/// Which of the game's UI shader programs draws a primitive
/// (`cUIPrimWork+0x0C`, render `0x00CCBA80`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiProgram {
    /// `uibaseshader` (draw mode 0): texture mode, vertex colour.
    #[default]
    Base,
    /// `uicustomobjshader` (mode 5, `cUIEx0501` strips): base + red channel
    /// sampled at `uv_red`, alpha × the screen-pixel grid texture
    /// (`grid_tex_01.wtb`, scanlines).
    Grid,
    /// `uicustomobjlightshader` (mode 7, `cUIEx0501` with the no-grid flag):
    /// base + red channel at `uv_red`.
    Light,
}

impl UiProgram {
    pub fn as_f32(self) -> f32 {
        match self {
            UiProgram::Base => 0.0,
            UiProgram::Grid => 1.0,
            UiProgram::Light => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiBlend {
    /// SRCALPHA, INVSRCALPHA.
    Alpha,
    /// SRCALPHA, ONE.
    Additive,
    /// dst - src * srcalpha (D3DBLENDOP_REVSUBTRACT).
    Subtract,
    /// ONE, INVSRCALPHA (premultiplied sources such as decoded movies).
    Premultiplied,
    Opaque,
}

impl UiBlend {
    /// UID blend field (`cUIPrimWork+0x70`): 0 alpha, 1 additive, 2 subtractive.
    pub fn from_uid(v: u32) -> UiBlend {
        match v {
            1 => UiBlend::Additive,
            2 => UiBlend::Subtract,
            0xFFFF_FFFF => UiBlend::Opaque,
            _ => UiBlend::Alpha,
        }
    }
}

/// How the shader reads the texture (`cUIPrimWork+0xE0`, `0x00FCEC90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiTexMode {
    #[default]
    Rgba,
    /// White, alpha = (r + g + b) / 3.
    LumaAlpha,
    /// White, alpha = texture alpha.
    AlphaOnly,
}

impl UiTexMode {
    pub fn from_uid(v: u32) -> UiTexMode {
        match v {
            1 => UiTexMode::LumaAlpha,
            2 => UiTexMode::AlphaOnly,
            _ => UiTexMode::Rgba,
        }
    }

    fn as_f32(self) -> f32 {
        match self {
            UiTexMode::Rgba => 0.0,
            UiTexMode::LumaAlpha => 1.0,
            UiTexMode::AlphaOnly => 2.0,
        }
    }
}

/// Handle of a texture uploaded to a `UiPass` (0 = white).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct UiTexture(pub u32);

impl UiTexture {
    pub const WHITE: UiTexture = UiTexture(0);
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiBatch {
    pub texture: UiTexture,
    pub blend: UiBlend,
    pub program: UiProgram,
    /// Vertex range (6 vertices per quad).
    pub range: Range<u32>,
    /// Scissor rectangle in layout space (x, y, w, h): render state `0xB`
    /// of `0x00CCBA80`, which sets `0x00F98510` to the rectangle a
    /// `cUIDrawMask` stored in `0x01DC2CF0` (`0x00CFB4D0`).
    pub scissor: Option<[f32; 4]>,
}

/// One frame's quads, in submission order.
#[derive(Debug, Clone, Default)]
pub struct UiDrawList {
    pub vertices: Vec<UiVertex>,
    pub batches: Vec<UiBatch>,
    /// Scissor applied to the quads pushed from now on (`set_scissor`).
    pub scissor: Option<[f32; 4]>,
}

/// A quad: corners in order top-left, top-right, bottom-left, bottom-right
/// (the game's vertex order, `0x00CAF060`).
#[derive(Debug, Clone, Copy)]
pub struct UiQuad {
    pub corners: [[f32; 2]; 4],
    pub uvs: [[f32; 2]; 4],
    pub colors: [[f32; 4]; 4],
}

impl UiDrawList {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.batches.clear();
        self.scissor = None;
    }

    /// Clips the quads pushed from now on to `rect` (layout space x, y, w,
    /// h), or stops clipping (`None`).
    pub fn set_scissor(&mut self, rect: Option<[f32; 4]>) {
        self.scissor = rect;
    }

    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }

    pub fn quad_count(&self) -> usize {
        self.vertices.len() / 6
    }

    pub fn push(&mut self, texture: UiTexture, blend: UiBlend, mode: UiTexMode, q: &UiQuad) {
        self.push_program(texture, blend, mode, UiProgram::Base, q, [0.0, 0.0]);
    }

    /// `push` for any program; `red_offset` (UV units) is added to the red
    /// channel's texture coordinate of the `uicustomobj*` programs.
    pub fn push_program(&mut self, texture: UiTexture, blend: UiBlend, mode: UiTexMode, program: UiProgram, q: &UiQuad, red_offset: [f32; 2]) {
        let start = self.vertices.len() as u32;
        // Triangles (0, 1, 2), (1, 3, 2) as the game's index buffer.
        for i in [0usize, 1, 2, 1, 3, 2] {
            let uv = q.uvs[i];
            self.vertices.push(UiVertex { pos: q.corners[i], uv, color: q.colors[i], mode: mode.as_f32(), uv_red: [uv[0] + red_offset[0], uv[1] + red_offset[1]] });
        }
        let end = self.vertices.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.texture == texture && b.blend == blend && b.program == program && b.scissor == self.scissor && b.range.end == start => b.range.end = end,
            _ => self.batches.push(UiBatch { texture, blend, program, range: start..end, scissor: self.scissor }),
        }
    }

    /// Axis-aligned rectangle helper.
    pub fn rect(&mut self, texture: UiTexture, blend: UiBlend, mode: UiTexMode, rect: [f32; 4], uv: [f32; 4], color: [f32; 4]) {
        let [x, y, w, h] = rect;
        let [u0, v0, u1, v1] = uv;
        self.push(
            texture,
            blend,
            mode,
            &UiQuad {
                corners: [[x, y], [x + w, y], [x, y + h], [x + w, y + h]],
                uvs: [[u0, v0], [u1, v0], [u0, v1], [u1, v1]],
                colors: [color; 4],
            },
        );
    }
}

struct UiTex {
    texture: Option<wgpu::Texture>,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    size: [u32; 2],
}

/// Pipelines, textures and buffers of the UI pass.
pub struct UiPass {
    pipelines: HashMap<(UiBlend, UiProgram), wgpu::RenderPipeline>,
    uniform: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Point / repeat sampler of the grid texture (screen-pixel tiling).
    grid_sampler: wgpu::Sampler,
    /// Group 2: the `uicustomobjshader` grid texture (white until `set_grid`).
    grid_group: wgpu::BindGroup,
    textures: Vec<UiTex>,
    vertices: wgpu::Buffer,
    capacity: u64,
    /// Target size of the last `prepare` (scissor rectangles).
    size: [u32; 2],
    /// Colour format the pass renders to (the target's non-sRGB variant).
    pub format: wgpu::TextureFormat,
}

impl UiPass {
    pub fn new(r: &Renderer) -> UiPass {
        let device = &r.device;
        let format = r.format.remove_srgb_suffix();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()),
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui frame"),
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
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui texture"),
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&frame_layout), Some(&tex_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        const ATTRS: [wgpu::VertexAttribute; 5] =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32, 4 => Float32x2];
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<UiVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        };
        // Destination alpha is preserved (captures stay opaque).
        let keep_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let colour = |src, dst, operation| wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: src, dst_factor: dst, operation },
            alpha: keep_alpha,
        };
        use wgpu::{BlendFactor as F, BlendOperation as O};
        let make = |blend: UiBlend, program: UiProgram| {
            let state = match blend {
                UiBlend::Alpha => colour(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
                UiBlend::Additive => colour(F::SrcAlpha, F::One, O::Add),
                UiBlend::Subtract => colour(F::SrcAlpha, F::One, O::ReverseSubtract),
                UiBlend::Premultiplied => colour(F::One, F::OneMinusSrcAlpha, O::Add),
                UiBlend::Opaque => colour(F::One, F::Zero, O::Add),
            };
            let constants = [("PROGRAM", program.as_f32() as f64)];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("ui {blend:?} {program:?}")),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone())],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(state), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mut pipelines = HashMap::new();
        for b in [UiBlend::Alpha, UiBlend::Additive, UiBlend::Subtract, UiBlend::Premultiplied, UiBlend::Opaque] {
            for p in [UiProgram::Base, UiProgram::Grid, UiProgram::Light] {
                pipelines.insert((b, p), make(b, p));
            }
        }
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui frame"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // The grid texture is point-sampled and repeats (`0x00FD20A0`).
        let grid_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui grid"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let capacity = 1 << 16;
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui vertices"),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let white = crate::model::solid_texture(r, [255, 255, 255, 255], false);
        let make_group = |view: &wgpu::TextureView, s: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui texture"),
                layout: &tex_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(s) },
                ],
            })
        };
        let group = make_group(&white, &sampler);
        let grid_group = make_group(&white, &grid_sampler);
        UiPass {
            pipelines,
            uniform,
            frame_group,
            tex_layout,
            sampler,
            grid_sampler,
            grid_group,
            textures: vec![UiTex { texture: None, view: white, group, size: [1, 1] }],
            vertices,
            capacity,
            size: [1, 1],
            format,
        }
    }

    fn group(&self, r: &Renderer, view: &wgpu::TextureView, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
        r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui texture"),
            layout: &self.tex_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }

    /// Uses texture `id` (`core/coreui.dtt` `grid_tex_01.wtb`) as the grid of
    /// the `Grid` program.
    pub fn set_grid(&mut self, r: &Renderer, id: UiTexture) {
        if let Some(t) = self.textures.get(id.0 as usize) {
            self.grid_group = self.group(r, &t.view, &self.grid_sampler);
        }
    }

    /// Uploads a DDS (BC as-is where supported, else CPU-decoded), sampled
    /// without sRGB conversion.
    pub fn add_dds(&mut self, r: &Renderer, dds: &Dds) -> Option<UiTexture> {
        let view = upload_dds(r, dds, false, &mut ModelStats::default())?;
        let group = self.group(r, &view, &self.sampler);
        self.textures.push(UiTex { texture: None, view, group, size: [dds.width, dds.height] });
        Some(UiTexture(self.textures.len() as u32 - 1))
    }

    /// Uploads straight RGBA8 pixels (`width * height * 4` bytes).
    pub fn add_rgba(&mut self, r: &Renderer, width: u32, height: u32, rgba: &[u8]) -> UiTexture {
        let texture = r.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui rgba"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = self.group(r, &view, &self.sampler);
        self.textures.push(UiTex { texture: Some(texture), view, group, size: [width, height] });
        let id = UiTexture(self.textures.len() as u32 - 1);
        self.update_rgba(r, id, rgba);
        id
    }

    /// Replaces the pixels of a texture made by `add_rgba` (same size).
    pub fn update_rgba(&self, r: &Renderer, id: UiTexture, rgba: &[u8]) {
        let Some(t) = self.textures.get(id.0 as usize) else { return };
        let Some(texture) = &t.texture else { return };
        let [w, h] = t.size;
        if rgba.len() < (w * h * 4) as usize {
            return;
        }
        r.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &rgba[..(w * h * 4) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    pub fn texture_size(&self, id: UiTexture) -> Option<[u32; 2]> {
        self.textures.get(id.0 as usize).map(|t| t.size)
    }

    /// Layout-space → NDC transform for an output of `width` x `height`:
    /// uniform scale, centred.
    pub fn viewport_transform(width: u32, height: u32) -> [f32; 4] {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let s = (w / UI_WIDTH).min(h / UI_HEIGHT);
        let (ox, oy) = ((w - UI_WIDTH * s) * 0.5, (h - UI_HEIGHT * s) * 0.5);
        [2.0 * s / w, -2.0 * s / h, 2.0 * ox / w - 1.0, 1.0 - 2.0 * oy / h]
    }

    /// A layout-space rectangle (x, y, w, h) in target pixels, clamped to
    /// the target (`0x00F98510` takes the rounded rectangle).
    pub fn scissor_pixels(rect: [f32; 4], size: [u32; 2]) -> [u32; 4] {
        let t = Self::viewport_transform(size[0], size[1]);
        let (sw, sh) = (size[0] as f32, size[1] as f32);
        let px = |x: f32, y: f32| (((x * t[0] + t[2]) + 1.0) * 0.5 * sw, (1.0 - (y * t[1] + t[3])) * 0.5 * sh);
        let (x0, y0) = px(rect[0], rect[1]);
        let (x1, y1) = px(rect[0] + rect[2], rect[1] + rect[3]);
        let x0 = x0.round().clamp(0.0, sw) as u32;
        let y0 = y0.round().clamp(0.0, sh) as u32;
        let x1 = x1.round().clamp(0.0, sw) as u32;
        let y1 = y1.round().clamp(0.0, sh) as u32;
        [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
    }

    /// The frame uniform: the transform, then the target size.
    pub fn frame_uniform(width: u32, height: u32) -> [f32; 8] {
        let t = Self::viewport_transform(width, height);
        [t[0], t[1], t[2], t[3], width.max(1) as f32, height.max(1) as f32, 0.0, 0.0]
    }

    /// Uploads the transform and the list's vertices.
    pub fn prepare(&mut self, r: &Renderer, list: &UiDrawList, width: u32, height: u32) {
        r.queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&Self::frame_uniform(width, height)));
        self.size = [width.max(1), height.max(1)];
        let bytes: &[u8] = bytemuck::cast_slice(&list.vertices);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.vertices = r.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ui vertices"),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            r.queue.write_buffer(&self.vertices, 0, bytes);
        }
    }

    /// Records the list (after `prepare`) into `pass`.
    pub fn record<'p>(&'p self, pass: &mut wgpu::RenderPass<'p>, list: &UiDrawList) {
        if list.batches.is_empty() {
            return;
        }
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(2, &self.grid_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let mut clipped = false;
        for b in &list.batches {
            let group = &self.textures.get(b.texture.0 as usize).unwrap_or(&self.textures[0]).group;
            match b.scissor {
                Some(rect) => {
                    let [x, y, w, h] = Self::scissor_pixels(rect, self.size);
                    if w == 0 || h == 0 {
                        continue;
                    }
                    pass.set_scissor_rect(x, y, w, h);
                    clipped = true;
                }
                None if clipped => {
                    pass.set_scissor_rect(0, 0, self.size[0], self.size[1]);
                    clipped = false;
                }
                None => {}
            }
            pass.set_pipeline(&self.pipelines[&(b.blend, b.program)]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(b.range.clone(), 0..1);
        }
        if clipped {
            pass.set_scissor_rect(0, 0, self.size[0], self.size[1]);
        }
    }

    /// Prepares and draws `list` onto `view` (a non-sRGB view of the target),
    /// clearing it first when `clear` is set.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        r: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        list: &UiDrawList,
        clear: Option<wgpu::Color>,
    ) {
        self.prepare(r, list, width, height);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.record(&mut pass, list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_transform() {
        // 16:9 output: the layout fills it exactly.
        let t = UiPass::viewport_transform(1920, 1080);
        let ndc = |x: f32, y: f32| (x * t[0] + t[2], y * t[1] + t[3]);
        assert!((ndc(0.0, 0.0).0 + 1.0).abs() < 1e-6 && (ndc(0.0, 0.0).1 - 1.0).abs() < 1e-6);
        assert!((ndc(1280.0, 720.0).0 - 1.0).abs() < 1e-6 && (ndc(1280.0, 720.0).1 + 1.0).abs() < 1e-6);
        // 4:3 is narrower than 16:9: bars at the top and bottom.
        let t = UiPass::viewport_transform(1024, 768);
        let y0 = t[3];
        assert!(y0 < 1.0 && y0 > 0.0);
    }

    #[test]
    fn batches_merge() {
        let mut l = UiDrawList::default();
        l.rect(UiTexture(1), UiBlend::Alpha, UiTexMode::Rgba, [0.0, 0.0, 10.0, 10.0], [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        l.rect(UiTexture(1), UiBlend::Alpha, UiTexMode::LumaAlpha, [0.0, 0.0, 10.0, 10.0], [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        l.rect(UiTexture(1), UiBlend::Additive, UiTexMode::Rgba, [0.0, 0.0, 10.0, 10.0], [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        assert_eq!(l.batches.len(), 2);
        assert_eq!(l.batches[0].range, 0..12);
        assert_eq!(l.quad_count(), 3);
    }
}
