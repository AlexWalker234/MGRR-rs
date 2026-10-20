//! The game's final screen pass: `FilterShaderGather.pso` /
//! `FilterShaderGatherNoise.pso` (`shader2.dat`, translated from the install
//! at boot), drawn by `0x00EB84F0` from `0x00A20B10` (frame slot 0x62,
//! `0x00A3AB10`), driven by the stage `.gad`'s `<Filter>` block:
//!
//! * tone curve: `ColorTableTexture` (s2), a 256-entry table looked up per
//!   channel, rebuilt every frame from the `pnt` control points and the
//!   adapted luminance (`mgrr_stage::tone::ToneCurve`, `0x00EB4790`);
//! * saturation: `g_Saido` (c186) = `saido` (the result is
//!   `rgb + (rgb - luma) · saido`, luma weights 0.298912 / 0.586611 / 0.114478);
//! * `g_MulColor` (c184) = `color` (multiplier) and `g_AddColor` (c185)
//!   = `addColor` (added, fading towards the bottom of the screen by `w`);
//! * the glare (`render::glare`, target G, s1) × `g_BloomColor` (c187) added;
//! * × `g_Brightness` (c188) = the brightness option × 0.2 (`0x009C5300`);
//! * the noise variant (outside Blade Mode) multiplies by
//!   `1 + g_NoiseColor.w · (noise · g_NoiseColor − 1)`, the noise texture
//!   (s3) at `uv · g_NoiseOffset.xy + g_NoiseOffset.zw` (`0x00A20B10`).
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
//! The glare chain (`render::glare`) runs before this pass and leaves its
//! result in G. `filter00.pso` (the older colour filter) is not drawn by the
//! PC exe's frame. The DOF draw is not reached either (`docs/re/shaders.md`).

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

/// The translated final-pass shaders (main world: created at boot):
/// `FilterShaderGather` and `FilterShaderGatherNoise`.
#[derive(Resource, Clone)]
pub struct FilterShader {
    pub plain: Handle<Shader>,
    pub noise: Handle<Shader>,
}

/// `pre_texture.wtb` entry 12 (id `125dfc87`, 128 × 128 R8G8B8): the
/// `NoiseTexture` (s3) of the noise variant, as RGBA bytes. `0x00EB2340`
/// binds entry 12 of the `pre_texture` pack (`0x01EDD5D0`, loaded by
/// `0x00EAF700`) when the pack holds at least 12 textures, else none.
#[derive(Resource, Clone)]
pub struct NoiseTexture {
    pub rgba: Arc<Vec<u8>>,
    pub size: (u32, u32),
}

impl NoiseTexture {
    pub const INDEX: usize = 12;

    /// Entry [`Self::INDEX`] of `pre_texture.wtb`.
    pub fn from_wtb(wtb: &[u8]) -> anyhow::Result<NoiseTexture> {
        let set = mgrr_formats::wta::TextureSet::from_wtb(wtb)?;
        let t = set.textures.get(Self::INDEX).ok_or_else(|| anyhow::anyhow!("pre_texture.wtb has no entry {}", Self::INDEX))?;
        let dds = t.parse_dds()?;
        let rgba = dds.decode_rgba8().ok_or_else(|| anyhow::anyhow!("noise texture: {:?} not decodable", dds.format))?;
        Ok(NoiseTexture { rgba: Arc::new(rgba), size: (dds.width, dds.height) })
    }
}

/// The brightness option (`GraphicOption`, `DAT_01B6EFC0`, 0..10): the
/// default `0x009C7A20` writes when the option is missing. The port has no
/// options screen.
pub const BRIGHTNESS_OPTION: u32 = 5;

/// `g_Brightness` (c188) for an option value (`0x009C5300`: rgb × option ×
/// 0.2, w 1).
pub fn brightness(option: u32) -> Vec4 {
    let k = option as f32 * 0.2;
    Vec4::new(k, k, k, 1.0)
}

/// One step of the noise offset (`0x00A20B10`, every final pass unless
/// `DAT_01BEA080 & 0x100000`): xy = `m_noiseParam.xy`; z and w move by
/// `m_noiseParam.z / w · sin t` and are wrapped into −1..1 by whole steps of
/// 1 (`t` = `DAT_01F6C938`, the summed game speed).
/// Original: 0x00A20B10
pub fn step_noise_offset(t: f32, param: Vec4, offset: Vec4) -> Vec4 {
    let s = t.sin();
    let wrap = |mut v: f32| {
        while v > 1.0 {
            v -= 1.0;
        }
        while v < -1.0 {
            v += 1.0;
        }
        v
    };
    Vec4::new(param.x, param.y, wrap(param.z * s + offset.z), wrap(param.w * s + offset.w))
}

/// The noise clock `DAT_01BE85F0` after one frame: plus the value
/// (`0x00E049B0`: result `+0x18`) of the speed handle `0x01BE9454`, a speed
/// object on channel 3 (`0x00A4B150`: `0x00E08640(3)`).
///
/// Original: 0x00A4B610
pub fn accumulate_noise_time(acc: f32, speed: f32) -> f32 {
    acc + speed
}

/// `t` of the noise step (`DAT_01F6C938`, set once a frame by
/// `0x00A28830`): in event mode 3 (`0x00E6B900`: `DAT_01DD9ED4 != 0`) the
/// event's time (`0x00E773A0` on `+0x3610`: −1 without one), else
/// `DAT_01F6C8E0`, the copy of the noise clock `DAT_01BE85F0` that
/// `0x00FC1520` makes each frame.
///
/// Original: 0x00A28830 (the `DAT_01F6C938` part)
pub fn noise_time(event_mode3: bool, event_time: Option<f32>, clock: f32) -> f32 {
    if event_mode3 {
        event_time.unwrap_or(-1.0)
    } else {
        clock
    }
}

/// `DAT_01BEA080` bit that freezes the noise offset (`0x00A20B10` skips
/// the step while it is set; no setter traced).
pub const FLAG_NOISE_FREEZE: u32 = 0x0010_0000;

/// The noise half of the final pass driver: with the glare drawn this frame
/// (`DAT_018D1F70`) the offset steps unless [`FLAG_NOISE_FREEZE`] is set in
/// `flags_080`; without it the pass is a plain copy (`0x00EB76A0`) and the
/// offset is left alone. The offset starts at zero (the guarded first-use
/// init of `0x01BE6710..0x01BE671C`).
/// Original: 0x00A20B10
pub fn final_pass_noise(glare_drawn: bool, flags_080: u32, t: f32, param: Vec4, offset: Vec4) -> Vec4 {
    if !glare_drawn || flags_080 & FLAG_NOISE_FREEZE != 0 {
        return offset;
    }
    step_noise_offset(t, param, offset)
}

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
    /// `1 − dir.y²` of the camera while it looks down, else 1 (`0x00EB50C0`).
    pub pitch: f32,
    /// Raiden in Blade Mode (`0x00A20B10`: player manager `vtable +0x28(−1)`
    /// → object `+0x48` → `vtable +0x32C`): the plain `FilterShaderGather`
    /// (`0x01EDCE10`); else the noise variant (`0x01EDCEA8`).
    pub plain: bool,
    /// The noise clock (`DAT_01BE85F0`, [`accumulate_noise_time`]) and the noise registers: c189
    /// `g_NoiseOffset` ([`step_noise_offset`]), c190 `g_NoiseColor`
    /// (`m_noiseCol`).
    pub noise_t: f32,
    pub noise: [Vec4; 2],
}

impl Default for FilterFrame {
    fn default() -> Self {
        FilterFrame { params: None, pitch: 1.0, plain: false, noise_t: 0.0, noise: [Vec4::ZERO; 2] }
    }
}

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

    /// `FilterShaderGather`'s registers as the exe sets them (`0x00EB50C0`
    /// builds the block, `0x00EB1010` uploads it): c184 g_MulColor = block
    /// `+0x30` colour.rgb / hdr_range, w = 2 · hdr_range · colour.w (not read
    /// by the shader); c185 g_AddColor = block `+0x50` addColor.rgb · p, w =
    /// 1 / (p · addColor.w) with p = 1 − dir.y² while the camera looks down
    /// (else 1); c186 g_Saido = block `+0x60` saido.rgb + the auto-exposure
    /// term, w = block `+0x70` glareRange.
    /// Original: 0x00EB1010
    pub fn registers(&self, pitch: f32) -> [Vec4; 3] {
        let [color, saido, add] = self.constants;
        let hdr = if self.hdr_range != 0.0 { self.hdr_range } else { 1.0 };
        let aw = pitch * add.w;
        [
            (color.truncate() / hdr).extend(2.0 * hdr * color.w),
            (add.truncate() * pitch).extend(if aw != 0.0 { 1.0 / aw } else { f32::MAX }),
            (saido.truncate() + Vec3::splat(self.saido_term)).extend(self.glare_range),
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

impl ExtractResource<RenderApp> for NoiseTexture {
    type Source = NoiseTexture;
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

/// Translates `FilterShaderGather.pso` and `FilterShaderGatherNoise.pso`
/// (`0x00A30E20` loads them with `FilterShaderGather(Noise).vso`, a
/// position × `g_WorldViewProjMatrix` + texcoord pass: here our fullscreen
/// triangle with texel-centre coordinates).
pub fn build_filter_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<FilterShader> {
    Ok(FilterShader {
        plain: build_post_shader(lib, shaders, "filtershadergather.pso", VERTEX)?,
        noise: build_post_shader(lib, shaders, "filtershadergathernoise.pso", VERTEX)?,
    })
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
/// glare G, s2 the tone table, s3 the noise) and one of our fullscreen
/// vertex stages.
fn build_post_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>, name: &str, vertex: &str) -> anyhow::Result<Handle<Shader>> {
    let bytes = lib.bytes(name).ok_or_else(|| anyhow::anyhow!("{name} not in shader.dat"))?;
    let ps = mgrr_d3d9::Shader::parse(&bytes)?;
    let prelude = "\
@group(0) @binding(0) var<uniform> filter_c: array<vec4<f32>, 256>;
@group(0) @binding(1) var filter_scene_t: texture_2d<f32>;
@group(0) @binding(2) var filter_scene_s: sampler;
@group(0) @binding(3) var filter_glare_t: texture_2d<f32>;
@group(0) @binding(4) var filter_glare_s: sampler;
@group(0) @binding(5) var filter_lut_t: texture_2d<f32>;
@group(0) @binding(6) var filter_lut_s: sampler;
@group(0) @binding(7) var filter_noise_t: texture_2d<f32>;
@group(0) @binding(8) var filter_noise_s: sampler;
";
    let mut ps_b = StageBindings { constants: "filter_c".into(), ..default() };
    for (slot, name) in ["scene", "glare", "lut", "noise"].iter().enumerate() {
        ps_b.samplers.insert(slot as u32, (format!("filter_{name}_t"), format!("filter_{name}_s")));
    }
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
                ExtractResourcePlugin::<NoiseTexture>::default(),
            ));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<LumaReadbacks>()
            .add_systems(RenderStartup, init_filter)
            .add_systems(Render, prepare_filter.in_set(RenderSystems::PrepareBindGroups).after(super::glare::prepare_glare))
            .add_systems(Render, map_luma.in_set(RenderSystems::Cleanup))
            .add_systems(Core3d, filter_pass.in_set(Core3dSystems::PostProcess));
    }
}

#[derive(Resource)]
struct FilterPipeline {
    layout: BindGroupLayoutDescriptor,
    scene_sampler: Sampler,
    glare_sampler: Sampler,
    lut_sampler: Sampler,
    noise_sampler: Sampler,
    /// 1 × 1 zero texture: G when the glare is off, the noise when none.
    black: TextureView,
    /// The uploaded noise texture.
    noise: Option<TextureView>,
    /// (plain, noise) gather pipelines.
    ids: Option<([Handle<Shader>; 2], [CachedRenderPipelineId; 2])>,
    luma_id: Option<(Handle<Shader>, CachedRenderPipelineId)>,
}

/// Samplers from the shader objects' sampler words (`0x00EB6C40`,
/// `0x00EB6E20`): `g_Sampler[0..1]` filter 2 (3 with anisotropy), address 3
/// (clamp); `ColorTableTexture` filter 1 (point), clamp; `NoiseTexture`
/// filter 2 / 3, address 1 (wrap). s0 is sampled at texel centres, where
/// point and linear agree (point here, as `filter03` needs it).
fn init_filter(mut commands: Commands, device: Res<RenderDevice>) {
    let tex = || (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering));
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr filter",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (uniform_buffer_sized(false, NonZeroU64::new(256 * 16)), tex().0, tex().1, tex().0, tex().1, tex().0, tex().1, tex().0, tex().1),
        ),
    );
    let mk = |filter, address| {
        device.create_sampler(&SamplerDescriptor {
            label: Some("mgrr filter"),
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: filter,
            min_filter: filter,
            ..default()
        })
    };
    let black = device
        .create_texture(&TextureDescriptor {
            label: Some("mgrr filter black"),
            size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor::default());
    commands.insert_resource(FilterPipeline {
        layout,
        scene_sampler: mk(FilterMode::Nearest, AddressMode::ClampToEdge),
        glare_sampler: mk(FilterMode::Linear, AddressMode::ClampToEdge),
        lut_sampler: mk(FilterMode::Nearest, AddressMode::ClampToEdge),
        noise_sampler: mk(FilterMode::Linear, AddressMode::Repeat),
        black,
        noise: None,
        ids: None,
        luma_id: None,
    });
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

#[allow(clippy::too_many_arguments)]
fn prepare_filter(
    mut commands: Commands,
    frame: Res<FilterFrame>,
    shader: Option<Res<FilterShader>>,
    luma_shader: Option<Res<LumaShader>>,
    noise_tex: Option<Res<NoiseTexture>>,
    pipeline: Option<ResMut<FilterPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<(Entity, &ExtractedView, Option<&FilterDraw>, Option<&super::glare::GlareDraw>), With<crate::camera::GameCameraView>>,
) {
    let (Some(shader), Some(mut pipeline)) = (shader, pipeline) else { return };
    let Some(params) = &frame.params else {
        for (e, _, d, _) in &views {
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
    let handles = [shader.plain.clone(), shader.noise.clone()];
    let ids = match &pipeline.ids {
        Some((h, ids)) if *h == handles => *ids,
        _ => {
            let ids = [mk_pipeline("mgrr FilterShaderGather", &handles[0], &pipeline.layout), mk_pipeline("mgrr FilterShaderGatherNoise", &handles[1], &pipeline.layout)];
            pipeline.ids = Some((handles, ids));
            ids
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
    if pipeline.noise.is_none() {
        if let Some(n) = &noise_tex {
            let size = Extent3d { width: n.size.0, height: n.size.1, depth_or_array_layers: 1 };
            let t = device.create_texture(&TextureDescriptor {
                label: Some("mgrr noise"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(t.as_image_copy(), &n.rgba, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n.size.0 * 4), rows_per_image: Some(n.size.1) }, size);
            pipeline.noise = Some(t.create_view(&TextureViewDescriptor::default()));
        }
    }
    // Without the noise texture the exe binds none; here the plain pass.
    let id = if frame.plain || pipeline.noise.is_none() { ids[0] } else { ids[1] };
    let mut constants = [Vec4::ZERO; 256];
    let [c184, c185, c186] = params.registers(frame.pitch);
    constants[184] = c184;
    constants[185] = c185;
    constants[186] = c186;
    constants[187] = params.glare.bloom();
    constants[188] = brightness(BRIGHTNESS_OPTION);
    constants[189] = frame.noise[0];
    constants[190] = frame.noise[1];
    let ubuf = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr filter"), contents: bytemuck::cast_slice(&constants), usage: BufferUsages::UNIFORM });
    for (entity, view, old, glare) in &views {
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
        let glare_view = glare.map_or(&pipeline.black, |g| g.result());
        let noise_view = pipeline.noise.as_ref().unwrap_or(&pipeline.black);
        let group = device.create_bind_group(
            "mgrr filter",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((
                ubuf.as_entire_binding(),
                &scene_view,
                &pipeline.scene_sampler,
                glare_view,
                &pipeline.glare_sampler,
                &lut_view,
                &pipeline.lut_sampler,
                noise_view,
                &pipeline.noise_sampler,
            )),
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

/// The final pass (`0x00EB84F0`): s0 the frame (`0x00F98ED0(0)`), s1 the
/// glare target G (`0x01BE08E0`), into the back buffer.
/// Original: 0x00EB84F0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_pass_noise_gates() {
        let p = Vec4::new(1.0, 2.0, 0.5, 0.5);
        let o = Vec4::new(0.0, 0.0, 0.25, -0.25);
        assert_eq!(final_pass_noise(false, 0, 1.0, p, o), o);
        assert_eq!(final_pass_noise(true, FLAG_NOISE_FREEZE, 1.0, p, o), o);
        assert_eq!(final_pass_noise(true, 0, 1.0, p, o), step_noise_offset(1.0, p, o));
        assert_eq!(accumulate_noise_time(2.0, 0.5), 2.5);
        assert_eq!(noise_time(false, Some(9.0), 2.5), 2.5);
        assert_eq!(noise_time(true, Some(9.0), 2.5), 9.0);
        assert_eq!(noise_time(true, None, 2.5), -1.0);
    }

    #[test]
    fn noise_offset_steps_and_wraps() {
        let p = Vec4::new(7.0, 9.3, 7.0, 10.0);
        let t = 1.0f32;
        let o = step_noise_offset(t, p, Vec4::ZERO);
        assert_eq!((o.x, o.y), (7.0, 9.3));
        // 7 · sin 1 = 5.89 → 0.89 (whole steps of 1), 10 · sin 1 = 8.41 → 0.41.
        assert!((o.z - (7.0 * t.sin() - 5.0)).abs() < 1e-5, "{o}");
        assert!((o.w - (10.0 * t.sin() - 8.0)).abs() < 1e-5, "{o}");
        let n = step_noise_offset(4.0, p, Vec4::ZERO);
        assert!(n.z >= -1.0 && n.z <= 1.0 && n.w >= -1.0 && n.w <= 1.0, "{n}");
        // 7 · sin 4 = −5.30 → −0.30.
        assert!((n.z - (7.0 * 4.0f32.sin() + 5.0)).abs() < 1e-5, "{n}");
    }

    #[test]
    fn gather_register_order() {
        let f = FilterGpu {
            constants: [Vec4::new(2.0, 2.0, 2.0, 0.5), Vec4::new(0.1, 0.2, 0.3, 0.0), Vec4::new(0.4, 0.4, 0.4, 2.0)],
            work: None,
            saido_term: 0.0,
            lut: [0; 256],
            hdr_range: 2.0,
            glare_range: 0.7,
            glare: super::super::glare::GlareParams::default(),
        };
        let [mul, add, saido] = f.registers(1.0);
        assert_eq!(mul, Vec4::new(1.0, 1.0, 1.0, 2.0));
        assert_eq!(add, Vec4::new(0.4, 0.4, 0.4, 0.5));
        assert_eq!(saido, Vec4::new(0.1, 0.2, 0.3, 0.7));
        assert_eq!(brightness(BRIGHTNESS_OPTION), Vec4::ONE);
    }
}
