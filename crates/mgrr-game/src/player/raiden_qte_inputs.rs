//! Per-action input handlers of the Raiden QTE / finisher / hold actions
//! (`0x00C07980`..`0x00C096E0`, functions.md raiden pass).
//!
//! Like [`super::raiden_action_inputs`], each handler is a chain of engine queries whose
//! later steps depend on earlier ones, so the engine is a trait ([`QteInputEngine`]) called
//! in the order of the exe and the tests record that order.
//!
//! None of these actions has a live state in `controller/action_inputs.rs` yet, so the
//! handlers are tested pure ports.

use super::raiden_action_inputs::{GLOBAL_NO_BLADE, GLOBAL_NO_RUN_A, GLOBAL_NO_RUN_B, RUN_LEN2, TICK, WALK_LEN2};
use crate::boss::lookat::wrap;

/// Squared angle (rad²) between the target direction and the stick past which `0x00C08080`
/// treats the stick as "away" (`1.0966228` ≈ 60°²).
pub const AWAY_ANGLE2: f32 = 1.096_622_8;

/// The attack-chooser block `0x00C07980` builds (ten words, in stack order).
pub const CHOOSER_PUSH: [u32; 10] = [1, 1, 1, 1, 0, 0, 0, 0, 1, 1];
/// The first chooser block of `0x00C08430`.
pub const CHOOSER_HOLD_A: [u32; 10] = [1, 1, 1, 1, 1, 0, 1, 0, 1, 1];
/// The second chooser block of `0x00C08430` (after the jump input failed).
pub const CHOOSER_HOLD_B: [u32; 10] = [1, 1, 1, 1, 0, 0, 0, 0, 1, 1];

/// Engine calls, in the order the handlers make them.
pub trait QteInputEngine {
    /// `0x00A8C760(bit)`: a motion flag of Flag0 is up.
    fn motion_flag(&mut self, bit: u32) -> bool;
    /// `vtable +0x320(dt)`: step the motion; true when it ended.
    fn step(&mut self, dt: f32) -> bool;
    /// Store a word into the player at a byte offset.
    fn store(&mut self, offset: u32, value: u32);
    /// `0x00B8CD60`: the parry (starts it when it returns true).
    fn parry(&mut self) -> bool;
    /// `0x00B89E20`: Blade Mode allowed.
    fn blade_allowed(&mut self) -> bool;
    /// `0x00B89F30`: Blade Mode wanted from the air / special inputs.
    fn blade_air(&mut self) -> bool;
    /// `0x00B7E090(0)`: start Blade Mode.
    fn start_blade(&mut self);
    /// `0x00C070A0(block)`: the attack chooser. `None` is the caller's stack block, which
    /// these handlers pass without setting.
    fn chooser(&mut self, block: Option<[u32; 10]>) -> bool;
    /// `0x00B94500(a, b, c)`: the jump input.
    fn jump_input(&mut self, a: bool, b: bool, c: bool) -> bool;
    /// `vtable +0x3EC`: free run allowed.
    fn free_run_allowed(&mut self) -> bool;
    /// `0x00B8A510`: start the free run.
    fn start_free_run(&mut self);
    /// `0x00A8CAF0(id, 0, 0, 0)`: change action (2 walk, 3 run).
    fn change_action(&mut self, id: u32);
    /// `0x00B96B30`: end the QTE action.
    fn end_qte(&mut self);
    /// `0x00DA0F50(0, 0, 0)`: screen effect off.
    fn screen_effect_off(&mut self);
    /// `vtable +0x39C`: leave the hold.
    fn leave_hold(&mut self);
    /// `0x00416D50(n)`: game mode `n` active.
    fn mode(&mut self, n: u32) -> bool;
    /// `0x00B94FC0`: attack reset.
    fn attack_reset(&mut self);
    /// `0x00A959F0(0)`: motion frame.
    fn frame(&mut self) -> i32;
    /// `0x00C13920` then `vtable +0xAC(mask)`: skill owned.
    fn skill(&mut self, mask: u32) -> bool;
    /// `0x00A8CAC0`: sub-phase of the motion.
    fn sub_phase(&mut self) -> i32;
    /// `vtable +0x1D4(arg)`.
    fn pre_update(&mut self, arg: u32);
    /// `vtable +0x34C`: forced event pending.
    fn forced_event(&mut self) -> bool;
    /// `vtable +0x314`: start the forced event.
    fn forced_event_start(&mut self);
    /// Multiply `+0x890..+0x89C` and `+0x1020..+0x102C` by `k`.
    fn scale_velocities(&mut self, k: f32);
    /// `0x00B86B00(1, 1, 1, 1)`.
    fn phase7(&mut self);
    /// `0x00A8EC30(target + 0x40)`: yaw toward the locked target (`None` without one).
    fn target_yaw(&mut self) -> Option<f32>;
    /// `0x00B85AE0(1, 0)` is non-null and differs from the current target link.
    fn other_target_differs(&mut self) -> bool;
    /// Target `vtable +0x14C(2, +0x4F0)` (false without a target).
    fn target_accepts_msg2(&mut self) -> bool;
    /// Link the two (`0x00A7C7F0` / `0x00A7C960`) and send `vtable +0x150(2, ..)` both ways.
    fn exchange_msg2(&mut self);
}

/// Player fields and globals the handlers read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteParams {
    /// `DAT_01BEA090`.
    pub global_flags: u32,
    /// `+0x341C`.
    pub slow_time: f32,
    /// `+0xD28` stick length squared.
    pub stick_len2: f32,
    /// `+0xD30` stick yaw.
    pub stick_yaw: f32,
    /// `+0x94` own yaw.
    pub own_yaw: f32,
    /// `+0x61C` action phase.
    pub phase: u32,
    /// `+0x10D4`.
    pub w_10d4: f32,
    /// `+0xCF8` / `+0xCFC` button edges.
    pub cf8: u32,
    pub cfc: u32,
    /// `+0xE20` (light) / `+0xE24` (strong) button masks.
    pub e20: u32,
    pub e24: u32,
    /// `+0x2568` / `+0x256C` buffered light / strong.
    pub w_2568: u32,
    pub w_256c: u32,
    /// `+0xE70`.
    pub e70: i32,
    /// `+0x27D0` (bit 0 keeps the screen effect).
    pub w_27d0: u32,
    /// `+0x27E8`.
    pub w_27e8: u32,
}

impl QteParams {
    fn run_allowed(&self) -> bool {
        self.global_flags & GLOBAL_NO_RUN_A == 0 && self.global_flags & GLOBAL_NO_RUN_B == 0
    }
    fn keep_effect(&self) -> bool {
        self.w_27d0 & 1 != 0
    }
}

/// `+0xB78` = 1, then 0 while flag 0 is up.
fn start<E: QteInputEngine>(e: &mut E) {
    e.store(0xB78, 1);
    if e.motion_flag(0) {
        e.store(0xB78, 0);
    }
}

/// Blade Mode from the ground inputs (no global bit 15; flag 23, flag 1 or `+0x341C` > 0;
/// `0x00B89E20`). Does not start it.
fn blade_gate<E: QteInputEngine>(e: &mut E, p: &QteParams) -> bool {
    p.global_flags & GLOBAL_NO_BLADE == 0
        && (e.motion_flag(0x17) || e.motion_flag(1) || p.slow_time > 0.0)
        && e.blade_allowed()
}

/// Walk (2) or run (3, past 900² with both global bits clear).
fn walk_or_run<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    if p.run_allowed() && p.stick_len2 > RUN_LEN2 {
        e.change_action(3);
    } else {
        e.change_action(2);
    }
}

/// The jump input with flags 0x1C, 0x11, 0x1C queried in that order and passed reversed.
fn jump_flags<E: QteInputEngine>(e: &mut E) -> bool {
    let a = e.motion_flag(0x1C);
    let b = e.motion_flag(0x11);
    let c = e.motion_flag(0x1C);
    e.jump_input(c, b, a)
}

/// Original: 0x00C07980
///
/// The shared "cancel into attack / free run / walk" check: returns true when it started
/// something. `push` builds [`CHOOSER_PUSH`] for the chooser; `force` stands in for flag 0.
#[allow(dead_code)] // tested pure port; its callers are not ported yet
pub fn cancel_check<E: QteInputEngine>(e: &mut E, p: &QteParams, push: bool, force: bool) -> bool {
    if e.motion_flag(0) || force {
        if push && e.chooser(Some(CHOOSER_PUSH)) {
            return true;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            return true;
        }
    }
    if (!e.motion_flag(0) && !force) || p.stick_len2 <= WALK_LEN2 {
        return false;
    }
    walk_or_run(e, p);
    true
}

/// Original: 0x00C07EE0
///
/// QTE action input: `+0x654` = 6, then each cancel ends the QTE.
#[allow(dead_code)] // tested pure port; the QTE action has no live state yet
pub fn qte_cancel<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    start(e);
    e.step(TICK);
    e.store(0x654, 6);
    if e.chooser(None) {
        e.end_qte();
        return;
    }
    if e.motion_flag(0) && e.jump_input(true, true, true) {
        e.end_qte();
        return;
    }
    if e.motion_flag(0) {
        if e.chooser(None) {
            e.end_qte();
            return;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            e.end_qte();
            return;
        }
    }
    if !e.motion_flag(0) || p.stick_len2 <= WALK_LEN2 {
        return;
    }
    walk_or_run(e, p);
    e.end_qte();
}

/// Original: 0x00C08080
///
/// Finisher-ready input: strong (`0x5A` while `+0x10D4` > 0, else `0x51` then `0x71`),
/// light (`0x4E`, then message 2 to the target), the chooser when the stick points away
/// from the target and another target is in range, else the jump input.
#[allow(dead_code)] // tested pure port; the finisher-ready action has no live state yet
pub fn finisher_ready<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    e.store(0x2644, 0);
    e.step(TICK);
    if p.phase == 0 {
        return;
    }
    let strong = p.cfc & p.e24 != 0 || p.w_256c != 0;
    let light = p.cfc & p.e20 != 0 || p.w_2568 != 0;
    if p.w_10d4 > 0.0 && strong {
        e.store(0x256C, 0);
        e.change_action(0x5A);
        return;
    }
    let yaw = e.target_yaw().unwrap_or(p.own_yaw);
    if p.stick_len2 > WALK_LEN2 {
        let d = wrap(yaw - p.stick_yaw);
        if AWAY_ANGLE2 <= d * d && e.other_target_differs() {
            if !e.chooser(None) {
                e.jump_input(true, true, true);
            }
            return;
        }
    }
    if strong {
        e.store(0x256C, 0);
        e.store(0x2628, 0);
        e.store(0x2630, 0);
        e.store(0x263C, 0xFFFF_FFFF);
        e.change_action(0x51);
        e.store(0x345C, 0);
        e.change_action(0x71);
    } else if light {
        e.store(0x2620, 0);
        e.store(0x2568, 0);
        e.change_action(0x4E);
        e.store(0x2628, 0);
        if e.target_accepts_msg2() {
            e.exchange_msg2();
        }
    } else {
        e.jump_input(true, true, true);
    }
}

/// Original: 0x00C082C0
#[allow(dead_code)] // tested pure port; its action has no live state yet
pub fn parry_chooser<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    e.store(0x2644, 0);
    e.step(TICK);
    if p.phase == 0 || e.parry() || e.chooser(None) {
        return;
    }
    if e.motion_flag(0) && e.jump_input(true, true, true) {
        return;
    }
    if e.motion_flag(0) {
        if e.chooser(None) {
            return;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            return;
        }
    }
    if e.motion_flag(0) && p.stick_len2 > WALK_LEN2 {
        walk_or_run(e, p);
    }
}

/// Original: 0x00C08430
///
/// Hold input: the `0x800` skill cancel (action 99) early in phase 1, Blade Mode, then the
/// chooser / jump / walk-run with the screen effect turned off unless `+0x27D0` bit 0.
#[allow(dead_code)] // tested pure port; its action has no live state yet
pub fn hold<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    e.store(0x2644, 0);
    start(e);
    e.store(0x2574, 0);
    e.step(TICK);
    if p.phase == 0 {
        return;
    }
    e.parry();
    if p.phase == 1 && (e.frame() as f32) < 8.0 && p.e70 > 0 && e.skill(0x800) {
        e.store(0xE70, 0);
        e.change_action(99);
        e.store(0x2644, 0);
        return;
    }
    if blade_gate(e, p) {
        if !p.keep_effect() {
            e.screen_effect_off();
        }
        e.start_blade();
        return;
    }
    if e.chooser(Some(CHOOSER_HOLD_A)) {
        if !p.keep_effect() {
            e.screen_effect_off();
        }
        return;
    }
    if !e.motion_flag(0) || p.stick_len2 <= WALK_LEN2 {
        if jump_flags(e) {
            return;
        }
        if e.motion_flag(0) {
            if e.chooser(Some(CHOOSER_HOLD_B)) {
                return;
            }
            if e.free_run_allowed() {
                e.start_free_run();
                return;
            }
        }
        if !e.motion_flag(0) || p.stick_len2 <= WALK_LEN2 {
            return;
        }
        walk_or_run(e, p);
    } else {
        // The stick is already past the walk limit: no global check on the run here.
        if !p.keep_effect() {
            e.screen_effect_off();
        }
        e.change_action(if p.stick_len2 > RUN_LEN2 { 3 } else { 2 });
    }
}

/// Original: 0x00C08750
#[allow(dead_code)] // tested pure port; its action has no live state yet
pub fn hold_release<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    if p.w_27e8 != 0 {
        e.attack_reset();
    }
    e.store(0x2644, 0);
    e.store(0x2574, 0);
    e.step(TICK);
    if p.phase == 0 {
        return;
    }
    if blade_gate(e, p) {
        e.start_blade();
        return;
    }
    if p.phase == 1 && e.parry() {
        return;
    }
    if e.motion_flag(0) && e.jump_input(true, true, true) {
        return;
    }
    if e.chooser(None) || !e.motion_flag(0) || p.stick_len2 <= WALK_LEN2 {
        return;
    }
    if !e.mode(7) && !e.mode(0x1B) && p.stick_len2 > RUN_LEN2 {
        e.change_action(3);
    } else {
        e.change_action(2);
    }
}

/// Original: 0x00C09270
///
/// Every start leaves the hold (`vtable +0x39C`) first or after.
#[allow(dead_code)] // tested pure port; its action has no live state yet
pub fn hold_air<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    e.step(TICK);
    if e.parry() {
        e.leave_hold();
        return;
    }
    if p.phase == 0 {
        return;
    }
    if e.blade_air() {
        e.leave_hold();
        e.start_blade();
        return;
    }
    if e.sub_phase() < 4 {
        let light = p.cf8 & p.e20 != 0;
        if !e.motion_flag(0x16) {
            if !light {
                if e.jump_input(true, true, true) {
                    e.leave_hold();
                    return;
                }
                e.motion_flag(0);
                if !e.chooser(None) {
                    if e.free_run_allowed() {
                        e.start_free_run();
                    } else {
                        e.motion_flag(0);
                        if p.stick_len2 <= WALK_LEN2 {
                            return;
                        }
                        walk_or_run(e, p);
                    }
                }
                e.leave_hold();
                return;
            }
        } else if !light {
            e.store(0x61C, 4);
            if e.motion_flag(0xB) {
                e.store(0x61C, 8);
            }
        }
    }
    if jump_flags(e) {
        e.leave_hold();
        return;
    }
    if e.motion_flag(0) {
        if e.chooser(None) {
            e.leave_hold();
            return;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            e.leave_hold();
            return;
        }
    }
    if e.motion_flag(0) && p.stick_len2 > WALK_LEN2 {
        walk_or_run(e, p);
        e.leave_hold();
    }
}

/// Original: 0x00C096E0
///
/// Phase 3 waits for the motion (→ 4), a forced event (action `0xB`) or `+0x27D0` bit 0
/// (→ 6); phase 5 allows the cancels; phase 7 runs `0x00B86B00(1, 1, 1, 1)`.
#[allow(dead_code)] // tested pure port; its action has no live state yet
pub fn landing<E: QteInputEngine>(e: &mut E, p: &QteParams) {
    start(e);
    e.pre_update(1);
    if e.parry() {
        return;
    }
    if p.phase == 3 {
        if e.forced_event() {
            e.forced_event_start();
            e.scale_velocities(0.0);
            e.store(0x90, 0);
            e.change_action(0xB);
            return;
        }
        if p.keep_effect() {
            e.store(0x61C, 6);
            return;
        }
        if e.step(TICK) {
            e.store(0x61C, 4);
            return;
        }
    } else {
        e.step(TICK);
    }
    if e.blade_air() {
        e.store(0x90, 0);
        e.start_blade();
        return;
    }
    if p.phase == 5 {
        if e.chooser(None) {
            return;
        }
        if e.motion_flag(0) && e.jump_input(true, true, true) {
            return;
        }
        if e.motion_flag(0) && p.stick_len2 > WALK_LEN2 {
            // No global check on the run here.
            e.change_action(if p.stick_len2 <= RUN_LEN2 { 2 } else { 3 });
            return;
        }
    }
    if p.phase == 7 {
        e.phase7();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        flags: Vec<u32>,
        step_done: bool,
        parry: bool,
        chooser: bool,
        blade_ok: bool,
        blade_air: bool,
        jump: bool,
        free_run: bool,
        modes: Vec<u32>,
        frame: i32,
        skill: bool,
        sub_phase: i32,
        forced: bool,
        target_yaw: Option<f32>,
        other: bool,
        accepts: bool,
    }
    impl QteInputEngine for Mock {
        fn motion_flag(&mut self, bit: u32) -> bool {
            self.flags.contains(&bit)
        }
        fn step(&mut self, dt: f32) -> bool {
            assert_eq!(dt, TICK);
            self.log.push("step".into());
            self.step_done
        }
        fn store(&mut self, o: u32, v: u32) {
            self.log.push(format!("store {o:x}={v:x}"));
        }
        fn parry(&mut self) -> bool {
            self.log.push("parry".into());
            self.parry
        }
        fn blade_allowed(&mut self) -> bool {
            self.blade_ok
        }
        fn blade_air(&mut self) -> bool {
            self.blade_air
        }
        fn start_blade(&mut self) {
            self.log.push("blade".into());
        }
        fn chooser(&mut self, b: Option<[u32; 10]>) -> bool {
            self.log.push(match b {
                None => "chooser".into(),
                Some(b) => format!("chooser {b:?}"),
            });
            self.chooser
        }
        fn jump_input(&mut self, a: bool, b: bool, c: bool) -> bool {
            self.log.push(format!("jump {}{}{}", a as u8, b as u8, c as u8));
            self.jump
        }
        fn free_run_allowed(&mut self) -> bool {
            self.free_run
        }
        fn start_free_run(&mut self) {
            self.log.push("freerun".into());
        }
        fn change_action(&mut self, id: u32) {
            self.log.push(format!("act {id:x}"));
        }
        fn end_qte(&mut self) {
            self.log.push("end".into());
        }
        fn screen_effect_off(&mut self) {
            self.log.push("fx off".into());
        }
        fn leave_hold(&mut self) {
            self.log.push("leave".into());
        }
        fn mode(&mut self, n: u32) -> bool {
            self.modes.contains(&n)
        }
        fn attack_reset(&mut self) {
            self.log.push("reset".into());
        }
        fn frame(&mut self) -> i32 {
            self.frame
        }
        fn skill(&mut self, mask: u32) -> bool {
            assert_eq!(mask, 0x800);
            self.skill
        }
        fn sub_phase(&mut self) -> i32 {
            self.sub_phase
        }
        fn pre_update(&mut self, arg: u32) {
            self.log.push(format!("pre {arg}"));
        }
        fn forced_event(&mut self) -> bool {
            self.forced
        }
        fn forced_event_start(&mut self) {
            self.log.push("forced".into());
        }
        fn scale_velocities(&mut self, k: f32) {
            self.log.push(format!("scale {k}"));
        }
        fn phase7(&mut self) {
            self.log.push("phase7".into());
        }
        fn target_yaw(&mut self) -> Option<f32> {
            self.target_yaw
        }
        fn other_target_differs(&mut self) -> bool {
            self.other
        }
        fn target_accepts_msg2(&mut self) -> bool {
            self.accepts
        }
        fn exchange_msg2(&mut self) {
            self.log.push("msg2".into());
        }
    }

    fn last(m: &Mock) -> &str {
        m.log.last().unwrap()
    }

    #[test]
    fn cancel_check_blocks_and_limits() {
        let p = QteParams { stick_len2: 900_000.0, ..Default::default() };
        let mut m = Mock { flags: vec![0], chooser: true, ..Default::default() };
        assert!(cancel_check(&mut m, &p, true, false));
        assert_eq!(m.log, ["chooser [1, 1, 1, 1, 0, 0, 0, 0, 1, 1]"]);
        // No flag 0 and no force: nothing.
        let mut m = Mock::default();
        assert!(!cancel_check(&mut m, &p, true, false));
        assert!(m.log.is_empty());
        // Forced, run past 900².
        let mut m = Mock::default();
        assert!(cancel_check(&mut m, &p, false, true));
        assert_eq!(m.log, ["act 3"]);
        // Global bit 24 makes it a walk; below 300² nothing.
        let q = QteParams { global_flags: GLOBAL_NO_RUN_A, ..p };
        let mut m = Mock::default();
        assert!(cancel_check(&mut m, &q, false, true));
        assert_eq!(m.log, ["act 2"]);
        let slow = QteParams { stick_len2: 90_000.0, ..p };
        assert!(!cancel_check(&mut Mock::default(), &slow, false, true));
    }

    #[test]
    fn qte_cancel_order() {
        let mut m = Mock { chooser: true, ..Default::default() };
        qte_cancel(&mut m, &QteParams::default());
        assert_eq!(m.log, ["store b78=1", "step", "store 654=6", "chooser", "end"]);
        let mut m = Mock { flags: vec![0], free_run: true, ..Default::default() };
        qte_cancel(&mut m, &QteParams::default());
        assert_eq!(&m.log[m.log.len() - 3..], ["chooser", "freerun", "end"]);
        let p = QteParams { stick_len2: 100_000.0, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        qte_cancel(&mut m, &p);
        assert_eq!(&m.log[m.log.len() - 2..], ["act 2", "end"]);
    }

    #[test]
    fn finisher_ready_strong_light() {
        let base = QteParams { phase: 1, e24: 2, e20: 1, ..Default::default() };
        let strong = QteParams { cfc: 2, ..base };
        let mut m = Mock::default();
        finisher_ready(&mut m, &strong);
        assert_eq!(
            m.log,
            [
                "store 2644=0", "step", "store 256c=0", "store 2628=0", "store 2630=0",
                "store 263c=ffffffff", "act 51", "store 345c=0", "act 71"
            ]
        );
        let mut m = Mock::default();
        finisher_ready(&mut m, &QteParams { w_10d4: 1.0, ..strong });
        assert_eq!(&m.log[2..], ["store 256c=0", "act 5a"]);
        let mut m = Mock { accepts: true, ..Default::default() };
        finisher_ready(&mut m, &QteParams { w_2568: 1, ..base });
        assert_eq!(&m.log[2..], ["store 2620=0", "store 2568=0", "act 4e", "store 2628=0", "msg2"]);
        let mut m = Mock::default();
        finisher_ready(&mut m, &base);
        assert_eq!(last(&m), "jump 111");
        let mut m = Mock::default();
        finisher_ready(&mut m, &QteParams::default());
        assert_eq!(m.log, ["store 2644=0", "step"]);
    }

    #[test]
    fn finisher_ready_away_from_target() {
        // Stick 90° off the target with another target in range: chooser, then jump.
        let p = QteParams { phase: 1, stick_len2: 1e6, stick_yaw: 1.5708, cfc: 2, e24: 2, ..Default::default() };
        let mut m = Mock { target_yaw: Some(0.0), other: true, ..Default::default() };
        finisher_ready(&mut m, &p);
        assert_eq!(&m.log[2..], ["chooser", "jump 111"]);
        // Inside the 60° cone the strong finisher runs instead.
        let near = QteParams { stick_yaw: 1.0, ..p };
        let mut m = Mock { target_yaw: Some(0.0), other: true, ..Default::default() };
        finisher_ready(&mut m, &near);
        assert_eq!(last(&m), "act 71");
        // Without a target the own yaw is used; the wrap brings 2π back to 0.
        let own = QteParams { own_yaw: std::f32::consts::TAU, stick_yaw: 0.2, ..p };
        let mut m = Mock { other: true, ..Default::default() };
        finisher_ready(&mut m, &own);
        assert_eq!(last(&m), "act 71");
        let third = std::f32::consts::FRAC_PI_3;
        assert!((AWAY_ANGLE2 - third * third).abs() < 1e-6);
    }

    #[test]
    fn parry_chooser_walk() {
        let p = QteParams { phase: 1, stick_len2: 900_000.0, global_flags: GLOBAL_NO_RUN_B, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        parry_chooser(&mut m, &p);
        assert_eq!(m.log, ["store 2644=0", "step", "parry", "chooser", "jump 111", "chooser", "act 2"]);
        let mut m = Mock { parry: true, ..Default::default() };
        parry_chooser(&mut m, &p);
        assert_eq!(last(&m), "parry");
    }

    #[test]
    fn hold_skill_cancel_and_blade() {
        let p = QteParams { phase: 1, e70: 3, ..Default::default() };
        let mut m = Mock { frame: 7, skill: true, ..Default::default() };
        hold(&mut m, &p);
        assert_eq!(
            m.log,
            ["store 2644=0", "store b78=1", "store 2574=0", "step", "parry", "store e70=0", "act 63", "store 2644=0"]
        );
        // Frame 8 is too late: the blade gate (flag 1) runs, effect off unless bit 0.
        let mut m = Mock { frame: 8, skill: true, flags: vec![1], blade_ok: true, ..Default::default() };
        hold(&mut m, &p);
        assert_eq!(&m.log[5..], ["fx off", "blade"]);
        let mut m = Mock { flags: vec![1], blade_ok: true, ..Default::default() };
        hold(&mut m, &QteParams { w_27d0: 1, ..p });
        assert_eq!(&m.log[5..], ["blade"]);
    }

    #[test]
    fn hold_chooser_blocks_and_run() {
        let p = QteParams { phase: 2, ..Default::default() };
        let mut m = Mock { chooser: true, ..Default::default() };
        hold(&mut m, &p);
        assert_eq!(&m.log[5..], ["chooser [1, 1, 1, 1, 1, 0, 1, 0, 1, 1]", "fx off"]);
        // No flag 0: the flags jump, then nothing.
        let mut m = Mock { flags: vec![0x11], ..Default::default() };
        hold(&mut m, &p);
        assert_eq!(last(&m), "jump 010");
        // Flag 0 below the walk limit: second block.
        let mut m = Mock { flags: vec![0], ..Default::default() };
        hold(&mut m, &p);
        assert_eq!(last(&m), "chooser [1, 1, 1, 1, 0, 0, 0, 0, 1, 1]");
        // Flag 0 past 900²: run with the effect off, ignoring the global bits.
        let fast = QteParams { stick_len2: 1e6, global_flags: GLOBAL_NO_RUN_B, ..p };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        hold(&mut m, &fast);
        assert_eq!(&m.log[m.log.len() - 2..], ["fx off", "act 3"]);
        let mid = QteParams { stick_len2: 100_000.0, w_27d0: 1, ..p };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        hold(&mut m, &mid);
        assert_eq!(last(&m), "act 2");
        assert!(!m.log.contains(&"fx off".to_string()));
    }

    #[test]
    fn hold_release_modes() {
        let p = QteParams { phase: 2, stick_len2: 1e6, w_27e8: 1, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        hold_release(&mut m, &p);
        assert_eq!(m.log, ["reset", "store 2644=0", "store 2574=0", "step", "jump 111", "chooser", "act 3"]);
        let mut m = Mock { flags: vec![0], modes: vec![0x1B], ..Default::default() };
        hold_release(&mut m, &p);
        assert_eq!(last(&m), "act 2");
        // Phase 1 asks the parry.
        let mut m = Mock { parry: true, ..Default::default() };
        hold_release(&mut m, &QteParams { phase: 1, ..p });
        assert_eq!(last(&m), "parry");
    }

    #[test]
    fn hold_air_branches() {
        let p = QteParams { phase: 1, ..Default::default() };
        let mut m = Mock { parry: true, ..Default::default() };
        hold_air(&mut m, &p);
        assert_eq!(m.log, ["step", "parry", "leave"]);
        let mut m = Mock { blade_air: true, ..Default::default() };
        hold_air(&mut m, &p);
        assert_eq!(m.log, ["step", "parry", "leave", "blade"]);
        // Early sub-phase, no flag 22, no light: below 300² it returns without leaving.
        let mut m = Mock::default();
        hold_air(&mut m, &p);
        assert_eq!(m.log, ["step", "parry", "jump 111", "chooser"]);
        let mut m = Mock { free_run: true, ..Default::default() };
        hold_air(&mut m, &p);
        assert_eq!(&m.log[m.log.len() - 2..], ["freerun", "leave"]);
        // Flag 22 without light: phase 4, or 8 with flag 11, then the tail.
        let mut m = Mock { flags: vec![0x16, 0xB], ..Default::default() };
        hold_air(&mut m, &p);
        assert_eq!(&m.log[2..], ["store 61c=4", "store 61c=8", "jump 000"]);
        // Late sub-phase skips to the tail.
        let fast = QteParams { stick_len2: 1e6, ..p };
        let mut m = Mock { flags: vec![0], sub_phase: 4, ..Default::default() };
        hold_air(&mut m, &fast);
        assert_eq!(&m.log[2..], ["jump 000", "chooser", "act 3", "leave"]);
    }

    #[test]
    fn landing_phases() {
        let p3 = QteParams { phase: 3, ..Default::default() };
        let mut m = Mock { forced: true, ..Default::default() };
        landing(&mut m, &p3);
        assert_eq!(m.log, ["store b78=1", "pre 1", "parry", "forced", "scale 0", "store 90=0", "act b"]);
        let mut m = Mock::default();
        landing(&mut m, &QteParams { w_27d0: 1, ..p3 });
        assert_eq!(last(&m), "store 61c=6");
        let mut m = Mock { step_done: true, ..Default::default() };
        landing(&mut m, &p3);
        assert_eq!(&m.log[3..], ["step", "store 61c=4"]);
        let mut m = Mock { blade_air: true, ..Default::default() };
        landing(&mut m, &QteParams { phase: 5, ..Default::default() });
        assert_eq!(&m.log[3..], ["step", "store 90=0", "blade"]);
        let p5 = QteParams { phase: 5, stick_len2: 1e6, global_flags: GLOBAL_NO_RUN_A, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        landing(&mut m, &p5);
        assert_eq!(&m.log[m.log.len() - 3..], ["chooser", "jump 111", "act 3"]);
        let mut m = Mock::default();
        landing(&mut m, &QteParams { phase: 7, ..Default::default() });
        assert_eq!(last(&m), "phase7");
    }
}
