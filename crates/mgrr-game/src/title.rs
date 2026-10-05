//! The title screen (`mgrr-ui::title`): the logo movie, "PRESS ANY KEY",
//! the main menu (`cTitleMenu`: CONTINUE / STORY → NEW GAME → difficulty /
//! OPTIONS / EXIT …, built from the save), the title BGM
//! (`bgm_pstart_pf09`) and its sounds. A new game or CONTINUE fades to
//! black and loads the stage (`0x009B50A0` case 11: NEW GAME jumps to
//! `pa10` / `btl_01_start`, CONTINUE to the checkpoint, `0x00A4D650`).
//!
//! Captures script the key press (`--press-at`) and the confirm
//! (`--confirm-at`, default 0.6 s before `--title-seconds`, so the fade ends
//! exactly there, like the viewer's title prelude): the confirm plays the
//! decide animation of the entry under the cursor and loads `--stage`.

use crate::audio::{GameAudio, SoundQueue};
use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::player::PLAYER_OBJECT;
use crate::save::Save;
use crate::ui::UiState;
use bevy::prelude::*;
use mgrr_ui::title::{self, Entry, TitleAction, TitlePhase};

/// Seconds of the fade to black after confirming.
pub const FADE_SECONDS: f32 = 0.6;
/// Where NEW GAME starts (`0x009B50A0` case 11: phase `0xA10`, sub-phase
/// `btl_01_start`).
pub const NEW_GAME_STAGE: &str = "pa10:btl_01_start";

/// `--difficulty` names by index.
pub const DIFFICULTY_NAMES: [&str; 5] = ["easy", "normal", "hard", "very_hard", "revengeance"];

/// Title flow state.
#[derive(Resource, Debug, Default)]
pub struct TitleFlow {
    /// Time the menu entry was confirmed.
    pub confirmed_at: Option<f32>,
    /// The confirmed entry quits the game.
    pub quit: bool,
    /// NEW GAME: the opening movie (ev0000) plays before the stage;
    /// CONTINUE skips it.
    pub opening: bool,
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
    save: Res<Save>,
    mut ui: ResMut<UiState>,
    mut images: ResMut<Assets<Image>>,
    audio: Option<ResMut<GameAudio>>,
) {
    if let Err(e) = ui.open_title(&vfs, &mut images, save.data.unlocks()) {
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
        if cli.capture() && !cli.title_menu {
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
    mut cli: ResMut<Cli>,
    input: Res<GameInput>,
    mut ui: ResMut<UiState>,
    mut save: ResMut<Save>,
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
    if cli.capture() && !cli.title_menu {
        // The title advances to t over the interval [t - dt, t) (viewer `step_title`).
        if clock.tick > 0 {
            let t0 = t - dt;
            if cli.press_time().is_some_and(|p| p >= t0 && p < t) {
                title.press(lib);
            }
            if flow.confirmed_at.is_none() && cli.confirm_time().is_some_and(|c| c >= t0 && c < t) {
                title.decide_now(lib);
                flow.confirmed_at = cli.confirm_time();
            }
            title.update(lib, step);
            title.take_sounds();
        }
    } else {
        if input.has(UiAction::Quit) && flow.confirmed_at.is_none() {
            exit.write(AppExit::Success);
            return;
        }
        if matches!(title.phase, TitlePhase::Logo | TitlePhase::Start) && (input.has(UiAction::Any) || input.has(UiAction::Confirm)) {
            title.press(lib);
            sounds.post(title::START_SOUND, PLAYER_OBJECT, t);
        }
        let menu_input = if title.phase == TitlePhase::Menu && flow.confirmed_at.is_none() { input.menu() } else { Default::default() };
        let action = if clock.tick > 0 { title.update_with(lib, step, menu_input) } else { None };
        for s in title.take_sounds() {
            sounds.post(s, PLAYER_OBJECT, t);
        }
        match action {
            Some(TitleAction::NewGame { difficulty, assist, tutorial, story }) => {
                // DEVIATION: the VR tutorial (`PEF3_START`) and the DLC
                // stories are not ported: every story starts R-00.
                if tutorial || story != 0 {
                    warn!("NEW GAME: tutorial / DLC story not ported, starting R-00");
                }
                save.data.new_game(difficulty, assist, story);
                save.write();
                cli.stage = Some(NEW_GAME_STAGE.to_string());
                cli.difficulty = DIFFICULTY_NAMES[difficulty.min(4) as usize].to_string();
                info!("NEW GAME: {} (assist {assist})", cli.difficulty);
                flow.confirmed_at = Some(t);
                flow.opening = true;
            }
            Some(TitleAction::Continue) => {
                if let Some(c) = save.data.checkpoint.clone() {
                    cli.stage = Some(c.stage_id());
                    cli.difficulty = DIFFICULTY_NAMES[save.data.difficulty.min(4) as usize].to_string();
                    info!("CONTINUE: {} ({})", c.stage_id(), cli.difficulty);
                    flow.confirmed_at = Some(t);
                } else {
                    title.back_to_menu(lib, Some(Entry::Continue));
                }
            }
            Some(TitleAction::Exit) => {
                flow.confirmed_at = Some(t);
                flow.quit = true;
            }
            Some(TitleAction::Open(e)) => {
                // DEVIATION: these screens are not ported yet; back on the menu.
                warn!("title: {e:?} is not implemented yet");
                title.back_to_menu(lib, Some(e));
            }
            Some(TitleAction::Back) | None => {}
        }
    }
    if let Some(c) = flow.confirmed_at {
        ui.black = ((t - c) / FADE_SECONDS).clamp(0.0, 1.0);
        // Leave after the frame where the fade completes.
        if t + dt >= c + FADE_SECONDS - 1e-4 {
            if flow.quit {
                exit.write(AppExit::Success);
            } else {
                // NEW GAME's opening movie (ev0000, or `--movie`), then the
                // stage; CONTINUE goes straight to its checkpoint.
                if flow.opening && !cli.no_movies && cli.movie_event().is_none() {
                    movie.0 = Some(crate::movie::SceneEvent { event: 0x0000, after: crate::movie::After::Stage(cli.stage_id().to_string()) });
                    next.set(AppState::Movie);
                } else {
                    next.set(crate::movie::after_title(&cli, &mut movie));
                }
            }
        }
    }
}
