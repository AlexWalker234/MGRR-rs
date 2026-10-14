//! The effects pass, in gamma space like the game (D3D9 blends the effects
//! on the 8-bit back buffer): at the start of `PostProcess` (before the
//! colour filter) the frame is copied into an `Rgba8Unorm` canvas — the
//! sRGB → plain copy keeps the stored bytes, i.e. the game's gamma values —
//! the effects are drawn into it with the game's blend table (`0x016DFCF0`)
//! and textures sampled raw (UNORM), and the canvas is copied back.
//!
//! Effect objects whose draw type is translated run the game's own shaders
//! (`esp_render`): one draw each, depth-tested in hardware against a copy of
//! the scene depth (`fx_depth.wgsl`, which also writes the view distance
//! the soft-particle shaders read). The rest (strips, bursts, screen-space
//! flares, draw types not translated) use the stand-in `fx.wgsl`, which
//! tests the scene depth (sample 0) itself.

use super::esp_render::{EspDraw, EspPrograms, EspTex, EspVertex, SLOTS};
use super::FxFrame;
use crate::render::{insert_shader, packed_layout};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::view::{ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mgrr_render::fx::FxKind;
use std::num::NonZeroU64;

const FX_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a20");
const FX_SHADER_MS: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a21");
const FX_DEPTH_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a22");
const FX_DEPTH_SHADER_MS: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a23");

/// The canvas format: plain 8-bit, so blending happens on gamma values.
const CANVAS_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// The effects' depth target (the scene depth copied by `fx_depth.wgsl`).
const FX_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;
/// The view distance the game's soft-particle shaders read.
const FX_DISTANCE_FORMAT: TextureFormat = TextureFormat::R16Float;
/// Bytes of one draw's constants (dynamic uniform offset stride).
const SLOT_BYTES: u64 = (SLOTS * 16) as u64;

/// One sprite (instance data, 96 bytes; `fx.wgsl` `SpriteIn`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuFxSprite {
    pub position: [f32; 3],
    pub rotation: f32,
    pub size: [f32; 2],
    pub pivot: [f32; 2],
    pub color: [f32; 4],
    /// UV of the top-left and bottom-right corners.
    pub uv: [f32; 4],
    /// x = soft range (m, 0 = off), y = mask mode (0 none, 1 replace, 2
    /// multiply), z = 1 for screen space, w unused.
    pub params: [f32; 4],
    /// Flare source (world), w = 1 when present (occlusion test).
    pub source: [f32; 4],
    /// World right / up of an oriented quad (w = 1); camera-facing when w = 0.
    pub axis_x: [f32; 4],
    pub axis_y: [f32; 4],
}

/// One strip vertex (`fx.wgsl` `RibbonIn`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuRibbonVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    /// y = mask mode (`MaskMode::shader_value`: 3 = shimmer), w = shimmer rate.
    pub params: [f32; 4],
}

/// `FxFrame` uniform of `fx.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FxUniform {
    pub view_proj: [[f32; 4]; 4],
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub cam_pos: [f32; 4],
    /// x = near plane (reversed-Z: view distance = near / depth).
    pub depth_params: [f32; 4],
}

impl FxUniform {
    /// From the camera (Bevy's reversed-Z infinite projection: clip z = near / view distance).
    pub fn new(cam: &GlobalTransform, clip_from_view: Mat4) -> Self {
        let world_from_view = cam.to_matrix();
        let view_proj = clip_from_view * world_from_view.inverse();
        let right = cam.right().as_vec3();
        let up = cam.up().as_vec3();
        let eye = cam.translation();
        FxUniform {
            view_proj: view_proj.to_cols_array_2d(),
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            depth_params: [clip_from_view.w_axis.z, 0.0, 0.0, 0.0],
        }
    }
}

impl ExtractResource<RenderApp> for FxFrame {
    type Source = FxFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

pub struct FxRenderPlugin;

impl Plugin for FxRenderPlugin {
    fn build(&self, app: &mut App) {
        let src = include_str!("fx.wgsl");
        insert_shader(app, &FX_SHADER, Shader::from_wgsl(src.replace("DEPTH_TEXTURE_TYPE", "texture_depth_2d"), "embedded://mgrr_game/fx/fx.wgsl"));
        insert_shader(app, &FX_SHADER_MS, Shader::from_wgsl(src.replace("DEPTH_TEXTURE_TYPE", "texture_depth_multisampled_2d"), "embedded://mgrr_game/fx/fx_ms.wgsl"));
        let dsrc = include_str!("fx_depth.wgsl");
        insert_shader(app, &FX_DEPTH_SHADER, Shader::from_wgsl(dsrc.replace("DEPTH_TEXTURE_TYPE", "texture_depth_2d"), "embedded://mgrr_game/fx/fx_depth.wgsl"));
        insert_shader(app, &FX_DEPTH_SHADER_MS, Shader::from_wgsl(dsrc.replace("DEPTH_TEXTURE_TYPE", "texture_depth_multisampled_2d"), "embedded://mgrr_game/fx/fx_depth_ms.wgsl"));
        app.add_plugins((ExtractResourcePlugin::<FxFrame>::default(), ExtractResourcePlugin::<EspPrograms>::default()));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<SpecializedRenderPipelines<FxPipeline>>()
            .init_resource::<SpecializedRenderPipelines<EspPipeline>>()
            .init_resource::<SpecializedRenderPipelines<DepthCopyPipeline>>()
            .init_resource::<EspMeshes>()
            .add_systems(RenderStartup, init_fx_pipeline)
            .add_systems(Render, prepare_fx.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, fx_pass.in_set(Core3dSystems::PostProcess).before(crate::render::filter::filter_pass));
    }
}

#[derive(Resource)]
pub struct FxPipeline {
    frame_layout: BindGroupLayoutDescriptor,
    tex_layout: BindGroupLayoutDescriptor,
    depth_layout: BindGroupLayoutDescriptor,
    depth_layout_ms: BindGroupLayoutDescriptor,
    sampler: Sampler,
    /// Repeating sampler of the ribbons.
    wrap: Sampler,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxKey {
    ribbon: bool,
    /// The game's blend index (`mgrr_fx::Blend::index`).
    blend: u8,
    ms_depth: bool,
}

/// The effects' depth state: the stand-in pass tests depth itself (always
/// passes here); the game's shaders test reversed Z (`D3DCMP_LESSEQUAL`).
fn depth_state(test: bool) -> DepthStencilState {
    DepthStencilState {
        format: FX_DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(if test { CompareFunction::GreaterEqual } else { CompareFunction::Always }),
        stencil: StencilState::default(),
        bias: DepthBiasState::default(),
    }
}

/// D3D9 blend state of the game's table `0x016DFCF0` (src, dst, op);
/// alpha keeps the destination (the frame's alpha holds shader masks).
fn blend_state(index: u8) -> Option<BlendState> {
    use BlendFactor as F;
    use BlendOperation as O;
    let c = |src, dst, op| BlendComponent { src_factor: src, dst_factor: dst, operation: op };
    let color = match index {
        0 => c(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
        1 => c(F::SrcAlpha, F::One, O::Add),
        2 => c(F::SrcAlpha, F::One, O::ReverseSubtract),
        3 => c(F::Dst, F::OneMinusSrcAlpha, O::Add),
        // D3D9 ignores the factors for MIN / MAX, as wgpu requires One / One.
        4 => c(F::One, F::One, O::Max),
        5 => c(F::OneMinusDst, F::OneMinusSrcAlpha, O::Add),
        6 => c(F::One, F::OneMinusSrcAlpha, O::Add),
        // DEVIATION: the D3D blend factor of 7 / 8 is not traced (white).
        7 => c(F::Dst, F::Zero, O::Add),
        8 => c(F::One, F::One, O::Min),
        9 => return None,
        10 => c(F::Dst, F::One, O::Add),
        _ => c(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
    };
    Some(BlendState { color, alpha: BlendComponent { src_factor: F::Zero, dst_factor: F::One, operation: O::Add } })
}

impl SpecializedRenderPipeline for FxPipeline {
    type Key = FxKey;

    fn specialize(&self, key: FxKey) -> RenderPipelineDescriptor {
        let shader = if key.ms_depth { FX_SHADER_MS } else { FX_SHADER };
        let buffer = if key.ribbon {
            packed_layout(VertexStepMode::Vertex, [VertexFormat::Float32x3, VertexFormat::Float32x2, VertexFormat::Float32x4, VertexFormat::Float32x4])
        } else {
            packed_layout(
                VertexStepMode::Instance,
                [
                    VertexFormat::Float32x3,
                    VertexFormat::Float32,
                    VertexFormat::Float32x2,
                    VertexFormat::Float32x2,
                    VertexFormat::Float32x4,
                    VertexFormat::Float32x4,
                    VertexFormat::Float32x4,
                    VertexFormat::Float32x4,
                    VertexFormat::Float32x4,
                    VertexFormat::Float32x4,
                ],
            )
        };
        RenderPipelineDescriptor {
            label: Some(format!("mgrr fx {} blend {}", if key.ribbon { "ribbon" } else { "sprite" }, key.blend).into()),
            layout: vec![self.frame_layout.clone(), self.tex_layout.clone(), if key.ms_depth { self.depth_layout_ms.clone() } else { self.depth_layout.clone() }],
            vertex: VertexState {
                shader: shader.clone(),
                entry_point: Some(if key.ribbon { "vs_ribbon" } else { "vs_sprite" }.into()),
                buffers: vec![buffer],
                ..default()
            },
            primitive: PrimitiveState { cull_mode: None, ..default() },
            depth_stencil: Some(depth_state(false)),
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                shader,
                entry_point: Some("fs_main".into()),
                targets: vec![Some(ColorTargetState { format: CANVAS_FORMAT, blend: blend_state(key.blend), write_mask: ColorWrites::COLOR })],
                ..default()
            }),
            ..default()
        }
    }
}

/// The translated effect shaders' pipelines.
#[derive(Resource)]
pub struct EspPipeline {
    consts_layout: BindGroupLayoutDescriptor,
    tex_layout: BindGroupLayoutDescriptor,
    wrap: Sampler,
    clamp: Sampler,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct EspKey {
    shader: Handle<Shader>,
    blend: u8,
    ztest: bool,
    /// 0 = the object's quad; 13 = mesh 13 (four single-attribute
    /// streams); 15 / 16 = mesh 15 with the variant's offsets.
    layout: u8,
}

/// Vertex buffers of a layout (`EspKey::layout`).
fn esp_buffers(layout: u8) -> Vec<VertexBufferLayout> {
    let h4 = |loc: u32, off: u64| VertexAttribute { format: VertexFormat::Float16x4, offset: off, shader_location: loc };
    match layout {
        // Points: one instance (a 4-vertex strip) per particle.
        12 => (0..2).map(|l| VertexBufferLayout { array_stride: 8, step_mode: VertexStepMode::Instance, attributes: vec![h4(l, 0)] }).collect(),
        13 => (0..4).map(|l| VertexBufferLayout { array_stride: 8, step_mode: VertexStepMode::Vertex, attributes: vec![h4(l, 0)] }).collect(),
        15 | 16 => {
            let v = if layout == 15 { 0 } else { 1 };
            let l = mgrr_fx::esp_multi::layout(0x5E, v);
            let attributes = l.iter().enumerate().filter_map(|(i, a)| a.map(|(_, off)| h4(i as u32, off as u64))).collect();
            vec![VertexBufferLayout { array_stride: 32, step_mode: VertexStepMode::Vertex, attributes }]
        }
        _ => vec![packed_layout(VertexStepMode::Vertex, [VertexFormat::Float32x4, VertexFormat::Float32x2, VertexFormat::Float32x4])],
    }
}

impl SpecializedRenderPipeline for EspPipeline {
    type Key = EspKey;

    fn specialize(&self, key: EspKey) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some(format!("mgrr esp blend {} z {} layout {}", key.blend, key.ztest, key.layout).into()),
            layout: vec![self.consts_layout.clone(), self.tex_layout.clone()],
            vertex: VertexState {
                shader: key.shader.clone(),
                entry_point: Some("vertex".into()),
                buffers: esp_buffers(key.layout),
                ..default()
            },
            primitive: PrimitiveState {
                topology: if key.layout == 12 { PrimitiveTopology::TriangleStrip } else { PrimitiveTopology::TriangleList },
                cull_mode: None,
                ..default()
            },
            depth_stencil: Some(depth_state(key.ztest)),
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                shader: key.shader,
                entry_point: Some("fragment".into()),
                targets: vec![Some(ColorTargetState { format: CANVAS_FORMAT, blend: blend_state(key.blend), write_mask: ColorWrites::COLOR })],
                ..default()
            }),
            ..default()
        }
    }
}

/// The depth copy (`fx_depth.wgsl`).
#[derive(Resource)]
pub struct DepthCopyPipeline {
    layout: BindGroupLayoutDescriptor,
    layout_ms: BindGroupLayoutDescriptor,
}

impl SpecializedRenderPipeline for DepthCopyPipeline {
    type Key = bool;

    fn specialize(&self, ms: bool) -> RenderPipelineDescriptor {
        let shader = if ms { FX_DEPTH_SHADER_MS } else { FX_DEPTH_SHADER };
        RenderPipelineDescriptor {
            label: Some("mgrr fx depth copy".into()),
            layout: vec![if ms { self.layout_ms.clone() } else { self.layout.clone() }],
            vertex: VertexState { shader: shader.clone(), entry_point: Some("vs".into()), ..default() },
            primitive: PrimitiveState::default(),
            depth_stencil: Some(DepthStencilState {
                format: FX_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                shader,
                entry_point: Some("fs".into()),
                targets: vec![Some(ColorTargetState { format: FX_DISTANCE_FORMAT, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}

fn init_fx_pipeline(mut commands: Commands, device: Res<RenderDevice>) {
    let frame_size = NonZeroU64::new(std::mem::size_of::<FxUniform>() as u64);
    let frame_layout = BindGroupLayoutDescriptor::new("mgrr fx frame", &BindGroupLayoutEntries::single(ShaderStages::VERTEX_FRAGMENT, uniform_buffer_sized(false, frame_size)));
    let tex_layout = BindGroupLayoutDescriptor::new(
        "mgrr fx texture",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (texture_2d(TextureSampleType::Float { filterable: true }), texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering)),
        ),
    );
    let scene_tex = texture_2d(TextureSampleType::Float { filterable: true });
    // Group 2: the scene depth and a copy of the frame before the effects
    // (the shimmer family refracts it: `g_Sampler1`, the frame buffer).
    let depth_layout = BindGroupLayoutDescriptor::new("mgrr fx depth", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_depth_2d(), scene_tex)));
    let depth_layout_ms = BindGroupLayoutDescriptor::new("mgrr fx depth ms", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_depth_2d_multisampled(), scene_tex)));
    let make_sampler = |label: &'static str, mode: AddressMode| {
        device.create_sampler(&SamplerDescriptor {
            label: Some(label),
            address_mode_u: mode,
            address_mode_v: mode,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..default()
        })
    };
    let fx_sampler = make_sampler("mgrr fx", AddressMode::ClampToEdge);
    let wrap = make_sampler("mgrr fx wrap", AddressMode::Repeat);
    commands.insert_resource(FxPipeline { frame_layout, tex_layout, depth_layout, depth_layout_ms, sampler: fx_sampler, wrap });

    let consts_layout = BindGroupLayoutDescriptor::new(
        "mgrr esp constants",
        &BindGroupLayoutEntries::single(ShaderStages::VERTEX_FRAGMENT, uniform_buffer_sized(true, NonZeroU64::new(SLOT_BYTES))),
    );
    let t = || texture_2d(TextureSampleType::Float { filterable: true });
    let s = || sampler(SamplerBindingType::Filtering);
    let esp_tex_layout = BindGroupLayoutDescriptor::new("mgrr esp textures", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (t(), s(), t(), s(), t(), s(), t(), s())));
    commands.insert_resource(EspPipeline {
        consts_layout,
        tex_layout: esp_tex_layout,
        wrap: make_sampler("mgrr esp wrap", AddressMode::Repeat),
        clamp: make_sampler("mgrr esp clamp", AddressMode::ClampToEdge),
    });
    let ub = || uniform_buffer_sized(false, frame_size);
    commands.insert_resource(DepthCopyPipeline {
        layout: BindGroupLayoutDescriptor::new("mgrr fx depth copy", &BindGroupLayoutEntries::sequential(ShaderStages::VERTEX_FRAGMENT, (texture_depth_2d(), ub()))),
        layout_ms: BindGroupLayoutDescriptor::new("mgrr fx depth copy ms", &BindGroupLayoutEntries::sequential(ShaderStages::VERTEX_FRAGMENT, (texture_depth_2d_multisampled(), ub()))),
    });
}

/// Textures and address modes of a translated draw.
type EspTexKey = ([Option<EspTex>; 4], [bool; 4]);

/// (texture, mask) of an effect batch.
type TexturePair = (AssetId<Image>, AssetId<Image>);

struct PreparedBatch {
    pipeline: CachedRenderPipelineId,
    tex_group: BindGroup,
    kind: FxKind,
    range: std::ops::Range<u32>,
}

/// One draw of a translated effect shader.
struct PreparedEsp {
    /// (mesh, stream per vertex slot, index count) of a multi-particle draw.
    mesh: Option<(u8, [usize; 4], u32)>,
    pipeline: CachedRenderPipelineId,
    tex_group: BindGroup,
    offset: u32,
    first_vertex: u32,
    vertex_count: u32,
}

enum Prepared {
    Legacy(PreparedBatch),
    Esp(Vec<PreparedEsp>),
}

/// Everything the effects pass draws for one view.
#[derive(Component)]
pub struct FxDraws {
    frame_group: BindGroup,
    depth_group: BindGroup,
    sprites: Option<Buffer>,
    ribbons: Option<Buffer>,
    esp_vertices: Option<Buffer>,
    /// The static multi-particle meshes (shared).
    meshes: EspMeshes,
    esp_consts_group: Option<BindGroup>,
    batches: Vec<Prepared>,
    canvas: Texture,
    canvas_view: TextureView,
    /// The frame before the effects (refraction source).
    scene: Texture,
    scene_view: TextureView,
    /// The depth copy and the view distance (`fx_depth.wgsl`).
    fx_depth_view: TextureView,
    distance_view: TextureView,
    copy_pipeline: CachedRenderPipelineId,
    copy_group: BindGroup,
    size: (u32, u32),
}

/// The game camera's views with what the fx pass needs.
type FxViews<'w, 's> = Query<'w, 's, (Entity, &'static ExtractedView, &'static Msaa, &'static ViewDepthStencilTexture, Option<&'static FxDraws>), With<crate::camera::GameCameraView>>;

#[allow(clippy::too_many_arguments)]
fn prepare_fx(
    mut commands: Commands,
    frame: Option<Res<FxFrame>>,
    pipeline: Option<Res<FxPipeline>>,
    esp_pipeline: Option<Res<EspPipeline>>,
    copy: Option<Res<DepthCopyPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FxPipeline>>,
    mut esp_pipelines: ResMut<SpecializedRenderPipelines<EspPipeline>>,
    mut copy_pipelines: ResMut<SpecializedRenderPipelines<DepthCopyPipeline>>,
    mut meshes: ResMut<EspMeshes>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    views: FxViews,
) {
    let (Some(frame), Some(pipeline), Some(esp_pipeline), Some(copy)) = (frame, pipeline, esp_pipeline, copy) else { return };
    for (entity, view, msaa, depth, old) in &views {
        let ms_depth = msaa.samples() > 1;
        // Warm the common pipelines up front so a capture never waits on
        // one the first time an effect uses it.
        for blend in [0u8, 1, 2, 3] {
            for ribbon in [false, true] {
                pipelines.specialize(&cache, &pipeline, FxKey { ribbon, blend, ms_depth });
            }
        }
        let copy_pipeline = copy_pipelines.specialize(&cache, &copy, ms_depth);
        if frame.batches.is_empty() {
            commands.entity(entity).remove::<FxDraws>();
            continue;
        }
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let make = |label: &'static str, format: TextureFormat, usage: TextureUsages| {
            let t = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            });
            let v = t.create_view(&TextureViewDescriptor::default());
            (t, v)
        };
        let (canvas, canvas_view, scene, scene_view, fx_depth_view, distance_view) = match old {
            Some(d) if d.size == (w, h) => (d.canvas.clone(), d.canvas_view.clone(), d.scene.clone(), d.scene_view.clone(), d.fx_depth_view.clone(), d.distance_view.clone()),
            _ => {
                let (t, v) = make("mgrr fx canvas", CANVAS_FORMAT, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST);
                let (st, sv) = make("mgrr fx scene", CANVAS_FORMAT, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
                let (_, dv) = make("mgrr fx depth copy", FX_DEPTH_FORMAT, TextureUsages::RENDER_ATTACHMENT);
                let (_, lv) = make("mgrr fx distance", FX_DISTANCE_FORMAT, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING);
                (t, v, st, sv, dv, lv)
            }
        };
        let mut uniform = frame.uniform;
        uniform.depth_params[1] = w as f32;
        uniform.depth_params[2] = h as f32;
        let frame_buf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr fx frame"), contents: bytemuck::bytes_of(&uniform), usage: BufferUsages::UNIFORM });
        let frame_group = device.create_bind_group("mgrr fx frame", &cache.get_bind_group_layout(&pipeline.frame_layout), &BindGroupEntries::single(frame_buf.as_entire_binding()));
        let depth_view = depth.texture().create_view(&TextureViewDescriptor { label: Some("mgrr fx depth"), aspect: TextureAspect::DepthOnly, ..default() });
        let depth_layout = if ms_depth { &pipeline.depth_layout_ms } else { &pipeline.depth_layout };
        let depth_group = device.create_bind_group("mgrr fx depth", &cache.get_bind_group_layout(depth_layout), &BindGroupEntries::sequential((&depth_view, &scene_view)));
        let copy_layout = if ms_depth { &copy.layout_ms } else { &copy.layout };
        let copy_group = device.create_bind_group("mgrr fx depth copy", &cache.get_bind_group_layout(copy_layout), &BindGroupEntries::sequential((&depth_view, frame_buf.as_entire_binding())));
        let vbuf = |label: &'static str, bytes: &[u8]| {
            (!bytes.is_empty()).then(|| device.create_buffer_with_data(&BufferInitDescriptor { label: Some(label), contents: bytes, usage: BufferUsages::VERTEX }))
        };
        let sprites = vbuf("mgrr fx sprites", bytemuck::cast_slice::<GpuFxSprite, u8>(&frame.sprites));
        let ribbons = vbuf("mgrr fx ribbons", bytemuck::cast_slice::<GpuRibbonVertex, u8>(&frame.ribbons));
        let esp_vertices = vbuf("mgrr esp vertices", bytemuck::cast_slice::<EspVertex, u8>(&frame.esp_vertices));
        // The translated draws' constants, one 512-byte block each.
        let esp_consts_group = (!frame.esp_draws.is_empty()).then(|| {
            let mut bytes: Vec<u8> = Vec::with_capacity(frame.esp_draws.len() * SLOT_BYTES as usize);
            for d in &frame.esp_draws {
                let mut c = d.consts;
                // Point sprites: the target's pixel size.
                if let Some(i) = d.program.slots.iter().position(|(n, _)| n == super::esp_render::POINT_TARGET) {
                    c[i] = [1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0];
                }
                bytes.extend_from_slice(bytemuck::cast_slice(&c));
            }
            let buf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr esp constants"), contents: &bytes, usage: BufferUsages::UNIFORM });
            device.create_bind_group(
                "mgrr esp constants",
                &cache.get_bind_group_layout(&esp_pipeline.consts_layout),
                &BindGroupEntries::single(BufferBinding { buffer: &buf, offset: 0, size: NonZeroU64::new(SLOT_BYTES) }),
            )
        });
        let tex_layout = cache.get_bind_group_layout(&pipeline.tex_layout);
        let esp_tex_layout = cache.get_bind_group_layout(&esp_pipeline.tex_layout);
        let mut groups: Vec<((TexturePair, bool), BindGroup)> = Vec::new();
        let mut esp_groups: Vec<(EspTexKey, BindGroup)> = Vec::new();
        let mut batches = Vec::with_capacity(frame.batches.len());
        for b in &frame.batches {
            if b.esp {
                let mut draws = Vec::with_capacity(b.range.len());
                for i in b.range.clone() {
                    let d: &EspDraw = &frame.esp_draws[i as usize];
                    let key = (d.textures, d.clamp);
                    let group = match esp_groups.iter().find(|(k, _)| *k == key) {
                        Some((_, g)) => g.clone(),
                        None => {
                            let mut views: Vec<&TextureView> = Vec::with_capacity(4);
                            let mut ok = true;
                            let white = images.get(b.mask);
                            for t in d.textures {
                                let v = match t {
                                    Some(EspTex::Image(id)) => images.get(id).map(|g| &g.texture_view),
                                    Some(EspTex::Depth) => Some(&distance_view),
                                    Some(EspTex::Frame) => Some(&scene_view),
                                    None => white.map(|g| &g.texture_view),
                                };
                                match v {
                                    Some(v) => views.push(v),
                                    None => ok = false,
                                }
                            }
                            if !ok {
                                continue;
                            }
                            let smp = |k: usize| if d.clamp[k] { &esp_pipeline.clamp } else { &esp_pipeline.wrap };
                            let g = device.create_bind_group(
                                "mgrr esp textures",
                                &esp_tex_layout,
                                &BindGroupEntries::sequential((views[0], smp(0), views[1], smp(1), views[2], smp(2), views[3], smp(3))),
                            );
                            esp_groups.push((key, g.clone()));
                            g
                        }
                    };
                    let layout = match d.mesh {
                        Some((15, v, _)) => 15 + (v & 1),
                        Some((m, _, _)) => m,
                        None => 0,
                    };
                    if let Some((m, _, _)) = d.mesh {
                        meshes.ensure(m, &device);
                    }
                    let id = esp_pipelines.specialize(&cache, &esp_pipeline, EspKey { shader: d.program.shader.clone(), blend: d.blend, ztest: d.ztest, layout });
                    let streams = d.mesh.map(|(m, v, n)| {
                        let order = mgrr_fx::esp_multi::layout(d.program.draw_type, v);
                        let s: [usize; 4] = std::array::from_fn(|i| order[i].map_or(0, |(s, _)| s));
                        (m, s, n)
                    });
                    draws.push(PreparedEsp { pipeline: id, tex_group: group, offset: i * SLOT_BYTES as u32, first_vertex: d.first_vertex, vertex_count: d.vertex_count, mesh: streams });
                }
                batches.push(Prepared::Esp(draws));
                continue;
            }
            // Ribbons (strips, tiled quads, model stand-ins) repeat their UVs
            // (scrolls and tiling run past 1); sprites clamp to their frame.
            let wrap = b.kind == FxKind::Ribbon;
            let group = match groups.iter().find(|(k, _)| *k == ((b.texture, b.mask), wrap)) {
                Some((_, g)) => g.clone(),
                None => {
                    let Some(t) = images.get(b.texture) else { continue };
                    let Some(m) = images.get(b.mask) else { continue };
                    let smp = if wrap { &pipeline.wrap } else { &pipeline.sampler };
                    let g = device.create_bind_group("mgrr fx texture", &tex_layout, &BindGroupEntries::sequential((&t.texture_view, &m.texture_view, smp)));
                    groups.push((((b.texture, b.mask), wrap), g.clone()));
                    g
                }
            };
            let key = FxKey { ribbon: b.kind == FxKind::Ribbon, blend: b.blend, ms_depth };
            let id = pipelines.specialize(&cache, &pipeline, key);
            batches.push(Prepared::Legacy(PreparedBatch { pipeline: id, tex_group: group, kind: b.kind, range: b.range.clone() }));
        }
        commands.entity(entity).insert(FxDraws {
            frame_group,
            depth_group,
            sprites,
            ribbons,
            esp_vertices,
            meshes: meshes.clone(),
            esp_consts_group,
            batches,
            canvas,
            canvas_view,
            scene,
            scene_view,
            fx_depth_view,
            distance_view,
            copy_pipeline,
            copy_group,
            size: (w, h),
        });
    }
}

pub fn fx_pass(view: ViewQuery<(&ViewTarget, &FxDraws)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, draws) = view.into_inner();
    if draws.batches.is_empty() {
        return;
    }
    let size = Extent3d { width: draws.size.0, height: draws.size.1, depth_or_array_layers: 1 };
    let post = target.post_process_write();
    let encoder = ctx.command_encoder();
    // The scene depth → our depth target and view distance.
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr fx depth copy"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &draws.distance_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Default::default()), store: StoreOp::Store },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &draws.fx_depth_view,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(p) = cache.get_render_pipeline(draws.copy_pipeline) {
            pass.set_pipeline(p);
            pass.set_bind_group(0, &draws.copy_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    // sRGB → plain copy keeps the bytes (the game's gamma values).
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draws.canvas.as_image_copy(), size);
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draws.scene.as_image_copy(), size);
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr effects"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &draws.canvas_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &draws.fx_depth_view,
                depth_ops: Some(Operations { load: LoadOp::Load, store: StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for b in &draws.batches {
            match b {
                Prepared::Legacy(b) => {
                    let Some(p) = cache.get_render_pipeline(b.pipeline) else { continue };
                    pass.set_pipeline(p);
                    pass.set_bind_group(0, &draws.frame_group, &[]);
                    pass.set_bind_group(1, &b.tex_group, &[]);
                    pass.set_bind_group(2, &draws.depth_group, &[]);
                    match b.kind {
                        FxKind::Sprites => {
                            let Some(buf) = &draws.sprites else { continue };
                            pass.set_vertex_buffer(0, (**buf).slice(..));
                            pass.draw(0..6, b.range.clone());
                        }
                        FxKind::Ribbon => {
                            let Some(buf) = &draws.ribbons else { continue };
                            pass.set_vertex_buffer(0, (**buf).slice(..));
                            pass.draw(b.range.clone(), 0..1);
                        }
                    }
                }
                Prepared::Esp(list) => {
                    let Some(cg) = &draws.esp_consts_group else { continue };
                    for d in list {
                        let Some(p) = cache.get_render_pipeline(d.pipeline) else { continue };
                        pass.set_pipeline(p);
                        pass.set_bind_group(0, cg, &[d.offset]);
                        pass.set_bind_group(1, &d.tex_group, &[]);
                        match d.mesh {
                            Some((m, streams, n)) => {
                                let Some(g) = draws.meshes.0.get(&m) else { continue };
                                if g.streams.len() == 1 {
                                    pass.set_vertex_buffer(0, (*g.streams[0]).slice(..));
                                } else {
                                    for (slot, &s) in streams.iter().enumerate() {
                                        pass.set_vertex_buffer(slot as u32, (*g.streams[s.min(g.streams.len() - 1)]).slice(..));
                                    }
                                }
                                if m == 12 {
                                    pass.draw(0..4, 0..n.min(g.index_count));
                                } else {
                                    pass.set_index_buffer((*g.indices).slice(..), IndexFormat::Uint16);
                                    pass.draw_indexed(0..n.min(g.index_count), 0, 0..1);
                                }
                            }
                            None => {
                                let Some(vb) = &draws.esp_vertices else { continue };
                                pass.set_vertex_buffer(0, (**vb).slice(..));
                                pass.draw(d.first_vertex..d.first_vertex + d.vertex_count, 0..1);
                            }
                        }
                    }
                }
            }
        }
    }
    encoder.copy_texture_to_texture(draws.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}

/// GPU buffers of a static multi-particle mesh (`esp_multi::MultiMesh`).
#[derive(Clone)]
pub struct GpuMesh {
    streams: Vec<Buffer>,
    indices: Buffer,
    index_count: u32,
}

/// The multi-particle meshes uploaded so far (render world).
#[derive(Resource, Clone, Default)]
pub struct EspMeshes(std::collections::HashMap<u8, GpuMesh>);

impl EspMeshes {
    fn ensure(&mut self, id: u8, device: &RenderDevice) {
        if self.0.contains_key(&id) {
            return;
        }
        let Some(m) = mgrr_fx::esp_multi::MultiMesh::by_id(id) else { return };
        let streams = m
            .streams
            .iter()
            .map(|s| device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr esp mesh"), contents: bytemuck::cast_slice(s), usage: BufferUsages::VERTEX }))
            .collect();
        // Points (mesh 12) have no indices: one per particle.
        let idx: Vec<u16> = if m.indices.is_empty() { (0..m.particles as u16).collect() } else { m.indices.clone() };
        let indices = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr esp mesh indices"), contents: bytemuck::cast_slice(&idx), usage: BufferUsages::INDEX });
        self.0.insert(id, GpuMesh { streams, indices, index_count: idx.len() as u32 });
    }
}