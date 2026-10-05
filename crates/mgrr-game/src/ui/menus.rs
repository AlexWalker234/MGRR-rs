//! In-game menus: the pause menu (`cPauseMenu`, `mgrr_ui::pause`) opened by
//! the pause key, and the game-over menu (`cGameOverNormalMenu`) after
//! Raiden's death. While either is up the world is stopped ([`Paused`]:
//! the object, motion, effect, camera and clock sets don't run; the UI and
//! the sound manager do).
//!
//! Death (`0x00C29A50`): `bgm_Mission_Failed_Enter1`, the save task; the
//! menu follows (`0x00990D40`, `bgm_Mission_Failed_Enter2`). RETRY and the
//! pause menu's RESTART reload the last checkpoint (`0x00A4D650` path),
//! TITLE returns to the title screen.

use super::UiState;
use crate::audio::SoundQueue;
use crate::cli::Cli;
use crate::game::{AppState, GameClock};
use crate::input::{GameInput, UiAction};
use crate::player::{PlayerStatus, PLAYER_OBJECT};
use crate::save::Save;
use bevy::prelude::*;
use mgrr_ui::pause::{GameOverAction, GameOverMenu, PauseAction, PauseMenu};

/// The world is stopped (pause / game over).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Paused(pub bool);

pub fn not_paused(p: Res<Paused>) -> bool {
    !p.0
}

/// DEVIATION (*inferred*): seconds from the death (life 0) to the game-over
/// menu; Raiden's death motion and the exe's delay are not traced.
pub const DEATH_TO_MENU: f32 = 2.5;

/// Frames since the death (`None` = alive).
#[derive(Resource, Debug, Default)]
pub struct Death(pub Option<u32>);

/// Owner key of the gauge's electricity effect.
const OWNER_GAUGE: u64 = 0x5C2E_E000_0000_0101;

/// `cDryCellGauge2` (`0x00D426F0`): the black gauge's electricity, core EST
/// 355 (screen space, lightning flipbooks 050 / 051), runs while the
/// batteries' colour state is MID / FULL (`+0x300`, `0x00D2CFE0`), the boot-up
/// has finished (`+0x2B8` bit 0, boot case 7) and the HUD shows; otherwise
/// it is faded out. (EST 356, the additive variant, belongs to a mode the
/// port does not have: `0x00B7CDA0` / vtable `+0x344` non-zero.)
pub fn gauge_electricity(ui: Res<UiState>, fx: Option<ResMut<crate::fx::Effects>>, paused: Res<Paused>, mut on: Local<bool>) {
    let Some(mut fx) = fx else { return };
    let want = !paused.0 && ui.hud_alpha > 0.0 && ui.event_black <= 0.0 && ui.hud.as_ref().is_some_and(|h| h.booted() && h.charged_state());
    if want && !*on {
        fx.spawn_owned(0, 355, Mat4::IDENTITY, Some(OWNER_GAUGE));
        *on = true;
    } else if !want && *on {
        fx.release_owner(OWNER_GAUGE);
        *on = false;
    }
}

/// Reloads the stage at the last checkpoint (or the current stage).
fn restart(cli: &mut Cli, save: &Save, next: &mut NextState<AppState>) {
    if let Some(c) = &save.data.checkpoint {
        cli.stage = Some(c.stage_id());
    }
    info!("restart from {}", cli.stage_id());
    next.set(AppState::Loading);
}

#[allow(clippy::too_many_arguments)]
pub fn menus_tick(
    mut ui: ResMut<UiState>,
    input: Res<GameInput>,
    status: Res<PlayerStatus>,
    clock: Res<GameClock>,
    (mut paused, mut death, mut watch): (ResMut<Paused>, ResMut<Death>, ResMut<crate::save::CheckpointWatch>),
    mut cli: ResMut<Cli>,
    save: Res<Save>,
    mut queue: ResMut<SoundQueue>,
    mut next: ResMut<NextState<AppState>>,
    cutscenes: Option<Res<crate::cutscene::Cutscenes>>,
) {
    let ui = &mut *ui;
    // "CHECKPOINT" after a restart-point save.
    if let Some(c) = ui.checkpoint.as_mut() {
        if std::mem::take(&mut watch.show) {
            c.request(&ui.lib, watch.phase.unwrap_or(0));
        }
        if !paused.0 {
            c.update(&ui.lib);
        }
        c.layout.tint[3] = ui.hud_alpha;
    }
    let t = clock.seconds();
    let menu = input.menu();
    let pause_key = input.has(UiAction::Pause);
    let mut sounds = Vec::new();
    // Game over.
    if status.active && status.life <= 0.0 && ui.hud.is_some() {
        match death.0 {
            None => {
                death.0 = Some(0);
                sounds.push("bgm_Mission_Failed_Enter1");
            }
            Some(f) => death.0 = Some(f + 1),
        }
    }
    if let Some(f) = death.0 {
        if ui.gameover.is_none() && f as f32 / GameClock::HZ >= DEATH_TO_MENU {
            match GameOverMenu::open(&ui.lib) {
                Ok(m) => {
                    ui.gameover = Some(m);
                    paused.0 = true;
                }
                Err(e) => warn!("game over menu: {e:#}"),
            }
        }
    }
    if let Some(g) = ui.gameover.as_mut() {
        let a = g.update(&ui.lib, menu);
        sounds.extend(g.take_sounds());
        match a {
            Some(GameOverAction::Retry) => restart(&mut cli, &save, &mut next),
            Some(GameOverAction::Title) => next.set(AppState::Title),
            None => {}
        }
    } else if let Some(p) = ui.pause.as_mut() {
        let a = p.update(&ui.lib, menu, pause_key);
        sounds.extend(p.take_sounds());
        match a {
            Some(PauseAction::Resume) => {
                ui.pause = None;
                paused.0 = false;
            }
            Some(PauseAction::Title) => next.set(AppState::Title),
            Some(PauseAction::Restart) => restart(&mut cli, &save, &mut next),
            Some(a @ (PauseAction::Options | PauseAction::Help)) => {
                // DEVIATION: the help / options screens are not ported yet.
                warn!("pause: {a:?} is not implemented yet");
                ui.pause = None;
                paused.0 = false;
            }
            None => {}
        }
    // During an in-engine event the pause key opens the event pause menu
    // (`cutscene::event_pause_menu`) instead.
    } else if pause_key && status.active && death.0.is_none() && ui.black <= 0.0 && !cutscenes.is_some_and(|c| c.busy()) {
        match PauseMenu::open(&ui.lib) {
            Ok(m) => {
                ui.pause = Some(m);
                paused.0 = true;
            }
            Err(e) => warn!("pause menu: {e:#}"),
        }
        if let Some(p) = ui.pause.as_mut() {
            sounds.extend(p.take_sounds());
        }
    }
    for s in sounds {
        let object = if s.starts_with("bgm_") { 0 } else { PLAYER_OBJECT };
        queue.post(s, object, t);
    }
}
