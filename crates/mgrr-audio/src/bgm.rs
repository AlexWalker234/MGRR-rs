//! The game's BGM director: which BGM events the game posts around the
//! Wwise music, reconstructed from the exe (addresses in `docs/audio.md`).
//!
//! * Boot (`0x009CB6E0`): loads `sound/bgm/BGM.bnk` (+ DLC2/3), posts
//!   `bgm_init` (states to their defaults, `bgm_statusSB_mode = nothing`,
//!   SB distances as game parameters), caches the `bgm_statusSB_mode` ids.
//! * Phase start (`0x00D5E1A0`): posts `bgm_pstart` (resets the BGM states),
//!   `se_pstart`, `bgm_pstart_p<phase>` / `se_pstart_p<phase>` (`0x00D58F60`)
//!   and `bgm_pstart_p<phase>_<sub-phase>` (`"%s%03x%s%s"` with
//!   `bgm_pstart_p`, the phase number in hex, `_`, the `SubPhase` name);
//!   a restart from a checkpoint posts `bgm_psub_p<phase>_<sub-phase>`.
//!   R-00 (`pa10`, sub-phase `start`) → `bgm_pstart_pa10_start` (bank
//!   `BGM_ra00.bnk` in `sta/ra00.dat`).
//! * Every frame (`0x009CA910` reads the `bgm_statusSB_mode` state, then
//!   `0x009C9570`): the stealth/battle ("SB") status machine posts
//!   `bgm_p<phase>_statusSB_stage|stealth|battle` (which set
//!   `bgm_High_Low = Low|Low|High` on R-00) from the nearest enemy's
//!   distance and whether an enemy within range is in combat.
//!
//! `BgmDirector` reproduces the last two; enemies are supplied by the caller
//! (the viewer has no AI yet).

use crate::engine::{GameObject, SoundEngine};

/// `bgm_statusSB_mode` values → the director's mode (`DAT_0188F518`).
const MODES: [(&str, u32); 8] = [
    ("auto2", 1),
    ("auto3", 2),
    ("stop", 0),
    ("always_stage", 3),
    ("always_stealth", 4),
    ("always_battle", 5),
    ("nothing", 6),
    ("game", 7),
];

/// SB status (`DAT_0188F514`): 3 stage, 4 stealth, 5 battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SbStatus {
    Unset,
    Stage,
    Stealth,
    Battle,
}

/// What the director needs to know about enemies this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyInfo {
    /// Distance from the player to the nearest active enemy (m).
    pub nearest: f32,
    /// Distance of the nearest enemy that is in combat with the player
    /// (`0x00C3CB10` checks "any enemy in combat within r"), if any.
    pub combat: Option<f32>,
}

impl EnemyInfo {
    fn in_combat_within(&self, r: f32) -> bool {
        self.combat.is_some_and(|d| d < r)
    }
}

pub struct BgmDirector {
    /// Phase number as the game prints it (`0xa10` for `pa10`).
    pub phase: u32,
    pub mode: u32,
    pub status: SbStatus,
    /// Frames without an enemy.
    no_enemy_frames: f32,
    pub object: GameObject,
    /// Posted events (frame tick, name) for logs.
    pub log: Vec<String>,
}

/// `pa10` → 0xa10 (the phase id after the `p`, read as hex).
pub fn phase_number(phase: &str) -> Option<u32> {
    u32::from_str_radix(phase.strip_prefix('p').or_else(|| phase.strip_prefix('P'))?, 16).ok()
}

impl BgmDirector {
    pub fn new(phase: u32) -> Self {
        BgmDirector { phase, mode: 6, status: SbStatus::Unset, no_enemy_frames: 0.0, object: 0, log: Vec::new() }
    }

    fn post(&mut self, e: &mut SoundEngine, name: String) {
        let ok = e.post_event_name(&name, self.object);
        self.log.push(format!("{name}{}", if ok { "" } else { " (not in banks)" }));
    }

    /// `0x009C94E0`: in the scripted mode 7 the battle status
    /// (`bgm_p%03x_statusSB_battle`), once (`cActForceBattleFlag` 1).
    pub fn script_battle(&mut self, e: &mut SoundEngine) {
        if self.mode == 7 && self.status != SbStatus::Battle {
            self.post_status(e, SbStatus::Battle);
        }
    }

    /// `0x009C9440`: in the scripted mode 7 the stage status, once
    /// (`cActForceBattleFlag` 0).
    pub fn script_stage(&mut self, e: &mut SoundEngine) {
        if self.mode == 7 && self.status != SbStatus::Stage {
            self.post_status(e, SbStatus::Stage);
        }
    }

    fn post_status(&mut self, e: &mut SoundEngine, s: SbStatus) {
        let n = match s {
            SbStatus::Stage => "stage",
            SbStatus::Stealth => "stealth",
            SbStatus::Battle => "battle",
            SbStatus::Unset => return,
        };
        self.status = s;
        let name = format!("bgm_p{:03x}_statusSB_{n}", self.phase);
        self.post(e, name);
    }

    /// Boot: `bgm_init`.
    pub fn boot(&mut self, e: &mut SoundEngine) {
        self.post(e, "bgm_init".into());
    }

    /// Phase start at `subphase` (`start`, `road_start`, ...).
    pub fn phase_start(&mut self, e: &mut SoundEngine, subphase: &str) {
        self.phase_start_common(e);
        self.post(e, format!("bgm_pstart_p{:03x}_{subphase}", self.phase));
    }

    /// The phase-start events before the sub-phase's own BGM event.
    pub fn phase_start_common(&mut self, e: &mut SoundEngine) {
        self.post(e, "bgm_pstart".into());
        self.post(e, "se_pstart".into());
        self.post(e, format!("bgm_pstart_p{:03x}", self.phase));
        self.post(e, format!("se_pstart_p{:03x}", self.phase));
    }

    fn param(e: &SoundEngine, name: &str) -> f32 {
        e.game_parameter_name(name).unwrap_or(0.0)
    }

    /// One 60 Hz frame (`0x009CA910` + `0x009C9570`). `enemy` = None when
    /// no enemy is active.
    pub fn tick(&mut self, e: &mut SoundEngine, enemy: Option<EnemyInfo>) {
        // Mode from the Wwise state bgm_statusSB_mode.
        let group = e.names.resolve("bgm_statusSB_mode");
        let prev = self.mode;
        if let Some(v) = e.state(group) {
            if let Some(&(_, m)) = MODES.iter().find(|(n, _)| e.names.resolve(n) == v) {
                self.mode = m;
            }
        }
        if self.mode != prev {
            match self.mode {
                1 | 2 if prev == 6 => self.initial_status(e, enemy),
                3 => self.post_status(e, SbStatus::Stage),
                4 => self.post_status(e, SbStatus::Stealth),
                5 => self.post_status(e, SbStatus::Battle),
                _ => {}
            }
            return;
        }
        if self.mode == 0 || self.mode == 7 {
            return;
        }
        if !matches!(self.mode, 1 | 2) {
            self.no_enemy_frames = 0.0;
            return;
        }
        let d3 = Self::param(e, "bgm_SB_Distance3");
        let d4 = Self::param(e, "bgm_SB_Distance4");
        let delay = Self::param(e, "bgm_SB_NoEnemyDelayTime");
        match enemy {
            None => {
                self.no_enemy_frames += 1.0;
                if self.no_enemy_frames >= delay * 60.0 {
                    if self.mode == 1 {
                        if self.status != SbStatus::Stealth {
                            self.post_status(e, SbStatus::Stealth);
                        }
                    } else if self.status != SbStatus::Stage {
                        self.post_status(e, SbStatus::Stage);
                    }
                }
            }
            Some(en) => {
                self.no_enemy_frames = 0.0;
                let d = en.nearest;
                match self.status {
                    SbStatus::Stage if d <= d3 => {
                        let s = if en.in_combat_within(d3) { SbStatus::Battle } else { SbStatus::Stealth };
                        self.post_status(e, s);
                    }
                    SbStatus::Stealth => {
                        if d < d4 {
                            if en.in_combat_within(d4) {
                                self.post_status(e, SbStatus::Battle);
                            }
                        } else if self.mode != 1 {
                            self.post_status(e, SbStatus::Stage);
                        }
                    }
                    SbStatus::Battle => {
                        if d >= d4 {
                            let s = if self.mode != 1 { SbStatus::Stage } else { SbStatus::Stealth };
                            self.post_status(e, s);
                        } else if !en.in_combat_within(d4) {
                            self.post_status(e, SbStatus::Stealth);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// `0x009C9950`: status when auto mode starts.
    fn initial_status(&mut self, e: &mut SoundEngine, enemy: Option<EnemyInfo>) {
        let d3 = Self::param(e, "bgm_SB_Distance3");
        match enemy {
            Some(en) if en.nearest < d3 => {
                let s = if en.in_combat_within(d3) { SbStatus::Battle } else { SbStatus::Stealth };
                self.post_status(e, s);
            }
            _ if self.mode != 1 => self.post_status(e, SbStatus::Stage),
            _ => self.post_status(e, SbStatus::Stealth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_numbers() {
        assert_eq!(phase_number("pa10"), Some(0xa10));
        assert_eq!(format!("bgm_pstart_p{:03x}_{}", phase_number("p715").unwrap(), "start"), "bgm_pstart_p715_start");
    }
}
