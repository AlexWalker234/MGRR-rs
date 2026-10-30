//! The game work manager's battle counters (`GameWorkManagerImplement`,
//! vtable `0x016A678C`, instance `DAT_01BEA184` through `0x00C1B9A0`): the
//! chain the combat log (`ui::chain`, `hud0039`) shows.
//!
//! | slot | function | does |
//! |---|---|---|
//! | `+0x34` | `0x00C1B650` | a hit on an enemy by slash `id`: `+0x10` += 1 unless `id` is the last one (`+0x18`; 0 always counts), `+0xC` = 1 |
//! | `+0x38` | `0x00C1B6E0` | a cut piece: `+0x14` += 1, `+0xC` = 1 |
//! | `+0x44` | `0x00C1B7F0` | a kill (class, how): `+0x88` += 1, per-class / per-kind counts, `+0xC` = 1 (kind 3 also calls `+0x34(0)`) |
//! | `+0x74` / `+0x78` / `+0x7C` | `0x00C42A90` / `0x00C42AA0` / `0x00C1B8C0` | read `+0x10` hits, `+0x14` parts, `+0x20` kills |
//! | `+0x80` | `0x00C42AB0` | the chain runs: `+0x24` > 0 |
//!
//! The update (`0x00C2C580` → `0x00C2C2D0`, every frame with the frame
//! time): `+0xC` set → the chain timer `+0x24` = 6 s; while it runs `+0x20`
//! += this frame's kills (`+0x88`) and the timer counts down (to 0 at once
//! with `DAT_01BEA064` bit 0x1000000); at 0 the best hits `+0x1C` = `+0x10`
//! and the chain clears. `+0x28` (`0x00C1B5D0`) caps the timer at 1 s;
//! `DAT_01BEA094` bit 0x1000000 clears the hits. The per-frame counts
//! (`+0x68`..`+0xB4`) clear at the end of the frame (`0x00C1B070`).
//!
//! Callers: the cut job `0x00A1C910` (`+0x38` per piece, `+0x6C`, and
//! `+0x34(slash)` when the cut model is an enemy `0x2xxxx` other than
//! `0x20180`), the cut entries `0x00A1B140` / `0x00A1B1F0` / `0x00A1B2B0` /
//! `0x00A1B750` / `0x00A1C430`, RAY's QTE slashes (`0x00AEDDA0`,
//! `+0x34(0)`), the enemies' kill registration (vtable, `0x00AC8710`:
//! `+0x44` once per enemy).

pub mod flag_set;
pub mod route_cursor;
pub mod set_slots;
pub mod sound_table;
pub mod ui_helpers;

use bevy::prelude::*;

/// Seconds a chain lasts after its last hit (`0x00C2C2D0`).
pub const CHAIN_SECONDS: f32 = 6.0;

#[derive(Resource, Debug, Default, Clone)]
pub struct GameWork {
    /// `+0xC`: something happened this frame (restarts the chain).
    pub poke: bool,
    /// `+0x10`: hits.
    pub hits: i32,
    /// `+0x14`: cut parts.
    pub parts: i32,
    /// `+0x18`: the last slash id.
    pub last_slash: u32,
    /// `+0x1C`: the best chain's hits.
    pub best: i32,
    /// `+0x20`: kills in the chain.
    pub kills: i32,
    /// `+0x24`: seconds left in the chain.
    pub timer: f32,
    /// `+0x88`: kills this frame.
    pub kills_frame: i32,
    /// `+0x84`: soldiers that gave up this frame (*inferred* meaning: its
    /// bump, vtable `+0x4C` `0x00C1B780` = an interlocked increment through
    /// `0x00AC48E0`, comes right before the give-up `0xB000A`).
    pub retreats_frame: i32,
    /// The battle record's total (`DAT_01B76168`, added by `0x00C2C390`,
    /// capped at 999999); no reader found in the exe.
    pub retreats: i32,
}

impl GameWork {
    /// `+0x34`: an enemy hit by slash `slash` (0 = always a new hit).
    pub fn hit(&mut self, slash: u32) {
        if slash == 0 || slash != self.last_slash {
            self.hits += 1;
            self.poke = true;
            self.last_slash = slash;
        }
    }

    /// `+0x38`: a cut piece.
    pub fn part(&mut self) {
        self.parts += 1;
        self.poke = true;
    }

    /// `+0x44`: an enemy killed.
    pub fn kill(&mut self) {
        self.kills_frame += 1;
        self.poke = true;
    }

    /// `+0x44(class, how)` as `0x00C1B7F0` does it: how 3 first counts a
    /// hit `+0x34(0)`; the kill counts `+0x88`; `+0xC` (the chain refresh)
    /// only for classes 0..2. The per-class / per-how counts (`+0x38 +
    /// class·4`, `+0x74..+0x80`, `+0xB4`) have no reader in the port.
    /// Original: 0x00C1B7F0
    pub fn kill_as(&mut self, class: u32, how: u32) {
        if how == 3 {
            self.hit(0);
        }
        self.kills_frame += 1;
        if class <= 2 {
            self.poke = true;
        }
    }

    /// `+0x4C`: a soldier gave up (`0x00AC48E0`).
    pub fn retreat(&mut self) {
        self.retreats_frame += 1;
    }

    /// `+0x80`: the chain runs.
    pub fn chain(&self) -> bool {
        self.timer > 0.0
    }

    /// `0x00C2C2D0` for one frame of `dt` seconds, then the frame counts
    /// cleared (`0x00C1B070`).
    pub fn update(&mut self, dt: f32) {
        if self.poke {
            self.timer = CHAIN_SECONDS;
            self.poke = false;
        }
        if self.timer > 0.0 {
            self.kills += self.kills_frame;
            self.timer -= dt;
            if self.timer <= 0.0 {
                if self.hits > 0 {
                    self.best = self.hits;
                }
                self.kills = 0;
                self.hits = 0;
                self.timer = 0.0;
                self.parts = 0;
            }
        }
        self.retreats = (self.retreats + self.retreats_frame).min(999_999);
        self.kills_frame = 0;
        self.retreats_frame = 0;
    }
}

/// The manager's frame (`GameSet::Ui` order is not traced: after the
/// objects, *inferred*).
pub fn update_game_work(mut work: ResMut<GameWork>, paused: Option<Res<crate::ui::menus::Paused>>) {
    if paused.is_some_and(|p| p.0) {
        return;
    }
    work.update(1.0 / 60.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_3_kill_does_not_refresh_the_chain() {
        let mut w = GameWork::default();
        w.kill_as(3, 1);
        assert_eq!((w.kills_frame, w.poke, w.hits), (1, false, 0));
        w.kill_as(3, 3);
        assert_eq!((w.kills_frame, w.poke, w.hits), (2, true, 1));
        let mut s = GameWork::default();
        s.kill_as(0, 0);
        assert!(s.poke);
    }

    #[test]
    fn retreats_add_up_per_frame() {
        let mut w = GameWork::default();
        w.retreat();
        w.retreat();
        w.update(1.0 / 60.0);
        assert_eq!((w.retreats, w.retreats_frame), (2, 0));
        w.update(1.0 / 60.0);
        assert_eq!(w.retreats, 2);
    }

    #[test]
    fn chain_runs_six_seconds() {
        let mut w = GameWork::default();
        w.hit(5);
        w.hit(5);
        w.part();
        w.part();
        w.kill();
        w.update(1.0 / 60.0);
        assert_eq!((w.hits, w.parts, w.kills), (1, 2, 1));
        assert!(w.chain());
        for _ in 0..358 {
            w.update(1.0 / 60.0);
        }
        assert!(w.chain());
        w.update(1.0 / 60.0);
        w.update(1.0 / 60.0);
        assert!(!w.chain());
        assert_eq!((w.hits, w.parts, w.kills, w.best), (0, 0, 0, 1));
    }
}
