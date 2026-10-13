//! The game's colour-grading post pass: `filter00.pso` (translated from the
//! install at boot) driven by the stage `.gad`'s `<Filter>` block:
//!
//! * tone curve: `ColorTableTexture` (s1), a 256-entry table looked up per
//!   channel, rebuilt every frame from the `pnt` control points and the
//!   adapted luminance (`mgrr_stage::tone::ToneCurve`, `0x00EB4790`);
//! * saturation: `g_Saido` (c185) = `saido` (the result is
//!   `rgb + (rgb - luma) · saido`, luma weights 0.298912 / 0.586611 / 0.114478);
//! * `g_MatrialColor` (c184) = `color` (multiplier) and `g_AddColor` (c186)
//!   = `addColor` (added, fading towards the bottom of the screen by `w`).
//!
//! Like the UI pass, the frame's bytes are copied into an `Rgba8Unorm`
//! texture first (the game's back buffer holds gamma values; ours stores the
//! same bytes in an sRGB texture), filtered into an `Rgba8Unorm` canvas and
//! copied back: the game's 8-bit gamma-space maths.
//! * auto exposure: `filter03.pso` (translated) averages 64 taps of the
//!   frame into one texel (`0x00A2F510`), read back to the main world
//!   (`LumaFeed`), adapted (`render::exposure`, `0x00EAE710` / `0x00EACE00`)
//!   and fed to the tone curve and `g_Saido` (`drive_exposure`).
//!
//! The glare (bloom) is `render::glare`, added after this pass. The DOF
//! draw is not reached in the PC exe (`docs/re/shaders.md`).

use super::d3d::D3dShaders;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mgrr_d3d9::wgsl::{translate, PairOptions, StageBindings};
use mgrr_stage::gad::FilterParams;
use mgrr_stage::tone::ToneCurve;
use std::sync::{Arc, Mutex};
use std::num::NonZeroU64;

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// The translated filter shader (main world: created at boot).
#[derive(Resource, Clone)]
pub struct FilterShader(pub Handle<Shader>);

/// The translated `filter03.pso` (the luminance average), when it translated.
#[derive(Resource, Clone)]
pub struct LumaShader(pub Handle<Shader>);

/// The latest luminance texel read back from the GPU (R, G, B, A bytes),
/// shared between the render world (writer) and the main world.
#[derive(Resource, Clone, Default)]
pub struct LumaFeed(pub Arc<Mutex<Option<[u8; 4]>>>);

/// The filter of the current stage (`None` = pass off).
#[derive(Resource, Clone)]
pub struct FilterFrame {
    pub params: Option<FilterGpu>,
    /// Blade Mode's blue screen tone, 0..1 (`blade::screen_tone`).
    pub blade: f32,
    /// `1 − dir.y²` of the camera while it looks down, else 1 (`0x00EB50C0`).
    pub pitch: f32,
}

impl Default for FilterFrame {
    fn default() -> Self {
        FilterFrame { params: None, blade: 0.0, pitch: 1.0 }
    }
}

/// Blade Mode screen tone. DEVIATION (inferred): the game's slow-motion
/// screen effect (`0x004039A0` from `0x00BC27A0`, an effect object) is not
/// identified; the stage filter is pushed towards a desaturated blue.
pub const BLADE_TONE_COLOR: Vec4 = Vec4::new(0.66, 0.84, 1.0, 1.0);
pub const BLADE_TONE_SAIDO: f32 = -0.5;

#[derive(Clone, PartialEq)]
pub struct FilterGpu {
    /// The Work's `color`, `saido`, `addColor` as stored.
    pub constants: [Vec4; 3],
    /// The Work the tone curve and the exposure are built from every frame
    /// (`None` for a blend of two curves, e.g. an event's filter fading in:
    /// its LUT is then kept as given).
    pub work: Option<FilterParams>,
    /// The exposure term added to `g_Saido`'s components (`0x00EB50C0`).
    pub saido_term: f32,
    pub lut: [u8; 256],
    /// `hdr_range`: the scene is lit in a range compressed by it (the fog
    /// table is scaled by it, `0x00EB50C0`) and the filter divides it out.
    pub hdr_range: f32,
    /// `glareRange` (`g_Saido.w`: the glare mask in the output alpha).
    pub glare_range: f32,
    /// The glare chain's inputs (`render::glare`).
    pub glare: super::glare::GlareParams,
}

impl FilterGpu {
    /// The Work's filter with the tone curve at luminance 0 (the filter
    /// manager's value at construction, `0x00EBF000`); `drive_exposure`
    /// rebuilds it every frame.
    pub fn from_gad(f: &FilterParams) -> FilterGpu {
        let mut curve = ToneCurve::default();
        curve.build(f, 0.0);
        FilterGpu {
            constants: [f.color, f.saido, f.add_color],
            work: Some(f.clone()),
            saido_term: 0.0,
            lut: curve.lut(),
            hdr_range: f.hdr_range,
            glare_range: f.glare_range,
            glare: super::glare::GlareParams::from_work(f),
        }
    }

    /// `filter00.pso`'s registers as the exe sets them (`0x00EB50C0` builds
    /// the block, `0x00EB1010` uploads it): c184 g_MatrialColor = colour.rgb
    /// / hdr_range; c185 g_Saido = saido.rgb + the auto-exposure term,
    /// w = glareRange; c186 g_AddColor = addColor.rgb · p, w =
    /// 1 / (p · addColor.w) with p = 1 − dir.y² while the camera looks down
    /// (else 1).
    pub fn registers(&self, pitch: f32) -> [Vec4; 3] {
        let [color, saido, add] = self.constants;
        let hdr = if self.hdr_range != 0.0 { self.hdr_range } else { 1.0 };
        let aw = pitch * add.w;
        [
            (color.truncate() / hdr).extend(color.w),
            (saido.truncate() + Vec3::splat(self.saido_term)).extend(self.glare_range),
            (add.truncate() * pitch).extend(if aw != 0.0 { 1.0 / aw } else { f32::MAX }),
        ]
    }
}

impl ExtractResource<RenderApp> for FilterFrame {
    type Source = FilterFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

impl ExtractResource<RenderApp> for FilterShader {
    type Source = FilterShader;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

impl ExtractResource<RenderApp> for LumaShader {
    type Source = LumaShader;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

impl ExtractResource<RenderApp> for LumaFeed {
    type Source = LumaFeed;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// Fullscreen triangle feeding the translated pixel shader's `texcoord0`
/// (texel centres, top-left origin).
const VERTEX: &str = "
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Varyings {
    var out: Varyings;
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.texcoord0 = vec4<f32>(uv, 0.0, 1.0);
    return out;
}
";

/// Translates `filter00.pso` (plain WGSL with its own bindings).
pub fn build_filter_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<Handle<Shader>> {
    build_post_shader(lib, shaders, "filter00.pso", VERTEX)
}

/// Fullscreen triangle without texture coordinates (`filter03.pso` reads
/// only its own constants).
const VERTEX_PLAIN: &str = "
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Varyings {
    var out: Varyings;
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    return out;
}
";

/// Translates `filter03.pso`: the 64-tap average of the frame's centre
/// (u, v in 0.3..0.7, × 1/64) that `0x00A2F510` draws into one texel.
pub fn build_luma_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<Handle<Shader>> {
    build_post_shader(lib, shaders, "filter03.pso", VERTEX_PLAIN)
}

/// A post pixel shader with the filter's bind group (s0 the frame, s1 the
/// tone table) and one of our fullscreen vertex stages.
fn build_post_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>, name: &str, vertex: &str) -> anyhow::Result<Handle<Shader>> {
    let bytes = lib.bytes(name).ok_or_else(|| anyhow::anyhow!("{name} not in shader.dat"))?;
    let ps = mgrr_d3d9::Shader::parse(&bytes)?;
    let prelude = "\
@group(0) @binding(0) var<uniform> filter_c: array<vec4<f32>, 256>;
@group(0) @binding(1) var filter_scene_t: texture_2d<f32>;
@group(0) @binding(2) var filter_scene_s: sampler;
@group(0) @binding(3) var filter_lut_t: texture_2d<f32>;
@group(0) @binding(4) var filter_lut_s: sampler;
";
    let mut ps_b = StageBindings { constants: "filter_c".into(), ..default() };
    ps_b.samplers.insert(0, ("filter_scene_t".into(), "filter_scene_s".into()));
    ps_b.samplers.insert(1, ("filter_lut_t".into(), "filter_lut_s".into()));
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
    src.push_str(vertex);
    Ok(shaders.add(Shader::from_wgsl(src, format!("embedded://mgrr_runtime/{}.wgsl", name.trim_end_matches(".pso")))))
}

pub struct FilterPlugin;

impl Plugin for FilterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FilterFrame>()
            .init_resource::<LumaFeed>()
            .init_resource::<super::exposure::Exposure>()
            .add_plugins((
                ExtractResourcePlugin::<FilterFrame>::default(),
                ExtractResourcePlugin::<FilterShader>::default(),
                ExtractResourcePlugin::<LumaShader>::default(),
                ExtractResourcePlugin::<LumaFeed>::default(),
            ));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<LumaReadbacks>()
            .add_systems(RenderStartup, init_filter)
            .add_systems(Render, prepare_filter.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Render, map_luma.in_set(RenderSystems::Cleanup))
            .add_systems(Core3d, filter_pass.in_set(Core3dSystems::PostProcess));
    }
}

#[derive(Resource)]
struct FilterPipeline {
    layout: BindGroupLayoutDescriptor,
    scene_sampler: Sampler,
    lut_sampler: Sampler,
    id: Option<(Handle<Shader>, CachedRenderPipelineId)>,
    luma_id: Option<(Handle<Shader>, CachedRenderPipelineId)>,
}

fn init_filter(mut commands: Commands, device: Res<RenderDevice>) {
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr filter",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer_sized(false, NonZeroU64::new(256 * 16)),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let mk = |filter| {
        device.create_sampler(&SamplerDescriptor {
            label: Some("mgrr filter"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            mag_filter: filter,
            min_filter: filter,
            ..default()
        })
    };
    commands.insert_resource(FilterPipeline { layout, scene_sampler: mk(FilterMode::Nearest), lut_sampler: mk(FilterMode::Linear), id: None, luma_id: None });
}

/// Per-view textures and bind group of the filter.
#[derive(Component)]
pub(crate) struct FilterDraw {
    pipeline: CachedRenderPipelineId,
    scene: Texture,
    canvas: Texture,
    canvas_view: TextureView,
    group: BindGroup,
    size: (u32, u32),
    lut: Texture,
    lut_bytes: [u8; 256],
    /// `filter03` pipeline and its 1 x 1 target.
    luma: Option<(CachedRenderPipelineId, Texture, TextureView)>,
}

impl FilterDraw {
    /// The frame as it was before the filter (bytes = gamma values).
    pub(crate) fn scene(&self) -> &Texture {
        &self.scene
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_filter(
    mut commands: Commands,
    frame: Res<FilterFrame>,
    shader: Option<Res<FilterShader>>,
    luma_shader: Option<Res<LumaShader>>,
    pipeline: Option<ResMut<FilterPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<(Entity, &ExtractedView, Option<&FilterDraw>), With<crate::camera::GameCameraView>>,
) {
    let (Some(shader), Some(mut pipeline)) = (shader, pipeline) else { return };
    let Some(params) = &frame.params else {
        for (e, _, d) in &views {
            if d.is_some() {
                commands.entity(e).remove::<FilterDraw>();
            }
        }
        return;
    };
    let mk_pipeline = |label: &'static str, h: &Handle<Shader>, layout: &BindGroupLayoutDescriptor| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            vertex: VertexState { shader: h.clone(), entry_point: Some("vertex".into()), ..default() },
            fragment: Some(FragmentState {
                shader: h.clone(),
                entry_point: Some("fragment".into()),
                targets: vec![Some(ColorTargetState { format: FORMAT, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    };
    let id = match &pipeline.id {
        Some((h, id)) if *h == shader.0 => *id,
        _ => {
            let id = mk_pipeline("mgrr filter00", &shader.0, &pipeline.layout);
            pipeline.id = Some((shader.0.clone(), id));
            id
        }
    };
    let luma_id = match (luma_shader, &pipeline.luma_id) {
        (None, _) => None,
        (Some(l), Some((h, id))) if *h == l.0 => Some(*id),
        (Some(l), _) => {
            let id = mk_pipeline("mgrr filter03", &l.0, &pipeline.layout);
            pipeline.luma_id = Some((l.0.clone(), id));
            Some(id)
        }
    };
    let mut constants = [Vec4::ZERO; 256];
    let k = frame.blade.clamp(0.0, 1.0);
    let [c184, c185, c186] = params.registers(frame.pitch);
    constants[184] = c184 * Vec4::ONE.lerp(BLADE_TONE_COLOR, k);
    constants[185] = c185 + (Vec4::new(BLADE_TONE_SAIDO, BLADE_TONE_SAIDO, BLADE_TONE_SAIDO, c185.w) - c185) * k;
    constants[186] = c186;
    let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr filter"), contents: bytemuck::cast_slice(&constants), usage: BufferUsages::UNIFORM });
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
        let (scene, canvas, lut) = match old {
            Some(d) if d.size == (w, h) => (d.scene.clone(), d.canvas.clone(), d.lut.clone()),
            _ => (
                mk("mgrr filter scene", TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST),
                mk("mgrr filter canvas", TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC),
                device.create_texture(&TextureDescriptor {
                    label: Some("mgrr filter lut"),
                    size: Extent3d { width: 256, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: FORMAT,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                }),
            ),
        };
        if old.is_none_or(|d| d.size != (w, h) || d.lut_bytes != params.lut) {
            let texels: Vec<u8> = params.lut.iter().flat_map(|&v| [v, v, v, 255]).collect();
            queue.write_texture(
                lut.as_image_copy(),
                &texels,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256 * 4), rows_per_image: Some(1) },
                Extent3d { width: 256, height: 1, depth_or_array_layers: 1 },
            );
        }
        let scene_view = scene.create_view(&TextureViewDescriptor::default());
        let lut_view = lut.create_view(&TextureViewDescriptor::default());
        let group = device.create_bind_group(
            "mgrr filter",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((ubuf.as_entire_binding(), &scene_view, &pipeline.scene_sampler, &lut_view, &pipeline.lut_sampler)),
        );
        let canvas_view = canvas.create_view(&TextureViewDescriptor::default());
        let luma = luma_id.map(|lid| {
            let tex = match old.and_then(|d| d.luma.as_ref()) {
                Some((_, t, _)) => t.clone(),
                None => device.create_texture(&TextureDescriptor {
                    label: Some("mgrr luminance"),
                    size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: FORMAT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                    view_formats: &[],
                }),
            };
            let view = tex.create_view(&TextureViewDescriptor::default());
            (lid, tex, view)
        });
        commands.entity(entity).insert(FilterDraw { pipeline: id, scene, canvas, canvas_view, group, size: (w, h), lut, lut_bytes: params.lut, luma });
    }
}

pub(crate) fn filter_pass(
    view: ViewQuery<(&ViewTarget, &FilterDraw)>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    mut rb: ResMut<LumaReadbacks>,
    mut ctx: RenderContext,
) {
    let (target, draw) = view.into_inner();
    let Some(pipeline) = cache.get_render_pipeline(draw.pipeline) else { return };
    let size = Extent3d { width: draw.size.0, height: draw.size.1, depth_or_array_layers: 1 };
    let post = target.post_process_write();
    let encoder = ctx.command_encoder();
    // sRGB → plain copies keep the bytes: the gamma values the game filters.
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draw.scene.as_image_copy(), size);
    if let Some((lid, tex, view)) = &draw.luma {
        if let Some(luma) = cache.get_render_pipeline(*lid) {
            luma_pass(encoder, luma, &draw.group, tex, view, &device, &mut rb);
        }
    }
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr filter"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &draw.canvas_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Default::default()), store: StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &draw.group, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_texture(draw.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}

/// The luminance texel (`0x00A2F510`, per frame): `filter03` of the frame
/// into one texel at (0, 0) of its target (`0x01BE0630`, 8 x 1), then
/// copied out (the exe copies the target into one of four 8 x 8 textures,
/// `0x01BE0718 + 0x4C k`, and `0x00EAE710` locks the previous one). Here the
/// texel goes through a mapped buffer and reaches the main world a frame or
/// two later.
/// DEVIATION (*inferred*): the source sampler is point-filtered (the D3D9
/// default; the engine's sampler block for this draw is not traced).
fn luma_pass(encoder: &mut CommandEncoder, pipeline: &RenderPipeline, group: &BindGroup, tex: &Texture, view: &TextureView, device: &RenderDevice, rb: &mut LumaReadbacks) {
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr filter03"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Default::default()), store: StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }
    let buffer = rb.free.lock().unwrap().pop().unwrap_or_else(|| {
        device.create_buffer(&BufferDescriptor { label: Some("mgrr luminance"), size: 256, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false })
    });
    encoder.copy_texture_to_buffer(
        tex.as_image_copy(),
        TexelCopyBufferInfo { buffer: &buffer, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(1) } },
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    );
    rb.copied.push(buffer);
}

/// Luminance readback buffers: free pool and copies waiting to be mapped.
#[derive(Resource, Default)]
pub(crate) struct LumaReadbacks {
    free: Arc<Mutex<Vec<Buffer>>>,
    copied: Vec<Buffer>,
}

/// After submission: map the copies; the latest texel lands in `LumaFeed`.
fn map_luma(feed: Option<Res<LumaFeed>>, mut rb: ResMut<LumaReadbacks>) {
    let Some(feed) = feed else {
        rb.copied.clear();
        return;
    };
    let pool = rb.free.clone();
    for buffer in rb.copied.drain(..) {
        let (free, b2, out) = (pool.clone(), buffer.clone(), feed.0.clone());
        buffer.slice(..).map_async(MapMode::Read, move |r| {
            if r.is_ok() {
                if let Ok(data) = b2.slice(..).get_mapped_range() {
                    *out.lock().unwrap() = Some([data[0], data[1], data[2], data[3]]);
                }
                b2.unmap();
            }
            free.lock().unwrap().push(b2);
        });
    }
}
