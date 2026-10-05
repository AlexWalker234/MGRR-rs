//! The title screen (`mgrr-ui::title`): the logo movie, "PRESS ANY KEY",
//! the main menu with the game's focus / decide animations, the title BGM
//! (`bgm_pstart_pf09`) and its sounds. Confirming an entry fades to black
//! and loads the stage; EXIT (or Esc) quits.
//!
//! Captures script the key press (`--press-at`) and the confirm
//! (`--confirm-at`, default 0.6 s before `--title-seconds`, so the fade ends
//! exactly there, like the viewer's title prelude).

use crate::audio::{GameAudio, SoundQueue};
use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::player::PLAYER_OBJECT;
use crate::ui::UiState;
use bevy::prelude::*;
use mgrr_ui::title::{self, TitlePhase};

/// Seconds of the fade to black after confirming.
pub const FADE_SECONDS: f32 = 0.6;

/// Title flow state.
#[derive(Resource, Debug, Default)]
pub struct TitleFlow {
    /// Time the menu entry was confirmed.
    pub confirmed_at: Option<f32>,
    /// The confirmed entry quits the game.
    pub quit: bool,
}

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Title), enter_title)
            .add_systems(FixedUpdate, title_tick.in_set(GameSet::Ui).run_if(in_state(AppState::Title)))
            .add_systems(OnExit(AppState::Title), exit_title);
    }
}

fn enter_title(
    mut commands: Commands,
    vfs: Res<GameVfs>,
    cli: Res<Cli>,
    mut ui: ResMut<UiState>,
    mut images: ResMut<Assets<Image>>,
    audio: Option<ResMut<GameAudio>>,
) {
    if let Err(e) = ui.open_title(&vfs, &mut images) {
        error!("title screen: {e:#}");
    }
    ui.black = 0.0;
    ui.hud_alpha = 1.0;
    if let Some(mut audio) = audio {
        if let Err(e) = audio.reset(&vfs) {
            warn!("title sound: {e:#}");
        }
        // The title's sounds (logo, menu) are in core's bank.
        audio.load_banks(&vfs, &["core.dat".to_string()]);
        if !cli.no_music {
            if let Err(e) = audio.start_title_music(&vfs) {
                warn!("no title music: {e:#}");
            }
        }
        audio.add_cue(0.05, title::LOGO_SOUND, PLAYER_OBJECT);
        if cli.capture() {
            // Scripted inputs sound exactly when they happen (the viewer's cues).
            if let Some(p) = cli.press_time() {
                audio.add_cue(p, title::START_SOUND, PLAYER_OBJECT);
            }
            if let Some(c) = cli.confirm_time() {
                audio.add_cue(c, title::DECIDE_SOUND, PLAYER_OBJECT);
            }
        }
    }
    commands.insert_resource(TitleFlow::default());
}

fn exit_title(mut ui: ResMut<UiState>) {
    ui.close_title();
}

#[allow(clippy::too_many_arguments)]
fn title_tick(
    clock: Res<GameClock>,
    cli: Res<Cli>,
    input: Res<GameInput>,
    mut ui: ResMut<UiState>,
    mut flow: ResMut<TitleFlow>,
    mut sounds: ResMut<SoundQueue>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut movie: ResMut<crate::movie::EventRequest>,
) {
    let dt = 1.0 / GameClock::HZ;
    let t = clock.seconds();
    // The step as the viewer computes it (`t − (t − 1/60)` in f32): the logo
    // movie frame is `floor(time · 30)` and flips a tick early or late on the
    // last ULP otherwise.
    let step = (t - (t - dt)).min(dt);
    let ui = &mut *ui;
    let Some(title) = ui.title.as_mut() else {
        next.set(AppState::Loading);
        return;
    };
    let lib = &ui.lib;
    if cli.capture() {
        // The title advances to t over the interval [t - dt, t) (viewer `step_title`).
        if clock.tick > 0 {
            let t0 = t - dt;
            if cli.press_time().is_some_and(|p| p >= t0 && p < t) {
                title.press(lib);
            }
            if flow.confirmed_at.is_none() && cli.confirm_time().is_some_and(|c| c >= t0 && c < t) {
                if title.phase == TitlePhase::Menu {
                    title.decide(lib);
                }
                flow.confirmed_at = cli.confirm_time();
            }
            title.update(lib, step);
        }
    } else {
        if input.has(UiAction::Quit) && flow.confirmed_at.is_none() {
            exit.write(AppExit::Success);
            return;
        }
        match title.phase {
            TitlePhase::Logo | TitlePhase::Start if input.has(UiAction::Any) => {
                title.press(lib);
                sounds.post(title::START_SOUND, PLAYER_OBJECT, t);
            }
            TitlePhase::Menu => {
                if input.has(UiAction::Up) && title.move_cursor(lib, false) {
                    sounds.post(title::CURSOR_SOUND, PLAYER_OBJECT, t);
                }
                if input.has(UiAction::Down) && title.move_cursor(lib, true) {
                    sounds.post(title::CURSOR_SOUND, PLAYER_OBJECT, t);
                }
                if input.has(UiAction::Confirm) {
                    if let Some(seq) = title.decide(lib) {
                        sounds.post(title::DECIDE_SOUND, PLAYER_OBJECT, t);
                        flow.confirmed_at = Some(t);
                        flow.quit = seq == title::MENU_EXIT;
                    }
                }
            }
            _ => {}
        }
        if clock.tick > 0 {
            title.update(lib, step);
        }
    }
    if let Some(c) = flow.confirmed_at {
        ui.black = ((t - c) / FADE_SECONDS).clamp(0.0, 1.0);
        // Leave after the frame where the fade completes.
        if t + dt >= c + FADE_SECONDS - 1e-4 {
            if flow.quit {
                exit.write(AppExit::Success);
            } else {
                // NEW GAME's opening movie (or `--movie`), then the stage.
                next.set(crate::movie::after_title(&cli, &mut movie));
            }
        }
    }
}
