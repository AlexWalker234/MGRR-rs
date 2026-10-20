//! The free-run strong attack: `Pl0000` action `0x7A` (unit `0x4B`, execute
//! `0x00B9D430`, input `0x00C0B9F0`) and its follow-up `0x79` (unit `0x2A9`,
//! execute `0x00B9D240`, input `0x00C0B820`).
//!
//! The free-run input (`0x00C07A90`) enters `0x7A` on a strong press while the
//! run button is held with the stick pushed (`+0x40CC`; not in game mode 5
//! with `+0x1400`, `0x00B80980`: not modelled), after the jump press and
//! before the light slash; it clears the strong buffer. A strong press with
//! the run button not held goes through the ordinary chooser (`0x51`).

use super::*;

/// `FlagsTrack` Flag0 bits the two input handlers read (`0x00A8C760`): move
/// cancel (flag 0, `flag0::MOVE_CANCEL`), combo window (1), parry window
/// (11), the free-run re-entry window (17), the blade gate (23), the jump
/// window (28), parry off (31).
mod bit {
    pub const COMBO: u32 = 1 << 1;
    pub const PARRY_WINDOW: u32 = 1 << 11;
    pub const RUN_WINDOW: u32 = 1 << 17;
    pub const BLADE_GATE: u32 = 1 << 23;
    pub const JUMP_WINDOW: u32 = 1 << 28;
    pub const NO_PARRY: u32 = 1 << 31;
}

/// The units: `0x7A` plays `0x4B`, `0x79` plays `0x2A9`.
pub const UNIT_FIRST: u32 = 0x4B;
pub const UNIT_SECOND: u32 = 0x2A9;

impl Controller {
    /// Original: 0x00C07A90 (the strong press of the free-run input)
    ///
    /// `0x00C07A90`'s test: a strong press (`+0xCFC & +0xE24`, or the
    /// counter `+0x256C`) with `+0x40CC` (run held, stick past 300), from the
    /// exe pad work (`player::raiden_pad`). `0x00B80980` is not ported.
    pub(super) fn free_strong_wanted(&self, _pad: &PadState) -> bool {
        let p = &self.work.pad;
        (p.block.pressed & p.masks.strong != 0 || p.counters.strong_press != 0) && p.run_held
    }

    /// Original: 0x00B9D430 / 0x00B9D240 (phase 0)
    ///
    /// The execute's phase 0 (`0x00B9D430` / `0x00B9D240`): the unit with a
    /// 4-frame blend (0.0667 s, speed 1), the attack target, a snap toward it
    /// (`0x00B7B270(1, 0.01 deg, pi)`), the attack reset `0x00B94FC0`. `0x7A`
    /// sheathes the blade (`+0xB74` = 1), `0x79` draws it.
    pub(super) fn begin_free_strong(&mut self, second: bool) {
        self.act = Act::FreeStrong { second };
        if !second {
            self.work.pad.counters.strong_press = 0;
            self.work.pad.counters.strong_press = 0;
        }
        self.drawn = second;
        if let Some(t) = self.target_yaw(f32::MAX) {
            self.yaw = turn_toward(self.yaw, t, 1.0, std::f32::consts::PI, 0.000_174_532_92);
        }
        let unit = if second { UNIT_SECOND } else { UNIT_FIRST };
        if let Some(u) = self.lib.map.get(unit).cloned() {
            self.play_motion_m(&u.motion, u.looping, 4.0, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror);
        } else {
            warn!("free-run strong unit {unit:#x} missing");
        }
    }

    /// Original: 0x00B9D430, 0x00B9D240 (state 1), 0x00C0B9F0, 0x00C0B820
    ///
    /// One tick of the two actions: the execute's turn, then the input
    /// handler's cancels.
    pub(super) fn free_strong_tick(&mut self, second: bool, pad: &PadState, cam_yaw: f32, stick_yaw: Option<f32>) {
        let (f0, _) = self.player.flags();
        let flag = |b: u32| f0 & b != 0;
        // Execute, state 1: in the Flag0 bit-5 window toward the target when
        // one lies in front of the stick (`0x00B86410`: within 60 deg of it,
        // or the stick at rest; `0x00B7B270(0.3, 0.01 deg, 16 deg)`), else
        // toward the stick past 300 (`vtable +0x308(0.3, 0.1 deg, 16 deg)`).
        if f0 & FLAG_HOMING != 0 {
            let target = self.combat.target.filter(|t| {
                let d = *t - self.body.pos;
                let a = wrap_angle(d.x.atan2(d.z) - self.last_stick_yaw.unwrap_or(self.yaw));
                !(a.abs() > 1.047_197_6 && pad.stick_len2() > 90000.0)
            });
            if let Some(t) = target {
                let d = t - self.body.pos;
                self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), 0.3, 0.279_252_68, 0.000_174_532_92);
            } else if pad.stick_len2() > 90000.0 {
                if let Some(t) = stick_yaw {
                    self.yaw = turn_toward(self.yaw, t, 0.3, 0.279_252_68, 0.001_745_329_2);
                }
            }
        }
        let blade_gate = flag(bit::BLADE_GATE) || flag(bit::COMBO) || self.slow.hit_frames > 0.0;
        let blade = self.blade_wanted && self.body.grounded && blade_gate;
        // Input `0x79`: Blade Mode first.
        if second && blade {
            self.enter(Act::Blade, pad, cam_yaw);
            return;
        }
        // `0x00B8CD60`: the parry (off while flag 31 is set).
        if self.work.pad.counters.light_press > 0 && !flag(bit::NO_PARRY) && self.parry_wanted(pad) {
            self.enter(Act::Guard, pad, cam_yaw);
            return;
        }
        if !second {
            // A press of either attack button after a landed blow in the
            // parry window (`+0x27D0` bit 0, flag 11): `0x79`.
            if self.attack_hit && flag(bit::PARRY_WINDOW) && pad.pressed(action::LIGHT_ATTACK | action::STRONG_ATTACK) {
                self.enter(Act::FreeStrong { second: true }, pad, cam_yaw);
                return;
            }
            // Blade Mode wanted (`0x00B89F30`): outside flag 11 it starts
            // (`0x00B7E090(0)`); inside it, with the gates (`0x00BC32B0`,
            // `0x00BDA140`, `0x00416D50(0)`), the Zangeki jump
            // (`zangeki_jump.rs`). Nothing else runs this tick.
            if blade {
                if !flag(bit::PARRY_WINDOW) {
                    self.enter(Act::Blade, pad, cam_yaw);
                } else if self.zangeki_jump_allowed() {
                    self.zangeki_jump_due = true;
                }
                return;
            }
        }
        // The chooser `0x00C070A0` needs the combo window (flag 1) first.
        if flag(bit::COMBO) {
            if let Some(a) = self.attack_choice(pad) {
                self.enter(a, pad, cam_yaw);
                return;
            }
        }
        // `0x00B94500`: the jump press in the jump window (flag 28); the run
        // button pressed with the stick pushed in the flag-17 window
        // re-enters the free run.
        if flag(bit::JUMP_WINDOW) && self.jump_buffer > 0 {
            self.enter(Act::Jump, pad, cam_yaw);
            return;
        }
        if flag(bit::RUN_WINDOW) && pad.pressed(action::NINJA_RUN) && pad.stick_len2() > 90000.0 {
            self.enter(Act::NinjaRun, pad, cam_yaw);
            return;
        }
        // Move-cancel window (flag 0): the chooser, the free run, walk / run.
        if flag(flag0::MOVE_CANCEL) {
            let next = self.attack_choice(pad).or_else(|| {
                if !self.moving(pad) {
                    return None;
                }
                if pad.held(action::NINJA_RUN) {
                    return Some(Act::NinjaRun);
                }
                Some(if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD { Act::Run } else { Act::Walk })
            });
            if let Some(n) = next {
                self.enter(n, pad, cam_yaw);
                return;
            }
        }
        // The execute's end: no motion layer playing -> `vtable +0x388(0)`.
        if self.player.finished() {
            self.enter(Act::Idle, pad, cam_yaw);
        }
    }
}
