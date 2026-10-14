//! Per-action input handlers ("Raiden: action inputs", `docs/player.md`
//! "Action inputs") of the actions the port has: the directional attack
//! `0x61` (`0x00C09930`, with its execute's follow-up phases 2 / 3 from
//! `0x00B9A3D0`), the specials / dash light `0x69`..`0x6C` (`0x00C0A340`),
//! the dash strong `0x6E` (`0x00C0A9A0`) and the heavy hit reaction `0xC6`
//! (`0x00C0FBA0`).
//!
//! Each runs once a tick in place of the generic attack cancels
//! (`tick.rs`, `Act::Attack` / `Act::Damage`). The attack chooser
//! `0x00C070A0` is called with a flag block; in all of these its entries 4 /
//! 6 are set, so it takes a press only in the motion's `Flag0` bit-1 window
//! (or bit 24 with `+0x39E0`: not modelled), except in the move-cancel tail
//! (`0x00708E60`-style block, entries 4..7 clear: any time).
//!
//! Not ported (not modelled in the port): `vtable +0x320(1/60)` at the top of
//! every handler, `+0xB78` (set unless `Flag0` bit 0), `vtable +0x1D4(1)` in
//! the specials' `Flag1` bit-11 branch, the forced-event leave of `0x6E`
//! (`vtable +0x34C` → `+0x388(0)`), `DAT_01BEA090` bit 15 (no Blade Mode),
//! the chooser's other flag entries (0..3, 5, 8, 9; only 0 (clears the light
//! string counter `+0x2620`) and 1 (`+0x2628`) were read), and `+0x2620`
//! itself (the port's light string position is `combo_node`, not mapped to
//! it, so the follow-up's clear of it is not done).

use super::*;

/// `Flag0` bits the handlers read (`0x00A8C760(n)`).
mod bit {
    pub const COMBO: u32 = 1 << 1;
    pub const RUN_WINDOW: u32 = 1 << 17;
    pub const BLADE_GATE: u32 = 1 << 23;
    pub const SPECIAL: u32 = 1 << 25;
    pub const JUMP_WINDOW: u32 = 1 << 28;
    pub const NO_PARRY: u32 = 1 << 31;
}

/// `Flag1` bit 11 (flag `0x2B`): the specials' air branch (set in `3500`,
/// the `0x6B` unit `0x294`).
const AIR_BRANCH: u32 = 1 << 11;

/// `0x00C09930`: more than 15 frames of light hold (`+0xE84`) turn the
/// bit-25 special into the hold attack `0x53`.
pub const DIR_HOLD_FRAMES: f32 = 15.0;

/// `0x00B9A3D0` phase 2: the follow-up's blend `DAT_0163B71C` (1/15 s).
const FOLLOW_UP_BLEND: f32 = 4.0;

impl Controller {
    /// Whether `0x61`, `0x69`..`0x6C` or `0x6E` runs its own input here.
    pub(super) fn has_action_input(chain: Chain, unit: u32) -> bool {
        use super::super::combo::{DASH_LIGHT_UNIT, DASH_STRONG_UNIT};
        match chain {
            Chain::Directional | Chain::Special => true,
            Chain::Skill => matches!(unit, DASH_LIGHT_UNIT | DASH_STRONG_UNIT),
            _ => false,
        }
    }

    /// Original: 0x00B8CD60
    ///
    /// The parry test the handlers start with: the light buffer, flag 31
    /// clear, the target within the parry angle.
    fn parry_input(&self, pad: &PadState, f0: u32) -> bool {
        self.light_buffer > 0 && f0 & bit::NO_PARRY == 0 && self.parry_wanted(pad)
    }

    /// Original: 0x00B89F30
    ///
    /// Blade Mode wanted from the special inputs: `Flag0` bit 23 or 1, or the
    /// chance slow running (`+0x341C` > 0), and `0x00B89E20`.
    fn blade_gated(&self, f0: u32) -> bool {
        let gate = f0 & (bit::BLADE_GATE | bit::COMBO) != 0 || self.slow.hit_frames > 0.0;
        self.blade_wanted && self.body.grounded && gate
    }

    /// Original: 0x00C070A0
    ///
    /// The chooser as these handlers call it: in the bit-1 window (or with
    /// `any`: the move-cancel tail). A strong press starts the strong tree
    /// over (`+0x263C` = −1).
    fn chooser(&mut self, pad: &PadState, f0: u32, any: bool) -> Option<Act> {
        if !any && f0 & bit::COMBO == 0 {
            return None;
        }
        let a = self.attack_choice(pad)?;
        if matches!(a, Act::Attack { chain: Chain::Strong, .. }) {
            self.strong_state = -1;
            self.strong_x_link = false;
            self.strong_x_first = false;
        }
        Some(a)
    }

    /// Original: 0x00B94500, 0x00708E60 (the tail's chooser block)
    ///
    /// The tail every handler ends with: `0x00B94500(flag 28, flag 17,
    /// flag 28)` (the jump press in the bit-28 window, the run button pressed
    /// with the stick pushed in the bit-17 window re-enters the free run);
    /// in the move-cancel window (bit 0) the chooser, the free run, then
    /// walk / run past 300 (run past 900 unless the duel).
    fn action_input_tail(&mut self, pad: &PadState, f0: u32) -> Option<Act> {
        if f0 & bit::JUMP_WINDOW != 0 && self.jump_buffer > 0 {
            return Some(Act::Jump);
        }
        if f0 & bit::RUN_WINDOW != 0 && pad.pressed(action::NINJA_RUN) && pad.stick_len2() > 90000.0 {
            return Some(Act::NinjaRun);
        }
        if f0 & flag0::MOVE_CANCEL == 0 {
            return None;
        }
        if let Some(a) = self.chooser(pad, f0, true) {
            return Some(a);
        }
        if !self.moving(pad) {
            return None;
        }
        if pad.held(action::NINJA_RUN) {
            return Some(Act::NinjaRun);
        }
        Some(if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD { Act::Run } else { Act::Walk })
    }

    /// Original: 0x00C09930, 0x00C0A340, 0x00C0A9A0
    ///
    /// One tick of the input of `0x61`, `0x69`..`0x6C` or `0x6E` (after the
    /// execute's turn in `tick.rs`); the action ends at its motion's end
    /// (the executes' `vtable +0x388(0)`).
    pub(super) fn action_input_tick(&mut self, chain: Chain, unit: u32, pad: &PadState, cam_yaw: f32) {
        use super::super::combo::{DASH_STRONG_UNIT, HOLD_LIGHT_UNIT, SPECIAL_X};
        let (f0, f1) = self.player.flags();
        let x = self.light_buffer > 0;
        if self.parry_input(pad, f0) {
            self.enter(Act::Guard, pad, cam_yaw);
            return;
        }
        let mut next = None;
        if chain == Chain::Directional {
            // `0x00C09930`.
            if self.blade_gated(f0) {
                self.enter(Act::Blade, pad, cam_yaw);
                return;
            }
            // Phase 1 (the first unit), the combo window and a light press
            // (`+0xCFC & +0xE20`, or the buffer `+0x2568`): phase 2, the
            // follow-up.
            if !self.dir_follow && f0 & bit::COMBO != 0 && x {
                self.begin_directional_follow_up(pad, cam_yaw);
                return;
            }
            // The bit-25 window with a light press: the special `0x6C`; with
            // more than 15 frames of light hold the hold attack `0x53` (no
            // skill test here).
            if f0 & bit::SPECIAL != 0 && x {
                if self.light_held > DIR_HOLD_FRAMES {
                    self.light_held = 0.0;
                    next = Some(Act::Attack { chain: Chain::Skill, step: HOLD_LIGHT_UNIT as usize });
                } else {
                    next = Some(Act::Attack { chain: Chain::Special, step: SPECIAL_X as usize });
                }
            } else {
                next = self.chooser(pad, f0, false);
            }
        } else if unit != DASH_STRONG_UNIT && f1 & AIR_BRANCH != 0 {
            // `0x00C0A340` with flag `0x2B`: Blade Mode, and in the combo
            // window the aerial attacks `0x00B86B00(1, 0, 1, 1)` (its fourth
            // argument is not traced) instead of the chooser.
            if self.blade_gated(f0) {
                self.enter(Act::Blade, pad, cam_yaw);
                return;
            }
            if f0 & bit::COMBO != 0 {
                if let Some(a) = self.air_attack_choice(pad, true, false, true) {
                    self.start_air_attack(a, false, pad, cam_yaw);
                    return;
                }
            }
        } else {
            // `0x00C0A340` (phases 0 / 1; the hold follow-up's phases 6 / 7
            // take no input and are not in the port) and `0x00C0A9A0`
            // (phases below 4): Blade Mode, the chooser.
            if self.blade_gated(f0) {
                self.enter(Act::Blade, pad, cam_yaw);
                return;
            }
            next = self.chooser(pad, f0, false);
        }
        if let Some(n) = next.or_else(|| self.action_input_tail(pad, f0)) {
            self.enter(n, pad, cam_yaw);
        } else if self.player.finished() {
            self.enter(Act::Idle, pad, cam_yaw);
        }
    }

    /// Original: 0x00B9A3D0 (phase 2)
    ///
    /// The directional attack's follow-up: the pair's second unit (blend
    /// 1/15 s), the light buffer taken (`+0x2568` = 0), a snap toward the
    /// target kept at the side's offset (`0x00B7B270(1, 0.01°, π, offset)`),
    /// the attack reset; then phase 3 (`tick.rs`: homing with offset 0).
    fn begin_directional_follow_up(&mut self, pad: &PadState, cam_yaw: f32) {
        use super::super::combo::{DIRECTIONAL, DIRECTIONAL_OFFSET};
        let unit = DIRECTIONAL[self.dir_side][self.dir_pair][1];
        // (`begin_attack` takes both buffers; the input clears only the
        // light one.)
        let strong = self.strong_buffer;
        self.begin_attack(Chain::Directional, unit, FOLLOW_UP_BLEND, pad, cam_yaw);
        self.strong_buffer = strong;
        if let Some(t) = self.target_yaw(f32::MAX) {
            let goal = wrap_angle(t + DIRECTIONAL_OFFSET[self.dir_side]);
            self.yaw = turn_toward(self.yaw, goal, 1.0, std::f32::consts::PI, 0.000_174_532_92);
        }
        self.dir_follow = true;
    }

    /// Original: 0x00C0FBA0
    ///
    /// The heavy reaction `0xC6`'s input, after its phase 0: the chooser in
    /// the combo window, else in the move-cancel window the jump input
    /// `0x00B94500(1, 1, 1)` (free run, jump), else the parry. No walk /
    /// run and no Blade Mode: the reaction ends at its motion's end.
    pub(super) fn heavy_reaction_input(&mut self, pad: &PadState, cam_yaw: f32) -> bool {
        let (f0, _) = self.player.flags();
        if let Some(a) = self.chooser(pad, f0, false) {
            self.enter(a, pad, cam_yaw);
            return true;
        }
        if f0 & flag0::MOVE_CANCEL != 0 {
            if self.moving(pad) && pad.held(action::NINJA_RUN) {
                self.enter(Act::NinjaRun, pad, cam_yaw);
                return true;
            }
            if self.jump_buffer > 0 {
                self.enter(Act::Jump, pad, cam_yaw);
                return true;
            }
        }
        if self.parry_input(pad, f0) {
            self.enter(Act::Guard, pad, cam_yaw);
            return true;
        }
        false
    }
}
