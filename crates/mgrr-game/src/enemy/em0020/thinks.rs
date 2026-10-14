//! Sam (`Em0020`): pure decisions of the think/QTE state functions in
//! 0x00423B00..0x004254E0. Engine calls (motion play, state request, effects)
//! come back as values; the caller performs them.
#![allow(dead_code)]

use std::f32::consts::FRAC_PI_2;

/// What a guard-hold think asks the engine to do.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ThinkStep {
    /// `FUN_00420b80(id, 0, 0, 0, 0)` state request.
    pub request: Option<u32>,
    /// Spawn the hold effect and set `+0x13AC = 1`.
    pub spawn_hold_effect: bool,
    /// New values of `+0x10BC`, `+0x10C0`, `+0x10C4` when written.
    pub set_10bc: Option<i32>,
    pub set_10c0: Option<i32>,
    pub set_10c4: Option<i32>,
    /// Add to yaw `+0x94`.
    pub yaw_add: f32,
}

/// Fields read by the two guard-hold thinks.
#[derive(Clone, Copy, Debug, Default)]
pub struct GuardHold {
    pub stage: i32,
    pub v10bc: i32,
    pub v13ac: i32,
    pub flag_33: bool,
    pub flag_30: bool,
    /// Low byte of `DAT_01b7b914`.
    pub buttons: u8,
    /// `DAT_01b7b910 & 0x10000`.
    pub b910_10000: bool,
    pub anim_finished: bool,
    pub v10c0: i32,
}

fn guard_hold(g: &GuardHold, with_b910: bool, yaw: bool, done: u32, held_done: u32) -> ThinkStep {
    let mut s = ThinkStep::default();
    if g.stage <= 0 {
        return s;
    }
    if g.v10bc == 0 {
        if g.flag_33 && g.v13ac == 0 {
            s.spawn_hold_effect = true;
        }
        if g.flag_30 {
            s.set_10c4 = Some(1);
        }
        if g.buttons & 0xb0 != 0 {
            s.set_10bc = Some(1);
            s.set_10c0 = Some(0);
            return s;
        }
        if g.buttons & 0x40 != 0 {
            s.set_10bc = Some(1);
            s.set_10c0 = Some(if with_b910 && !g.b910_10000 { 0 } else { 1 });
            return s;
        }
        if !g.anim_finished {
            return s;
        }
        if yaw {
            s.yaw_add = FRAC_PI_2;
        }
        s.set_10c0 = Some(0);
        s.request = Some(done);
    } else {
        if !g.anim_finished {
            return s;
        }
        if g.v10c0 != 0 {
            s.request = Some(held_done);
            return s;
        }
        if yaw {
            s.yaw_add = FRAC_PI_2;
        }
        s.request = Some(done);
    }
    s
}

/// Original: 0x00423B00 (Sam guard-hold think, turning variant).
pub fn guard_hold_turn(g: &GuardHold) -> ThinkStep {
    guard_hold(g, true, true, 0x70005, 0x7000b)
}

/// Original: 0x00423C70 (Sam guard-hold think, non-turning variant).
pub fn guard_hold_plain(g: &GuardHold) -> ThinkStep {
    guard_hold(g, false, false, 0x70006, 0x70003)
}

/// Original: 0x00423220. Extra: `+0x1110` is written; the held branch rolls
/// `FUN_00dde2a0(0, 3)` (`roll`): non-zero gives 0x70002 with `+0x1110 = 1`,
/// zero gives 0x70004 with `+0x1110 = 0`.
pub fn guard_hold_423220(g: &GuardHold, roll: i16) -> (ThinkStep, Option<i32>) {
    let mut s = guard_hold(g, false, false, 0x70005, 0x70004);
    let mut v1110 = None;
    if g.stage > 0 {
        if g.v10bc == 0 {
            if s.request.is_some() {
                v1110 = Some(0);
            }
        } else if g.anim_finished && g.v10c0 != 0 {
            if roll != 0 {
                s.request = Some(0x70002);
                v1110 = Some(1);
            } else {
                v1110 = Some(0);
            }
        }
    }
    (s, v1110)
}

/// Original: 0x00423380. The held branch tests `+0x58` (z): inside
/// `-2.0..=2.0` gives 0x70004 with `+0x1110 = 0`, else 0x7000A with 1.
pub fn guard_hold_423380(g: &GuardHold, v58: f32) -> (ThinkStep, Option<i32>) {
    let mut s = guard_hold(g, false, false, 0x70006, 0x70004);
    let mut v1110 = None;
    if g.stage > 0 && g.v10bc != 0 && g.anim_finished && g.v10c0 != 0 {
        if (-2.0..=2.0).contains(&v58) {
            v1110 = Some(0);
        } else {
            s.request = Some(0x7000a);
            v1110 = Some(1);
        }
    }
    (s, v1110)
}

/// Original: 0x00423500 (guard-hold think, 0x70007 / 0x70004).
pub fn guard_hold_423500(g: &GuardHold) -> ThinkStep {
    guard_hold(g, false, false, 0x70007, 0x70004)
}

/// Original: 0x00423630. Waits on flag 0x31 instead of 0x33/0x30; while the
/// flag is set it also sets `+0x10C4`, `DAT_01DC1300` and `DAT_01DC12FC`.
/// `buttons & 0x70` gives 10BC=1/10C0=0; bit 7 gives 10BC=1/10C0=1.
pub fn guard_hold_423630(stage: i32, v10bc: i32, flag_31: bool, buttons: u8, finished: bool, v10c0: i32) -> ThinkStep {
    let mut s = ThinkStep::default();
    if stage <= 0 {
        return s;
    }
    if v10bc == 0 {
        if flag_31 {
            s.set_10c4 = Some(1);
            if buttons & 0x70 != 0 {
                s.set_10bc = Some(1);
                s.set_10c0 = Some(0);
                return s;
            }
            if buttons & 0x80 != 0 {
                s.set_10bc = Some(1);
                s.set_10c0 = Some(1);
                return s;
            }
        }
        if !finished {
            return s;
        }
        s.set_10c0 = Some(0);
        s.request = Some(0x70009);
    } else if finished {
        s.request = Some(if v10c0 != 0 { 0x70008 } else { 0x70009 });
    }
    s
}

/// Original: 0x004231F0. State 2 and animation finished request 0x7000C.
pub fn done_4231f0(state: i32, finished: bool) -> Option<u32> {
    (state == 2 && finished).then_some(0x7000c)
}

/// Original: 0x00423700 / 0x00423830 / 0x00423960. When the animation is done
/// request `target`, then release the hold effect if `+0x13AC` is set.
pub fn finish_release(finished: bool, v13ac: i32, target: u32) -> Option<(u32, bool)> {
    finished.then_some((target, v13ac != 0))
}
pub const T_423700: u32 = 0x80003;
pub const T_423830: u32 = 0x20000;
pub const T_423960: u32 = 0x20000;

/// Original: 0x00423750 / 0x00423880 / 0x004239B0 (hold set-up). State 0
/// spawns the hold effect when `+0x13AC == 0` and plays `motion` (0x89, 0x8B,
/// 0x8D); states 0 and 1 then call the time-scale helper.
pub fn hold_setup(state: i32, v13ac: i32, motion: i32) -> (bool, Option<i32>, bool) {
    match state {
        0 => (v13ac == 0, Some(motion), true),
        1 => (false, None, true),
        _ => (false, None, false),
    }
}

/// Original: 0x00423A90. Finished: virtual call `(100, 0)` then request 0x80003.
pub fn done_423a90(finished: bool) -> Option<u32> {
    finished.then_some(0x80003)
}

/// Original: 0x00423AD0. Finished: request 0x20000.
pub fn done_423ad0(finished: bool) -> Option<u32> {
    finished.then_some(0x20000)
}

/// Data of one simple two-state attack action.
#[derive(Clone, Copy, Debug)]
pub struct SimpleAction {
    pub motion: i32,
    pub next: u32,
    /// State 0 sets `+0x11C8` from the motion progress when `+0x13E0 != 0`.
    pub scale_11c8: bool,
    /// State 1 clears `+0x13E0`.
    pub clear_13e0: bool,
    /// Finish writes `+0x11C8 = 1.0`.
    pub reset_11c8: bool,
}

const fn sa(motion: i32, next: u32, scale: bool, clear: bool, reset: bool) -> SimpleAction {
    SimpleAction { motion, next, scale_11c8: scale, clear_13e0: clear, reset_11c8: reset }
}

pub const A_423DA0: SimpleAction = sa(0x93, 0x7000d, false, false, false);
pub const A_423E50: SimpleAction = sa(0x95, 0x7000f, true, true, true);
pub const A_423F80: SimpleAction = sa(0x96, 0x70010, false, false, false);
pub const A_424030: SimpleAction = sa(0x98, 0x70012, true, true, true);
pub const A_424140: SimpleAction = sa(0x99, 0x70013, false, false, false);
pub const A_4241F0: SimpleAction = sa(0x9b, 0x70015, true, true, true);
pub const A_4242F0: SimpleAction = sa(0x9c, 0x70016, false, false, false);
pub const A_4243A0: SimpleAction = sa(0x9e, 0x70018, false, false, false);
pub const A_424450: SimpleAction = sa(0x9f, 0x70019, false, false, false);
pub const A_424500: SimpleAction = sa(0xa0, 0x7001a, false, false, false);
pub const A_4245B0: SimpleAction = sa(0xa1, 0x80003, false, false, false);
pub const A_424660: SimpleAction = sa(0xa3, 0x7001c, false, true, true);
pub const A_424750: SimpleAction = sa(0xa5, 0x7001e, true, true, true);
pub const A_424850: SimpleAction = sa(0xa6, 0x70010, false, false, false);
pub const A_424900: SimpleAction = sa(0xa7, 0x70020, false, true, true);
pub const A_4249C0: SimpleAction = sa(0xa9, 0x70022, true, true, true);
pub const A_424AC0: SimpleAction = sa(0xaa, 0x70010, false, false, false);

/// Result of one simple-action step.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SimpleStep {
    /// Play this motion (0.2 blend) and add the motion length to `+0x13D0`.
    pub play_motion: Option<i32>,
    /// Set `+0x11C8 = progress / length`.
    pub scale_11c8: bool,
    pub clear_13e0: bool,
    pub set_11c8_one: bool,
    pub request: Option<u32>,
}

/// Original: 0x00423DA0 (and the 16 sibling simple actions above).
/// `state` is `FUN_00a8cac0`; `v13e0` is `+0x13E0`.
pub fn simple_action(a: &SimpleAction, state: i32, v13e0: i32, anim_finished: bool) -> SimpleStep {
    let mut s = SimpleStep::default();
    if state == 0 {
        s.play_motion = Some(a.motion);
        s.scale_11c8 = a.scale_11c8 && v13e0 != 0;
    } else if state == 1 {
        s.clear_13e0 = a.clear_13e0;
        if anim_finished {
            s.set_11c8_one = a.reset_11c8;
            s.request = Some(a.next);
        }
    }
    s
}

/// Result of one chained-motion step.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ChainStep {
    pub play_motion: Option<i32>,
    pub new_state: Option<i32>,
    pub request: Option<u32>,
    /// 0x00424B70 only: `FUN_00e03a70(0, v)` time-scale value.
    pub time_scale: Option<f32>,
    /// 0x00424F50 only: `+0x1204` write.
    pub set_1204: Option<i32>,
    pub set_13ec: bool,
}

/// Original: 0x00424B70 (Sam multi-hit chain, motions 0xFA..0x100).
/// `key10` is `FUN_00a95540(0, 10)`.
pub fn chain_424b70(state: i32, anim_finished: bool, key10: bool) -> ChainStep {
    let mut s = ChainStep::default();
    let mut st = state;
    // Even states play a motion and (except state 0) fall into the wait state.
    if st % 2 == 0 && (0..=0xc).contains(&st) {
        s.play_motion = Some(0xfa + st / 2);
        s.new_state = Some(st + 1);
        if st == 0 {
            return s;
        }
        if st == 10 {
            s.time_scale = Some(0.12);
        }
        st += 1;
    }
    if st == 0xb && key10 {
        s.time_scale = Some(1.0);
    }
    if st % 2 == 1 && st <= 0xd && anim_finished {
        if st == 0xd {
            s.request = Some(0x200001);
        } else {
            s.new_state = Some(st + 1);
        }
    }
    s
}

/// Original: 0x00424F50 (Sam finisher chain, motions 0x102..0x106).
/// `s959f0` is `FUN_00a959f0(0)`.
pub fn chain_424f50(state: i32, anim_finished: bool, s959f0: i32) -> ChainStep {
    let mut s = ChainStep::default();
    let mut st = state;
    if matches!(st, 0 | 2 | 4 | 6 | 8) {
        s.play_motion = Some(0x102 + st / 2);
        s.new_state = Some(st + 1);
        st += 1;
    }
    match st {
        3 | 7 => {
            if s959f0 > 0 {
                s.set_1204 = Some(0);
            }
            if anim_finished {
                s.set_1204 = Some(1);
                s.new_state = Some(st + 1);
            }
        }
        1 | 5 => {
            if anim_finished {
                s.new_state = Some(st + 1);
            }
        }
        9 => {
            if anim_finished {
                s.request = Some(0x10000);
                s.set_13ec = true;
            }
        }
        _ => {}
    }
    s
}

/// Fields written by 0x00425200.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reset425200 {
    pub v13e4: i32,
    pub v13e0: i32,
    pub v10bc: i32,
    pub v10c0: i32,
    pub request: u32,
    /// Release the hold effect (`+0x13AC` was set), then clear it.
    pub release_hold: bool,
}

/// Original: 0x00425200.
pub fn reset_425200(v13ac: i32) -> Reset425200 {
    Reset425200 { v13e4: 1, v13e0: 1, v10bc: 1, v10c0: 0, request: 0x20000, release_hold: v13ac != 0 }
}

/// Original: 0x004254E0. BGM cue played in state 0 for the counter `+0x14B8`.
pub fn sword_bgm(v14b8: i16) -> Option<&'static str> {
    match v14b8 {
        0 => Some("bgm_Samuel_Stage6_Sword_Lost"),
        1 => Some("bgm_Samuel_Stage6_Sword_Pickedup"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_actions() {
        let s = simple_action(&A_423E50, 0, 1, false);
        assert_eq!(s.play_motion, Some(0x95));
        assert!(s.scale_11c8);
        let s = simple_action(&A_423E50, 1, 1, true);
        assert!(s.clear_13e0 && s.set_11c8_one);
        assert_eq!(s.request, Some(0x7000f));
        let s = simple_action(&A_423DA0, 1, 1, true);
        assert!(!s.clear_13e0 && !s.set_11c8_one);
        assert_eq!(s.request, Some(0x7000d));
        assert_eq!(simple_action(&A_424AC0, 1, 0, false).request, None);
    }

    #[test]
    fn guard_hold_paths() {
        let mut g = GuardHold { stage: 1, ..Default::default() };
        g.buttons = 0x40;
        assert_eq!(guard_hold_turn(&g).set_10c0, Some(0));
        g.b910_10000 = true;
        assert_eq!(guard_hold_turn(&g).set_10c0, Some(1));
        assert_eq!(guard_hold_plain(&g).set_10c0, Some(1));
        g.buttons = 0;
        g.anim_finished = true;
        let s = guard_hold_turn(&g);
        assert_eq!((s.request, s.yaw_add), (Some(0x70005), FRAC_PI_2));
        g.v10bc = 1;
        g.v10c0 = 1;
        assert_eq!(guard_hold_plain(&g).request, Some(0x70003));
    }

    #[test]
    fn chains() {
        let s = chain_424b70(0, true, false);
        assert_eq!((s.play_motion, s.new_state, s.request), (Some(0xfa), Some(1), None));
        assert_eq!(chain_424b70(1, true, false).new_state, Some(2));
        assert_eq!(chain_424b70(2, true, false).new_state, Some(4));
        assert_eq!(chain_424b70(0xd, true, false).request, Some(0x200001));
        assert_eq!(chain_424b70(10, false, false).time_scale, Some(0.12));
        let s = chain_424f50(8, true, 0);
        assert_eq!(s.play_motion, Some(0x106));
        assert_eq!(chain_424f50(9, true, 0).request, Some(0x10000));
        assert_eq!(chain_424f50(3, true, 1).set_1204, Some(1));
    }

    #[test]
    fn earlier_guards() {
        let mut g = GuardHold { stage: 1, v10bc: 1, v10c0: 1, anim_finished: true, ..Default::default() };
        assert_eq!(guard_hold_423220(&g, 2), (ThinkStep { request: Some(0x70002), ..Default::default() }, Some(1)));
        assert_eq!(guard_hold_423220(&g, 0).1, Some(0));
        assert_eq!(guard_hold_423380(&g, 5.0).0.request, Some(0x7000a));
        assert_eq!(guard_hold_423380(&g, -2.0).0.request, Some(0x70004));
        assert_eq!(guard_hold_423500(&g).request, Some(0x70004));
        g.v10bc = 0;
        g.anim_finished = true;
        assert_eq!(guard_hold_423500(&g).request, Some(0x70007));
        assert_eq!(guard_hold_423630(1, 0, true, 0x80, false, 0).set_10c0, Some(1));
        assert_eq!(guard_hold_423630(1, 1, false, 0, true, 1).request, Some(0x70008));
        assert_eq!(done_4231f0(2, true), Some(0x7000c));
        assert_eq!(done_4231f0(1, true), None);
        assert_eq!(finish_release(true, 1, T_423700), Some((0x80003, true)));
        assert_eq!(hold_setup(0, 0, 0x89), (true, Some(0x89), true));
        assert_eq!(hold_setup(2, 0, 0x89), (false, None, false));
    }

    #[test]
    fn misc() {
        assert!(reset_425200(1).release_hold);
        assert_eq!(sword_bgm(1), Some("bgm_Samuel_Stage6_Sword_Pickedup"));
        assert_eq!(sword_bgm(2), None);
    }
}
