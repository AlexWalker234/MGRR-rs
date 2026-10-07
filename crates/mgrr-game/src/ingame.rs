//! `Loading` and `InGame`: the stage, Raiden, effects, sound and HUD are
//! loaded in one go when `Loading` is entered (DEVIATION: blocking, no
//! "NOW LOADING" screen yet), then the stage runs. Arriving from the title,
//! the stage fades in from black over 0.6 s and the HUD after it (the
//! viewer's title → stage recording). Esc returns to the title.

use crate::anim::Animator;
use crate::audio::GameAudio;
use crate::cli::{parse_fx_spec, Cli};
use crate::fx::{load_stage_effects, Effects};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::player::{spawn_player, Player};
use crate::stage::{spawn_stage, spawn_water, Uploads};
use crate::ui::UiState;
use anyhow::Result;
use bevy::ecs::system::SystemState;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;

/// Seconds the stage fades in from black after the title.
pub const FADE_IN: f32 = 0.6;
/// Seconds the HUD fades in after that.
pub const HUD_FADE: f32 = 0.4;

/// How the stage was entered.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct StageEntry {
    pub from_title: bool,
}

pub struct InGamePlugin;

impl Plugin for InGamePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StageEntry>()
            .add_systems(OnExit(AppState::Title), |mut e: ResMut<StageEntry>| e.from_title = true)
            .add_systems(OnEnter(AppState::Loading), load_ingame)
            // The fades feed the HUD tint of the same tick (the viewer sets them
            // before advancing the UI).
            .add_systems(FixedUpdate, stage_flow.in_set(GameSet::Ui).before(crate::ui::update_hud).run_if(in_state(AppState::InGame)));
    }
}

/// Loads everything the stage needs (exclusive: it touches most resources).
fn load_ingame(world: &mut World) {
    let t0 = std::time::Instant::now();
    if let Err(e) = try_load(world) {
        error!("loading the stage failed: {e:#}");
        world.write_message(AppExit::error());
        return;
    }
    info!("stage ready ({:.1} s)", t0.elapsed().as_secs_f32());
    world.resource_mut::<NextState<AppState>>().set(AppState::InGame);
}

/// The system parameters the loader needs.
type LoadState = SystemState<(Commands<'static, 'static>, Uploads<'static>, ResMut<'static, Effects>, ResMut<'static, Assets<SkinnedMeshInverseBindposes>>)>;

fn try_load(world: &mut World) -> Result<()> {
    let cli = world.resource::<Cli>().clone();
    let vfs = world.resource::<GameVfs>().clone();
    // A movie's phase jump (`crate::movie`) names the stage, else `--stage`.
    let id = world.resource_mut::<crate::movie::NextStage>().0.take().unwrap_or_else(|| cli.stage_id().to_string());
    let mut state: LoadState = SystemState::new(world);
    {
        let (mut commands, mut up, mut fx, mut inv) = state.get_mut(world).map_err(|e| anyhow::anyhow!("loading parameters: {e:?}"))?;
        let mut stage = spawn_stage(&mut commands, &mut up, &vfs, &id)?;
        // Effect packs of the stage's rooms: ambient effects, `--fx`, the
        // sword trail, and the water surfaces (sea) they contain.
        load_stage_effects(&mut fx, &vfs, &stage.desc, &cli, &stage.start)?;
        let bc = up.textures.bc;
        (stage.water, stage.water_models) = spawn_water(&mut commands, &mut up, &fx.lib, &stage.lighting, &stage.scene);
        // Collision of the rooms and the placed objects (Havok .hkx).
        commands.insert_resource(crate::collision::load_stage_collision(&vfs, &stage.desc, &stage.objects));
        if !cli.no_player {
            spawn_player(&mut commands, &mut up, &vfs, &stage, &cli, &mut inv)?;
        }
        // The phase's enemies (play mode, or asked for with --enemies).
        if (cli.play_mode() && !cli.no_player) || cli.enemies.is_some() {
            match crate::enemy::spawn_enemies(&mut commands, &mut up, &vfs, &stage, &cli, &mut inv, &mut fx) {
                Ok(n) => info!("enemies: {n} placed"),
                Err(e) => warn!("enemies: {e:#}"),
            }
        }
        // The roof's animated props (`boss::props`: the bell tower).
        let banks = crate::boss::props::spawn_props(&mut commands, &mut up, &vfs, &stage, &mut inv, &mut fx);
        commands.insert_resource(crate::boss::props::PropBanks(banks));
        // Every effect texture of the loaded packs (stage, core, enemies).
        let n = fx.preload_textures(&mut up.images, bc);
        info!("effects: {n} texture frames preloaded");
        commands.insert_resource(stage);
    }
    state.apply(world);
    // Trail windows from Raiden's motion script.
    let windows: Vec<(f32, f32)> = {
        let mut q = world.query_filtered::<&Animator, With<Player>>();
        q.iter(world).next().and_then(|a| a.scripted.as_ref()).map(|s| s.script.attack_windows()).unwrap_or_default()
    };
    if !windows.is_empty() {
        info!("attack windows: {windows:.2?}");
    }
    world.resource_mut::<Effects>().attack_windows = windows;

    // The stage's colour grading (the game's filter00 pass) when the game's
    // shaders draw the scene.
    let filter = (!cli.no_filter && world.contains_resource::<crate::render::filter::FilterShader>())
        .then(|| world.resource::<crate::stage::StageInfo>().scene.gad.as_ref().and_then(|g| g.filter.as_ref()).map(crate::render::filter::FilterGpu::from_gad))
        .flatten();
    world.resource_mut::<crate::render::filter::FilterFrame>().params = filter;

    // Sound: stage banks + BGM; `--fx` explosions at their positions.
    let stage_desc = world.resource::<crate::stage::StageInfo>().desc.clone();
    let start = world.resource::<crate::stage::StageInfo>().start;
    if let Some(mut audio) = world.get_resource_mut::<GameAudio>() {
        audio.reset(&vfs)?;
        if let Err(e) = audio.start_stage(&vfs, &cli, &stage_desc) {
            warn!("no stage music: {e:#}");
        }
        let rot = Quat::from_rotation_y(start.yaw_degrees.to_radians());
        for (i, spec) in cli.fx.iter().enumerate() {
            let (_, pos, at, every, _) = parse_fx_spec(spec)?;
            let obj = 100 + i as mgrr_audio::GameObject;
            audio.lock().set_position(obj, start.position + rot * pos);
            let mut t = at;
            while t < 120.0 {
                audio.add_cue(t, &cli.fx_sound, obj);
                if every <= 0.0 {
                    break;
                }
                t += every;
            }
        }
    }

    // The placed enemies' own banks (RAY's `em0200.bnk` and voices).
    if let Some(extra) = world.remove_resource::<crate::enemy::ExtraBanks>() {
        if let Some(audio) = world.get_resource::<GameAudio>() {
            audio.load_banks(&vfs, &extra.0);
        }
    }

    if let Some(extra) = world.remove_resource::<crate::boss::props::PropBanks>() {
        if let Some(audio) = world.get_resource::<GameAudio>() {
            audio.load_banks(&vfs, &extra.0);
        }
    }

    // HUD + subtitles.
    if !cli.no_hud {
        let phase = stage_desc.phase.clone();
        world.resource_scope(|world, mut ui: Mut<UiState>| {
            let mut images = world.resource_mut::<Assets<Image>>();
            if let Err(e) = ui.open_hud(&vfs, &mut images, phase.as_deref(), &cli) {
                warn!("no HUD: {e:#}");
            }
        });
    }
    // Battle results: the common room's `battleresult.bxm`.
    crate::results::load(world, &vfs, &stage_desc);
    // Radio: the phase's triggers, codec sequences and voice bank.
    if let Err(e) = crate::radio::load(world, &vfs, &stage_desc, &cli) {
        warn!("no radio: {e:#}");
    }
    // Checkpoints: the phase start and the restart-point sub-phases.
    world.insert_resource(crate::save::CheckpointWatch {
        phase: stage_desc.phase.as_deref().and_then(mgrr_stage::costume::phase_number),
        restart_points: stage_desc.restart_points.clone(),
        last: None,
        show: false,
    });
    let from_title = world.resource::<crate::ingame::StageEntry>().from_title;
    let mut ui = world.resource_mut::<UiState>();
    ui.black = if from_title { 1.0 } else { 0.0 };
    ui.hud_alpha = if from_title { 0.0 } else { 1.0 };
    Ok(())
}

/// Stage flow per tick: the fade-in after the title, Esc back to the title.
fn stage_flow(clock: Res<GameClock>, entry: Res<StageEntry>, cli: Res<Cli>, input: Res<GameInput>, mut ui: ResMut<UiState>, mut next: ResMut<NextState<AppState>>) {
    let t = clock.seconds();
    if entry.from_title {
        ui.black = (1.0 - t / FADE_IN).clamp(0.0, 1.0);
        ui.hud_alpha = ((t - FADE_IN) / HUD_FADE).clamp(0.0, 1.0);
    }
    // Pad Back (dev): straight to the title; the pause key opens the pause
    // menu (`ui::menus`).
    if !cli.capture() && input.has(UiAction::Quit) {
        next.set(AppState::Title);
    }
}
