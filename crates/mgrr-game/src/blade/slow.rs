//! The player's slow motion (Blade Mode time slow, `docs/blademode.md`).
//!
//! The exe keeps it on the player (`Pl0000 + 0x341C..0x3458`):
//!
//! | Field | Here |
//! |---|---|
//! | `+0x341C` frames left | `timer` |
//! | `+0x3420` / `+0x3424` target world / player rate | `target_world` / `target_player` |
//! | `+0x3428` / `+0x342C` current world / player rate | `world` / `player` |
//! | `+0x3430` ease per frame | `ease` |
//! | `+0x3450` flag (a "chance" slow: Blade Mode entered during it slows harder) | `flag` |
//! | `+0x3434` / `+0x3438` active / slow-in sound played | `active` / `sound_on` |
//!
//! * `Pl0000_startSlow` `0x00B85350` starts one (only if longer than the
//!   running one; the current rates jump to the previous targets);
//! * `Pl0000_updateSlow` `0x00BC27A0` per frame: counts the timer down, eases
//!   the current rates towards the targets and sets the time groups
//!   (`0x00E03A70`): group 0 = world, group 1 = player / world, group 2 its
//!   inverse; plays `core_se_btl_slow_in` / `_out` when it starts / stops;
//!   with the timer out the rates snap back to 1;
//! * `Pl0000_endSlow` `0x00B7AA80` (Blade Mode exit) stops it at once.

/// See the module docs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slow {
    pub timer: f32,
    pub target_world: f32,
    pub target_player: f32,
    pub world: f32,
    pub player: f32,
    pub ease: f32,
    pub flag: bool,
    pub active: bool,
    pub sound_on: bool,
    /// The 斬 display (`+0x3458` / `DAT_01DC08D4`, read by
    /// `EffectZanDisp_update` `0x00D2DF10`): on for a chance slow started
    /// with it (`Pl0000_slowZanDispOn` `0x00B7AA00`), off when the slow ends.
    /// Blade Mode's own slow never sets it (`Zangeki_startBladeModeSlow`
    /// `0x00BBC0E0` passes 0).
    pub zan_disp: bool,
    /// The hit stop (`+0x343C` frames, `+0x3440` rate; `0x00B7AB80`): while
    /// it runs, every time group plays at the rate (`Pl0000_updateSlow`).
    pub hit_frames: f32,
    pub hit_rate: f32,
    /// A time-group scale set by a script (`TimeManager_setGroupScale(0, ..)`,
    /// RAY's arm cut `90C6`), not by `Pl0000_startSlow`: the world rate drops
    /// for `timer` frames but the player's slow screen, tone and sounds
    /// (`Pl0000_updateSlow`) do not start.
    pub scripted: bool,
}

impl Default for Slow {
    fn default() -> Self {
        Slow { timer: 0.0, target_world: 1.0, target_player: 1.0, world: 1.0, player: 1.0, ease: 0.1, flag: false, active: false, sound_on: false, zan_disp: false, hit_frames: 0.0, hit_rate: 1.0, scripted: false }
    }
}

/// Default ease when no slow runs (`0x0163B728` = 0.1).
pub const IDLE_EASE: f32 = 0.1;

impl Slow {
    /// `0x00B85350`: a slow of `duration` frames towards `player` / `world`
    /// rates, eased at `ease` per frame. Shorter than the running one: kept.
    /// `duration` 0 resets everything.
    pub fn start(&mut self, duration: f32, player: f32, world: f32, flag: bool, ease: f32) {
        if duration == 0.0 {
            *self = Slow { sound_on: self.sound_on, ..Slow::default() };
            return;
        }
        self.ease = ease;
        self.flag = flag;
        if self.timer < duration {
            self.player = self.target_player;
            self.world = self.target_world;
            self.timer = duration;
            self.target_player = player;
            self.target_world = world;
        }
    }

    /// A script's group-0 scale for `frames` frames (`TimeManager_setGroupScale`):
    /// the same world rate as a slow, flagged so that none of the player's slow
    /// effects follow (see [`Slow::scripted`]).
    pub fn start_scripted(&mut self, frames: f32, rate: f32) {
        self.start(frames, rate, rate, false, 1.0);
        self.scripted = true;
    }

    /// `0x00B85350` with its 斬 argument: a chance slow; the display comes on
    /// when no slow was running (`Pl0000_slowZanDispOn`, with
    /// `core_se_btl_char_zan`). Returns whether it came on.
    pub fn start_chance(&mut self, duration: f32, player: f32, world: f32, ease: f32) -> bool {
        let on = self.timer <= 0.0;
        if on {
            self.zan_disp = true;
        }
        self.start(duration, player, world, true, ease);
        on
    }

    /// `0x00B7AA80`: stops the slow; returns whether the slow-out sound plays.
    pub fn end(&mut self) -> bool {
        let sound = self.sound_on;
        *self = Slow { timer: -1.0, ..Slow::default() };
        sound
    }

    /// `0x00BC27A0`, one frame: returns `Some(true)` when the slow-in sound
    /// plays, `Some(false)` for the slow-out sound.
    pub fn tick(&mut self, frames: f32) -> Option<bool> {
        if self.timer > 0.0 {
            self.timer -= frames;
        }
        if self.hit_frames > 0.0 {
            self.hit_frames -= frames;
        }
        let mut active = false;
        if self.timer <= 0.0 {
            self.target_player = 1.0;
            self.target_world = 1.0;
            self.world = 1.0;
            self.player = 1.0;
            self.ease = IDLE_EASE;
        } else {
            if self.target_world < 1.0 {
                self.world += (self.target_world - self.world) * self.ease;
                self.player += (self.target_player - self.player) * self.ease;
            }
            active = true;
        }
        if self.hit_frames > 0.0 {
            active = true;
        }
        if !active {
            self.scripted = false;
        }
        let mut sound = None;
        if self.scripted {
            self.active = active;
            return None;
        }
        if active && !self.active && !self.sound_on {
            self.sound_on = true;
            sound = Some(true);
        }
        if self.sound_on && !active {
            self.sound_on = false;
            self.zan_disp = false;
            sound = Some(false);
        }
        self.active = active;
        sound
    }

    /// `0x00B7AB80`: a hit stop of `frames` at `rate` (kept while a longer
    /// one runs is not tested by the exe; it only skips while `+0x3454`
    /// runs, not traced).
    pub fn hit_stop(&mut self, frames: f32, rate: f32) {
        self.hit_frames = frames;
        self.hit_rate = rate;
    }

    /// Time group 0: everything but the player.
    pub fn world_rate(&self) -> f32 {
        if self.hit_frames > 0.0 {
            return self.hit_rate;
        }
        if self.active && self.target_world < 1.0 {
            self.world
        } else {
            1.0
        }
    }

    /// The player's own rate (group 0 × group 1).
    pub fn player_rate(&self) -> f32 {
        if self.hit_frames > 0.0 {
            return self.hit_rate;
        }
        if self.active && self.target_world < 1.0 {
            self.player
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_in_and_snaps_out() {
        let mut s = Slow::default();
        s.start(10.0, 0.8, 0.4, false, 0.1);
        assert_eq!(s.tick(1.0), Some(true));
        // One ease step from 1 towards 0.4 / 0.8.
        assert!((s.world_rate() - 0.94).abs() < 1e-6);
        assert!((s.player_rate() - 0.98).abs() < 1e-6);
        for _ in 0..8 {
            assert_eq!(s.tick(1.0), None);
        }
        // 1 − 0.6 · (1 − 0.9⁹) after nine steps.
        assert!((s.world_rate() - 0.6324).abs() < 1e-3, "{}", s.world_rate());
        // The timer runs out: rates snap back, the slow-out sound plays.
        assert_eq!(s.tick(1.0), Some(false));
        assert_eq!(s.world_rate(), 1.0);
        // A shorter slow does not replace a longer one.
        s.start(180.0, 0.8, 0.4, false, 0.1);
        s.start(10.0, 0.3, 0.3, false, 0.1);
        assert_eq!(s.timer, 180.0);
        assert_eq!(s.target_world, 0.4);
        assert!(!s.end());
    }
}

#[cfg(test)]
mod scripted_tests {
    use super::*;

    #[test]
    fn scripted_scale_slows_the_world_without_the_players_slow_effects() {
        let mut s = Slow::default();
        s.start_scripted(10.0, 0.0421);
        // No slow-in sound; the world still runs at the scale.
        assert_eq!(s.tick(1.0), None);
        assert!(s.scripted && s.world_rate() < 0.99);
        for _ in 0..12 {
            assert_eq!(s.tick(1.0), None);
        }
        assert!(!s.scripted && s.world_rate() == 1.0);
    }
}
