//! The game's glare (bloom): `0x00EBDF20` (`cFilter::vftable[1]`), drawn
//! from the frame before the final filter pass, then added by the final
//! pass (`FilterShaderGather`: `+ glare · g_BloomColor`). Every pixel
//! shader is the install's (`filter01/02/05/08.pso`, translated at boot).
//!
//! Targets (`0x00A21920`): G `0x01BE08E0` 320×176 (every draw goes here,
//! the result), P `0x01BE0930` 320×176, Q `0x01BE0A20` 80×48, R
//! `0x01BE0A70` 48×32. A draw covers the region (0, 0, w, h) of G and
//! `0x00FA17A0` copies that region into the step's own target. See
//! `docs/re/shaders.md` "Glare" for the order and constants.
//!
//! DEVIATION: the exe adds the glare inside `FilterShaderGather` together
//! with the colour filter; here the colour filter (`render::filter`,
//! `filter00.pso`) stays as it is and a pass of ours adds
//! `glare.rgb · (1 / hdr_range)` to its result (the same sum, clamped to
//! 8 bits once). The samplers are linear / clamp (*inferred* from the
//! shader objects' sampler words: filter 2 or 3, address 3).

use super::d3d::D3dShaders;
use super::filter::FilterDraw;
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
use mgrr_stage::gad::FilterParams;
use std::num::NonZeroU64;

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// The glare inputs of the filter block (`*(cFilter + 0x60)`, filled by
/// `0x00EB50C0` from the Work at `cFilter + 0x25C0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlareParams {
    /// Block `+0x3C` = Work `color.w` (the bright-pass threshold of
    /// pixels with alpha 0, × 2 · hdr_range).
    pub color_w: f32,
    /// Block `+0x40..+0x4C` = `glareColor` (rgb, a = strength).
    pub glare_color: Vec4,
    /// Block `+0x74` = `glareRangeAlphaMul` (the bright-pass scale of
    /// pixels with alpha 0).
    pub alpha_mul: f32,
    /// `cFilter + 0x4430` = `hdr_range`.
    pub hdr_range: f32,
}

/// Work `+0x8C4` / `+0x8C8` (block `+0x78` / `+0x7C`): not read from the
/// GAD; the Work defaults (`0x00A2A8A0`) are 0 and 1.
const WORK_8C4: f32 = 0.0;
const WORK_8C8: f32 = 1.0;

impl GlareParams {
    pub fn from_work(f: &FilterParams) -> Self {
        GlareParams { color_w: f.color.w, glare_color: f.glare_color, alpha_mul: f.glare_range_alpha_mul, hdr_range: f.hdr_range }
    }

    /// `a + (b − a) t` (the Work lerp `0x00EAC200` covers these floats).
    pub fn lerp(&self, b: &GlareParams, t: f32) -> GlareParams {
        let f = |a: f32, b: f32| a + (b - a) * t;
        GlareParams {
            color_w: f(self.color_w, b.color_w),
            glare_color: self.glare_color + (b.glare_color - self.glare_color) * t,
            alpha_mul: f(self.alpha_mul, b.alpha_mul),
            hdr_range: f(self.hdr_range, b.hdr_range),
        }
    }

    /// `g_BloomColor` of the final pass (`0x00EB1010`: `DAT_018D5DF4` × 3,
    /// 1; `DAT_018D5DF4` = 1 / hdr_range).
    pub fn bloom(&self) -> Vec4 {
        let k = if self.hdr_range != 0.0 { 1.0 / self.hdr_range } else { 1.0 };
        Vec4::new(k, k, k, 1.0)
    }
}

/// The pixel shaders of the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sh {
    /// `filter01.pso`: horizontal 5 taps (±3.5 / ±1.5 texels of 320),
    /// tinted from `g_GlareColor1` (c185) to `g_GlareColor2` (c186) by
    /// the blurred alpha.
    F01,
    /// `filter02.pso`: vertical 5 taps (±3.5 / ±1.5 texels of 176).
    F02,
    /// `filter05.pso`: bright pass (two taps at ±2 · c185.zw; threshold /
    /// scale lerped by the alpha between c184.x/z and c184.y/w).
    F05,
    /// `filter08.pso`: `rgb · c184`, alpha = c185.w.
    F08,
}

/// A texture of the chain (G is always the render target and the copy
/// source).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tex {
    Scene,
    P,
    Q,
    R,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// Draw `src` through `sh` into the region (0, 0, w, h) of G; `add` =
    /// blend (SRCALPHA, ONE), else none. Registers c184..c186.
    Draw { sh: Sh, src: Tex, w: u32, h: u32, add: bool, regs: [Vec4; 3] },
    /// `0x00FA17A0`: copy the region (0, 0, w, h) of G into `dst`.
    Copy { dst: Tex, w: u32, h: u32 },
}

/// `edd604` (1, 1, 1, 2): the blur pair's g_MatrialColor.
const BLUR_COLOR: Vec4 = Vec4::new(1.0, 1.0, 1.0, 2.0);
/// `edd5f4` (0, 1, 0, 1): Filter05's g_MatrialColor in `0x00EB0A90`.
const HP_COLOR: Vec4 = Vec4::new(0.0, 1.0, 0.0, 1.0);

/// `0x00EB0A90` after its bright pass: copy into `dst`, `Filter02`,
/// copy, `Filter01` (c185 = glareColor · a, each below 0.1 raised to 0.1;
/// c186 = (1, 1, 1, 0)), copy.
/// Original: 0x00EB0A90
fn blur(ops: &mut Vec<Op>, g: &GlareParams, dst: Tex, w: u32, h: u32) {
    let a = g.glare_color.w;
    let tint = (g.glare_color.truncate() * a).max(Vec3::splat(0.1)).extend(0.0);
    ops.push(Op::Copy { dst, w, h });
    ops.push(Op::Draw { sh: Sh::F02, src: dst, w, h, add: false, regs: [BLUR_COLOR, Vec4::ZERO, Vec4::ZERO] });
    ops.push(Op::Copy { dst, w, h });
    ops.push(Op::Draw { sh: Sh::F01, src: dst, w, h, add: false, regs: [BLUR_COLOR, tint, Vec4::new(1.0, 1.0, 1.0, 0.0)] });
    ops.push(Op::Copy { dst, w, h });
}

/// The whole chain of one frame.
/// Original: 0x00EBDF20
pub fn chain(g: &GlareParams) -> Vec<Op> {
    let mut ops = Vec::new();
    let h2 = g.hdr_range + g.hdr_range;
    let hp = |zw: [f32; 4]| Vec4::from_array(zw);
    // Bright pass of the frame into all of G (`0x00EAE450`).
    ops.push(Op::Draw {
        sh: Sh::F05,
        src: Tex::Scene,
        w: 320,
        h: 176,
        add: false,
        regs: [Vec4::new(g.color_w * h2, g.alpha_mul, WORK_8C4 * h2, WORK_8C8), hp([0.0015625, 0.0028409092, 0.0015625, 0.0015625]), Vec4::ONE],
    });
    // (no source) → P, 320×176. DAT_01EDDAC4 (the previous glare at 0.9
    // added first) and DAT_018D5E58 (P's ping-pong) are 0 in the exe and
    // never written.
    blur(&mut ops, g, Tex::P, 320, 176);
    // P → Q, 80×48, mode 0.
    ops.push(Op::Draw { sh: Sh::F05, src: Tex::P, w: 80, h: 48, add: false, regs: [HP_COLOR, hp([0.00625, 0.010416667, 0.0015625, -0.0028409092]), Vec4::ONE] });
    blur(&mut ops, g, Tex::Q, 80, 48);
    // P → R, 48×32: mode 1 (bright pass only), then mode 2 (added, then
    // the blur pair).
    ops.push(Op::Draw { sh: Sh::F05, src: Tex::P, w: 48, h: 32, add: false, regs: [HP_COLOR, hp([0.010416667, 0.015625, 0.0, 0.0028409092]), Vec4::ONE] });
    ops.push(Op::Draw { sh: Sh::F05, src: Tex::P, w: 48, h: 32, add: true, regs: [HP_COLOR, hp([0.010416667, 0.015625, 0.0015625, 0.0]), Vec4::ONE] });
    blur(&mut ops, g, Tex::R, 48, 32);
    // Composite into G: P (1, 1, 1) alpha 0.4, then Q and R × 0.4 added
    // (`0x01EDDAA4`, `0x01EDDA94`, `0x01EDDA84`; c185.w the alpha).
    ops.push(Op::Draw { sh: Sh::F08, src: Tex::P, w: 320, h: 176, add: false, regs: [Vec4::new(1.0, 1.0, 1.0, 0.4), Vec4::new(1.0, 1.0, 1.0, 0.4), Vec4::ZERO] });
    for src in [Tex::Q, Tex::R] {
        ops.push(Op::Draw { sh: Sh::F08, src, w: 320, h: 176, add: true, regs: [Vec4::new(0.4, 0.4, 0.4, 1.0), Vec4::ONE, Vec4::ZERO] });
    }
    ops
}

fn size(t: Tex) -> (u32, u32) {
    match t {
        Tex::Scene | Tex::P => (320, 176),
        Tex::Q => (80, 48),
        Tex::R => (48, 32),
    }
}

/// Translated glare shaders (main world, built at boot).
#[derive(Resource, Clone)]
pub struct GlareShaders {
    pub f01: Handle<Shader>,
    pub f02: Handle<Shader>,
    pub f05: Handle<Shader>,
    pub f08: Handle<Shader>,
    /// Ours: frame + glare · bloom.
    pub add: Handle<Shader>,
}

impl ExtractResource<RenderApp> for GlareShaders {
    type Source = GlareShaders;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// The glare of the current frame (`None` = off).
#[derive(Resource, Clone, Default)]
pub struct GlareFrame(pub Option<GlareParams>);

impl ExtractResource<RenderApp> for GlareFrame {
    type Source = GlareFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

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

const PRELUDE: &str = "\
@group(0) @binding(0) var<uniform> glare_c: array<vec4<f32>, 256>;
@group(0) @binding(1) var glare_t0: texture_2d<f32>;
@group(0) @binding(2) var glare_s0: sampler;
@group(0) @binding(3) var glare_t1: texture_2d<f32>;
@group(0) @binding(4) var glare_s1: sampler;
";

fn translate_ps(lib: &D3dShaders, shaders: &mut Assets<Shader>, name: &str) -> anyhow::Result<Handle<Shader>> {
    let bytes = lib.bytes(name).ok_or_else(|| anyhow::anyhow!("{name} not in shader.dat"))?;
    let ps = mgrr_d3d9::Shader::parse(&bytes)?;
    let mut ps_b = StageBindings { constants: "glare_c".into(), ..default() };
    ps_b.samplers.insert(0, ("glare_t0".into(), "glare_s0".into()));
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
    src.push_str(VERTEX);
    Ok(shaders.add(Shader::from_wgsl(src, format!("embedded://mgrr_runtime/glare_{}.wgsl", name.trim_end_matches(".pso")))))
}

/// The final add (part of `FilterShaderGather`: `mad r0, glare, c187, r0`):
/// t0 the filtered frame, t1 G, c187 g_BloomColor.
const ADD: &str = "
struct Varyings { @builtin(position) position: vec4<f32>, @location(0) texcoord0: vec4<f32> };
@fragment
fn fragment(v: Varyings) -> @location(0) vec4<f32> {
    let f = textureSample(glare_t0, glare_s0, v.texcoord0.xy);
    let g = textureSample(glare_t1, glare_s1, v.texcoord0.xy);
    // Debug (MGRR_GLARE_DEBUG): 1 = G only, 2 = t0's alpha.
    if (glare_c[188].x == 1.0) { return vec4<f32>(g.rgb, 1.0); }
    if (glare_c[188].x == 2.0) { return vec4<f32>(f.aaa, 1.0); }
    return vec4<f32>(f.rgb + g.rgb * glare_c[187].rgb, f.a);
}
";

/// Translates `filter01/02/05/08.pso`.
pub fn build_glare_shaders(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<GlareShaders> {
    let add = format!("{PRELUDE}{ADD}{VERTEX}");
    Ok(GlareShaders {
        f01: translate_ps(lib, shaders, "filter01.pso")?,
        f02: translate_ps(lib, shaders, "filter02.pso")?,
        f05: translate_ps(lib, shaders, "filter05.pso")?,
        f08: translate_ps(lib, shaders, "filter08.pso")?,
        add: shaders.add(Shader::from_wgsl(add, "embedded://mgrr_runtime/glare_add.wgsl")),
    })
}

pub struct GlarePlugin;

impl Plugin for GlarePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GlareFrame>()
            .add_plugins((ExtractResourcePlugin::<GlareFrame>::default(), ExtractResourcePlugin::<GlareShaders>::default()))
            .add_systems(PostUpdate, glare_from_filter);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_glare)
            .add_systems(Render, prepare_glare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, glare_pass.in_set(Core3dSystems::PostProcess).after(super::filter::filter_pass));
    }
}

/// The glare follows the colour filter's Work (off with the filter).
fn glare_from_filter(filter: Res<super::filter::FilterFrame>, cli: Option<Res<crate::cli::Cli>>, mut glare: ResMut<GlareFrame>) {
    let want = if cli.is_some_and(|c| c.no_glare) { None } else { filter.params.as_ref().map(|p| p.glare) };
    if glare.0 != want {
        debug!("glare: {want:?}");
        glare.0 = want;
    }
}

#[derive(Resource)]
struct GlarePipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    /// (shader handle, [blend none, add]) per `Sh`, and the final add.
    ids: Vec<(Handle<Shader>, [CachedRenderPipelineId; 2])>,
    add: Option<(Handle<Shader>, CachedRenderPipelineId)>,
}

fn init_glare(mut commands: Commands, device: Res<RenderDevice>) {
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr glare",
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
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr glare"),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(GlarePipeline { layout, sampler, ids: Vec::new(), add: None });
}

struct GpuOp {
    pipeline: CachedRenderPipelineId,
    group: BindGroup,
    w: u32,
    h: u32,
}

enum Step {
    Draw(GpuOp),
    Copy(Tex, u32, u32),
}

/// Per-view targets and this frame's draws.
#[derive(Component)]
pub(crate) struct GlareDraw {
    size: (u32, u32),
    g: Texture,
    g_view: TextureView,
    p: Texture,
    q: Texture,
    r: Texture,
    frame: Texture,
    canvas: Texture,
    canvas_view: TextureView,
    steps: Vec<Step>,
    add: Option<(CachedRenderPipelineId, BindGroup)>,
}

fn tex(device: &RenderDevice, label: &'static str, (w, h): (u32, u32), usage: TextureUsages) -> Texture {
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
}

#[allow(clippy::too_many_arguments)]
fn prepare_glare(
    mut commands: Commands,
    frame: Res<GlareFrame>,
    shaders: Option<Res<GlareShaders>>,
    pipeline: Option<ResMut<GlarePipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedView, Option<&FilterDraw>, Option<&GlareDraw>), With<crate::camera::GameCameraView>>,
) {
    let (Some(shaders), Some(mut pipeline)) = (shaders, pipeline) else { return };
    let Some(params) = frame.0 else {
        for (e, _, _, d) in &views {
            if d.is_some() {
                commands.entity(e).remove::<GlareDraw>();
            }
        }
        return;
    };
    let mk = |label: &'static str, h: &Handle<Shader>, blend: Option<BlendState>, layout: &BindGroupLayoutDescriptor| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            vertex: VertexState { shader: h.clone(), entry_point: Some("vertex".into()), ..default() },
            fragment: Some(FragmentState {
                shader: h.clone(),
                entry_point: Some("fragment".into()),
                targets: vec![Some(ColorTargetState { format: FORMAT, blend, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    };
    let handles = [&shaders.f01, &shaders.f02, &shaders.f05, &shaders.f08];
    if pipeline.ids.len() != 4 || pipeline.ids.iter().zip(handles).any(|((h, _), n)| h != n) {
        // D3DBLEND_SRCALPHA, D3DBLEND_ONE (5, 2), op add, for colour and alpha.
        let add = BlendComponent { src_factor: BlendFactor::SrcAlpha, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let ids = handles.iter().map(|h| ((*h).clone(), [mk("mgrr glare", h, None, &pipeline.layout), mk("mgrr glare add", h, Some(BlendState { color: add, alpha: add }), &pipeline.layout)])).collect();
        pipeline.ids = ids;
    }
    let add_id = match &pipeline.add {
        Some((h, id)) if *h == shaders.add => *id,
        _ => {
            let id = mk("mgrr glare final", &shaders.add, None, &pipeline.layout);
            pipeline.add = Some((shaders.add.clone(), id));
            id
        }
    };
    let layout = cache.get_bind_group_layout(&pipeline.layout);
    let ops = chain(&params);
    for (entity, view, filter, old) in &views {
        let Some(filter) = filter else { continue };
        let (w, h) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let small = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let (g, p, q, r, fr, canvas) = match old {
            Some(d) if d.size == (w, h) => (d.g.clone(), d.p.clone(), d.q.clone(), d.r.clone(), d.frame.clone(), d.canvas.clone()),
            _ => (
                tex(&device, "mgrr glare G", (320, 176), TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC),
                tex(&device, "mgrr glare P", size(Tex::P), small),
                tex(&device, "mgrr glare Q", size(Tex::Q), small),
                tex(&device, "mgrr glare R", size(Tex::R), small),
                tex(&device, "mgrr glare frame", (w, h), small),
                tex(&device, "mgrr glare canvas", (w, h), TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC),
            ),
        };
        let scene_view = filter.scene().create_view(&TextureViewDescriptor::default());
        let views_of = [&p, &q, &r].map(|t| t.create_view(&TextureViewDescriptor::default()));
        let g_view = g.create_view(&TextureViewDescriptor::default());
        let mut steps = Vec::with_capacity(ops.len());
        for op in &ops {
            match *op {
                Op::Copy { dst, w, h } => steps.push(Step::Copy(dst, w, h)),
                Op::Draw { sh, src, w, h, add, regs } => {
                    let mut c = [Vec4::ZERO; 256];
                    c[184..187].copy_from_slice(&regs);
                    let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr glare"), contents: bytemuck::cast_slice(&c), usage: BufferUsages::UNIFORM });
                    let src_view = match src {
                        Tex::Scene => &scene_view,
                        Tex::P => &views_of[0],
                        Tex::Q => &views_of[1],
                        Tex::R => &views_of[2],
                    };
                    let group = device.create_bind_group("mgrr glare", &layout, &BindGroupEntries::sequential((ubuf.as_entire_binding(), src_view, &pipeline.sampler, src_view, &pipeline.sampler)));
                    let k = sh as usize;
                    steps.push(Step::Draw(GpuOp { pipeline: pipeline.ids[k].1[add as usize], group, w, h }));
                }
            }
        }
        let mut c = [Vec4::ZERO; 256];
        c[187] = params.bloom();
        let debug = std::env::var("MGRR_GLARE_DEBUG").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        c[188].x = debug;
        let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr glare final"), contents: bytemuck::cast_slice(&c), usage: BufferUsages::UNIFORM });
        let frame_view = fr.create_view(&TextureViewDescriptor::default());
        let first = if debug == 2.0 { &scene_view } else { &frame_view };
        let group = device.create_bind_group("mgrr glare final", &layout, &BindGroupEntries::sequential((ubuf.as_entire_binding(), first, &pipeline.sampler, &g_view, &pipeline.sampler)));
        let canvas_view = canvas.create_view(&TextureViewDescriptor::default());
        commands.entity(entity).insert(GlareDraw { size: (w, h), g, g_view, p, q, r, frame: fr, canvas, canvas_view, steps, add: Some((add_id, group)) });
    }
}

pub(crate) fn glare_pass(view: ViewQuery<(&ViewTarget, &GlareDraw)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, draw) = view.into_inner();
    let Some((add_id, add_group)) = &draw.add else { return };
    // Every pipeline ready, or the frame goes out without glare.
    let ready = draw.steps.iter().all(|s| match s {
        Step::Draw(op) => cache.get_render_pipeline(op.pipeline).is_some(),
        Step::Copy(..) => true,
    });
    let Some(add) = cache.get_render_pipeline(*add_id) else { return };
    if !ready {
        return;
    }
    let encoder = ctx.command_encoder();
    for step in &draw.steps {
        match step {
            Step::Draw(op) => {
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("mgrr glare"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &draw.g_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_viewport(0.0, 0.0, op.w as f32, op.h as f32, 0.0, 1.0);
                pass.set_pipeline(cache.get_render_pipeline(op.pipeline).unwrap());
                pass.set_bind_group(0, &op.group, &[]);
                pass.draw(0..3, 0..1);
            }
            Step::Copy(dst, w, h) => {
                let t = match dst {
                    Tex::P => &draw.p,
                    Tex::Q => &draw.q,
                    Tex::R => &draw.r,
                    Tex::Scene => continue,
                };
                encoder.copy_texture_to_texture(draw.g.as_image_copy(), t.as_image_copy(), Extent3d { width: *w, height: *h, depth_or_array_layers: 1 });
            }
        }
    }
    // The final add, on the bytes of the filtered frame (gamma values).
    let size = Extent3d { width: draw.size.0, height: draw.size.1, depth_or_array_layers: 1 };
    let post = target.post_process_write();
    encoder.copy_texture_to_texture(post.source_texture.as_image_copy(), draw.frame.as_image_copy(), size);
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("mgrr glare final"),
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
        pass.set_pipeline(add);
        pass.set_bind_group(0, add_group, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_texture(draw.canvas.as_image_copy(), post.destination_texture.as_image_copy(), size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_order() {
        let g = GlareParams { color_w: 0.5, glare_color: Vec4::new(0.5, 0.02, 1.0, 0.5), alpha_mul: 1.0, hdr_range: 2.0 };
        let ops = chain(&g);
        // bright pass + 3 blurs (5 each) + 3 extra bright passes + 3 composites
        assert_eq!(ops.len(), 1 + 15 + 3 + 3);
        match ops[0] {
            Op::Draw { sh: Sh::F05, src: Tex::Scene, regs, .. } => assert_eq!(regs[0], Vec4::new(2.0, 1.0, 0.0, 1.0)),
            _ => panic!(),
        }
        match ops[4] {
            Op::Draw { sh: Sh::F01, regs, .. } => assert_eq!(regs[1], Vec4::new(0.25, 0.1, 0.5, 0.0)),
            _ => panic!(),
        }
        assert!(matches!(ops.last(), Some(Op::Draw { sh: Sh::F08, src: Tex::R, add: true, .. })));
        assert_eq!(g.bloom(), Vec4::new(0.5, 0.5, 0.5, 1.0));
    }
}
