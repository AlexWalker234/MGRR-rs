//! The engine's directional shadow maps (`docs/re/shadows.md`), drawn with
//! the game's own shaders:
//!
//! * the shadow manager (`0x0189F6F0`) fits two cascades in play, four
//!   during in-engine events, around the game camera each frame
//!   (`mgrr_stage::shadow::ShadowFit`, `0x00A45A50`);
//! * per cascade `k` the passes registered by `0x00A43440` run in order:
//!   the casters (`0x00A42BA0`: a 1024² map cleared to 0 / depth 1, every
//!   shadow-casting material with `ModelShaderShadowCaster*`, writing
//!   `1 − |z_light| / far`), then the receiver (`0x00A2FD70`, `0x00A3A4C0`,
//!   `0x00A42ED0`): a full-screen `ModelShaderNewShadowReceiver` pass that
//!   rebuilds each pixel's world position from the screen-space Z map
//!   (`ModelShaderZMap*`), tests it against cascade `k` with four taps and
//!   writes the result into the screen-size shadow mask's blue channel.
//!   Stencil `NOTEQUAL 1`, pass `INCR` leaves every pixel to the first
//!   cascade that covers it; cascades after the first blend `MIN` into blue /
//!   alpha only;
//! * the colour pass reads the mask (`Shadow_Tex_sampler`, s11) at the
//!   pixel's screen position: `shadow = saturate(mask.z + g_ShadowUse)`.
//!
//! On Bevy each cascade and the Z map are cameras drawing the materials'
//! caster / Z-map twins (render layers [`CASTER_LAYER`], [`ZMAP_LAYER`],
//! `render::model::upload_shadow_materials`) into `R32Float` images; the
//! receiver is our pass in the game camera's `Core3d` schedule before the
//! opaque pass, with its own stencil buffer.
//!
//! The receiver's bias is the GAD `m_margin[k]` × 0.1 (cascade 0) / 0.25
//! in depth normalised by the cascades' far (`0x00A3A4C0`): with the
//! stages' margins (1.2 .. 7) that is several metres, so in play the
//! cascades only darken under large structures (the light maps hold the
//! rest). With a tiny bias (a diagnostic, not shipped) the cascade shadows
//! land exactly on the light maps' baked shadows, which checks the fit, the
//! matrices and the mask lookup. `MGRR_SHOW_SHADOW_MASK=1` shows the mask
//! instead of the frame; `MGRR_SHADOW_LOG=1` logs the fit.
//!
//! DEVIATIONS (inferred, CLAUDE.md §9): the mask is cleared to 1 (lit)
//! before the receivers (the clear is not traced); the map is 1024² (1536²
//! with the config flag `0x01BEA084 & 0x40`, not ported); the casters' depth
//! limit (`+0xE84[k]`, written by the spot-light path only) is 1; the
//! receiver's full-screen quad samples texel centres; the shadow blur
//! (`0x00A42C80`) and the spot / point light shadows (the `0x00A45A50` pool
//! path) are not ported.

use super::d3d::D3dShaders;
use crate::camera::{GameCamera, GameCameraView};
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraProjection, CameraUpdateSystems, ImageRenderTarget, RenderTarget, SubCameraView};
use bevy::core_pipeline::core_3d::main_opaque_pass_3d;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::image::ImageSampler;
use bevy::math::Vec3A;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mgrr_d3d9::bytecode::Usage;
use mgrr_d3d9::wgsl::{translate, PairOptions, StageBindings, VertexInput};
use mgrr_stage::gad::ShadowParam;
use mgrr_stage::shadow::{ShadowCamera, ShadowFit, ShadowFrame};
use std::num::NonZeroU64;

/// Render layer of the shadow-caster twins (the cascade cameras).
pub const CASTER_LAYER: usize = 2;
/// Render layer of the Z-map twins (the Z-map camera).
pub const ZMAP_LAYER: usize = 3;
/// Cascades of the shadow manager.
pub const CASCADES: usize = 4;
/// Shadow map size (`0x01BE1C90`).
pub const MAP_SIZE: u32 = 1024;

/// The screen-space shadow mask (`0x01BE1CE0`, `Shadow_Tex_sampler`).
pub const SHADOW_MASK: Handle<Image> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a50");
/// The screen-space Z map (`g_Z_sampler`).
pub const ZMAP: Handle<Image> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a51");
/// The cascade maps.
pub const CASCADE_MAPS: [Handle<Image>; CASCADES] = [
    uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a52"),
    uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a53"),
    uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a54"),
    uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a55"),
];

const MASK_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: TextureFormat = TextureFormat::R32Float;
const STENCIL_FORMAT: TextureFormat = TextureFormat::Depth24PlusStencil8;

/// The shadow manager's values of this frame (main world; the light
/// buffer's `SHADOW` registers come from here).
#[derive(Resource, Debug, Clone, Default)]
pub struct ShadowView {
    pub active: bool,
    pub frame: ShadowFrame,
    pub param: Option<ShadowParam>,
    /// `g_CameraParam`: near, far − near, 1 / P00, 1 / P11.
    pub camera_param: Vec4,
    /// Mask size in pixels.
    pub screen: UVec2,
}

impl ShadowView {
    /// The light buffer's `SHADOW` registers (`render::lights::layout`).
    pub fn registers(&self) -> [Vec4; 3] {
        let far_inv = if self.frame.far > 0.0 { 1.0 / self.frame.far } else { 0.0 };
        let nki = self.param.map_or(0.0, |p| p.nki_base);
        let s = self.screen.max(UVec2::ONE).as_vec2();
        [Vec4::new(far_inv, 1.0, nki, 0.0), self.camera_param, Vec4::new(0.5 / s.x, 0.5 / s.y, 0.0, 0.0)]
    }
}

/// The cascade fit's persistent state.
#[derive(Resource, Default)]
struct FitState(ShadowFit);

/// A cascade camera.
#[derive(Component)]
struct CascadeCamera(usize);

/// The Z-map camera.
#[derive(Component)]
struct ZMapCamera;

/// The receiver's register files (main world → render world).
#[derive(Resource, Clone, Default)]
pub struct ReceiverFrame {
    /// A stage is drawn: the mask is cleared (and receives cascades).
    pub stage: bool,
    pub vs: Vec<Vec4>,
    /// One pixel-shader register file per drawn cascade.
    pub ps: Vec<Vec<Vec4>>,
}

impl ExtractResource<RenderApp> for ReceiverFrame {
    type Source = ReceiverFrame;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// The translated receiver pair (main world: created at boot).
#[derive(Resource, Clone)]
pub struct ReceiverShader(pub Handle<Shader>);

impl ExtractResource<RenderApp> for ReceiverShader {
    type Source = ReceiverShader;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

/// The cascade projection as the exe builds it (`0x00DDCBB0`, z 0..1).
#[derive(Debug, Clone)]
struct D3dOrtho {
    clip_from_view: Mat4,
    far: f32,
}

impl CameraProjection for D3dOrtho {
    fn get_clip_from_view(&self) -> Mat4 {
        self.clip_from_view
    }

    fn get_clip_from_view_for_sub(&self, _sub_view: &SubCameraView) -> Mat4 {
        self.clip_from_view
    }

    fn update(&mut self, _width: f32, _height: f32) {}

    fn far(&self) -> f32 {
        self.far
    }

    fn get_frustum_corners(&self, _z_near: f32, _z_far: f32) -> [Vec3A; 8] {
        let inv = self.clip_from_view.inverse();
        let c = |x: f32, y: f32, z: f32| Vec3A::from(inv.project_point3(Vec3::new(x, y, z)));
        [c(1.0, -1.0, 0.0), c(1.0, 1.0, 0.0), c(-1.0, 1.0, 0.0), c(-1.0, -1.0, 0.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, -1.0, 1.0)]
    }
}

pub struct ShadowPlugin;

impl Plugin for ShadowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShadowView>()
            .init_resource::<FitState>()
            .init_resource::<ReceiverFrame>()
            .add_plugins((ExtractResourcePlugin::<ReceiverFrame>::default(), ExtractResourcePlugin::<ReceiverShader>::default()))
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, fit_shadows.before(CameraUpdateSystems).before(bevy::transform::TransformSystems::Propagate));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_receiver)
            .add_systems(Render, prepare_receiver.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core3d, receiver_pass.in_set(Core3dSystems::MainPass).before(main_opaque_pass_3d));
        if std::env::var_os("MGRR_SHOW_SHADOW_MASK").is_some() {
            render_app.add_systems(Core3d, show_mask.in_set(Core3dSystems::PostProcess).after(super::filter::filter_pass));
        }
    }
}

fn target_image(w: u32, h: u32, format: TextureFormat, fill: &[u8]) -> Image {
    let mut img = Image::new_fill(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, fill, format, RenderAssetUsages::default());
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST | TextureUsages::COPY_SRC;
    img.sampler = ImageSampler::nearest();
    img
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let one = 1.0f32.to_le_bytes();
    let zero = 0.0f32.to_le_bytes();
    images.insert(SHADOW_MASK.id(), target_image(1, 1, MASK_FORMAT, &[255; 4])).expect("shadow mask");
    images.insert(ZMAP.id(), target_image(1, 1, DEPTH_FORMAT, &one)).expect("z map");
    for (k, h) in CASCADE_MAPS.iter().enumerate() {
        images.insert(h.id(), target_image(MAP_SIZE, MAP_SIZE, DEPTH_FORMAT, &zero)).expect("shadow map");
        // The caster pass clears colour 0 (ARGB 0xFF000000) and depth.
        commands.spawn((
            CascadeCamera(k),
            Camera3d::default(),
            Camera { order: -10 + k as isize, is_active: false, clear_color: ClearColorConfig::Custom(Color::linear_rgba(0.0, 0.0, 0.0, 1.0)), ..default() },
            RenderTarget::Image(ImageRenderTarget { handle: h.clone(), scale_factor: 1.0 }),
            Projection::custom(D3dOrtho { clip_from_view: Mat4::IDENTITY, far: 1.0 }),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            RenderLayers::layer(CASTER_LAYER),
            Transform::IDENTITY,
            Name::new(format!("shadow cascade {k}")),
        ));
    }
    commands.spawn((
        ZMapCamera,
        Camera3d::default(),
        Camera { order: -5, is_active: false, clear_color: ClearColorConfig::Custom(Color::linear_rgba(1.0, 1.0, 1.0, 1.0)), ..default() },
        RenderTarget::Image(ImageRenderTarget { handle: ZMAP, scale_factor: 1.0 }),
        Projection::Perspective(default()),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(ZMAP_LAYER),
        Transform::IDENTITY,
        Name::new("z map camera"),
    ));
}

/// Row `r` of a column-vector matrix: D3D9 register `c<base + r>` of the
/// transposed matrix the engine uploads.
fn rows(regs: &mut [Vec4], base: usize, m: Mat4) {
    for r in 0..4 {
        regs[base + r] = m.row(r);
    }
}

/// One frame of the shadow manager: the fit, the cascade / Z-map cameras,
/// the receiver's registers (`0x00A3A4C0`, `0x00A33BB0`, `0x00A42ED0`).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn fit_shadows(
    mut fit: ResMut<FitState>,
    mut view: ResMut<ShadowView>,
    mut receiver: ResMut<ReceiverFrame>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<super::material::D3dMaterial>>,
    lights: Option<Res<super::lights::StageLights>>,
    cutscenes: Option<Res<crate::cutscene::Cutscenes>>,
    game: Query<(&Camera, &Transform, &Projection), (With<GameCamera>, Without<CascadeCamera>, Without<ZMapCamera>)>,
    mut cascades: Query<(&CascadeCamera, &mut Camera, &mut Transform, &mut Projection), (Without<GameCamera>, Without<ZMapCamera>)>,
    mut zmap: Query<(&mut Camera, &mut Transform, &mut Projection), (With<ZMapCamera>, Without<GameCamera>, Without<CascadeCamera>)>,
) {
    let Ok((cam, tf, proj)) = game.single() else { return };
    let size = cam.physical_viewport_size().unwrap_or(UVec2::ONE).max(UVec2::ONE);
    if view.screen != size {
        view.screen = size;
        images.insert(SHADOW_MASK.id(), target_image(size.x, size.y, MASK_FORMAT, &[255; 4])).expect("shadow mask");
        images.insert(ZMAP.id(), target_image(size.x, size.y, DEPTH_FORMAT, &1.0f32.to_le_bytes())).expect("z map");
        // Materials reading the mask rebuild their bind groups.
        let ids: Vec<_> = materials.iter().filter(|(_, m)| m.s11.as_ref() == Some(&SHADOW_MASK)).map(|(id, _)| id).collect();
        for id in ids {
            let _ = materials.get_mut(id);
        }
    }
    let shadow = lights.as_ref().and_then(|l| l.manager.shadow());
    receiver.stage = lights.is_some();
    receiver.ps.clear();
    let Some((param, dir_idx)) = shadow else {
        view.active = false;
        for (_, mut c, _, _) in &mut cascades {
            c.is_active = false;
        }
        for (mut c, _, _) in &mut zmap {
            c.is_active = false;
        }
        return;
    };
    let lights = lights.expect("shadow param");
    let Projection::Perspective(p) = proj else { return };
    let aspect = size.x as f32 / size.y as f32;
    let tan_y = (p.fov * 0.5).tan();
    let world_from_view = tf.to_matrix();
    let event = cutscenes.is_some_and(|c| c.playing.is_some());
    let shadow_cam = ShadowCamera { world_from_view, near: p.near, tan_half: [tan_y * aspect, tan_y] };
    let to_light = lights.manager.light_dir(dir_idx);
    let frame = fit.0.fit(&shadow_cam, to_light, &param, event);
    let p11 = 1.0 / tan_y;
    let p00 = p11 / aspect;
    view.active = true;
    view.param = Some(param);
    view.camera_param = Vec4::new(p.near, p.far - p.near, 1.0 / p00, 1.0 / p11);
    for (cc, mut c, mut t, mut pr) in &mut cascades {
        match frame.cascades.get(cc.0) {
            Some(k) => {
                c.is_active = true;
                *t = Transform::from_matrix(k.view.inverse());
                *pr = Projection::custom(D3dOrtho { clip_from_view: k.proj, far: frame.far.max(1e-3) });
            }
            None => c.is_active = false,
        }
    }
    for (mut c, mut t, mut pr) in &mut zmap {
        c.is_active = true;
        *t = *tf;
        *pr = proj.clone();
    }
    // The receiver's registers.
    let clip_from_view = proj.get_clip_from_view();
    let view_from_world = world_from_view.inverse();
    let mut vs = vec![Vec4::ZERO; 256];
    // g_Proj (c4: P00, c5: P11), g_WorldViewProj = identity (the quad is
    // given in clip space).
    rows(&mut vs, 4, clip_from_view);
    rows(&mut vs, 24, Mat4::IDENTITY);
    receiver.vs = vs;
    let far_inv = if frame.far > 0.0 { 1.0 / frame.far } else { 0.0 };
    let w = size.x as f32;
    for (k, c) in frame.cascades.iter().enumerate() {
        let mut ps = vec![Vec4::ZERO; 256];
        rows(&mut ps, 8, clip_from_view * view_from_world);
        rows(&mut ps, 12, world_from_view);
        rows(&mut ps, 28, c.proj * c.view);
        rows(&mut ps, 32, c.view);
        // c184 g_ShadowFarInv (`0x00A3A4C0`): 1 / far, 0, 1.
        ps[184] = Vec4::new(far_inv, 0.0, 1.0, 0.0);
        // c185 g_ShadowForWin: margin × 0.1 (cascade 0) / 0.25, pixel offset
        // (directional mode: no spot / point shadows).
        let scale = if k == 0 { 0.1 } else { 0.25 };
        ps[185] = Vec4::new(0.0, param.margin[k] * scale, param.pixel_offset[k], 0.0);
        // c189 g_CastTexSize (`0x00A42ED0`): 0.5 / W, W / 1536, W, W.
        ps[189] = Vec4::new(0.5 / w, w / 1536.0, w, w);
        ps[193] = view.camera_param;
        receiver.ps.push(ps);
    }
    if std::env::var_os("MGRR_SHADOW_LOG").is_some() {
        info!("shadow: {param:?}");
        info!("shadow: far {:.2} eye {:?} to_light {:?} cascades {:?}", frame.far, frame.light_eye, to_light, frame.cascades.iter().map(|c| (c.range, c.proj.z_axis.z, c.proj.w_axis.z)).collect::<Vec<_>>());
    }
    view.frame = frame;
}

// ---------------------------------------------------------------- receiver

const PRELUDE: &str = "\
@group(0) @binding(0) var<uniform> rc_vs: array<vec4<f32>, 256>;
@group(0) @binding(1) var<uniform> rc_ps: array<vec4<f32>, 256>;
@group(0) @binding(2) var rc_z_t: texture_2d<f32>;
@group(0) @binding(3) var rc_z_s: sampler;
@group(0) @binding(4) var rc_map_t: texture_2d<f32>;
@group(0) @binding(5) var rc_map_s: sampler;
";

/// Translates `ModelShaderNewShadowReceiver.vso` + `.pso` (plain WGSL with
/// its own bindings; the vertex stream is position, texcoord).
pub fn build_receiver_shader(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> anyhow::Result<Handle<Shader>> {
    let get = |n: &str| -> anyhow::Result<mgrr_d3d9::Shader> {
        let b = lib.bytes(n).ok_or_else(|| anyhow::anyhow!("{n} not in shader.dat"))?;
        Ok(mgrr_d3d9::Shader::parse(&b)?)
    };
    let vs = get("modelshadernewshadowreceiver.vso")?;
    let ps = get("modelshadernewshadowreceiver.pso")?;
    let mut ps_b = StageBindings { constants: "rc_ps".into(), ..default() };
    ps_b.samplers.insert(6, ("rc_z_t".into(), "rc_z_s".into()));
    ps_b.samplers.insert(11, ("rc_map_t".into(), "rc_map_s".into()));
    let input = |u: Usage, i: u32| match (u, i) {
        (Usage::Position, 0) => Some(VertexInput { location: 0, uint: false }),
        (Usage::TexCoord, 0) => Some(VertexInput { location: 1, uint: false }),
        _ => None,
    };
    let opts = PairOptions {
        vs: StageBindings { constants: "rc_vs".into(), ..default() },
        ps: ps_b,
        vertex_input: &input,
        instance_index: false,
        color_targets: 1,
        half_pixel: None,
        alpha_test: None,
        depth_output: false,
        color_transform: None,
        point_sprite: None,
        d3d_depth: false,
    };
    let src = translate(Some(&vs), Some(&ps), PRELUDE, &opts)?;
    Ok(shaders.add(Shader::from_wgsl(src, "embedded://mgrr_runtime/newshadowreceiver.wgsl")))
}

#[derive(Resource)]
struct ReceiverPipeline {
    layout: BindGroupLayoutDescriptor,
    point: Sampler,
    quad: Buffer,
    /// (shader, [first cascade, later cascades]).
    ids: Option<(Handle<Shader>, [CachedRenderPipelineId; 2])>,
    stencil: Option<(UVec2, TextureView)>,
}

fn init_receiver(mut commands: Commands, device: Res<RenderDevice>) {
    let regs = NonZeroU64::new(256 * 16);
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr shadow receiver",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer_sized(false, regs),
                uniform_buffer_sized(false, regs),
                texture_2d(TextureSampleType::Float { filterable: false }),
                sampler(SamplerBindingType::NonFiltering),
                texture_2d(TextureSampleType::Float { filterable: false }),
                sampler(SamplerBindingType::NonFiltering),
            ),
        ),
    );
    let point = device.create_sampler(&SamplerDescriptor {
        label: Some("mgrr shadow point"),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Nearest,
        min_filter: FilterMode::Nearest,
        ..default()
    });
    // Full-screen triangle: clip-space position, texcoord (top-left origin).
    let quad: [f32; 24] = [-1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 3.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 1.0, -1.0, -3.0, 0.0, 1.0, 0.0, 2.0, 0.0, 1.0];
    let quad = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr shadow quad"), contents: bytemuck::cast_slice(&quad), usage: BufferUsages::VERTEX });
    commands.insert_resource(ReceiverPipeline { layout, point, quad, ids: None, stencil: None });
}

fn receiver_descriptor(layout: &BindGroupLayoutDescriptor, shader: &Handle<Shader>, first: bool) -> RenderPipelineDescriptor {
    // Stencil NOTEQUAL ref 1, KEEP / KEEP / INCR (`0x00A42ED0`).
    let face = StencilFaceState { compare: CompareFunction::NotEqual, fail_op: StencilOperation::Keep, depth_fail_op: StencilOperation::Keep, pass_op: StencilOperation::IncrementWrap };
    // Later cascades: blend MIN, blue / alpha writes (`0x00A2FD70`).
    let min = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Min };
    let (blend, write_mask) = if first { (None, ColorWrites::ALL) } else { (Some(BlendState { color: min, alpha: min }), ColorWrites::BLUE | ColorWrites::ALPHA) };
    RenderPipelineDescriptor {
        label: Some("mgrr shadow receiver".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            entry_point: Some("vertex".into()),
            buffers: vec![super::packed_layout(VertexStepMode::Vertex, [VertexFormat::Float32x4, VertexFormat::Float32x4])],
            ..default()
        },
        fragment: Some(FragmentState {
            shader: shader.clone(),
            entry_point: Some("fragment".into()),
            targets: vec![Some(ColorTargetState { format: MASK_FORMAT, blend, write_mask })],
            ..default()
        }),
        depth_stencil: Some(DepthStencilState {
            format: STENCIL_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::Always),
            stencil: StencilState { front: face, back: face, read_mask: 0xFF, write_mask: 0xFF },
            bias: DepthBiasState::default(),
        }),
        ..default()
    }
}

/// The receiver's per-view draw.
#[derive(Component)]
struct ReceiverDraw {
    pipelines: Option<[CachedRenderPipelineId; 2]>,
    mask: TextureView,
    stencil: TextureView,
    groups: Vec<BindGroup>,
    quad: Buffer,
}

#[allow(clippy::too_many_arguments)]
fn prepare_receiver(
    mut commands: Commands,
    frame: Option<Res<ReceiverFrame>>,
    shader: Option<Res<ReceiverShader>>,
    pipeline: Option<ResMut<ReceiverPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    views: Query<(Entity, Option<&ReceiverDraw>), With<GameCameraView>>,
) {
    let (Some(frame), Some(mut pipeline)) = (frame, pipeline) else { return };
    let mask = images.get(&SHADOW_MASK);
    if !frame.stage || mask.is_none() {
        for (e, d) in &views {
            if d.is_some() {
                commands.entity(e).remove::<ReceiverDraw>();
            }
        }
        return;
    }
    let mask = mask.expect("mask");
    let ids = match (&shader, &pipeline.ids) {
        (Some(s), Some((h, ids))) if *h == s.0 => Some(*ids),
        (Some(s), _) => {
            let ids = [true, false].map(|first| cache.queue_render_pipeline(receiver_descriptor(&pipeline.layout, &s.0, first)));
            pipeline.ids = Some((s.0.clone(), ids));
            Some(ids)
        }
        (None, _) => None,
    };
    let size = UVec2::new(mask.texture.width(), mask.texture.height());
    let stencil = match &pipeline.stencil {
        Some((s, v)) if *s == size => v.clone(),
        _ => {
            let t = device.create_texture(&TextureDescriptor {
                label: Some("mgrr shadow stencil"),
                size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: STENCIL_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let v = t.create_view(&TextureViewDescriptor::default());
            pipeline.stencil = Some((size, v.clone()));
            v
        }
    };
    let mut groups = Vec::new();
    if let (Some(_), Some(z)) = (ids, images.get(&ZMAP)) {
        let vs = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr shadow vs"), contents: bytemuck::cast_slice(&frame.vs), usage: BufferUsages::UNIFORM });
        for (k, ps) in frame.ps.iter().enumerate() {
            let Some(map) = images.get(&CASCADE_MAPS[k]) else { break };
            let psb = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("mgrr shadow ps"), contents: bytemuck::cast_slice(ps), usage: BufferUsages::UNIFORM });
            groups.push(device.create_bind_group(
                "mgrr shadow receiver",
                &cache.get_bind_group_layout(&pipeline.layout),
                &BindGroupEntries::sequential((vs.as_entire_binding(), psb.as_entire_binding(), &z.texture_view, &pipeline.point, &map.texture_view, &pipeline.point)),
            ));
        }
    }
    let pipelines = ids;
    for (e, _) in &views {
        commands.entity(e).insert(ReceiverDraw { pipelines, mask: mask.texture_view.clone(), stencil: stencil.clone(), groups: groups.clone(), quad: pipeline.quad.clone() });
    }
}

/// Debug view (`MGRR_SHOW_SHADOW_MASK`): the mask replaces the frame.
fn show_mask(view: ViewQuery<(&bevy::render::view::ViewTarget, &ReceiverDraw)>, images: Res<RenderAssets<GpuImage>>, mut ctx: RenderContext) {
    let (target, _) = view.into_inner();
    let Some(mask) = images.get(&SHADOW_MASK) else { return };
    let post = target.post_process_write();
    let size = mask.texture.size();
    if post.destination_texture.size() != size {
        return;
    }
    ctx.command_encoder().copy_texture_to_texture(mask.texture.as_image_copy(), post.destination_texture.as_image_copy(), size);
}

/// Clears the mask to 1 and draws the receivers of the frame's cascades.
fn receiver_pass(view: ViewQuery<&ReceiverDraw>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let draw = view.into_inner();
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("mgrr shadow receiver"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: &draw.mask,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Clear(LinearRgba::WHITE.into()), store: StoreOp::Store },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: &draw.stencil,
            depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }),
            stencil_ops: Some(Operations { load: LoadOp::Clear(0), store: StoreOp::Discard }),
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let Some([a, b]) = draw.pipelines else { return };
    let (Some(first), Some(rest)) = (cache.get_render_pipeline(a), cache.get_render_pipeline(b)) else { return };
    pass.set_stencil_reference(1);
    pass.set_vertex_buffer(0, (*draw.quad).slice(..));
    for (k, g) in draw.groups.iter().enumerate() {
        pass.set_pipeline(if k == 0 { first } else { rest });
        pass.set_bind_group(0, g, &[]);
        pass.draw(0..3, 0..1);
    }
}
