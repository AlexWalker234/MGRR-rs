//! The effects pass, in gamma space like the game (D3D9 blends the effects
//! on the 8-bit back buffer): at the start of `PostProcess` (before the
//! colour filter) the frame is copied into an `Rgba8Unorm` canvas — the
//! sRGB → plain copy keeps the stored bytes, i.e. the game's gamma values —
//! the sprites, strips and screen-space flares are drawn into it with the
//! game's blend table (`0x016DFCF0`) and textures sampled raw (UNORM), and
//! the canvas is copied back. Depth is tested in the shader against the
//! scene depth (sample 0), which also drives the soft-particle fade
//! (`espshadersoftpt3d`: alpha × saturate((scene − particle) / range)).

use super::FxFrame;
use crate::render::{insert_shader, packed_layout};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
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

/// The canvas format: plain 8-bit, so blending happens on gamma values.
const CANVAS_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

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
        app.add_plugins(ExtractResourcePlugin::<FxFrame>::default());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<SpecializedRenderPipelines<FxPipeline>>()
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
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxKey {
    ribbon: bool,
    /// The game's blend index (`mgrr_fx::Blend::index`).
    blend: u8,
    ms_depth: bool,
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
            depth_stencil: None,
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

fn init_fx_pipeline(mut commands: Commands, device: Res<RenderDevice>) {
    let frame_layout = BindGroupLayoutDescriptor::new(
        "mgrr fx frame",
        &BindGroupLayoutEntries::single(ShaderStages::VERTEX_FRAGMENT, uniform_buffer_sized(false, NonZeroU64::new(std::mem::size_of::<FxUniform>() as u64))),
    );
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
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr fx"),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..default()
    });
    commands.insert_resource(FxPipeline { frame_layout, tex_layout, depth_layout, depth_layout_ms, sampler });
}

/// (texture, mask) of an effect batch.
type TexturePair = (AssetId<Image>, AssetId<Image>);

struct PreparedBatch {
    pipeline: CachedRenderPipelineId,
    tex_group: BindGroup,
    kind: FxKind,
    range: std::ops::Range<u32>,
}

/// Everything the effects pass draws for one view.
#[derive(Component)]
pub struct FxDraws {
    frame_group: BindGroup,
    depth_group: BindGroup,
    sprites: Option<Buffer>,
    ribbons: Option<Buffer>,
    batches: Vec<PreparedBatch>,
    canvas: Texture,
    canvas_view: TextureView,
    /// The frame before the effects (refraction source).
    scene: Texture,
    scene_view: TextureView,
    size: (u32, u32),
}

/// The game camera's views with what the fx pass needs.
type FxViews<'w, 's> = Query<'w, 's, (Entity, &'static ExtractedView, &'static Msaa, &'static ViewDepthStencilTexture, Option<&'static FxDraws>), With<crate::camera::GameCameraView>>;

#[allow(clippy::too_many_arguments)]
fn prepare_fx(
    mut commands: Commands,
    frame: Option<Res<FxFrame>>,
    pipeline: Option<Res<FxPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FxPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    views: FxViews,
) {
    let (Some(frame), Some(pipeline)) = (frame, pipeline) else { return };
    for (entity, view, msaa, depth, old) in &views {
        let ms_depth = msaa.samples() > 1;
        // Warm the common pipelines up front so a capture never waits on
        // one the first time an effect uses it.
        for blend in [0u8, 1, 2, 3] {
            for ribbon in [false, true] {
                pipelines.specialize(&cache, &pipeline, FxKey { ribbon, blend, ms_depth });
            }
        }
        if frame.batches.is_empty() {
            commands.entity(entity).remove::<FxDraws>();
            continue;
        }
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let (canvas, canvas_view, scene, scene_view) = match old {
            Some(d) if d.size == (w, h) => (d.canvas.clone(), d.canvas_view.clone(), d.scene.clone(), d.scene_view.clone()),
            _ => {
                let make = |label: &'static str, usage: TextureUsages| {
                    let t = device.create_texture(&TextureDescriptor {
                        label: Some(label),
                        size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: CANVAS_FORMAT,
                        usage,
                        view_formats: &[],
                    });
                    let v = t.create_view(&TextureViewDescriptor::default());
                    (t, v)
                };
                let (t, v) = make("mgrr fx canvas", TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST);
                let (st, sv) = make("mgrr fx scene", TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
                (t, v, st, sv)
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
        let vbuf = |label: &'static str, bytes: &[u8]| {
            (!bytes.is_empty()).then(|| device.create_buffer_with_data(&BufferInitDescriptor { label: Some(label), contents: bytes, usage: BufferUsages::VERTEX }))
        };
        let sprites = vbuf("mgrr fx sprites", bytemuck::cast_slice::<GpuFxSprite, u8>(&frame.sprites));
        let ribbons = vbuf("mgrr fx ribbons", bytemuck::cast_slice::<GpuRibbonVertex, u8>(&frame.ribbons));
        let tex_layout = cache.get_bind_group_layout(&pipeline.tex_layout);
        let mut groups: Vec<(TexturePair, BindGroup)> = Vec::new();
        let mut batches = Vec::with_capacity(frame.batches.len());
        for b in &frame.batches {
            let group = match groups.iter().find(|(k, _)| *k == (b.texture, b.mask)) {
                Some((_, g)) => g.clone(),
                None => {
                    let Some(t) = images.get(b.texture) else { continue };
                    let Some(m) = images.get(b.mask) else { continue };
                    let g = device.create_bind_group("mgrr fx texture", &tex_layout, &BindGroupEntries::sequential((&t.texture_view, &m.texture_view, &pipeline.sampler)));
                    groups.push(((b.texture, b.mask), g.clone()));
                    g
                }
            };
            let key = FxKey { ribbon: b.kind == FxKind::Ribbon, blend: b.blend, ms_depth };
            let id = pipelines.specialize(&cache, &pipeline, key);
            batches.push(PreparedBatch { pipeline: id, tex_group: group, kind: b.kind, range: b.range.clone() });
        }
        commands.entity(entity).insert(FxDraws { frame_group, depth_group, sprites, ribbons, batches, canvas, canvas_view, scene, scene_view, size: (w, h) });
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
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &draws.frame_group, &[]);
        pass.set_bind_group(2, &draws.depth_group, &[]);
        for b in &draws.batches {
            let Some(p) = cache.get_render_pipeline(b.pipeline) else { continue };
            pass.set_pipeline(p);
            pass.set_bind_group(1, &b.tex_group, &[]);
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
    }
    encoder.copy_texture_to_texture(draws.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}
