//! The screen post effect of `esp09` objects: `espshaderscreenblur.pso`
//! (translated from `shadereff.dat` at boot) averages four samples of the
//! frame along the line from each pixel to the effect's screen point
//! (`g_Rate` c185 = the centre in UV, `g_Blur` c186 = the four sample
//! distances as fractions of that line), × `g_MatrialColor` c184, blended by
//! its alpha over the frame (`0x00F77050`: alpha blend).
//!
//! Like the filter pass, the frame's gamma bytes are copied into an
//! `Rgba8Unorm` texture, the blur is drawn into a canvas holding the frame
//! and copied back. It runs after the effects and before the colour filter
//! (`esp09` objects draw in the effect pass, before the game's filter).
//! DEVIATION (*inferred*): the draw work's `g_Blur` comes from the `esp09`
//! draw callback, not traced; we use `(0, −1, −2, −3) · 0.02 · width`.

use crate::render::d3d::D3dShaders;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mgrr_d3d9::wgsl::{translate, PairOptions, StageBindings};
use std::num::NonZeroU64;

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// Blurs drawn per frame (more are dropped; the game counts them in the
/// effect manager's `+0x1F28`).
pub const MAX_BLURS: usize = 4;
/// Sample step of `g_Blur` per unit of the object's width (*inferred*).
pub const BLUR_STEP: f32 = 0.02;

/// The translated blur shader (main world: created at boot).
#[derive(Resource, Clone)]
pub struct BlurShader(pub Handle<Shader>);

/// This frame's blurs: (c184 colour, c185 centre, c186 distances).
#[derive(Resource, Clone, Default)]
pub struct BlurFrame {
    pub blurs: Vec<[Vec4; 3]>,
}

impl ExtractResource<RenderApp> for BlurFrame {
    type Source = BlurFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

impl ExtractResource<RenderApp> for BlurShader {
    type Source = BlurShader;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// Constants of one `esp09` blur.
pub fn constants(b: &mgrr_fx::sim::ScreenBlur) -> [Vec4; 3] {
    let k = BLUR_STEP * b.size.max(0.0);
    [b.color, Vec4::new(b.centre.x, b.centre.y, 0.0, 0.0), Vec4::new(0.0, -k, -2.0 * k, -3.0 * k)]
}

/// Fullscreen triangle feeding `texcoord0` = the clip position (x, y, ·, w),
/// what the effect quad's `.vso` passes.
const VERTEX: &str = "
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Varyings {
    var out: Varyings;
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    let clip = uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    out.position = vec4<f32>(clip, 0.0, 1.0);
    out.texcoord0 = vec4<f32>(clip, 0.0, 1.0);
    return out;
}
";

/// Translates `espshaderscreenblur.pso` (plain WGSL with its own bindings).
pub fn build_blur_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<Handle<Shader>> {
    let bytes = lib.bytes("espshaderscreenblur.pso").ok_or_else(|| anyhow::anyhow!("espshaderscreenblur.pso not in shadereff.dat"))?;
    let ps = mgrr_d3d9::Shader::parse(&bytes)?;
    let prelude = "\
@group(0) @binding(0) var<uniform> blur_c: array<vec4<f32>, 256>;
@group(0) @binding(1) var blur_scene_t: texture_2d<f32>;
@group(0) @binding(2) var blur_scene_s: sampler;
";
    let mut ps_b = StageBindings { constants: "blur_c".into(), ..default() };
    ps_b.samplers.insert(0, ("blur_scene_t".into(), "blur_scene_s".into()));
    let none = |_: mgrr_d3d9::bytecode::Usage, _: u32| None;
    let opts = PairOptions {
        vs: StageBindings::default(),
        ps: ps_b,
        vertex_input: &none,
        instance_index: false,
        color_targets: 1,
        half_pixel: None,
        alpha_test: None,
        depth_output: false,
        color_transform: None,
        point_sprite: None,
        d3d_depth: false,
    };
    let mut src = translate(None, Some(&ps), prelude, &opts)?;
    src.push_str(VERTEX);
    Ok(shaders.add(Shader::from_wgsl(src, "embedded://mgrr_runtime/espshaderscreenblur.wgsl")))
}

pub struct BlurPlugin;

impl Plugin for BlurPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlurFrame>()
            .add_plugins((ExtractResourcePlugin::<BlurFrame>::default(), ExtractResourcePlugin::<BlurShader>::default()));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_blur)
            .add_systems(Render, prepare_blur.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, blur_pass.in_set(Core3dSystems::PostProcess).after(crate::fx::render::fx_pass).before(crate::render::filter::filter_pass));
    }
}

#[derive(Resource)]
struct BlurPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    id: Option<(Handle<Shader>, CachedRenderPipelineId)>,
}

fn init_blur(mut commands: Commands, device: Res<RenderDevice>) {
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr screen blur",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer_sized(false, NonZeroU64::new(256 * 16)),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr screen blur"),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(BlurPipeline { layout, sampler, id: None });
}

/// Per-view textures and bind groups of the blur pass.
#[derive(Component)]
pub(crate) struct BlurDraw {
    pipeline: CachedRenderPipelineId,
    scene: Texture,
    canvas: Texture,
    canvas_view: TextureView,
    groups: Vec<BindGroup>,
    size: (u32, u32),
}

#[allow(clippy::too_many_arguments)]
fn prepare_blur(
    mut commands: Commands,
    frame: Res<BlurFrame>,
    shader: Option<Res<BlurShader>>,
    pipeline: Option<ResMut<BlurPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedView, Option<&BlurDraw>), With<crate::camera::GameCameraView>>,
) {
    let (Some(shader), Some(mut pipeline)) = (shader, pipeline) else { return };
    if frame.blurs.is_empty() {
        for (e, _, d) in &views {
            if d.is_some() {
                commands.entity(e).remove::<BlurDraw>();
            }
        }
        return;
    }
    let id = match &pipeline.id {
        Some((h, id)) if *h == shader.0 => *id,
        _ => {
            let desc = RenderPipelineDescriptor {
                label: Some("mgrr espshaderscreenblur".into()),
                layout: vec![pipeline.layout.clone()],
                vertex: VertexState { shader: shader.0.clone(), entry_point: Some("vertex".into()), ..default() },
                fragment: Some(FragmentState {
                    shader: shader.0.clone(),
                    entry_point: Some("fragment".into()),
                    targets: vec![Some(ColorTargetState {
                        format: FORMAT,
                        blend: Some(BlendState {
                            color: BlendComponent { src_factor: BlendFactor::SrcAlpha, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add },
                            alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add },
                        }),
                        write_mask: ColorWrites::ALL,
                    })],
                    ..default()
                }),
                ..default()
            };
            let id = cache.queue_render_pipeline(desc);
            pipeline.id = Some((shader.0.clone(), id));
            id
        }
    };
    for (entity, view, old) in &views {
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let mk = |label, usage| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage,
                view_formats: &[],
            })
        };
        let (scene, canvas) = match old {
            Some(d) if d.size == (w, h) => (d.scene.clone(), d.canvas.clone()),
            _ => (
                mk("mgrr blur scene", TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST),
                mk("mgrr blur canvas", TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST),
            ),
        };
        let scene_view = scene.create_view(&TextureViewDescriptor::default());
        let groups = frame
            .blurs
            .iter()
            .take(MAX_BLURS)
            .map(|b| {
                let mut c = [Vec4::ZERO; 256];
                c[184] = b[0];
                c[185] = b[1];
                c[186] = b[2];
                let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr screen blur"), contents: bytemuck::cast_slice(&c), usage: BufferUsages::UNIFORM });
                device.create_bind_group("mgrr screen blur", &cache.get_bind_group_layout(&pipeline.layout), &BindGroupEntries::sequential((ubuf.as_entire_binding(), &scene_view, &pipeline.sampler)))
            })
            .collect();
        let canvas_view = canvas.create_view(&TextureViewDescriptor::default());
        commands.entity(entity).insert(BlurDraw { pipeline: id, scene, canvas, canvas_view, groups, size: (w, h) });
    }
}

pub(crate) fn blur_pass(view: ViewQuery<(&ViewTarget, &BlurDraw)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, draw) = view.into_inner();
    let Some(pipeline) = cache.get_render_pipeline(draw.pipeline) else { return };
    if draw.groups.is_empty() {
        return;
    }
    let size = Extent3d { width: draw.size.0, height: draw.size.1, depth_or_array_layers: 1 };
    let post = target.post_process_write();
    let encoder = ctx.command_encoder();
    // The blurs sample the frame as it was before them (one copy), drawn
    // over the frame in the canvas.
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draw.scene.as_image_copy(), size);
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draw.canvas.as_image_copy(), size);
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr screen blur"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &draw.canvas_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        for g in &draw.groups {
            pass.set_bind_group(0, g, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    encoder.copy_texture_to_texture(draw.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}
