#![allow(dead_code)] // pure decisions, wired in when the engine state exists
//! Raiden input handlers for the codec-walk turns and the held stances
//! (0x00B8C800..0x00B8EEA0), as pure decisions.
//!
//! Every handler starts with the dispatcher prelude and then asks the
//! forced-event virtual (`vtable +0x34C`); the engine state those read is
//! passed in through [`StanceIn`]. The angle wrap `0x00DDBA30` is taken to be
//! the PI wrap of `controller::wrap_angle`.

use super::wrap_angle;

/// What a stance input handler asks for after its prelude.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StanceStep {
    /// Nothing this frame.
    None,
    /// Forced event pending: `vtable +0x388(0)`.
    Forced,
    /// The parry input (`0x00B8CD60`) took the frame.
    Parry,
    /// Blade gate (`0x00B89F30`) then `0x00B7E090(0)`.
    BladeMode,
    /// `0x00A8CAF0(action, sub, 0, 0)`.
    Action(u32, u32),
    /// Phase (`+0x61C`) written directly.
    Phase(i32),
}

/// Engine state the stance handlers read.
#[derive(Clone, Copy, Debug, Default)]
pub struct StanceIn {
    pub forced: bool,
    pub parry: bool,
    pub blade: bool,
    pub phase: i32,
    /// Hold mask (index 0x38F) still held in the pad mask (0x33E).
    pub hold: bool,
    /// Push mask (index 0x390) pressed.
    pub push: bool,
    /// Index 0x392 mask pressed.
    pub btn_392: bool,
    pub dist_sq: f32,
    /// `DAT_01BEA090`.
    pub flags_090: u32,
    /// `0x00416D50(8)` / `0x00416D50(7)`.
    pub busy8: bool,
    pub busy7: bool,
    /// Costume is 9.
    pub costume9: bool,
    /// `0x00A959F0(0)` (frames in the phase).
    pub phase_frames: i32,
    /// Index 0x9E5 non-zero.
    pub flag_9e5: bool,
    /// Index 0x248 (stance timer).
    pub timer_248: f32,
    /// `0x00A8C760(0xB)`.
    pub btn_b: bool,
    pub action: u32,
    pub yaw: f32,
    pub target_angle: f32,
}

/// Squared angle limit of the aim strafe switch (`0x016492A4`).
pub const AIM_SIDE_LIMIT_SQ: f32 = 0.7615436;
const HALF_PI: f32 = 1.5707964;

/// Original: 0x00B8C800 (inputs 0x25 / 0x26, codec walk turns). Returns the
/// events asked for, in order. `lane` is index 0x344, `flags_094` is
/// `DAT_01BEA094`.
pub fn codec_turn(forced: bool, action: u32, lane: f32, flags_094: u32, dist_sq: f32) -> Vec<u32> {
    if !forced {
        return vec![0x22];
    }
    let mut ev = Vec::new();
    let check_far = |ev: &mut Vec<u32>| {
        if flags_094 & 0x4000_0000 == 0 && dist_sq > 90000.0 {
            ev.push(0x24);
        }
    };
    if action == 0x25 {
        if lane <= 190.0 {
            ev.push(0x23);
        }
        if lane >= -200.0 {
            check_far(&mut ev);
        } else {
            ev.push(0x26);
        }
    } else {
        if lane >= -190.0 {
            ev.push(0x23);
        }
        if lane < 200.0 {
            check_far(&mut ev);
        } else {
            ev.push(0x26);
        }
    }
    ev
}

fn lead(i: &StanceIn) -> Option<StanceStep> {
    if i.forced {
        Some(StanceStep::Forced)
    } else {
        None
    }
}

/// Original: 0x00B8DF80 (input 0x7F: common part, then the parry input).
/// Original: 0x00B8E230 (input 0x85: same).
pub fn parry_only(i: &StanceIn) -> StanceStep {
    lead(i).unwrap_or(if i.parry { StanceStep::Parry } else { StanceStep::None })
}

/// Original: 0x00B8E2B0 (input 0x88: parry, Blade Mode).
pub fn parry_blade(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.parry {
        StanceStep::Parry
    } else if i.blade {
        StanceStep::BladeMode
    } else {
        StanceStep::None
    }
}

/// Original: 0x00B8E000 (input 0x83, held stance A standing).
pub fn stance_a_stand(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.phase == 0 {
        return StanceStep::None;
    }
    if i.parry {
        return StanceStep::Parry;
    }
    if i.blade {
        return StanceStep::BladeMode;
    }
    if !i.hold || i.busy8 {
        StanceStep::Action(0x87, 0)
    } else if i.dist_sq > 90000.0 {
        StanceStep::Action(0x84, 0)
    } else if i.phase == 1 && i.push {
        StanceStep::Action(0x85, 0)
    } else {
        StanceStep::None
    }
}

/// Original: 0x00B8E120 (input 0x84, held stance A moving).
pub fn stance_a_move(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.parry {
        return StanceStep::Parry;
    }
    if i.blade {
        return StanceStep::BladeMode;
    }
    if !i.hold || i.flags_090 & 0x80_0000 != 0 {
        StanceStep::Action(0x87, 0)
    } else if i.dist_sq < 62500.0 {
        StanceStep::Action(0x83, 0)
    } else if i.phase == 1 && i.push {
        StanceStep::Action(0x85, 0)
    } else {
        StanceStep::None
    }
}

/// Shared head of the stance B inputs (0x8A..0x8D): costume 9 with the 0x392
/// button -> 0x8F; hold released or `DAT_01BEA090` 0x1000000 / 0x800000 ->
/// 0x8E.
fn stance_b_head(i: &StanceIn) -> Option<StanceStep> {
    if i.costume9 && i.btn_392 {
        return Some(StanceStep::Action(0x8F, 0));
    }
    if !i.hold || i.flags_090 & 0x100_0000 != 0 || i.flags_090 & 0x80_0000 != 0 {
        return Some(StanceStep::Action(0x8E, 0));
    }
    None
}

/// Original: 0x00B8E590 (input 0x8A, held stance B).
/// Original: 0x00B8E6D0 (input 0x8B, held stance B).
pub fn stance_b_enter(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.phase == 0 {
        return StanceStep::None;
    }
    if let Some(s) = stance_b_head(i) {
        return s;
    }
    if i.dist_sq > 90000.0 {
        if !i.busy7 && i.dist_sq > 810000.0 {
            StanceStep::Action(0x8D, 0)
        } else {
            StanceStep::Action(0x8C, 0)
        }
    } else {
        StanceStep::None
    }
}

/// Original: 0x00B8E810 (input 0x8C, stance B walk).
pub fn stance_b_walk(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.phase == 0 {
        return StanceStep::None;
    }
    if let Some(s) = stance_b_head(i) {
        return s;
    }
    if i.phase > 3 {
        return StanceStep::None;
    }
    if i.dist_sq <= 62500.0 {
        return StanceStep::Phase(4);
    }
    if i.busy7 || i.dist_sq <= 810000.0 {
        return StanceStep::None;
    }
    if i.phase == 1 && i.phase_frames <= 10 {
        StanceStep::Action(0x8D, 0)
    } else {
        StanceStep::Action(0x8D, 2)
    }
}

/// Original: 0x00B8E9B0 (input 0x8D, stance B run).
pub fn stance_b_run(i: &StanceIn) -> StanceStep {
    if let Some(s) = lead(i) {
        return s;
    }
    if i.phase == 0 {
        return StanceStep::None;
    }
    if let Some(s) = stance_b_head(i) {
        return s;
    }
    if i.phase > 3 {
        return StanceStep::None;
    }
    if i.dist_sq <= 62500.0 {
        StanceStep::Phase(4)
    } else if i.dist_sq <= 722500.0 {
        StanceStep::Action(0x8C, 2)
    } else {
        StanceStep::None
    }
}

fn aim_released(i: &StanceIn) -> bool {
    !i.hold || i.flag_9e5 || i.flags_090 & 0x100_0000 != 0 || i.busy8
}

/// Squared wrapped angle of the target against the yaw -/+ 90 degrees.
fn side_errors_sq(i: &StanceIn) -> (f32, f32) {
    let l = wrap_angle(i.yaw - HALF_PI);
    let r = wrap_angle(i.yaw + HALF_PI);
    let dl = wrap_angle(i.target_angle - l);
    let dr = wrap_angle(i.target_angle - r);
    (dl * dl, dr * dr)
}

/// Original: 0x00B8EAE0 (input 0x91, aim). Returns the events in order.
pub fn aim_input(i: &StanceIn) -> Vec<StanceStep> {
    if i.forced {
        return vec![StanceStep::Forced];
    }
    if i.phase == 0 {
        return vec![];
    }
    if aim_released(i) {
        return vec![StanceStep::Action(0x8E, 0)];
    }
    let mut ev = Vec::new();
    if !i.btn_392 {
        ev.push(StanceStep::Action(0x90, 0));
    }
    let (l, r) = side_errors_sq(i);
    if l <= AIM_SIDE_LIMIT_SQ {
        ev.push(StanceStep::Action(0x92, 0));
    }
    if r <= AIM_SIDE_LIMIT_SQ {
        ev.push(StanceStep::Action(0x93, 0));
    }
    ev
}

/// Original: 0x00B8EC80 (inputs 0x92 / 0x93, aim strafe).
pub fn aim_strafe(i: &StanceIn) -> Vec<StanceStep> {
    if i.forced {
        return vec![StanceStep::Forced];
    }
    if i.phase == 0 {
        return vec![];
    }
    if aim_released(i) {
        return vec![StanceStep::Action(0x8E, 0)];
    }
    if !(i.timer_248 >= 60.0 && i.btn_b) {
        return vec![];
    }
    let mut ev = Vec::new();
    if !i.btn_392 {
        ev.push(StanceStep::Action(0x90, 0));
    }
    if i.dist_sq <= 90000.0 {
        ev.push(StanceStep::Action(0x91, 0));
        return ev;
    }
    let (l, r) = side_errors_sq(i);
    if i.action == 0x93 && l <= AIM_SIDE_LIMIT_SQ {
        ev.push(StanceStep::Action(0x92, 0));
    }
    if i.action == 0x92 && r <= AIM_SIDE_LIMIT_SQ {
        ev.push(StanceStep::Action(0x93, 0));
    }
    ev
}

/// Result of the landing input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandStep {
    pub step: StanceStep,
    /// Index 0x225 (`+0x894`) set to this.
    pub set_speed: Option<f32>,
}

/// Original: 0x00B8EEA0 (input 0x9A). `step_done` is the `vtable +0x320`
/// result, `btn1_taken` is button 1 held with `0x00B86B00(1,1,1,1)` true,
/// `flag_9f0` is index 0x9F0.
pub fn landing_input(step_done: bool, parry: bool, blade: bool, btn1_taken: bool, flag_9f0: bool) -> LandStep {
    let none = |s| LandStep { step: s, set_speed: None };
    if step_done {
        return none(StanceStep::Action(0xC, 0));
    }
    if parry {
        return none(StanceStep::Parry);
    }
    if blade {
        return none(StanceStep::BladeMode);
    }
    if btn1_taken {
        return none(StanceStep::None);
    }
    LandStep { step: StanceStep::None, set_speed: if flag_9f0 { Some(0.3) } else { None } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> StanceIn {
        StanceIn { forced: false, phase: 1, hold: true, dist_sq: 100000.0, ..Default::default() }
    }

    #[test]
    fn codec_turns() {
        assert_eq!(codec_turn(false, 0x25, 0.0, 0, 0.0), vec![0x22]);
        assert_eq!(codec_turn(true, 0x25, 100.0, 0, 0.0), vec![0x23]);
        assert_eq!(codec_turn(true, 0x25, 250.0, 0, 100000.0), vec![0x24]);
        assert_eq!(codec_turn(true, 0x25, -250.0, 0, 0.0), vec![0x23, 0x26]);
        assert_eq!(codec_turn(true, 0x26, 200.0, 0, 0.0), vec![0x23, 0x26]);
        assert_eq!(codec_turn(true, 0x26, -190.0, 0x4000_0000, 1e9), vec![0x23]);
    }

    #[test]
    fn stance_a() {
        let mut i = base();
        assert_eq!(stance_a_stand(&i), StanceStep::Action(0x84, 0));
        i.hold = false;
        assert_eq!(stance_a_stand(&i), StanceStep::Action(0x87, 0));
        i.hold = true;
        i.dist_sq = 100.0;
        i.push = true;
        assert_eq!(stance_a_stand(&i), StanceStep::Action(0x85, 0));
        assert_eq!(stance_a_move(&i), StanceStep::Action(0x83, 0));
        i.forced = true;
        assert_eq!(parry_only(&i), StanceStep::Forced);
    }

    #[test]
    fn stance_b() {
        let mut i = base();
        i.dist_sq = 1_000_000.0;
        assert_eq!(stance_b_enter(&i), StanceStep::Action(0x8D, 0));
        i.busy7 = true;
        assert_eq!(stance_b_enter(&i), StanceStep::Action(0x8C, 0));
        i.busy7 = false;
        i.phase_frames = 5;
        assert_eq!(stance_b_walk(&i), StanceStep::Action(0x8D, 0));
        i.phase_frames = 11;
        assert_eq!(stance_b_walk(&i), StanceStep::Action(0x8D, 2));
        i.dist_sq = 62500.0;
        assert_eq!(stance_b_walk(&i), StanceStep::Phase(4));
        i.dist_sq = 800000.0;
        assert_eq!(stance_b_run(&i), StanceStep::None);
        i.dist_sq = 700000.0;
        assert_eq!(stance_b_run(&i), StanceStep::Action(0x8C, 2));
        i.costume9 = true;
        i.btn_392 = true;
        assert_eq!(stance_b_run(&i), StanceStep::Action(0x8F, 0));
    }

    #[test]
    fn aim() {
        let mut i = base();
        i.btn_392 = true;
        i.yaw = 0.0;
        i.target_angle = -HALF_PI;
        assert_eq!(aim_input(&i), vec![StanceStep::Action(0x92, 0)]);
        i.target_angle = HALF_PI;
        assert_eq!(aim_input(&i), vec![StanceStep::Action(0x93, 0)]);
        i.busy8 = true;
        assert_eq!(aim_input(&i), vec![StanceStep::Action(0x8E, 0)]);
        i.busy8 = false;
        i.timer_248 = 61.0;
        i.btn_b = true;
        i.action = 0x93;
        i.target_angle = -HALF_PI;
        assert_eq!(aim_strafe(&i), vec![StanceStep::Action(0x92, 0)]);
        i.dist_sq = 10.0;
        assert_eq!(aim_strafe(&i), vec![StanceStep::Action(0x91, 0)]);
    }

    #[test]
    fn landing() {
        assert_eq!(landing_input(true, true, true, true, true).step, StanceStep::Action(0xC, 0));
        assert_eq!(landing_input(false, false, false, false, true).set_speed, Some(0.3));
        assert_eq!(landing_input(false, false, false, true, true).set_speed, None);
    }
}
