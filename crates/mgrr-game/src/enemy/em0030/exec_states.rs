//! The Gekko's smaller action bodies (`0x00B60CC0..0x00B6CCE0`): the waits,
//! the steps, the parried / crawl bodies, the leg-stuck family `0x7xxxx`
//! and the legless drop `0xB0004`. `Gekko::execute` falls through to
//! [`Gekko::exec_states`] for the actions it does not handle itself.
//!
//! Engine calls these bodies make that the rewrite has no counterpart for
//! yet: `0x00A8D280()` (`0x50006` / `0x5000B`: `+0x760` = a ticket from
//! the interlocked counter `0x00A4AED0(5)`, not a time group; its reader
//! is not traced).

use super::{action, Gekko, DEG};
use crate::enemy::em0010::TickIn;

/// Action ids of the bodies in this module.
pub mod id {
    pub const ALERT_WAIT: u32 = 0x10001;
    pub const LOOK_WAIT: u32 = 0x10002;
    pub const WALK_TO: u32 = 0x10008;
    pub const LOST: u32 = 0x20001;
    pub const FADE_OUT: u32 = 0x80002;
    pub const TURN_QUEUED: u32 = 0x40001;
    pub const PARRIED_B: u32 = 0x30003;
    pub const PARRIED_LOOP: u32 = 0x30004;
    pub const STEP_A: u32 = 0x40004;
    pub const STEP_B: u32 = 0x40005;
    pub const STARTLE: u32 = 0x40006;
    pub const ATTACK_50006: u32 = 0x50006;
    pub const CRAWL: u32 = 0x5000B;
    pub const STUCK: u32 = 0x70000;
    pub const STUCK_HOLD: u32 = 0x70001;
    pub const STUCK_END: u32 = 0x70002;
    pub const STUCK_B: u32 = 0x70003;
    pub const STUCK_B_HOLD: u32 = 0x70004;
    pub const STUCK_C: u32 = 0x70006;
    pub const LEGLESS_DROP: u32 = 0xB0004;
}

/// The stuck holds' timer `+0xDE8` (frames).
pub const STUCK_FRAMES: f32 = 300.0;

/// Original: 0x00B6CA40: the stuck hold registers a Zandatsu target
/// (3 m / 1.5 m, kind 10, flags 1) every frame of its step 1.
pub fn stuck_target(action: u32, step: u32) -> bool {
    action == id::STUCK_HOLD && step == 1
}

/// Original: 0x00B624E0: the drop unit by the leg state `+0xDC0` and
/// whether it is mirrored (`+0xE50` = 0x40 for the even states 8 / 10 /
/// 0xC / 0xE). Other states play unit 0.
pub fn drop_unit(state: u32) -> (u32, bool) {
    match state {
        7 => (0xE0, false),
        8 => (0xE0, true),
        9 => (0xD1, false),
        10 => (0xD1, true),
        0xB => (0xF9, false),
        0xC => (0xF9, true),
        0xD => (0xEC, false),
        0xE => (0xEC, true),
        0xF => (0xF2, false),
        _ => (0, false),
    }
}

/// Original: 0x00B614C0: the `0x30003` unit by the leg state.
pub fn parried_b_unit(state: u32) -> u32 {
    match state & 0xFFFF {
        3 => 0xBC,
        4 => 0xBD,
        6 => 0xBF,
        _ => 0xBE,
    }
}

impl Gekko {
    /// One unit, then `SetWait` when it ends (the shape of most bodies here).
    fn unit_then_wait(&mut self, id: u32, blend: f32, mirrored: bool) {
        if self.step == 0 {
            self.play_mirrored(id, blend, mirrored);
            self.step = 1;
        } else if self.step == 1 && self.finished() {
            self.set_wait();
        }
    }

    /// One unit, then the request `next` with the stuck timer at 300.
    fn unit_then_stuck(&mut self, id: u32, next: u32) {
        self.db4 |= 8;
        if self.step == 0 {
            self.play(id, 1.0 / 6.0, 1.0);
            self.est_stops.push((9, 10.0));
            self.step = 1;
        } else if self.step == 1 && self.finished() {
            self.request(next, 0);
            self.stuck_timer = STUCK_FRAMES;
        }
    }

    /// The stuck holds: alternate units by `+0xE6C` bit `bit`, then `next`
    /// once the timer `+0xDE8` is below 0.
    fn stuck_hold(&mut self, a: u32, b: u32, bit: u32, next: u32, zandatsu: bool) {
        self.db4 |= 8;
        if self.step == 0 {
            let id = if self.alt & bit != 0 { b } else { a };
            self.alt ^= bit;
            self.play(id, 1.0 / 6.0, 1.0);
            self.step = 1;
            // Out of the rush-block grab the hold has no Zandatsu window.
            if zandatsu && self.prev_action == 0xA0000 {
                self.step = 2;
                return;
            }
        }
        if self.step == 1 {
            // `0x00B6CA40`: the pair `+0x81C` = 0 / `+0x820` = 7.
            if zandatsu {
                self.pair_81c = (0, 7);
            }
            if self.stuck_timer < 0.0 {
                self.request(next, 0);
            }
        }
    }

    /// Runs the body of the current action when it is one of this module's;
    /// false for an action nobody handles (the caller then waits).
    pub(super) fn exec_states(&mut self, input: &TickIn) -> bool {
        let dt = input.time;
        match self.action {
            // Original: 0x00B60CC0 (exec 0x10002): unit 0x28, 90 frames.
            id::LOOK_WAIT => {
                if self.step == 0 {
                    self.play(0x28, 1.0 / 6.0, 1.0);
                    self.timer = 90.0;
                    self.step = 1;
                    self.f18d4 = true;
                } else if self.step == 1 && self.finished() {
                    self.set_wait();
                }
                if self.timer > 0.0 {
                    self.timer -= dt;
                }
                self.turn(0.1, 0.1 * DEG, 5.0 * DEG);
            }
            // Original: 0x00B64C10 (exec 0x80002, fade out): dying; at
            // step 0 the hit body released, effects stopped (`0x00EAA6E0`),
            // the corps told (`0x00C4D1A0`), `+0x4E4` = 1, voice (3, 3, 1);
            // then the alpha −1/90 a frame (not by dt) on it and its legs,
            // removed below 0. The rewrite counts the alpha in frames on
            // `fade` (90 = opaque) and removes at 0 through the exploded
            // path; the step-0 engine calls are not modelled.
            id::FADE_OUT => {
                self.e68 |= 0x2000_0000;
                if self.step == 0 {
                    self.fade = 90.0;
                    self.exploded = true;
                    self.step = 1;
                }
                if self.step == 1 {
                    self.fade -= 1.0;
                }
            }
            // Original: 0x00B6AE90 (exec 0x20001, lost): unit 0x4D, 90
            // frames; at its end the walk goal is the home point `+0x18B0`
            // (no route here: the route point `0x00A8D790` is not ported),
            // then `0x10008`, stuck-ready cleared.
            id::LOST => {
                if self.step == 0 {
                    let (u, blend, t) = super::vt_slots::LOST_UNIT;
                    self.play(u, blend, 1.0);
                    self.timer = t;
                    self.step = 1;
                } else if self.step == 1 && self.finished() {
                    self.goal = self.home;
                    self.point_reached = false;
                    self.request(id::WALK_TO, 0);
                    self.e68 &= !0x800_0000;
                }
            }
            // Original: 0x00B60DE0 (exec 0x10008): units 8 → 9 until the
            // point is reached (`+0x18D0`).
            id::WALK_TO => {
                self.e68 |= 0x2000_0000;
                match self.step {
                    0 => {
                        self.play(8, 8.0 / 60.0, 1.0);
                        self.step = 1;
                        self.f18d4 = true;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(9, 0.2, 1.0);
                        self.step = 3;
                    }
                    3 if self.point_reached => self.set_wait(),
                    _ => {}
                }
                self.turn(0.1, 0.01 * DEG, 5.0 * DEG);
            }
            // Original: 0x00B62EB0 (exec 0x10001): units 8 → 9 (×10) → 10,
            // 600 frames; within 7 m the look-at yaw is nudged −90° / +90°
            // on loops 1 / 2 (`legs::alert_nudge`).
            id::ALERT_WAIT => {
                match self.step {
                    0 | 1 => {
                        if self.step == 0 {
                            self.play(8, 1.0 / 6.0, 1.0);
                            self.timer = 600.0;
                            self.step = 1;
                            self.f18d4 = true;
                            self.loops_done = 0;
                        }
                        if self.finished() {
                            self.step = 2;
                        }
                    }
                    2 | 3 => {
                        if self.step == 2 {
                            self.play(9, 0.2, 1.0);
                            self.step = 3;
                        }
                        if self.finished() {
                            self.loops_done += 1;
                            if self.loops_done > 9 {
                                self.step = 4;
                            }
                        }
                    }
                    4 | 5 => {
                        if self.step == 4 {
                            self.play(10, 1.0 / 6.0, 1.0);
                            self.step = 5;
                        }
                        if self.finished() {
                            self.set_wait();
                        }
                    }
                    _ => {}
                }
                if self.timer > 0.0 {
                    self.timer -= dt;
                }
                if self.face.is_some() && self.step <= 3 {
                    let off = super::legs::alert_nudge(input.target.dist2, self.timer, self.loops_done);
                    self.turn_off(0.1, 0.01 * DEG, 5.0 * DEG, off);
                }
            }
            // Original: 0x00B6AFB0 (exec 0x40001): units 0x31 → 0x32 (120
            // frames) → 0x33 → the queued action. Step 3 only counts the
            // timer; its think `0x00B737E0` queues the attack and moves it
            // to step 4 (`Gekko::think_turn_queued`).
            id::TURN_QUEUED => {
                match self.step {
                    0 => {
                        self.play(0x31, 1.0 / 6.0, 1.0);
                        self.step = 1;
                        self.f18d4 = true;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(0x32, 2.0 / 60.0, 1.0);
                        self.timer = 120.0;
                        self.step = 3;
                    }
                    3 => self.timer -= dt,
                    4 => {
                        self.play(0x33, 1.0 / 6.0, 1.0);
                        self.step = 5;
                    }
                    5 if self.finished() => match self.queued {
                        Some((a, p)) => {
                            self.request(a, p);
                        }
                        // inferred: the original requests `+0xDF8` even at
                        // -1; the rewrite waits instead.
                        None => self.set_wait(),
                    },
                    _ => {}
                }
                if self.face.is_some() {
                    self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
                }
            }
            // Original: 0x00B614C0 (exec 0x30003), mirrored by `+0xE50`.
            id::PARRIED_B => {
                let unit = parried_b_unit(self.param);
                if self.step == 0 {
                    // Own effect 9 stopped (`0x0043F5B0(9, 10)`).
                    self.est_stops.push((9, 10.0));
                }
                self.unit_then_wait(unit, 1.0 / 6.0, self.mirror);
            }
            // Original: 0x00B615A0 (exec 0x30004): 0x45 → 0x46 (×3) → 0x47.
            id::PARRIED_LOOP => {
                self.e68 |= 0x2000_0000;
                match self.step {
                    0 => {
                        self.play(0x45, 1.0 / 6.0, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(0x46, 1.0 / 6.0, 1.0);
                        self.loops_done = 0;
                        self.step = 3;
                    }
                    3 if self.finished() => {
                        self.loops_done += 1;
                        if self.loops_done > 2 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(0x47, 1.0 / 6.0, 1.0);
                        self.step = 5;
                    }
                    5 if self.finished() => self.set_wait(),
                    _ => {}
                }
            }
            // Original: 0x00B60F90 / 0x00B61090 (exec 0x40004 / 0x40005):
            // unit 0x13 / 0x15 (0x14 / 0x16 for leg state 4), 90 frames;
            // turning on motion flag 0 (0.2, 0.1°, 2° / 4°).
            id::STEP_A | id::STEP_B => {
                let a = self.action;
                let four = self.param & 0xFFFF == 4;
                let (unit, max) = if a == id::STEP_A { (if four { 0x14 } else { 0x13 }, 2.0) } else { (if four { 0x16 } else { 0x15 }, 4.0) };
                if self.step == 0 {
                    self.play(unit, 1.0 / 6.0, 1.0);
                    self.timer = 90.0;
                    self.step = 1;
                } else if self.step == 1 && self.finished() {
                    self.set_wait();
                }
                if self.face.is_some() && self.flag(0) {
                    self.turn(0.2, 0.1 * DEG, max * DEG);
                }
            }
            // Original: 0x00B61190 (exec 0x40006): unit 0x4A.
            id::STARTLE => {
                self.e68 |= 0x2000_0000;
                self.unit_then_wait(0x4A, 1.0 / 6.0, false);
            }
            // Original: 0x00B61880 (exec 0x50006): unit 0x73, 90 frames.
            id::ATTACK_50006 => {
                self.e68 |= 0x2000_0000;
                self.db4 |= 2;
                if self.step == 0 {
                    self.timer = 90.0;
                }
                self.unit_then_wait(0x73, 1.0 / 12.0, false);
            }
            // Original: 0x00B61A30 (exec 0x5000B): 0x81 → 0x82 (×5) → 0x83,
            // all mirrored by `+0xE50`.
            id::CRAWL => {
                self.db4 |= 2;
                let m = self.mirror;
                match self.step {
                    0 => {
                        self.play_mirrored(0x81, 1.0 / 12.0, m);
                        self.step = 1;
                        self.loops_done = 0;
                    }
                    1 => {
                        if self.finished() {
                            self.step = 2;
                        }
                        self.loops_done = 0;
                    }
                    2 => {
                        self.play_mirrored(0x82, 1.0 / 12.0, m);
                        self.step = 3;
                    }
                    3 if self.finished() => {
                        self.loops_done += 1;
                        if self.loops_done > 4 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play_mirrored(0x83, 1.0 / 12.0, m);
                        self.step = 5;
                    }
                    5 if self.finished() => self.set_wait(),
                    _ => {}
                }
            }
            // Original: 0x00B6C990 / 0x00B6CB80 / 0x00B6CCE0 (exec 0x70000 /
            // 0x70003 / 0x70006): one unit, then the hold with 300 frames.
            id::STUCK => self.unit_then_stuck(0xAC, id::STUCK_HOLD),
            id::STUCK_B => self.unit_then_stuck(0xB2, id::STUCK_B_HOLD),
            id::STUCK_C => {
                let unit = if self.param & 0xFFFF == 4 { 0xB9 } else { 0xB8 };
                self.unit_then_stuck(unit, id::STUCK_B_HOLD);
            }
            // Original: 0x00B6CA40 (exec 0x70001): 0xAE / 0xAF alternate.
            id::STUCK_HOLD => {
                self.e68 |= 0x8200_0000;
                self.stuck_hold(0xAE, 0xAF, 0x20, id::STUCK_END, true);
            }
            // Original: 0x00B6CC30 (exec 0x70004): 0xB4 / 0xB5 alternate.
            id::STUCK_B_HOLD => {
                self.e68 |= 0x8100_0000;
                self.stuck_hold(0xB4, 0xB5, 0x10, action::RECOVER, false);
            }
            // Original: 0x00B61C30 (exec 0x70002): unit 0xAD, then the
            // wait; `+0xE68` bit 0x2000000 cleared.
            id::STUCK_END => {
                self.db4 |= 8;
                if self.step == 0 {
                    self.play(0xAD, 1.0 / 6.0, 1.0);
                    self.step = 1;
                } else if self.step == 1 && self.finished() {
                    self.set_wait();
                    self.e68 &= !0x0200_0000;
                }
            }
            // Original: 0x00B624E0 (exec 0xB0004): hit-stop, then the death
            // unit by the leg state, held.
            id::LEGLESS_DROP => {
                self.e68 |= 0x2000_0000;
                match self.step {
                    0 => {
                        // `+0x824` = 1, `+0x828` = 0x78 (*inferred*: the
                        // blow stop counter, as `ZONE`).
                        self.hit_stop = 120.0;
                        self.step = 1;
                        self.drop_play();
                    }
                    1 => self.drop_play(),
                    _ => {}
                }
            }
            _ => return false,
        }
        true
    }

    fn drop_play(&mut self) {
        let (unit, m) = drop_unit(self.cut_state);
        self.mirror = m;
        self.play_mirrored(unit, 1.0 / 6.0, m);
        self.step = 2;
        self.loops_done = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        assert_eq!(drop_unit(8), (0xE0, true));
        assert_eq!(drop_unit(0xF), (0xF2, false));
        assert_eq!(drop_unit(3), (0, false));
        assert_eq!(parried_b_unit(0x8000_0004), 0xBD);
        assert_eq!(parried_b_unit(2), 0xBE);
        assert!(stuck_target(id::STUCK_HOLD, 1));
        assert!(!stuck_target(id::STUCK_HOLD, 2));
    }
}
