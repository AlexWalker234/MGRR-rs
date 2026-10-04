//! The effects pass in Bevy's `Core3d` schedule (port of `mgrr-render`'s
//! `FxPass`): after the main transparent pass it draws this frame's sprites
//! (instanced quads, six vertices generated in the shader) and ribbons into
//! the view's MSAA colour target, testing the scene depth read-only and
//! sampling it for the soft fade (`fx.wgsl`).

use super::{FxBatch, FxFrame};
use crate::render::{insert_shader, packed_layout};
use bevy::core_pipeline::core_3d::main_transparent_pass_3d;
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
use mgrr_render::fx::{FxBlend, FxKind, GpuRibbonVertex, GpuSprite};
use mgrr_render::Lighting;
use std::num::NonZeroU64;

const FX_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a20");
const FX_SHADER_MS: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a21");

/// `FxFrame` uniform of `fx.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FxUniform {
    pub view_proj: [[f32; 4]; 4],
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub cam_pos: [f32; 4],
    pub fog_color: [f32; 4],
    pub fog_params: [f32; 4],
    pub depth_params: [f32; 4],
}

impl FxUniform {
    /// From the camera (Bevy's reversed-Z infinite projection: clip z = near / view distance).
    pub fn new(cam: &GlobalTransform, clip_from_view: Mat4, l: &Lighting) -> Self {
        let world_from_view = cam.to_matrix();
        let view_proj = clip_from_view * world_from_view.inverse();
        let right = cam.right().as_vec3();
        let up = cam.up().as_vec3();
        let eye = cam.translation();
        let fog_on = l.fog_far > l.fog_near && l.fog_max > 0.0;
        let c = l.fog_color;
        FxUniform {
            view_proj: view_proj.to_cols_array_2d(),
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            fog_color: [c.x, c.y, c.z, if fog_on { 1.0 } else { 0.0 }],
            fog_params: [l.fog_near, l.fog_far.max(l.fog_near + 1e-3), l.fog_max, 0.0],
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
            .add_systems(Core3d, fx_pass.in_set(Core3dSystems::MainPass).after(main_transparent_pass_3d));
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
    additive: bool,
    format: TextureFormat,
    samples: u32,
}

impl SpecializedRenderPipeline for FxPipeline {
    type Key = FxKey;

    fn specialize(&self, key: FxKey) -> RenderPipelineDescriptor {
        let ms = key.samples > 1;
        let shader = if ms { FX_SHADER_MS } else { FX_SHADER };
        let buffer = if key.ribbon {
            packed_layout(VertexStepMode::Vertex, [VertexFormat::Float32x3, VertexFormat::Float32x2, VertexFormat::Float32x4])
        } else {
            packed_layout(
                VertexStepMode::Instance,
                [VertexFormat::Float32x3, VertexFormat::Float32, VertexFormat::Float32x2, VertexFormat::Float32x2, VertexFormat::Float32x4],
            )
        };
        let (fs, blend) = if key.additive {
            (
                "fs_add",
                BlendState {
                    color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                    alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                },
            )
        } else {
            ("fs_alpha", BlendState::ALPHA_BLENDING)
        };
        RenderPipelineDescriptor {
            label: Some(format!("mgrr fx {} {}", if key.ribbon { "ribbon" } else { "sprite" }, if key.additive { "add" } else { "alpha" }).into()),
            layout: vec![self.frame_layout.clone(), self.tex_layout.clone(), if ms { self.depth_layout_ms.clone() } else { self.depth_layout.clone() }],
            vertex: VertexState {
                shader: shader.clone(),
                entry_point: Some(if key.ribbon { "vs_ribbon" } else { "vs_sprite" }.into()),
                buffers: vec![buffer],
                ..default()
            },
            primitive: PrimitiveState { cull_mode: None, ..default() },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                // Reversed-Z.
                depth_compare: Some(CompareFunction::Greater),
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState { count: key.samples, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(FragmentState {
                shader,
                entry_point: Some(fs.into()),
                targets: vec![Some(ColorTargetState { format: key.format, blend: Some(blend), write_mask: ColorWrites::ALL })],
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
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let depth_layout = BindGroupLayoutDescriptor::new("mgrr fx depth", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_depth_2d()));
    let depth_layout_ms = BindGroupLayoutDescriptor::new("mgrr fx depth ms", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_depth_2d_multisampled()));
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
}

#[allow(clippy::too_many_arguments)]
fn prepare_fx(
    mut commands: Commands,
    frame: Option<Res<FxFrame>>,
    pipeline: Option<Res<FxPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FxPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    views: Query<(Entity, &ExtractedView, &Msaa, &ViewDepthStencilTexture), With<crate::camera::GameCameraView>>,
) {
    let (Some(frame), Some(pipeline)) = (frame, pipeline) else { return };
    for (entity, view, msaa, depth) in &views {
        if frame.batches.is_empty() {
            commands.entity(entity).remove::<FxDraws>();
            continue;
        }
        let samples = msaa.samples();
        let frame_buf = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("mgrr fx frame"),
            contents: bytemuck::bytes_of(&frame.uniform),
            usage: BufferUsages::UNIFORM,
        });
        let frame_group = device.create_bind_group("mgrr fx frame", &cache.get_bind_group_layout(&pipeline.frame_layout), &BindGroupEntries::single(frame_buf.as_entire_binding()));
        let depth_view = depth.texture().create_view(&TextureViewDescriptor { label: Some("mgrr fx depth"), aspect: TextureAspect::DepthOnly, ..default() });
        let depth_layout = if samples > 1 { &pipeline.depth_layout_ms } else { &pipeline.depth_layout };
        let depth_group = device.create_bind_group("mgrr fx depth", &cache.get_bind_group_layout(depth_layout), &BindGroupEntries::single(&depth_view));
        let vbuf = |label: &'static str, bytes: &[u8]| {
            (!bytes.is_empty()).then(|| device.create_buffer_with_data(&BufferInitDescriptor { label: Some(label), contents: bytes, usage: BufferUsages::VERTEX }))
        };
        let sprites = vbuf("mgrr fx sprites", bytemuck::cast_slice::<GpuSprite, u8>(&frame.sprites));
        let ribbons = vbuf("mgrr fx ribbons", bytemuck::cast_slice::<GpuRibbonVertex, u8>(&frame.ribbons));
        let tex_layout = cache.get_bind_group_layout(&pipeline.tex_layout);
        let mut groups: Vec<(TexturePair, BindGroup)> = Vec::new();
        let mut batches = Vec::with_capacity(frame.batches.len());
        for b in &frame.batches {
            let FxBatch { kind, blend, texture, mask, range } = b.clone();
            let group = match groups.iter().find(|(k, _)| *k == (texture, mask)) {
                Some((_, g)) => g.clone(),
                None => {
                    let Some(t) = images.get(texture) else { continue };
                    let Some(m) = images.get(mask) else { continue };
                    let g = device.create_bind_group("mgrr fx texture", &tex_layout, &BindGroupEntries::sequential((&t.texture_view, &m.texture_view, &pipeline.sampler)));
                    groups.push(((texture, mask), g.clone()));
                    g
                }
            };
            let key = FxKey { ribbon: kind == FxKind::Ribbon, additive: blend == FxBlend::Additive, format: view.target_format, samples };
            let id = pipelines.specialize(&cache, &pipeline, key);
            batches.push(PreparedBatch { pipeline: id, tex_group: group, kind, range });
        }
        commands.entity(entity).insert(FxDraws { frame_group, depth_group, sprites, ribbons, batches });
    }
}

fn fx_pass(view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &FxDraws)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, depth, draws) = view.into_inner();
    if draws.batches.is_empty() {
        return;
    }
    let depth_view = depth.texture().create_view(&TextureViewDescriptor::default());
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("mgrr effects"),
        color_attachments: &[Some(target.get_color_attachment())],
        // Read-only depth: tested, and sampled by the soft fade.
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &depth_view, depth_ops: None, stencil_ops: None }),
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
