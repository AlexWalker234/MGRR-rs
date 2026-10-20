//! Raiden's way into and out of Blade Mode (`0x00B7E090`, `0x00B8A040`,
//! `0x00B8A140`), the leave check of action 0x45's input (`0x00B89F80`), the
//! "Blade Mode allowed" test with its side effects on the work (`0x00B89E20`)
//! and the reset to idle (`0x00B87BD0`). The Controller's host is in
//! `blade_in_out_live.rs`.
//!
//! The bodies are engine-call sequences; each call is a method of
//! [`BladeInOutHost`] made in the exe's order, and the fields the functions
//! write themselves live in [`BladeFields`] and the work block
//! ([`WorkBlock`], Raiden's `+0x7D0` Zangeki context).

use super::blade_resets::WorkBlock;
use super::blade_work::AllowedIn;

/// Action `0x45` (Blade Mode) and the work state `0x44` (Zangeki).
pub const ACTION_BLADE: u32 = 0x45;
pub const STATE_ZANGEKI: u32 = 0x44;
/// The fall action the work's resume slot (`+0x3EC`) holds after an aerial
/// Blade Mode.
pub const ACTION_FALL: u32 = 0xB;
/// The work machine's `DeadStatePl0010` node (`0x00B91CC0` case 0xB).
pub const STATE_DEAD: u32 = 0xB;
/// The kind `0x00B7E090` is given by the forced entries that keep the
/// current action (no action 0x45, no time-group reset).
pub const KIND_KEEP_ACTION: i32 = 0x11;
/// The time groups `0x00B7E090` sets back to one logic tick, in order.
pub const TIME_GROUPS: [u32; 7] = [2, 3, 4, 5, 6, 7, 8];
/// `DAT_01BEA090` bit 31: the sheath is put back on the hip
/// (`0x00A9E120(3, 0x711, 0)`).
pub const FLAG_090_SHEATH: u32 = 0x8000_0000;

/// Engine calls of the ports below.
pub trait BladeInOutHost {
    /// `0x00D82980(state)` on Raiden's state machine (`+0x7CC`).
    fn in_state(&self, state: u32) -> bool;
    /// `0x00D82DE0(+0x7D0)` on the state machine.
    fn reset_work_machine(&mut self);
    /// The work at `+0x7D0` exists and casts to `StateMachineContextPl0010`
    /// (`DAT_01BE9EF4`, `0x00DD6D80`; `0x00606DE0` is the same cast).
    fn work_ok(&self) -> bool;
    /// `0x00A8CAF0(id, arg, 0, 0)`.
    fn request_action(&mut self, id: u32, arg: u32);
    /// Raiden's vtable `+0x39C`.
    fn vcall_39c(&mut self);
    /// `0x00A9E120(3, 0x711, 0)`.
    fn sheath_on_hip(&mut self);
    /// `0x00A94BC0(group, dt)`.
    fn time_group(&mut self, group: u32, dt: f32);
    /// The work's node for `state` (its `+4` table's first virtual), entered
    /// through `0x00D825D0` on the state machine.
    fn enter_work_state(&mut self, state: u32);
    /// `0x00B7A500`: the Blade Mode input (LT) is held.
    fn lt_entry(&mut self) -> bool;
    /// `0x00B7FA30(arg)`.
    fn call_b7fa30(&mut self, arg: u32);
    /// `0x00A8D9D0`.
    fn call_a8d9d0(&mut self) -> bool;
}

/// Raiden's fields these functions write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BladeFields {
    /// `+0x26D4`, `+0x3458`, `+0x2644`, `+0x26E0`.
    pub f26d4: u32,
    pub f3458: u32,
    pub f2644: u32,
    pub f26e0: u32,
    /// `+0x40C8`: the Blade Mode kind.
    pub f40c8: i32,
    /// `+0xBFC`: Blade Mode was entered (read once after a slash by
    /// `0x00B8C400`).
    pub fbfc: bool,
    /// `+0x3BCC`.
    pub f3bcc: u32,
    /// `+0x890..+0x89C`: the velocity.
    pub vel: [f32; 4],
    /// `+0x44`: the height; `+0x2C60`: the height the fall starts from.
    pub pos_y: f32,
    pub f2c60: f32,
    /// `DAT_01DC08D4`.
    pub g_dc08d4: u32,
    /// `+0x26D8`: set by action 0x45's input (`0x00B95270`) every frame.
    pub f26d8: u32,
    /// `+0x3188`: 180 when that input leaves Blade Mode.
    pub f3188: f32,
}

/// Inputs of the leave check `0x00B89F80`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeaveIn {
    /// `DAT_01BEA090`.
    pub flags_090: u32,
    /// `+0x3BCC`.
    pub f3bcc: u32,
    /// `+0x40C8`.
    pub kind_40c8: i32,
    /// `0x00B83E50` on the work: `+0x2F4..+0x300` clear, `+0x304` < 1,
    /// `+0x5D8` <= 0.
    pub work_idle: bool,
    /// `+0x3860`.
    pub v3860: u32,
}

/// Original: 0x00B89F80 (Raiden: leave Blade Mode?) -- forced by
/// `DAT_01BEA090` bit 0x8000 or `+0x3BCC`; a raised work hold `+0x2F0`
/// (dropped once LT is let go) forces it too; kind 4, bit 0x20000000 or a
/// busy work (`0x00606DE0` without `0x00B83E50`) keep Blade Mode; `+0x3860`
/// forces; else it leaves once LT is not held (`0x00B7A500`).
pub fn leave_check(h: &mut impl BladeInOutHost, i: &LeaveIn, w: &mut WorkBlock) -> bool {
    if i.flags_090 & 0x8000 != 0 || i.f3bcc != 0 {
        return true;
    }
    if h.work_ok() && w.w0bc != 0 {
        if !h.lt_entry() {
            w.w0bc = 0;
        }
        if w.w0bc != 0 {
            return true;
        }
    }
    if i.kind_40c8 == 4 || i.flags_090 & 0x2000_0000 != 0 {
        return false;
    }
    if h.work_ok() && !i.work_idle {
        return false;
    }
    if i.v3860 != 0 {
        return true;
    }
    !h.lt_entry()
}

/// Original: 0x00B7E090 (Raiden: enter Blade Mode) -- `kind` goes to
/// `+0x40C8`; kind 0x11 keeps the current action.
pub fn enter_blade_mode(h: &mut impl BladeInOutHost, f: &mut BladeFields, flags_090: u32, kind: i32) {
    f.f26d4 = 0;
    f.g_dc08d4 = 0;
    f.f3458 = 0;
    h.vcall_39c();
    if kind != KIND_KEEP_ACTION {
        if flags_090 & FLAG_090_SHEATH != 0 {
            h.sheath_on_hip();
        }
        for g in TIME_GROUPS {
            h.time_group(g, 1.0 / 60.0);
        }
        h.request_action(ACTION_BLADE, 0);
    }
    f.f2644 = 0;
    f.f40c8 = kind;
    h.enter_work_state(STATE_ZANGEKI);
    f.fbfc = true;
}

/// The work part both leaves share: the resume slot (`+0x3EC` / `+0x3F0`)
/// is taken (positive values only) and cleared with `+0x188`; `hold` raises
/// `+0x2F0`.
fn take_resume(h: &impl BladeInOutHost, w: &mut WorkBlock, hold: bool) -> (u32, u32) {
    let mut r = (0, 0);
    if h.work_ok() {
        if (w.w0fb as i32) > 0 {
            r.0 = w.w0fb;
        }
        if (w.w0fc as i32) > 0 {
            r.1 = w.w0fc;
        }
        w.w0fb = 0;
        w.w0fc = 0;
        w.w062 = 0;
        if hold {
            w.w0bc = 1;
        }
    }
    r
}

/// Original: 0x00B8A040 (Raiden: leave Blade Mode, resume) -- only while in
/// state 0x44: the machine reset, the work's resume action taken; unless
/// `no_action`, it is requested (the fall `0xB` with the velocity cleared
/// and `+0x2C60` = the height). `+0x40C8` = 0. The exe's second argument is
/// unused.
pub fn leave_blade_resume(h: &mut impl BladeInOutHost, w: &mut WorkBlock, f: &mut BladeFields, no_action: bool, hold: bool) {
    f.f3bcc = 0;
    if !h.in_state(STATE_ZANGEKI) {
        return;
    }
    h.reset_work_machine();
    let (action, arg) = take_resume(h, w, hold);
    if !no_action {
        if action == ACTION_FALL {
            // DEVIATION: the exe's `+0x89C` takes an uninitialised stack word
            // (`[ESP+0x1C]` at `0x00B8A0FF`); the port writes 0.
            f.vel = [0.0; 4];
            f.f2c60 = f.pos_y;
        }
        h.request_action(action, arg);
    }
    f.f40c8 = 0;
}

/// Original: 0x00B8A140 (Raiden: leave Blade Mode to an action) -- as
/// [`leave_blade_resume`] but the given `action` is requested (argument 0)
/// and the resume slot is only cleared.
pub fn leave_blade_to(h: &mut impl BladeInOutHost, w: &mut WorkBlock, f: &mut BladeFields, action: u32, hold: bool) {
    f.f3bcc = 0;
    if !h.in_state(STATE_ZANGEKI) {
        return;
    }
    h.reset_work_machine();
    let _ = take_resume(h, w, hold);
    h.request_action(action, 0);
    f.f40c8 = 0;
}

/// Original: 0x00B89E20 (Blade Mode allowed, with the work side effects) --
/// past the duel / hit-stop / mode-5 tests: in state 0xB the machine is
/// reset; a raised work hold (`+0x2F0`) drops once LT is let go and blocks
/// while it stays. `i.work_busy` / `i.b7a500` are ignored: the host answers.
pub fn blade_allowed(h: &mut impl BladeInOutHost, i: &AllowedIn, w: &mut WorkBlock) -> bool {
    if i.flags_090 & 0x8000 != 0 || i.flags_090 & 0x10 != 0 {
        return false;
    }
    if i.flags_094 & 0x20 != 0 && (i.hit_frames <= 0.0 || i.v3450 == 0) {
        return false;
    }
    if i.mode == 5 && i.v1400 != 0 {
        return false;
    }
    if h.work_ok() {
        if h.in_state(STATE_DEAD) {
            h.reset_work_machine();
        }
        if w.w0bc != 0 {
            if !h.lt_entry() {
                w.w0bc = 0;
            }
            if w.w0bc != 0 {
                return false;
            }
        }
    }
    if i.flags_090 & 0x2000_0000 != 0 {
        return true;
    }
    if i.flags_060 & 0x0200_0000 == 0 && i.v3860 == 0 && i.v405c <= 0.0 && i.v40b8 == 0 {
        return h.lt_entry();
    }
    false
}

/// Motion flags 0x17 and 1 (`Flag0` bits; `0x00A8C760(n)` = bit n).
pub const FLAG_17: u32 = 1 << 0x17;
pub const FLAG_1: u32 = 1 << 1;

/// Original: 0x00B89F30 (Blade Mode wanted from the action inputs) -- the
/// tests before its `0x00B89E20` call: not under `DAT_01BEA090` bit 15, and
/// motion flag 0x17 or 1 set or the Chance slow (`+0x341C`) running.
pub fn wanted_gate(flags_090: u32, f0: u32, chance_slow: f32) -> bool {
    if flags_090 & 0x8000 != 0 {
        return false;
    }
    f0 & (FLAG_17 | FLAG_1) != 0 || chance_slow > 0.0
}

/// Original: 0x00B87BD0 (`Pl0000` slot 226: reset to idle) -- `0x00B7FA30(0)`,
/// `+0x26E0` = 0, action 0 (then 1 when `0x00A8D9D0`), vtable `+0x39C`.
pub fn back_to_idle(h: &mut impl BladeInOutHost, f: &mut BladeFields) {
    h.call_b7fa30(0);
    f.f26e0 = 0;
    h.request_action(0, 0);
    if h.call_a8d9d0() {
        h.request_action(1, 0);
    }
    h.vcall_39c();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        state: u32,
        work: bool,
        lt: bool,
        a8d9d0: bool,
    }

    impl BladeInOutHost for Mock {
        fn in_state(&self, s: u32) -> bool {
            self.state == s
        }
        fn reset_work_machine(&mut self) {
            self.log.push("reset".into());
        }
        fn work_ok(&self) -> bool {
            self.work
        }
        fn request_action(&mut self, id: u32, arg: u32) {
            self.log.push(format!("act{id:X}:{arg}"));
        }
        fn vcall_39c(&mut self) {
            self.log.push("v39c".into());
        }
        fn sheath_on_hip(&mut self) {
            self.log.push("sheath".into());
        }
        fn time_group(&mut self, g: u32, dt: f32) {
            assert_eq!(dt, 1.0 / 60.0);
            self.log.push(format!("tg{g}"));
        }
        fn enter_work_state(&mut self, s: u32) {
            self.log.push(format!("state{s:X}"));
        }
        fn lt_entry(&mut self) -> bool {
            self.log.push("lt".into());
            self.lt
        }
        fn call_b7fa30(&mut self, a: u32) {
            self.log.push(format!("b7fa30:{a}"));
        }
        fn call_a8d9d0(&mut self) -> bool {
            self.a8d9d0
        }
    }

    #[test]
    fn enter_sets_kind_and_requests_0x45() {
        let mut h = Mock::default();
        let mut f = BladeFields { f26d4: 3, f2644: 1, g_dc08d4: 9, ..Default::default() };
        enter_blade_mode(&mut h, &mut f, FLAG_090_SHEATH, 0);
        assert_eq!(h.log[0], "v39c");
        assert_eq!(h.log[1], "sheath");
        assert_eq!(h.log[2], "tg2");
        assert_eq!(h.log[8], "tg8");
        assert_eq!(&h.log[9..], ["act45:0", "state44"]);
        assert_eq!((f.f26d4, f.f2644, f.g_dc08d4, f.f40c8, f.fbfc), (0, 0, 0, 0, true));
        let mut h = Mock::default();
        enter_blade_mode(&mut h, &mut f, FLAG_090_SHEATH, KIND_KEEP_ACTION);
        assert_eq!(h.log, ["v39c", "state44"]);
        assert_eq!(f.f40c8, 0x11);
    }

    #[test]
    fn resume_fall_clears_velocity() {
        let mut h = Mock { state: STATE_ZANGEKI, work: true, ..Default::default() };
        let mut w = WorkBlock { w0fb: ACTION_FALL, w0fc: 2, w062: 1, ..Default::default() };
        let mut f = BladeFields { f3bcc: 1, f40c8: 2, vel: [1.0; 4], pos_y: 7.5, ..Default::default() };
        leave_blade_resume(&mut h, &mut w, &mut f, false, true);
        assert_eq!(h.log, ["reset", "actB:2"]);
        assert_eq!((w.w0fb, w.w0fc, w.w062, w.w0bc), (0, 0, 0, 1));
        assert_eq!((f.vel, f.f2c60, f.f3bcc, f.f40c8), ([0.0; 4], 7.5, 0, 0));
        // Outside state 0x44 only +0x3BCC drops.
        let mut h = Mock::default();
        let mut f = BladeFields { f3bcc: 1, f40c8: 2, ..Default::default() };
        leave_blade_resume(&mut h, &mut w, &mut f, false, false);
        assert!(h.log.is_empty());
        assert_eq!((f.f3bcc, f.f40c8), (0, 2));
        // A negative slot resumes action 0; `no_action` requests nothing.
        let mut h = Mock { state: STATE_ZANGEKI, work: true, ..Default::default() };
        let mut w = WorkBlock { w0fb: -1i32 as u32, ..Default::default() };
        leave_blade_resume(&mut h, &mut w, &mut f, false, false);
        assert_eq!(h.log, ["reset", "act0:0"]);
        let mut h = Mock { state: STATE_ZANGEKI, work: true, ..Default::default() };
        leave_blade_resume(&mut h, &mut w, &mut f, true, false);
        assert_eq!(h.log, ["reset"]);
    }

    #[test]
    fn leave_to_action() {
        let mut h = Mock { state: STATE_ZANGEKI, work: false, ..Default::default() };
        let mut w = WorkBlock { w0fb: 5, ..Default::default() };
        let mut f = BladeFields { f40c8: 8, ..Default::default() };
        leave_blade_to(&mut h, &mut w, &mut f, 0xD9, true);
        assert_eq!(h.log, ["reset", "actD9:0"]);
        // Without a work its slot is left alone.
        assert_eq!((w.w0fb, w.w0bc, f.f40c8), (5, 0, 0));
    }

    #[test]
    fn allowed_drops_the_hold() {
        let i = AllowedIn::default();
        let mut w = WorkBlock { w0bc: 1, ..Default::default() };
        let mut h = Mock { work: true, state: STATE_DEAD, lt: true, ..Default::default() };
        assert!(!blade_allowed(&mut h, &i, &mut w));
        assert_eq!(h.log, ["reset", "lt"]);
        h.lt = false;
        h.log.clear();
        assert!(!blade_allowed(&mut h, &i, &mut w));
        assert_eq!(w.w0bc, 0);
        h.lt = true;
        assert!(blade_allowed(&mut h, &i, &mut w));
        let duel = AllowedIn { flags_090: 0x10, ..Default::default() };
        h.log.clear();
        assert!(!blade_allowed(&mut h, &duel, &mut w));
        assert!(h.log.is_empty());
    }

    #[test]
    fn leave_check_order() {
        let mut w = WorkBlock::default();
        let idle = LeaveIn { work_idle: true, ..Default::default() };
        // LT held: stays; let go: leaves.
        let mut h = Mock { work: true, lt: true, ..Default::default() };
        assert!(!leave_check(&mut h, &idle, &mut w));
        h.lt = false;
        assert!(leave_check(&mut h, &idle, &mut w));
        // A busy work (a slash's `+0x2F8`, `+0x5D8`) keeps it.
        assert!(!leave_check(&mut h, &LeaveIn { work_idle: false, ..idle }, &mut w));
        // Kind 4 keeps it; `+0x3BCC` forces it before every hold.
        assert!(!leave_check(&mut h, &LeaveIn { kind_40c8: 4, ..idle }, &mut w));
        h.lt = true;
        assert!(leave_check(&mut h, &LeaveIn { f3bcc: 1, kind_40c8: 4, ..idle }, &mut w));
        // The work hold forces it while LT stays held, and drops on release.
        w.w0bc = 1;
        assert!(leave_check(&mut h, &idle, &mut w));
        h.lt = false;
        h.log.clear();
        assert!(leave_check(&mut h, &idle, &mut w));
        assert_eq!(w.w0bc, 0);
        assert_eq!(h.log, ["lt", "lt"]);
    }

    #[test]
    fn idle_reset_order() {
        let mut h = Mock { a8d9d0: true, ..Default::default() };
        let mut f = BladeFields { f26e0: 4, ..Default::default() };
        back_to_idle(&mut h, &mut f);
        assert_eq!(h.log, ["b7fa30:0", "act0:0", "act1:0", "v39c"]);
        assert_eq!(f.f26e0, 0);
    }

    /// `0x00B89F30`: bit 15 shuts it; else motion flag 0x17 or 1, or the
    /// Chance slow, lets `0x00B89E20` run. The cancel bits (0, 17) do not.
    #[test]
    fn wanted_gate_flags() {
        assert!(wanted_gate(0, FLAG_17, 0.0));
        assert!(wanted_gate(0, FLAG_1, 0.0));
        assert!(wanted_gate(0, 0, 3.0));
        assert!(!wanted_gate(0, 0, 0.0));
        assert!(!wanted_gate(0, 1 | 1 << 17, 0.0));
        assert!(!wanted_gate(0x8000, FLAG_17 | FLAG_1, 5.0));
    }

    /// `0x00B89E20`: manager mode 5 with `+0x1400` shuts Blade Mode; mode 5
    /// alone or `+0x1400` in another mode do not.
    #[test]
    fn mode5_with_1400_blocks() {
        let mut w = WorkBlock::default();
        let mut h = Mock { lt: true, ..Default::default() };
        let base = AllowedIn::default();
        assert!(!blade_allowed(&mut h, &AllowedIn { mode: 5, v1400: 1, ..base }, &mut w));
        assert!(blade_allowed(&mut h, &AllowedIn { mode: 5, ..base }, &mut w));
        assert!(blade_allowed(&mut h, &AllowedIn { mode: 2, v1400: 1, ..base }, &mut w));
    }
}
