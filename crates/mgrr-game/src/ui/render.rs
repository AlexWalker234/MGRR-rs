//! The UI pass in Bevy's `Core3d` schedule (port of `mgrr-render::ui`).
//!
//! D3D9 blends the game's UI in gamma space on the back buffer. Bevy's main
//! texture is `Rgba8UnormSrgb` (writes are encoded, blending is linear), so
//! after post-processing the pass copies the frame's raw bytes into a
//! `Rgba8Unorm` canvas (copies between the sRGB and plain variants keep the
//! bytes), draws the quads there with the game's blend modes — the same 8-bit
//! gamma-space maths as the game — and copies the canvas into the next main
//! texture (`ViewTarget::post_process_write`). DEVIATION (CLAUDE.md §9): an
//! extra copy instead of a gamma-space back buffer.

use super::UiFrame;
use crate::render::{insert_shader, packed_layout};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::upscaling::upscaling;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mgrr_render::ui::{UiBlend, UiPass as MgrrUiPass, UiVertex};
use std::num::NonZeroU64;

const UI_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a30");
/// The canvas the UI is blended on (gamma space).
const CANVAS_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

impl ExtractResource<RenderApp> for UiFrame {
    type Source = UiFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

pub struct UiRenderPlugin;

impl Plugin for UiRenderPlugin {
    fn build(&self, app: &mut App) {
        insert_shader(app, &UI_SHADER, Shader::from_wgsl(include_str!("ui.wgsl"), "embedded://mgrr_game/ui/ui.wgsl"));
        app.add_plugins(ExtractResourcePlugin::<UiFrame>::default());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<SpecializedRenderPipelines<UiPipeline>>()
            .add_systems(RenderStartup, init_ui_pipeline)
            .add_systems(Render, prepare_ui.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, ui_pass.after(Core3dSystems::PostProcess).before(upscaling));
    }
}

#[derive(Resource)]
pub struct UiPipeline {
    frame_layout: BindGroupLayoutDescriptor,
    tex_layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
}

impl SpecializedRenderPipeline for UiPipeline {
    type Key = UiBlend;

    fn specialize(&self, blend: UiBlend) -> RenderPipelineDescriptor {
        // Destination alpha is preserved (captures stay opaque).
        let keep_alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let colour = |src, dst, operation| BlendState { color: BlendComponent { src_factor: src, dst_factor: dst, operation }, alpha: keep_alpha };
        use BlendFactor as F;
        use BlendOperation as O;
        let state = match blend {
            UiBlend::Alpha => colour(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
            UiBlend::Additive => colour(F::SrcAlpha, F::One, O::Add),
            UiBlend::Subtract => colour(F::SrcAlpha, F::One, O::ReverseSubtract),
            UiBlend::Premultiplied => colour(F::One, F::OneMinusSrcAlpha, O::Add),
            UiBlend::Opaque => colour(F::One, F::Zero, O::Add),
        };
        RenderPipelineDescriptor {
            label: Some(format!("mgrr ui {blend:?}").into()),
            layout: vec![self.frame_layout.clone(), self.tex_layout.clone()],
            vertex: VertexState {
                shader: UI_SHADER,
                entry_point: Some("vs_main".into()),
                buffers: vec![packed_layout(
                    VertexStepMode::Vertex,
                    [VertexFormat::Float32x2, VertexFormat::Float32x2, VertexFormat::Float32x4, VertexFormat::Float32],
                )],
                ..default()
            },
            primitive: PrimitiveState { cull_mode: None, ..default() },
            fragment: Some(FragmentState {
                shader: UI_SHADER,
                entry_point: Some("fs_main".into()),
                targets: vec![Some(ColorTargetState { format: CANVAS_FORMAT, blend: Some(state), write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}

fn init_ui_pipeline(mut commands: Commands, device: Res<RenderDevice>) {
    let frame_layout = BindGroupLayoutDescriptor::new("mgrr ui frame", &BindGroupLayoutEntries::single(ShaderStages::VERTEX, uniform_buffer_sized(false, NonZeroU64::new(16))));
    let tex_layout = BindGroupLayoutDescriptor::new(
        "mgrr ui texture",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering))),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr ui"),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..default()
    });
    commands.insert_resource(UiPipeline { frame_layout, tex_layout, sampler });
}

struct PreparedUiBatch {
    pipeline: CachedRenderPipelineId,
    group: BindGroup,
    range: std::ops::Range<u32>,
}

/// The UI draws of one view and its canvas.
#[derive(Component)]
pub struct UiDraws {
    canvas: Texture,
    canvas_view: TextureView,
    size: (u32, u32),
    frame_group: BindGroup,
    vertices: Buffer,
    batches: Vec<PreparedUiBatch>,
}

#[allow(clippy::too_many_arguments)]
fn prepare_ui(
    mut commands: Commands,
    frame: Option<Res<UiFrame>>,
    pipeline: Option<Res<UiPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<UiPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    mut views: Query<(Entity, &ExtractedView, Option<&mut UiDraws>), With<crate::camera::GameCameraView>>,
) {
    let (Some(frame), Some(pipeline)) = (frame, pipeline) else { return };
    for (entity, view, draws) in &mut views {
        if frame.batches.is_empty() {
            if draws.is_some() {
                commands.entity(entity).remove::<UiDraws>();
            }
            continue;
        }
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let xform = MgrrUiPass::viewport_transform(w, h);
        let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr ui frame"), contents: bytemuck::cast_slice(&xform), usage: BufferUsages::UNIFORM });
        let frame_group = device.create_bind_group("mgrr ui frame", &cache.get_bind_group_layout(&pipeline.frame_layout), &BindGroupEntries::single(ubuf.as_entire_binding()));
        let vertices = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("mgrr ui vertices"),
            contents: bytemuck::cast_slice::<UiVertex, u8>(&frame.vertices),
            usage: BufferUsages::VERTEX,
        });
        let tex_layout = cache.get_bind_group_layout(&pipeline.tex_layout);
        let mut groups: Vec<(AssetId<Image>, BindGroup)> = Vec::new();
        let mut batches = Vec::with_capacity(frame.batches.len());
        for (tex, blend, range) in &frame.batches {
            let group = match groups.iter().find(|(k, _)| k == tex) {
                Some((_, g)) => g.clone(),
                None => {
                    let Some(img) = images.get(*tex) else { continue };
                    let g = device.create_bind_group("mgrr ui texture", &tex_layout, &BindGroupEntries::sequential((&img.texture_view, &pipeline.sampler)));
                    groups.push((*tex, g.clone()));
                    g
                }
            };
            let id = pipelines.specialize(&cache, &pipeline, *blend);
            batches.push(PreparedUiBatch { pipeline: id, group, range: range.clone() });
        }
        let (canvas, canvas_view) = match draws.as_deref() {
            Some(d) if d.size == (w, h) => (d.canvas.clone(), d.canvas_view.clone()),
            _ => {
                let t = device.create_texture(&TextureDescriptor {
                    label: Some("mgrr ui canvas"),
                    size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: CANVAS_FORMAT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let v = t.create_view(&TextureViewDescriptor::default());
                (t, v)
            }
        };
        commands.entity(entity).insert(UiDraws { canvas, canvas_view, size: (w, h), frame_group, vertices, batches });
    }
}

fn ui_pass(view: ViewQuery<(&ViewTarget, &UiDraws)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, draws) = view.into_inner();
    if draws.batches.is_empty() {
        return;
    }
    let size = Extent3d { width: draws.size.0, height: draws.size.1, depth_or_array_layers: 1 };
    let post = target.post_process_write();
    let encoder = ctx.command_encoder();
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draws.canvas.as_image_copy(), size);
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr ui"),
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
        pass.set_vertex_buffer(0, (*draws.vertices).slice(..));
        for b in &draws.batches {
            let Some(p) = cache.get_render_pipeline(b.pipeline) else { continue };
            pass.set_pipeline(p);
            pass.set_bind_group(1, &b.group, &[]);
            pass.draw(b.range.clone(), 0..1);
        }
    }
    encoder.copy_texture_to_texture(draws.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}
