//! Rendering through Bevy: WMB4 models as Bevy meshes with `D3dMaterial`s
//! (`material.rs`, `model.rs`), DDS textures as Bevy images
//! (`texture.rs`), plus our own passes in Bevy's `Core3d` schedule:
//!
//! | pass | where | what |
//! |---|---|---|
//! | background | before `main_opaque_pass_3d` | the stage's fog-coloured gradient (viewer `bg_fs`) |
//! | effects | after `main_transparent_pass_3d` | particles + ribbons with soft depth fade (`fx::render`) |
//! | UI | after tonemapping, before upscaling | 2D quads in gamma space (`ui::render`) |
//!
//! DEVIATION (CLAUDE.md §9): the original is Direct3D 9; Bevy renders with
//! wgpu (DX12 / Vulkan), reversed-Z infinite projection, MSAA.

pub mod d3d;
#[allow(dead_code)]
pub mod event_light;
#[allow(dead_code)]
pub mod filter_shaders;
#[allow(dead_code)]
pub mod motion_blur;
#[allow(dead_code)]
pub mod render_constants;
pub mod dof;
pub mod exposure;
pub mod fade;
pub mod filter;
pub mod filter_pass;
pub mod glare;
pub mod gfx_sys;
pub mod fx_models;
pub mod lights;
pub mod material;
pub mod mesh_colour;
pub mod model;
pub mod screen_fade;
pub mod shadow;
pub mod texture;

use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::core_3d::main_opaque_pass_3d;
use bevy::mesh::VertexBufferLayout;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::binding_types::uniform_buffer_sized;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use material::{D3dMaterial, MODEL_SHADER, MODEL_VERTEX_SHADER, WATER_SHADER};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use texture::TextureCache;

const BACKGROUND_SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a10");

/// Set while the RAY boss fight runs (`boss::BossBattle` between `Fight1`
/// and `Done`): the only place the fog is thinned, see [`fog_range`].
static RAY_FIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_ray_fight(on: bool) {
    RAY_FIGHT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `MGRR_EXE_FOG=1` keeps the GAD fog in the RAY fight as well.
pub fn exe_fog() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MGRR_EXE_FOG").is_ok_and(|v| v == "1"))
}

/// DEVIATION: owner request (2026-10-13, narrowed 2026-10-15 to the RAY
/// fight) - during the RAY fight a GAD fog ramp `near..far` starts at 60% of
/// `far` and no closer than 30 m, so the distant haze stays and the arena is
/// clear. Everywhere else, and with `MGRR_EXE_FOG=1`, the GAD values pass
/// through, as do unused entries (the exe's near = far = 1e6).
pub fn fog_range(near: f32, far: f32) -> (f32, f32) {
    if exe_fog() || far <= near || !RAY_FIGHT.load(std::sync::atomic::Ordering::Relaxed) {
        return (near, far);
    }
    let n = near.max(far * 0.6).max(30.0);
    (n, far.max(n + 10.0))
}

/// Inserts a built-in shader under a fixed handle (no async asset load, so
/// pipelines can be created on the first frames).
pub fn insert_shader(app: &mut App, handle: &Handle<Shader>, shader: Shader) {
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    shaders.insert(handle.id(), shader).expect("insert built-in shader");
}

/// Render-world progress the main world can see: how many pipelines are
/// still compiling / waiting for shaders, and how many frames rendered.
#[derive(Resource, Clone, Default)]
pub struct RenderStatus(pub Arc<RenderStatusInner>);

#[derive(Default)]
pub struct RenderStatusInner {
    pub waiting_pipelines: AtomicUsize,
    pub frames: AtomicU64,
}

impl RenderStatus {
    pub fn waiting(&self) -> usize {
        self.0.waiting_pipelines.load(Ordering::Acquire)
    }

    pub fn frames(&self) -> u64 {
        self.0.frames.load(Ordering::Acquire)
    }
}

fn update_render_status(status: Res<RenderStatus>, cache: Res<PipelineCache>) {
    status.0.waiting_pipelines.store(cache.waiting_pipelines().count(), Ordering::Release);
    status.0.frames.fetch_add(1, Ordering::AcqRel);
}

/// The stage's background gradient (viewer `bg_fs`), linear colours; none
/// on the title (the camera clears to black).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneBackground {
    pub enabled: bool,
    pub top: Vec3,
    pub bottom: Vec3,
}

impl ExtractResource<RenderApp> for SceneBackground {
    type Source = SceneBackground;
    fn extract_resource(source: &Self::Source) -> Self {
        *source
    }
}

pub struct GameRenderPlugin;

impl Plugin for GameRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<D3dMaterial>::default(), filter::FilterPlugin, glare::GlarePlugin, lights::LightsPlugin, shadow::ShadowPlugin, fx_models::FxModelsPlugin));
        insert_shader(app, &MODEL_SHADER, Shader::from_wesl(include_str!("shaders/model.wesl"), "embedded://mgrr_game/render/shaders/model.wesl"));
        insert_shader(app, &WATER_SHADER, Shader::from_wesl(include_str!("shaders/water.wesl"), "embedded://mgrr_game/render/shaders/water.wesl"));
        insert_shader(app, &MODEL_VERTEX_SHADER, Shader::from_wesl(include_str!("shaders/model_vs.wesl"), "embedded://mgrr_game/render/shaders/model_vs.wesl"));
        insert_shader(app, &BACKGROUND_SHADER, Shader::from_wgsl(include_str!("shaders/background.wgsl"), "embedded://mgrr_game/render/shaders/background.wgsl"));
        let status = RenderStatus::default();
        app.insert_resource(status.clone())
            .init_resource::<SceneBackground>()
            .add_plugins(ExtractResourcePlugin::<SceneBackground>::default())
            .add_systems(Startup, init_texture_cache)
            .add_systems(
                PostUpdate,
                enlarge_skin_bounds
                    .after(bevy::camera::visibility::VisibilitySystems::CalculateBounds)
                    .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
            );
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .insert_resource(status)
            .init_resource::<SpecializedRenderPipelines<BackgroundPipeline>>()
            .add_systems(RenderStartup, init_background_pipeline)
            .add_systems(Render, (update_render_status.in_set(RenderSystems::Cleanup), prepare_background.in_set(RenderSystems::Prepare)))
            .add_systems(Core3d, background_pass.in_set(Core3dSystems::MainPass).before(main_opaque_pass_3d));
    }
}

fn init_texture_cache(mut commands: Commands, mut images: ResMut<Assets<Image>>, device: Option<Res<RenderDevice>>) {
    let bc = texture::bc_supported(device.as_deref());
    info!("textures: BC upload {}", if bc { "on" } else { "off (CPU decode)" });
    commands.insert_resource(TextureCache::new(&mut images, bc));
}

// ------------------------------------------------------------- background

#[derive(Resource)]
struct BackgroundPipeline {
    layout: BindGroupLayoutDescriptor,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BackgroundKey {
    format: TextureFormat,
    samples: u32,
}

impl SpecializedRenderPipeline for BackgroundPipeline {
    type Key = BackgroundKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("mgrr background".into()),
            layout: vec![self.layout.clone()],
            vertex: VertexState { shader: BACKGROUND_SHADER, entry_point: Some("vs".into()), ..default() },
            fragment: Some(FragmentState {
                shader: BACKGROUND_SHADER,
                entry_point: Some("fs".into()),
                targets: vec![Some(ColorTargetState { format: key.format, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            multisample: MultisampleState { count: key.samples, mask: !0, alpha_to_coverage_enabled: false },
            ..default()
        }
    }
}

fn init_background_pipeline(mut commands: Commands) {
    let layout = BindGroupLayoutDescriptor::new(
        "mgrr background",
        &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, uniform_buffer_sized(false, NonZeroU64::new(32))),
    );
    commands.insert_resource(BackgroundPipeline { layout });
}

/// Pipeline + bind group of the background for one view.
#[derive(Component)]
struct BackgroundDraw {
    pipeline: CachedRenderPipelineId,
    bind_group: BindGroup,
}

/// The game camera's views only (not the radio face camera, which clears to
/// transparent).
type BackgroundViews = (With<ViewTarget>, With<crate::camera::GameCameraView>);

#[allow(clippy::too_many_arguments)]
fn prepare_background(
    mut commands: Commands,
    bg: Option<Res<SceneBackground>>,
    pipeline: Option<Res<BackgroundPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<BackgroundPipeline>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedView, &bevy::render::view::Msaa), BackgroundViews>,
) {
    let (Some(bg), Some(pipeline)) = (bg, pipeline) else { return };
    for (entity, view, msaa) in &views {
        if !bg.enabled {
            commands.entity(entity).remove::<BackgroundDraw>();
            continue;
        }
        let id = pipelines.specialize(&cache, &pipeline, BackgroundKey { format: view.target_format, samples: msaa.samples() });
        let data: [f32; 8] = [bg.top.x, bg.top.y, bg.top.z, 0.0, bg.bottom.x, bg.bottom.y, bg.bottom.z, 0.0];
        let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("mgrr background"),
            contents: bytemuck::cast_slice(&data),
            usage: BufferUsages::UNIFORM,
        });
        let bind_group = device.create_bind_group(
            "mgrr background",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::single(buffer.as_entire_binding()),
        );
        commands.entity(entity).insert(BackgroundDraw { pipeline: id, bind_group });
    }
}

fn background_pass(view: ViewQuery<(&ViewTarget, &BackgroundDraw)>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (target, draw) = view.into_inner();
    let Some(pipeline) = cache.get_render_pipeline(draw.pipeline) else { return };
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("mgrr background"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &draw.bind_group, &[]);
    pass.draw(0..3, 0..1);
}

/// Helper for our passes: a densely packed per-vertex / per-instance buffer layout.
pub fn packed_layout(step: VertexStepMode, formats: impl IntoIterator<Item = VertexFormat>) -> VertexBufferLayout {
    VertexBufferLayout::from_vertex_formats(step, formats)
}

/// Frustum culling of one model draw. A skinned draw is culled by the box of
/// its posed joints (Bevy's `DynamicSkinnedMeshBounds`, from the per-joint
/// bounds of its bind-pose vertices, refreshed every frame and enlarged by
/// [`SKIN_BOUNDS_MARGIN`]); a skinned draw without joint bounds is never
/// culled. Unskinned draws use their mesh's box under the entity's transform.
/// DEVIATION (performance only): the D3D9 game has no culling of this kind.
pub fn cull_draw(e: &mut EntityCommands, d: &model::ModelDraw, skin: Option<&bevy::mesh::skinning::SkinnedMesh>) {
    if d.skinned && skin.is_some() {
        if d.skin_bounds {
            e.insert(bevy::camera::visibility::DynamicSkinnedMeshBounds);
        } else {
            e.insert(bevy::camera::visibility::NoFrustumCulling);
        }
    }
}

/// Metres added to each side of a skinned draw's joint box, plus a tenth of
/// its size (animation reaches vertex shaders could add on top of the joints).
const SKIN_BOUNDS_MARGIN: f32 = 0.25;

/// Enlarges the boxes `DynamicSkinnedMeshBounds` just refreshed.
fn enlarge_skin_bounds(mut boxes: Query<&mut bevy::camera::primitives::Aabb, (With<bevy::camera::visibility::DynamicSkinnedMeshBounds>, Changed<bevy::camera::primitives::Aabb>)>) {
    for mut a in &mut boxes {
        let pad = a.half_extents * 0.1 + bevy::math::Vec3A::splat(SKIN_BOUNDS_MARGIN);
        a.half_extents += pad;
    }
}

/// Draws a material for every model draw of `model` under `parent`.
pub fn spawn_model_draws(
    commands: &mut Commands,
    parent: Entity,
    model: &model::GameModel,
    skin: Option<&bevy::mesh::skinning::SkinnedMesh>,
) {
    spawn_model_draws_on(commands, parent, model, skin, bevy::camera::visibility::RenderLayers::default());
}

/// `spawn_model_draws` on render layers `layers` (the radio face camera
/// draws layer 1 only).
pub fn spawn_model_draws_on(
    commands: &mut Commands,
    parent: Entity,
    model: &model::GameModel,
    skin: Option<&bevy::mesh::skinning::SkinnedMesh>,
    layers: bevy::camera::visibility::RenderLayers,
) {
    let default_layers = layers == bevy::camera::visibility::RenderLayers::default();
    if let Some(light) = model.light {
        commands.entity(parent).insert(lights::LightObject { light, group: -1 });
    }
    for d in &model.draws {
        let mut e = commands.spawn((
            Mesh3d(d.mesh.clone()),
            MeshMaterial3d(model.materials[d.material].clone()),
            Transform::IDENTITY,
            if d.visible { Visibility::Inherited } else { Visibility::Hidden },
            ChildOf(parent),
        ));
        if let (true, Some(s)) = (d.skinned, skin) {
            e.insert(s.clone());
        }
        cull_draw(&mut e, d, skin);
        if !default_layers {
            e.insert(layers.clone());
            continue;
        }
        // The draw's shadow-caster / Z-map twins (children: they follow its
        // visibility), drawn only by the shadow cameras.
        let draw = e.id();
        let twins = model.shadow_materials.get(d.material).cloned().unwrap_or_default();
        for (mat, layer) in twins.into_iter().zip([shadow::CASTER_LAYER, shadow::ZMAP_LAYER]) {
            let Some(mat) = mat else { continue };
            let mut t = commands.spawn((
                Mesh3d(d.mesh.clone()),
                MeshMaterial3d(mat),
                Transform::IDENTITY,
                Visibility::Inherited,
                ChildOf(draw),
                bevy::camera::visibility::RenderLayers::layer(layer),
            ));
            // Culled by the shadow / Z-map cameras like the draw by the game
            // camera (each twin times each view was most of the render
            // world's time on the larger stages: RAY's fight at 25 fps).
            cull_draw(&mut t, d, skin);
            if let (true, Some(s)) = (d.skinned, skin) {
                t.insert(s.clone());
            }
        }
    }
}
