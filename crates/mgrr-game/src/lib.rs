//! METAL GEAR RISING: REVENGEANCE as a Bevy app. Overview: `docs/game.md`.
//!
//! ```text
//! Boot ──► Title ──(confirm)──► [Movie] ──► Loading ──► InGame ──(Esc)──► Title
//!   install, sound engine,      stage, Raiden,   60 Hz FixedUpdate in
//!   effects core, UI fonts      fx, banks, HUD   the original frame order
//! ```
//!
//! Plugins: `game` (states, fixed step, sets), `render` (materials, models,
//! textures, background pass), `anim`, `stage`, `player`, `blade` (Blade
//! Mode cuts, pieces), `fx`, `ui`, `audio`, `camera`, `input`, `title`,
//! `ingame`, `capture`, `radio` (triggers, codec sequences, voices), `movie`.

pub mod anim;
pub mod audio;
pub mod blade;
pub mod behaviour_utils;
pub mod boss;
pub mod game_control;
pub mod gut_watch;
pub mod hw_boot;
pub mod motion_glue;
pub mod camera;
pub mod camera_blend;
pub mod capture;
pub mod cli;
pub mod default_virtuals;
pub mod small_free_fns;
pub mod small_obj_helpers;
pub mod area_geom;
pub mod area_shape;
pub mod collision;
pub mod collision_factories;
pub mod physics_jobs;
pub mod collision_layers;
pub mod collision_pairs;
pub mod collision_object;
pub mod body_bounds;
pub mod body_user_data;
pub mod char_control;
pub mod char_control_queries;
pub mod rigid_body_collision;
pub mod collision_se;
pub mod game_sys2;
pub mod main_loop_flags;
pub mod obj_list;
pub mod collision_shapes;
pub mod hit_shape_bodies;
pub mod thrown_object;
pub mod hit_volume;
pub mod item_kind;
pub mod combat;
pub mod cutscene;
pub mod cut_reach;
pub mod target_debug;
pub mod territory;
pub mod phase_area;
pub mod cut_piece_push;
pub mod enemy;
pub mod event_camera;
pub mod camera_core;
pub mod camera_hw;
pub mod camera_state;
pub mod camera_steer;
pub mod tower_cam;
pub mod engine_math;
#[allow(dead_code)]
pub mod obj_id;
pub mod obj_read;
pub mod obj_res;
pub mod res_lookup;
#[allow(dead_code)]
pub mod obj_base;
pub mod obj_base_a9;
pub mod obj_base_a9b;
pub mod obj_base_a9c;
pub mod obj_base_a9d;
pub mod obj_base_a9e;
pub mod obj_base_a9f;
pub mod obj_base_ac;
pub mod obj_base_ac2;
pub mod obj_base_aa;
pub mod obj_base_a9g;
pub mod obj_base_aab;
pub mod obj_base_ac4;
pub mod obj_base_ad;
pub mod obj_base_ad2;
pub mod obj_base_ad3;
pub mod obj_base2;
pub mod obj_base_a8;
pub mod obj_base_a8b;
pub mod obj_handle;
#[allow(dead_code)]
pub mod param_block;
#[allow(dead_code)]
pub mod cloth_work;
pub mod cloth_wind;
pub mod cloth_bxm;
pub mod chain_setup;
pub mod cparts;
pub mod obj_attach;
pub mod follow_cam;
pub mod frame_pacing;
pub mod motion_cam;
pub mod fx;
pub mod game;
pub mod game_mgr;
#[allow(dead_code)]
pub mod group_filter;
pub mod gamework;
pub mod ingame;
pub mod input;
#[allow(dead_code)]
pub mod keyboard;
pub mod pad_device;
pub mod engine_misc_e3;
pub mod save_work;
pub mod cobj_e3;
pub mod cloth_capsules;
pub mod cloth_step;
pub mod cloth_solve;
pub mod cloth_live;
pub mod cloth_wind_drive;
pub mod lockon_cam;
pub mod model_draw;
pub mod motion_tracks;
pub mod motion_runtime;
pub mod motion_events;
pub mod motion_tree;
pub mod motion_play;
pub mod motion_expr;
#[allow(dead_code)]
pub mod motion_owner;
pub mod motion_node;
pub mod motion_pose;
pub mod motion_post;
#[allow(dead_code)]
pub mod motion_seq;
#[allow(dead_code)]
pub mod motion_pool;
pub mod motion_basics;
pub mod motion_node_ops;
pub mod motion_node_defaults;
pub mod motion_runtime_ops;
pub mod motion_model_update;
pub mod movie;
pub mod phase_order;
pub mod player;
pub mod playtest;
pub mod radio;
pub mod raiden_hits;
pub mod render;
pub mod results;
pub mod save;
pub mod screen;
pub mod stage;
pub mod title;
pub mod ui;

use anyhow::Result;
use bevy::app::ScheduleRunnerPlugin;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::settings::{Backends, RenderCreation, WgpuSettings};
use bevy::render::RenderPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use clap::Parser;
use cli::Cli;
use game::{AppState, GameVfs};
use mgrr_vfs::Vfs;
use std::sync::Arc;

/// Parses the command line and runs the game.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
    cli.validate()?;
    let vfs = Arc::new(Vfs::open_default()?);
    let capture = cli.capture();

    let mut app = App::new();
    let window = (!capture).then(|| Window {
        title: "METAL GEAR RISING: REVENGEANCE (MGRR-rs)".into(),
        resolution: WindowResolution::new(cli.window_width, cli.window_height),
        ..default()
    });
    let mut wgpu = WgpuSettings { backends: Some(Backends::DX12 | Backends::VULKAN), ..default() };
    if let Ok(b) = std::env::var("WGPU_BACKEND") {
        wgpu.backends = Some(Backends::from_comma_list(&b));
    }
    let plugins = DefaultPlugins
        .set(WindowPlugin {
            primary_window: window,
            exit_condition: if capture { ExitCondition::DontExit } else { ExitCondition::OnPrimaryClosed },
            ..default()
        })
        .set(RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(wgpu)),
            // Captures must never draw a frame with a pipeline still compiling.
            synchronous_pipeline_compilation: capture,
            ..default()
        })
        .set(LogPlugin { filter: "warn,mgrr_game=info,wgpu=error,naga=warn".into(), ..default() });
    if capture {
        app.add_plugins(plugins.disable::<WinitPlugin>()).add_plugins(ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO));
        // Exactly one 60 Hz tick per frame: deterministic captures.
        app.insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    } else {
        app.add_plugins(plugins);
    }
    app.insert_resource(GameVfs(vfs))
        .insert_resource(cli.clone())
        .add_plugins((
            game::GamePlugin,
            render::GameRenderPlugin,
            input::InputPlugin,
            camera::CameraPlugin,
            anim::AnimPlugin,
            stage::StagePlugin,
            player::PlayerPlugin,
            blade::BladePlugin,
            enemy::EnemyPlugin,
            combat::CombatPlugin,
            fx::FxPlugin,
            ui::UiPlugin,
            audio::AudioPlugin,
            title::TitlePlugin,
            ingame::InGamePlugin,
        ))
        .add_plugins((results::ResultsPlugin, boss::BossPlugin, radio::RadioPlugin, screen::ScreenPlugin, movie::MoviePlugin, cutscene::CutscenePlugin, save::SavePlugin))
        .add_systems(OnEnter(AppState::Boot), boot);
    if capture {
        app.add_plugins(capture::CapturePlugin);
    }
    // `MGRR_RENDER_DIAG=1`: per-pass CPU / GPU times in the log (profiling).
    if std::env::var_os("MGRR_RENDER_DIAG").is_some() {
        app.add_plugins((bevy::render::diagnostic::RenderDiagnosticsPlugin, bevy::diagnostic::LogDiagnosticsPlugin::default()));
        app.add_systems(Update, |meshes: Query<(&InheritedVisibility, &ViewVisibility, Has<bevy::camera::visibility::NoFrustumCulling>, Has<bevy::camera::visibility::DynamicSkinnedMeshBounds>), With<Mesh3d>>, pairs: Query<(&Mesh3d, &MeshMaterial3d<render::material::D3dMaterial>, &ViewVisibility)>, assets: Res<Assets<render::material::D3dMaterial>>, time: Res<Time>, mut next: Local<f32>| {
            *next -= time.delta_secs();
            if *next <= 0.0 {
                *next = 5.0;
                let total = meshes.iter().count();
                let inherited = meshes.iter().filter(|m| m.0.get()).count();
                let seen = meshes.iter().filter(|m| m.1.get()).count();
                let nocull = meshes.iter().filter(|m| m.2).count();
                let dynamic = meshes.iter().filter(|m| m.3).count();
                let dynamic_seen = meshes.iter().filter(|m| m.3 && m.1.get()).count();
                let mats: std::collections::HashSet<_> = pairs.iter().map(|p| p.1 .0.id()).collect();
                let mesh_ids: std::collections::HashSet<_> = pairs.iter().map(|p| p.0 .0.id()).collect();
                let twins: std::collections::HashSet<_> = pairs.iter().map(|p| (p.0 .0.id(), p.1 .0.id())).collect();
                let seen_mats: std::collections::HashSet<_> = pairs.iter().filter(|p| p.2.get()).map(|p| p.1 .0.id()).collect();
                log::info!("render diag: {} D3dMaterial draws, {} distinct materials ({} seen), {} distinct mesh+material, {} distinct meshes, {} material assets", pairs.iter().count(), mats.len(), seen_mats.len(), twins.len(), mesh_ids.len(), assets.len());
                log::info!("render diag: {total} Mesh3d, {inherited} inherited-visible, {seen} seen by a view, {nocull} NoFrustumCulling, {dynamic} skin-bounds draws ({dynamic_seen} seen)");
            }
        });
    }
    if cli.exit_after.is_some() {
        app.add_systems(FixedLast, playtest::exit_after.run_if(in_state(AppState::InGame)));
    }
    if let Some(p) = &cli.playtest {
        app.add_plugins(playtest::PlaytestPlugin(p.clone()));
    }
    match app.run() {
        AppExit::Success => Ok(()),
        AppExit::Error(code) => anyhow::bail!("exited with error code {code}"),
    }
}

/// Boot: sound engine (codebooks, names, Init/core banks), the effect
/// library's core pack and the UI library (MessCommon), then the title or
/// the stage.
fn boot(world: &mut World) {
    let t0 = std::time::Instant::now();
    let result = (|| -> Result<()> {
        let vfs = world.resource::<GameVfs>().clone();
        audio::init_audio(world)?;
        let lib = mgrr_fx::EffectLibrary::load_core(&vfs)?;
        world.insert_resource(fx::Effects::new(lib));
        let bc = render::texture::bc_supported(world.get_resource::<bevy::render::renderer::RenderDevice>());
        let ui = world.resource_scope(|_, mut images: Mut<Assets<Image>>| ui::UiState::new(&vfs, &mut images, bc))?;
        world.insert_resource(ui);
        match stage::SharedTextures::load(&vfs) {
            Ok(s) => {
                match render::filter::NoiseTexture::from_wtb(&s.0) {
                    Ok(n) => {
                        world.insert_resource(n);
                    }
                    Err(e) => warn!("noise texture: {e:#}"),
                }
                world.insert_resource(s);
            }
            Err(e) => warn!("shared textures: {e:#}"),
        }
        if !world.resource::<Cli>().standin_shaders {
            match render::d3d::D3dShaders::load(&vfs) {
                Ok(s) => {
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| render::filter::build_filter_shader(&s, &mut shaders)) {
                        Ok(h) => {
                            world.insert_resource(h);
                        }
                        Err(e) => warn!("FilterShaderGather(Noise).pso not translated: {e:#}"),
                    }
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| render::filter::build_luma_shader(&s, &mut shaders)) {
                        Ok(h) => {
                            world.insert_resource(render::filter::LumaShader(h));
                        }
                        Err(e) => warn!("filter03.pso not translated: {e:#}"),
                    }
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| render::glare::build_glare_shaders(&s, &mut shaders)) {
                        Ok(g) => {
                            world.insert_resource(g);
                        }
                        Err(e) => warn!("glare shaders not translated: {e:#}"),
                    }
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| screen::blur::build_blur_shader(&s, &mut shaders)) {
                        Ok(h) => {
                            world.insert_resource(screen::blur::BlurShader(h));
                        }
                        Err(e) => warn!("espshaderscreenblur.pso not translated: {e:#}"),
                    }
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| ui::render::build_ui_shaders(&s, &mut shaders)) {
                        Ok(u) => {
                            world.insert_resource(u);
                        }
                        Err(e) => warn!("UI shaders not translated: {e:#}"),
                    }
                    match world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| render::shadow::build_receiver_shader(&s, &mut shaders)) {
                        Ok(h) => {
                            world.insert_resource(render::shadow::ReceiverShader(h));
                        }
                        Err(e) => warn!("ModelShaderNewShadowReceiver not translated: {e:#}"),
                    }
                    let esp = world.resource_scope(|_, mut shaders: Mut<Assets<bevy::shader::Shader>>| fx::esp_render::build_esp_programs(&s, &mut shaders));
                    world.insert_resource(esp);
                    world.insert_resource(s);
                }
                Err(e) => warn!("the game's shaders could not be loaded ({e:#}); using the stand-in shaders"),
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        error!("boot failed: {e:#}");
        world.write_message(AppExit::error());
        return;
    }
    let cli = world.resource::<Cli>().clone();
    info!("boot done ({:.1} s)", t0.elapsed().as_secs_f32());
    let next = if cli.movie_event().is_some() && !cli.title {
        movie::request_startup_movie(world);
        AppState::Movie
    } else if cli.starts_with_title() {
        AppState::Title
    } else {
        AppState::Loading
    };
    world.resource_mut::<NextState<AppState>>().set(next);
}
