//! Raiden's damage handler (`0x00C04430`, called from the `Pl0000` frame
//! after `Pl0000_enemyHitCheck`) and the hit-reaction actions it requests
//! (behaviours `0xC5`..`0xDA` of the action table `0x00C054D4`).
//!
//! The handler takes the strongest hit of the frame's hit list (entries of
//! 0x150 bytes at `+0x67C`; `+0x11` = the hit level byte, `+0x30` = the
//! attack's direction, `+0x8C` / `+0x90` flag words) and turns its level
//! into a reaction level:
//!
//! | hit level | reaction | action | units |
//! |---|---|---|---|
//! | 0–3 | 0 | none (rumble 0.3, counted) | — |
//! | 4–5 | 1 | `0xC5` | `0x414..0x41B` by side |
//! | 6–7 | 2 | `0xC6` | `0x41E..0x425` by side |
//! | 8–10 | 4 | `0xC9` (`0xCB` one time in three) | `0x42A` / `0x437` → `0x430` / `0x438` → get-up |
//!
//! Ten level-0 hits make a level 1, six level-1 hits a level 2; the levels'
//! weights (1 / 2 / 2 / 3 / 3) add up over 300 frames and at 8 the hit is a
//! stagger `0xD0`. In the air a hit plays the overlay `0x451` and the fifth
//! (or any level ≥ 2) knocks Raiden down (`0xD5`).
//!
//! The enemies' hit records (`CollisionAttackData`) are filled by each
//! class's attack builder (vtable +0x130: soldier `0x00B36ED0`, Gekko
//! `0x00B63500`, RAY `0x00AEBA00`, Sam `0x0041EE70`, called from
//! `0x00A9F960`) by the attack's `AttackTrack` `No`: the level byte starts at
//! 5 (`0x004105D0`) and the builders raise it (7 / 10) and set flag words;
//! the `Power` goes to `+0x82`, not the level (`crate::enemy::hits`). The
//! battle parameter's fourth int is `HitStopTime` (`0x00D75D00` column
//! names). Raiden's own records (projectiles here) keep a plain level.

use std::f32::consts::{FRAC_PI_4, PI};

/// `DAT_0163DB48` / `DAT_0163D8F0`: the side sectors of the light / medium
/// reactions (π/4, 3π/4).
const QUARTER: f32 = FRAC_PI_4;
const THREE_QUARTERS: f32 = 3.0 * FRAC_PI_4;

/// The counters the handler keeps on `Pl0000`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DamageWork {
    /// `+0x2814`: level-0 hits (10 → a level-1 reaction).
    pub light_hits: u32,
    /// `+0x2818`: level-1 reactions (6 → a level-2 reaction).
    pub flinches: u32,
    /// `+0x281C`: hits taken in the air (5 → knocked down).
    pub air_hits: u32,
    /// `+0x2820`: knocked down in the air already.
    pub air_down: bool,
    /// `+0x2844`: the reactions' weights within the window.
    pub weight: i32,
    /// `+0x2848`: frames left of the weight window (300, reset by each
    /// reaction; at 0 the weight clears).
    pub weight_timer: i32,
    /// `+0x3924`: the low-life slow has played (`0x00B7CC20`: below 30 %).
    pub low_life: bool,
    /// `+0x3BC0`: the knock-flying hit was a launch (`0x00C04430`: `+0x90`
    /// bit 21 sets it, bit 23 clears it); `0xD1` (`0x00BF4070`) reads it for
    /// the rise 0.54 / the 22-frame apex hang and clears it.
    pub launched: bool,
}

/// A hit record's level byte `+0x11` and flag words `+0x8C` / `+0x90`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HitSpec {
    pub level: u8,
    pub f8c: u32,
    pub f90: u32,
}

impl From<u8> for HitSpec {
    fn from(level: u8) -> Self {
        HitSpec { level, ..Default::default() }
    }
}

/// One hit as the handler reads it.
#[derive(Debug, Clone, Copy)]
pub struct HitIn {
    /// `+0x11`: the hit level.
    pub level: u8,
    /// `+0x30`: the attack's direction (yaw, from the attacker to Raiden).
    pub dir: f32,
    /// Hit points (`+0x04`).
    pub damage: i32,
    /// The flag words `+0x8C` / `+0x90`.
    pub f8c: u32,
    pub f90: u32,
}

/// What the handler decided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reaction {
    /// The reaction level (`iStack_168`).
    pub level: i32,
    /// The action requested (`FUN_00A8CAF0`), if any.
    pub action: Option<u32>,
    /// `FUN_00DDA360(0, a, b, frames)`: pad rumble.
    pub rumble: Option<(f32, f32, u32)>,
}

/// The hit level → reaction level (`0x00C04430`, no flag words: the port's
/// enemies set none of `+0x8C` / `+0x90`).
pub fn reaction_level(level: u8) -> i32 {
    match level {
        0..=3 => 0,
        4..=5 => 1,
        6..=7 => 2,
        8..=10 => 4,
        // Above 10 the level stays −1: no reaction, nothing counted.
        _ => -1,
    }
}

impl DamageWork {
    /// The per-frame part before the hit list (`+0x2848` counts down; at 0
    /// it is re-armed at 300 and the weight clears).
    pub fn tick(&mut self) {
        let t = self.weight_timer;
        self.weight_timer -= 1;
        if t < 1 {
            self.weight_timer = 300;
            self.weight = 0;
        }
    }

    /// Landing clears the air counters (the air states' exits; *inferred*:
    /// the reset was not traced, the counters only matter within one jump).
    pub fn landed(&mut self) {
        self.air_hits = 0;
        self.air_down = false;
    }

    /// `0x00C04430` for one hit. `armor` = the motion's `Flag0` bit 8 (no
    /// reaction, the hit not counted); `airborne` = `Pl0000 +0x68C`; `rng` =
    /// the game's LCG for the one-in-three knock-down.
    pub fn react(&mut self, hit: HitIn, armor: bool, airborne: bool, rng: &mut super::combo::Lcg) -> Reaction {
        // `+0x8C` bit 28: levels below 6 do nothing.
        let mut level = if hit.f8c & 0x1000_0000 != 0 && hit.level < 6 { 0 } else { reaction_level(hit.level) };
        // `+0x90` bit 25: at least the knock-back.
        if hit.f90 & 0x200_0000 != 0 && level < 4 {
            level = 4;
        }
        self.react_flags(level, hit.f90, armor, airborne, rng)
    }

    /// The rules after the hit's level was turned into a reaction level
    /// (levels 3 / 5..9 come from the hit's flag words).
    pub fn react_level(&mut self, level: i32, armor: bool, airborne: bool, rng: &mut super::combo::Lcg) -> Reaction {
        self.react_flags(level, 0, armor, airborne, rng)
    }

    fn react_flags(&mut self, level: i32, f90: u32, armor: bool, airborne: bool, rng: &mut super::combo::Lcg) -> Reaction {
        let mut level = level;
        if self.light_hits > 9 {
            self.light_hits = 0;
            if level < 1 {
                level = 1;
            }
        }
        if self.flinches > 5 {
            self.flinches = 0;
            if level < 2 {
                level = 2;
            }
        }
        // `+0x90`: bits 23 / 21 send Raiden flying (7), bit 29 the
        // knock-back `0xCB` (5).
        if f90 & 0x80_0000 != 0 {
            level = 7;
            self.launched = false;
        }
        if f90 & 0x20_0000 != 0 {
            level = 7;
            self.launched = true;
        }
        if f90 & 0x2000_0000 != 0 {
            level = 5;
        }
        if armor {
            level = 0;
        }
        let mut out = Reaction { level, action: None, rumble: None };
        if level == 0 {
            if !armor {
                self.light_hits += 1;
            }
            out.rumble = Some((0.3, 0.0, 3));
        }
        // The level's weight toward the stagger (`iVar4`).
        let mut weight = 0;
        if !airborne {
            match level {
                1 => {
                    weight = 1;
                    self.flinches += 1;
                    out.action = Some(0xC5);
                    out.rumble = Some((0.4, 0.3, 4));
                }
                2 => {
                    weight = 2;
                    out.action = Some(0xC6);
                    out.rumble = Some((0.6, 0.4, 6));
                }
                3 => {
                    weight = 2;
                    out.action = Some(0xCA);
                    out.rumble = Some((0.7, 0.5, 7));
                }
                4 => {
                    weight = 3;
                    out.action = Some(if rng.range(0, 2) == 2 { 0xCB } else { 0xC9 });
                    out.rumble = Some((0.8, 0.6, 8));
                }
                5 => {
                    weight = 3;
                    out.action = Some(0xCB);
                    out.rumble = Some((0.8, 0.6, 8));
                }
                _ => {}
            }
            self.weight += weight;
            self.weight_timer = 300;
            if self.weight >= 8 || level == 6 {
                out.action = Some(0xD0);
                out.rumble = Some((0.8, 0.6, 8));
            }
            // Levels 8 / 9 (from the hit's flag words) knock Raiden down
            // (`0xD4`).
            if level == 8 || level == 9 {
                out.action = Some(0xD4);
                out.rumble = Some((0.8, 0.6, 8));
            }
            // Level 7 sends him flying (`0xD1`), on the ground or in the air.
            if level == 7 {
                out.action = Some(0xD1);
                out.rumble = Some((0.8, 0.8, 8));
            }
        } else {
            self.air_hits += 1;
            if self.air_hits > 4 && !self.air_down {
                out.action = Some(0xD5);
                self.air_down = true;
            }
            match level {
                2 | 3 | 5 => {
                    out.action = Some(0xD5);
                    self.air_down = true;
                    out.rumble = Some((0.7, 0.6, 8));
                }
                4 | 6 => {
                    out.action = Some(0xD5);
                    self.air_down = true;
                    out.rumble = Some((0.8, 0.8, 8));
                }
                7 => {
                    out.action = Some(0xD1);
                    out.rumble = Some((0.8, 0.8, 8));
                }
                _ => {}
            }
            // `+0x90` bit 24: knocked down out of the air (`0xD3`), after the
            // level's own request (the later request wins).
            if f90 & 0x100_0000 != 0 {
                out.action = Some(0xD3);
                self.air_down = true;
                out.rumble = Some((0.8, 0.8, 8));
            }
            // Level 7 sends him flying from the air too (`0xD1`, requested
            // after the air block).
            if level == 7 {
                out.action = Some(0xD1);
                out.rumble = Some((0.8, 0.8, 8));
            }
        }
        out
    }
}

/// The side unit of `0xC5` (`0x00BF33A0`) / `0xC6` (`0x00BF35C0`) from the
/// attack's direction relative to Raiden's facing (`+0x914`): `+0` front
/// (`|a| > 3π/4`: the attack comes at his face), `+1` back, `+2` / `+3` the
/// sides; the sheathed set (`+0xB74`) is 4 units on.
pub fn side_unit(base: u32, rel: f32, sheathed: bool) -> u32 {
    // 0xC5: back 0x415, (π/4, 3π/4) 0x416, (−3π/4, −π/4) 0x417, front 0x414;
    // 0xC6: back 0x41F, 0x421, 0x420, front 0x41E (the two sides swapped).
    let light = base == 0x414;
    let mut k = 1;
    if rel > QUARTER && rel < THREE_QUARTERS {
        k = if light { 2 } else { 3 };
    }
    if rel < -QUARTER && rel > -THREE_QUARTERS {
        k = if light { 3 } else { 2 };
    }
    if rel > THREE_QUARTERS || rel < -THREE_QUARTERS {
        k = 0;
    }
    base + k + if sheathed { 4 } else { 0 }
}

/// `0xC9` / `0xCA` (`0x00BF39D0`): the knock-back pair picked by
/// `Lcg::range(0, 1)`, then its continuation, then the get-up `0xCD`
/// (even) / `0xCE` (odd).
pub const KNOCK_BACK: [[u32; 2]; 2] = [[0x42A, 0x430], [0x437, 0x438]];
/// `0xCB` (`0x00BF3C30`): `0x439` → `0x43A` → `0xCD`.
pub const KNOCK_DOWN: [u32; 2] = [0x439, 0x43A];
/// Get-ups `0xCD` (`0x00BC1790`) / `0xCE` (`0x00BC1880`): drawn / sheathed.
pub const GET_UP: [[u32; 2]; 2] = [[0x42D, 0x431], [0x42F, 0x432]];
/// `0xD0` (`0x00BF3E10`): `0x443`, `0x444` held 300 frames, then `0x445`
/// (`0x446` sheathed).
pub const STAGGER: [u32; 4] = [0x443, 0x444, 0x445, 0x446];
pub const STAGGER_HOLD: f32 = 300.0;
/// `0xD5` (`0x00BF46D0`): knocked down in the air, `0x44D` until it ends,
/// then `0xD6` (`0x00BF4950`) `0x44E`.
pub const AIR_DOWN: [u32; 2] = [0x44D, 0x44E];
/// The knock-flying reactions (`0x00BF4070` .. `0x00BF4570`), requested by
/// the levels 7 (`0xD1`) / 8–9 (`0xD4`) and, in the air, the hit flag
/// `+0x90` bit 24 (`0xD3`, the Gekko's attack `8`):
/// * `0xD1` (`0x00BF4070`): unit `0x448`, invincible 10, Raiden turned to
///   the attack's direction + π, velocity (0, 0.432, 0) m a frame (0.54
///   after a launch, `+0x3BC0`), the frame's push `+0x2800` cleared; at the
///   unit's end → `0xD2`;
/// * `0xD2` (`0x00BF4280`): the fall `0x449` (blend 1/6 s), the push
///   normalised added to the velocity (x / z × 0.2, y × 0.15; above 0.5
///   up, y set to it × 0.15);
/// * `0xD3` (`0x00BF4480`): `0x44B`, invincible 10, velocity (0, −0.3, 0)
///   then −0.05 a frame;
/// * `0xD4` (`0x00BF4570`): `0x44C` (blend 1/6 s), invincible 2; at the
///   unit's end 15 frames, then the get-up `0xCD`.
pub const KNOCK_FLY: [u32; 4] = [0x448, 0x449, 0x44B, 0x44C];
/// `0xD7` (`0x00BF4A00`): `0x44F`, after `0xD6` lands; its end → `0xCD`.
pub const AIR_DOWN_LAND: u32 = 0x44F;
/// `0xCC` (`0x00BC1640`): the quick get-up, drawn / sheathed.
pub const QUICK_GET_UP: [u32; 2] = [0x434, 0x435];
pub const KNOCK_FLY_UP: [f32; 2] = [0.432, 0.54];
pub const KNOCK_FLY_PUSH: (f32, f32) = (0.2, 0.15);
pub const KNOCK_DOWN_FALL: (f32, f32) = (-0.3, -0.05);
pub const KNOCK_LAND_WAIT: f32 = 15.0;

/// The air hit overlay (`0x451`; `0x452` with the `+0x8C` bit 28 flag).
pub const AIR_OVERLAY: u32 = 0x451;
/// Death `0xDA` (`0x00BF4B50`): `0x45C`, blend 1/30 s; the game over
/// (`0x00C29A50`) starts with it.
pub const DEATH: u32 = 0x45C;
/// Invincibility the reactions set (`vtable +0x220(10)`; the stagger 15).
pub const REACTION_INVINCIBLE: f32 = 10.0;
/// The hit handler's hit stop when life drops under 30 % the first time or
/// runs out: every group at 0.1 for 45 frames (`0x00B7AB80(45, 0.1)`).
pub const LOW_LIFE_STOP: (f32, f32) = (45.0, 0.1);

/// Hit levels for the port's projectiles (laser beams, missiles, rockets,
/// rifle rounds), whose hit entries come from bullet objects
/// (`BehaviorBulletBase`) not traced yet: *inferred* to keep the reactions
/// the port gave them before (heavy → `0xC6`, light → `0xC5`).
pub const PROJECTILE_HEAVY: u8 = 6;
pub const PROJECTILE_LIGHT: u8 = 4;

/// The relative angle `+0x914` = wrap(attack direction − facing)
/// (`0x00DDBA30`).
pub fn relative(dir: f32, yaw: f32) -> f32 {
    let mut a = (dir - yaw) % std::f32::consts::TAU;
    if a > PI {
        a -= std::f32::consts::TAU;
    } else if a < -PI {
        a += std::f32::consts::TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(reaction_level(0), 0);
        assert_eq!(reaction_level(4), 1);
        assert_eq!(reaction_level(7), 2);
        assert_eq!(reaction_level(10), 4);
        assert_eq!(reaction_level(12), -1);
    }

    #[test]
    fn counters_escalate() {
        let mut w = DamageWork::default();
        let mut rng = crate::player::combo::Lcg(0);
        let hit = HitIn { level: 0, dir: 0.0, damage: 10, f8c: 0, f90: 0 };
        for _ in 0..10 {
            assert_eq!(w.react(hit, false, false, &mut rng).action, None);
        }
        // The eleventh level-0 hit flinches.
        assert_eq!(w.react(hit, false, false, &mut rng).action, Some(0xC5));
    }

    #[test]
    fn weight_staggers() {
        let mut w = DamageWork::default();
        let mut rng = crate::player::combo::Lcg(0);
        let hit = HitIn { level: 8, dir: 0.0, damage: 10, f8c: 0, f90: 0 };
        w.react(hit, false, false, &mut rng);
        w.react(hit, false, false, &mut rng);
        assert_eq!(w.react(hit, false, false, &mut rng).action, Some(0xD0));
    }

    #[test]
    fn flag_levels_knock_flying() {
        let mut w = DamageWork::default();
        let mut rng = crate::player::combo::Lcg(0);
        // Levels 7..9 only come from the hit's flag words.
        assert_eq!(w.react_level(7, false, false, &mut rng).action, Some(0xD1));
        assert_eq!(w.react_level(8, false, false, &mut rng).action, Some(0xD4));
        assert_eq!(w.react_level(7, false, true, &mut rng).action, Some(0xD1));
        // In the air, `+0x90` bit 24 (the Gekko's attack 8) is `0xD3`; on
        // the ground it does nothing by itself.
        let hit = HitIn { level: 7, dir: 0.0, damage: 10, f8c: 0, f90: 0x100_0000 };
        let mut w = DamageWork::default();
        assert_eq!(w.react(hit, false, true, &mut rng).action, Some(0xD3));
        let mut w = DamageWork::default();
        assert_eq!(w.react(hit, false, false, &mut rng).action, Some(0xC6));
    }

    #[test]
    fn launch_flag() {
        let mut rng = crate::player::combo::Lcg(0);
        let mut w = DamageWork::default();
        let hit = |f90| HitIn { level: 0, dir: 0.0, damage: 10, f8c: 0, f90 };
        assert_eq!(w.react(hit(0x20_0000), false, false, &mut rng).action, Some(0xD1));
        assert!(w.launched);
        assert_eq!(w.react(hit(0x80_0000), false, false, &mut rng).action, Some(0xD1));
        assert!(!w.launched);
        // Both bits: bit 21 is tested last.
        w.react(hit(0xA0_0000), false, false, &mut rng);
        assert!(w.launched);
    }

    #[test]
    fn sides() {
        assert_eq!(side_unit(0x414, PI, false), 0x414);
        assert_eq!(side_unit(0x414, 0.0, false), 0x415);
        assert_eq!(side_unit(0x414, 1.0, false), 0x416);
        assert_eq!(side_unit(0x414, -1.0, true), 0x41B);
        assert_eq!(side_unit(0x41E, 1.0, false), 0x421);
    }
}
