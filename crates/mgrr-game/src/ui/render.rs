//! The UI pass in Bevy's `Core3d` schedule, drawing with the game's own UI
//! pixel shaders translated from `shader2.dat` (`mgrr-d3d9`):
//! `uibaseshader.pso` (every ordinary primitive), `uicustomobjshader.pso`
//! (`cUIEx0501` strips: red-channel offset + the screen-pixel grid, the
//! HUD's scanlines) and `uicustomobjlightshader.pso` (0501 without the grid).
//! Our vertex stage feeds them what the game's `.vso` would: the texture
//! coordinate (v0), the screen-space mask coordinate (v1, the mask s14 is
//! white), colour × `g_TexValidRate` (v2) and × `g_ColorAddRate` (v3, 0),
//! `g_param` (v4: the texture mode's weights), the clip position (v5, for
//! the grid) and the red channel's coordinate (v6); `g_GridScale` (c71) =
//! target size / grid size. With `--standin-shaders` (or when translation
//! fails) `ui.wgsl` mirrors the same maths.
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
use crate::render::d3d::D3dShaders;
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
use mgrr_d3d9::wgsl::{translate, PairOptions, StageBindings};
use mgrr_render::ui::{UiBlend, UiPass as MgrrUiPass, UiProgram, UiVertex};
use std::num::NonZeroU64;

const UI_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a30");
/// The canvas the UI is blended on (gamma space).
const CANVAS_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// Size of `grid_tex_01.wtb` (the grid repeats every 8 screen pixels).
const GRID_SIZE: f32 = 8.0;

/// The translated UI shaders (main world: created at boot), by program.
#[derive(Resource, Clone)]
pub struct UiShaders(pub [Handle<Shader>; 3]);

impl ExtractResource<RenderApp> for UiShaders {
    type Source = UiShaders;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

impl ExtractResource<RenderApp> for UiFrame {
    type Source = UiFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

fn program_index(p: UiProgram) -> usize {
    match p {
        UiProgram::Base => 0,
        UiProgram::Grid => 1,
        UiProgram::Light => 2,
    }
}

/// Bindings the translated pixel shaders see, and our vertex stage.
const PRELUDE: &str = "
struct MgrrUiFrame {
    xform: vec4<f32>,
    size: vec4<f32>,
};
@group(0) @binding(0) var<uniform> mgrr_ui: MgrrUiFrame;
@group(0) @binding(1) var<uniform> ui_c: array<vec4<f32>, 256>;
@group(0) @binding(2) var ui_mask_t: texture_2d<f32>;
@group(0) @binding(3) var ui_mask_s: sampler;
@group(0) @binding(4) var ui_grid_t: texture_2d<f32>;
@group(0) @binding(5) var ui_grid_s: sampler;
@group(1) @binding(0) var ui_tex_t: texture_2d<f32>;
@group(1) @binding(1) var ui_tex_s: sampler;
";

/// Vertex stage for a translated UI pixel shader that reads `texcoords`.
fn vertex_stage(texcoords: &[u32]) -> String {
    let mut s = String::from(
        "
struct MgrrUiIn {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: f32,
    @location(4) uv_red: vec2<f32>,
};
@vertex
fn vertex(v: MgrrUiIn) -> Varyings {
    var out: Varyings;
    let clip = v.pos * mgrr_ui.xform.xy + mgrr_ui.xform.zw;
    out.position = vec4<f32>(clip, 0.0, 1.0);
    var param = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    if (v.mode > 1.5) {
        param = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    } else if (v.mode > 0.5) {
        param = vec4<f32>(0.0, 1.0, 0.0, 0.0);
    }
",
    );
    for &n in texcoords {
        s.push_str(match n {
            0 => "    out.texcoord0 = vec4<f32>(v.uv, 0.0, 1.0);\n",
            1 => "    out.texcoord1 = vec4<f32>(clip * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5), 0.0, 1.0);\n",
            2 => "    out.texcoord2 = v.color;\n",
            3 => "    out.texcoord3 = vec4<f32>(0.0);\n",
            4 => "    out.texcoord4 = param;\n",
            5 => "    out.texcoord5 = vec4<f32>(clip, 1.0, 1.0);\n",
            6 => "    out.texcoord6 = vec4<f32>(v.uv_red, 0.0, 1.0);\n",
            _ => "",
        });
    }
    s.push_str("    return out;\n}\n");
    s
}

/// Translates the three UI pixel shaders (plain WGSL with our bindings).
pub fn build_ui_shaders(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<UiShaders> {
    let mut out = Vec::new();
    for name in ["uibaseshader.pso", "uicustomobjshader.pso", "uicustomobjlightshader.pso"] {
        let bytes = lib.bytes(name).ok_or_else(|| anyhow::anyhow!("{name} not in shader2.dat"))?;
        let ps = mgrr_d3d9::Shader::parse(&bytes)?;
        let mut ps_b = StageBindings { constants: "ui_c".into(), ..default() };
        ps_b.samplers.insert(13, ("ui_tex_t".into(), "ui_tex_s".into()));
        ps_b.samplers.insert(14, ("ui_mask_t".into(), "ui_mask_s".into()));
        ps_b.samplers.insert(15, ("ui_grid_t".into(), "ui_grid_s".into()));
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
        let mut src = translate(None, Some(&ps), PRELUDE, &opts)?;
        let texcoords: Vec<u32> = (0..8).filter(|n| src.contains(&format!("texcoord{n}:"))).collect();
        src.push_str(&vertex_stage(&texcoords));
        if std::env::var_os("MGRR_DUMP_WGSL").is_some() {
            let dir = std::path::Path::new("re/tmp/wgsl");
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(dir.join(format!("{name}.wgsl")), &src);
        }
        out.push(shaders.add(Shader::from_wgsl(src, format!("embedded://mgrr_runtime/{name}.wgsl"))));
    }
    let [a, b, c]: [Handle<Shader>; 3] = out.try_into().map_err(|_| anyhow::anyhow!("three UI shaders"))?;
    Ok(UiShaders([a, b, c]))
}

pub struct UiRenderPlugin;

impl Plugin for UiRenderPlugin {
    fn build(&self, app: &mut App) {
        insert_shader(app, &UI_SHADER, Shader::from_wgsl(include_str!("ui.wgsl"), "embedded://mgrr_game/ui/ui.wgsl"));
        app.add_plugins((ExtractResourcePlugin::<UiFrame>::default(), ExtractResourcePlugin::<UiShaders>::default()));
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
    grid_sampler: Sampler,
    /// The translated shaders (`None`: `ui.wgsl`).
    shaders: Option<[Handle<Shader>; 3]>,
}

/// The `cUIPrimWork+0x70` value of a port blend (`None`: movie frames).
fn prim_blend_uid(b: UiBlend) -> Option<i32> {
    match b {
        UiBlend::Alpha => Some(0),
        UiBlend::Additive => Some(1),
        UiBlend::Subtract => Some(2),
        UiBlend::Opaque => Some(-1),
        UiBlend::Premultiplied => None,
    }
}

/// D3DBLEND value (as `0x00F9D970` takes it) → wgpu.
fn d3d_factor(v: u32) -> BlendFactor {
    use super::ui_ctrl::d3d_blend::*;
    match v {
        ZERO => BlendFactor::Zero,
        ONE => BlendFactor::One,
        SRC_ALPHA => BlendFactor::SrcAlpha,
        INV_SRC_ALPHA => BlendFactor::OneMinusSrcAlpha,
        _ => BlendFactor::One,
    }
}

/// D3DBLENDOP value → wgpu.
fn d3d_op(v: u32) -> BlendOperation {
    use super::ui_ctrl::d3d_blend::*;
    match v {
        OP_REV_SUBTRACT => BlendOperation::ReverseSubtract,
        OP_MAX => BlendOperation::Max,
        _ => BlendOperation::Add,
    }
}

impl SpecializedRenderPipeline for UiPipeline {
    type Key = (UiBlend, UiProgram);

    fn specialize(&self, (blend, program): Self::Key) -> RenderPipelineDescriptor {
        // Destination alpha is preserved (captures stay opaque).
        let keep_alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let colour = |src, dst, operation| BlendState { color: BlendComponent { src_factor: src, dst_factor: dst, operation }, alpha: keep_alpha };
        use BlendFactor as F;
        use BlendOperation as O;
        // The exe's colour blend for the prim's `+0x70` (`0x00CCBA80`).
        let state = match prim_blend_uid(blend) {
            Some(uid) => {
                let (src, dst, op) = super::ui_ctrl::prim_states(0, uid, 0, true).colour;
                colour(d3d_factor(src), d3d_factor(dst), d3d_op(op))
            }
            // Decoded movies (premultiplied): not a prim blend.
            None => colour(F::One, F::OneMinusSrcAlpha, O::Add),
        };
        let (shader, vs, fs) = match &self.shaders {
            Some(s) => (s[program_index(program)].clone(), "vertex", "fragment"),
            None => (
                UI_SHADER,
                "vs_main",
                match program {
                    UiProgram::Base => "fs_base",
                    UiProgram::Grid => "fs_grid",
                    UiProgram::Light => "fs_light",
                },
            ),
        };
        RenderPipelineDescriptor {
            label: Some(format!("mgrr ui {blend:?} {program:?}").into()),
            layout: vec![self.frame_layout.clone(), self.tex_layout.clone()],
            vertex: VertexState {
                shader: shader.clone(),
                entry_point: Some(vs.into()),
                buffers: vec![packed_layout(
                    VertexStepMode::Vertex,
                    [VertexFormat::Float32x2, VertexFormat::Float32x2, VertexFormat::Float32x4, VertexFormat::Float32, VertexFormat::Float32x2],
                )],
                ..default()
            },
            primitive: PrimitiveState { cull_mode: None, ..default() },
            fragment: Some(FragmentState {
                shader,
                entry_point: Some(fs.into()),
                targets: vec![Some(ColorTargetState { format: CANVAS_FORMAT, blend: Some(state), write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        }
    }
}

fn init_ui_pipeline(mut commands: Commands, device: Res<RenderDevice>) {
    let frame_layout = BindGroupLayoutDescriptor::new(
        "mgrr ui frame",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer_sized(false, NonZeroU64::new(32)),
                uniform_buffer_sized(false, NonZeroU64::new(256 * 16)),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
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
    // The grid is point-sampled and repeats (`0x00FD20A0`).
    let grid_sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr ui grid"),
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Nearest,
        min_filter: FilterMode::Nearest,
        mipmap_filter: MipmapFilterMode::Nearest,
        ..default()
    });
    commands.insert_resource(UiPipeline { frame_layout, tex_layout, sampler, grid_sampler, shaders: None });
}

struct PreparedUiBatch {
    pipeline: CachedRenderPipelineId,
    group: BindGroup,
    range: std::ops::Range<u32>,
    /// Scissor in target pixels (x, y, w, h).
    scissor: Option<[u32; 4]>,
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
    shaders: Option<Res<UiShaders>>,
    pipeline: Option<ResMut<UiPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<UiPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    mut views: Query<(Entity, &ExtractedView, Option<&mut UiDraws>), With<crate::camera::GameCameraView>>,
) {
    let (Some(frame), Some(mut pipeline)) = (frame, pipeline) else { return };
    let wanted = shaders.as_ref().map(|s| s.0.clone());
    if pipeline.shaders != wanted {
        // New shaders: specialize afresh.
        pipeline.shaders = wanted;
        *pipelines = SpecializedRenderPipelines::default();
    }
    for (entity, view, draws) in &mut views {
        if frame.batches.is_empty() {
            if draws.is_some() {
                commands.entity(entity).remove::<UiDraws>();
            }
            continue;
        }
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let uniform = MgrrUiPass::frame_uniform(w, h);
        let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr ui frame"), contents: bytemuck::cast_slice(&uniform), usage: BufferUsages::UNIFORM });
        // Pixel-shader constants: c71 g_GridScale (`0x00FCF010`).
        let mut ps = [Vec4::ZERO; 256];
        ps[71] = Vec4::new(w as f32 / GRID_SIZE, h as f32 / GRID_SIZE, 0.0, 0.0);
        let cbuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr ui constants"), contents: bytemuck::cast_slice(&ps), usage: BufferUsages::UNIFORM });
        let white = images.get(frame.white);
        let grid = frame.grid.and_then(|g| images.get(g)).or(white);
        let (Some(white), Some(grid)) = (white, grid) else { continue };
        let frame_group = device.create_bind_group(
            "mgrr ui frame",
            &cache.get_bind_group_layout(&pipeline.frame_layout),
            &BindGroupEntries::sequential((ubuf.as_entire_binding(), cbuf.as_entire_binding(), &white.texture_view, &pipeline.sampler, &grid.texture_view, &pipeline.grid_sampler)),
        );
        let vertices = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("mgrr ui vertices"),
            contents: bytemuck::cast_slice::<UiVertex, u8>(&frame.vertices),
            usage: BufferUsages::VERTEX,
        });
        let tex_layout = cache.get_bind_group_layout(&pipeline.tex_layout);
        let mut groups: Vec<(AssetId<Image>, BindGroup)> = Vec::new();
        let mut batches = Vec::with_capacity(frame.batches.len());
        for (tex, blend, program, range, scissor) in &frame.batches {
            let group = match groups.iter().find(|(k, _)| k == tex) {
                Some((_, g)) => g.clone(),
                None => {
                    let Some(img) = images.get(*tex) else { continue };
                    let g = device.create_bind_group("mgrr ui texture", &tex_layout, &BindGroupEntries::sequential((&img.texture_view, &pipeline.sampler)));
                    groups.push((*tex, g.clone()));
                    g
                }
            };
            let id = pipelines.specialize(&cache, &pipeline, (*blend, *program));
            let scissor = scissor.map(|r| MgrrUiPass::scissor_pixels(r, [w, h]));
            batches.push(PreparedUiBatch { pipeline: id, group, range: range.clone(), scissor });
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
        let (w, h) = draws.size;
        for b in &draws.batches {
            let Some(p) = cache.get_render_pipeline(b.pipeline) else { continue };
            // Render state `0xB` (`0x00CCBA80`): the mask's scissor rectangle.
            let [x, y, sw, sh] = b.scissor.unwrap_or([0, 0, w, h]);
            if sw == 0 || sh == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, sw, sh);
            pass.set_pipeline(p);
            pass.set_bind_group(1, &b.group, &[]);
            pass.draw(b.range.clone(), 0..1);
        }
    }
    encoder.copy_texture_to_texture(draws.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}
