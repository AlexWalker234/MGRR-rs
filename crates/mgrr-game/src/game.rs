//! App states, the 60 Hz fixed-step schedule and its ordered system sets.
//!
//! The original main loop (`0x00A52510`, see `docs/game.md`) runs one game
//! frame per display frame at 60 Hz: timing, pad input (`0x00A1E8A0`), the UI
//! object list (`0x00D20CF0`), the game tasks (`0x00DD8DA0`, a fiber
//! scheduler running every object), the ray-cast manager (`0x00907360` /
//! `0x009074A0`), late object managers (`0x00907BB0`), then after the message
//! pump the view/camera constants (`0x00FC1520`) and the sound manager
//! (`0x00E5DA00`). `GameSet` keeps that order inside `FixedUpdate`.

use bevy::prelude::*;
use mgrr_vfs::Vfs;
use std::sync::Arc;

/// The install, mounted once at startup.
#[derive(Resource, Clone)]
pub struct GameVfs(pub Arc<Vfs>);

impl std::ops::Deref for GameVfs {
    type Target = Vfs;
    fn deref(&self) -> &Vfs {
        &self.0
    }
}

/// Top-level flow: `Boot` (install, banks, fonts) → `Title` → `Loading`
/// (stage) → `InGame`. Esc in game returns to the title.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Boot,
    Title,
    Loading,
    InGame,
    /// A full-screen movie (scene event, `crate::movie`): between the title
    /// and a stage, or between two phases.
    Movie,
}

/// Ordered sets of the fixed 60 Hz game step (`FixedUpdate`), in the
/// original frame's order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Pad / keyboard state for this frame (`0x00A1E8A0`).
    Input,
    /// UI object list (`0x00D20CF0`): title menu, HUD, subtitles.
    Ui,
    /// Game objects / scene tasks (`0x00DD8DA0`): phase scripts, the player.
    Objects,
    /// Motions (run inside the object tasks in the original): sampling,
    /// skeleton pose, motion events (SeTrack / AttackTrack).
    Motion,
    /// Attachments that follow bones (the sword) and the effect tasks.
    Effects,
    /// Ray casts / collision queries (`0x00907360`; nothing yet).
    Collision,
    /// View / camera constants (`0x00FC1520`).
    Camera,
    /// Sound manager (`0x00E5DA00`): listener, BGM director, mixer tick.
    Sound,
    /// Advances the game clock (last).
    Clock,
}

/// Ticks of the fixed step since the current state was entered (`tick` 0 =
/// the state's first frame, at time 0).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct GameClock {
    pub tick: u64,
    /// Ticks since startup (all states).
    pub total: u64,
}

impl GameClock {
    pub const HZ: f32 = 60.0;

    /// Seconds since the current state was entered, at this tick (inside
    /// the fixed step).
    pub fn seconds(&self) -> f32 {
        self.tick as f32 / Self::HZ
    }

    /// Time of the last simulated tick: what the frame being prepared shows
    /// (outside the fixed step the clock has already advanced past it).
    pub fn shown_seconds(&self) -> f32 {
        self.tick.saturating_sub(1) as f32 / Self::HZ
    }
}

/// Whether the simulation may advance this frame. Captures hold it closed
/// until the GPU has compiled every pipeline the scene needs (warm-up), so
/// recorded frames are complete and deterministic.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SimGate {
    pub open: bool,
}

pub fn sim_open(gate: Res<SimGate>) -> bool {
    gate.open
}

/// The game's own states run the clock only in `Title`, `InGame` and `Movie`.
pub fn clock_running(state: Res<State<AppState>>) -> bool {
    matches!(state.get(), AppState::Title | AppState::InGame | AppState::Movie)
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        // The game logic rate (CLAUDE.md §2).
        app.insert_resource(Time::<Fixed>::from_hz(GameClock::HZ as f64))
            .init_state::<AppState>()
            .init_resource::<GameClock>()
            .insert_resource(SimGate { open: true })
            .configure_sets(
                FixedUpdate,
                (
                    GameSet::Input,
                    GameSet::Ui,
                    GameSet::Objects,
                    GameSet::Motion,
                    GameSet::Effects,
                    GameSet::Collision,
                    GameSet::Camera,
                    GameSet::Sound,
                    GameSet::Clock,
                )
                    .chain()
                    .run_if(sim_open)
                    .run_if(clock_running),
            )
            .add_systems(FixedUpdate, advance_clock.in_set(GameSet::Clock));
        for s in [AppState::Title, AppState::Loading, AppState::InGame, AppState::Movie] {
            app.add_systems(OnEnter(s), reset_clock);
        }
    }
}

/// `tick` (game time) stops while the game is paused (`ui::menus`), `total`
/// (frames; captures count them) does not.
fn advance_clock(mut clock: ResMut<GameClock>, paused: Option<Res<crate::ui::menus::Paused>>) {
    if !paused.is_some_and(|p| p.0) {
        clock.tick += 1;
    }
    clock.total += 1;
}

/// Every state starts its own clock at 0 (`OnEnter` runs before the frame's
/// `FixedUpdate`).
fn reset_clock(mut clock: ResMut<GameClock>) {
    clock.tick = 0;
}
