//! Per-action input handlers of the Raiden actions with the shared "attack / free-run /
//! walk" tail (`0x00C09F70`..`0x00C0C750`, `0x00C0FD90`..`0x00C0FEF0`).
//!
//! Each handler is a short chain of engine queries and starts whose later steps depend on
//! earlier ones, so the engine is a trait ([`InputEngine`]) called in the exact order of the
//! exe; the tests record that order. The copies differ only in their action id:
//!
//! * [`parry_first`]: `0x00C09F70`, `0x00C0AB70`, `0x00C0AF10` (the parry before Blade Mode);
//! * [`blade_first`]: `0x00C0B0E0`, `0x00C0B2B0`, `0x00C0B480`, `0x00C0B650` (Blade Mode, then the parry);
//! * [`air`]: `0x00C0BC80`, `0x00C0C270`, `0x00C0C410`, `0x00C0C5B0`, `0x00C0C750`;
//! * [`get_up`]: `0x00C0FD90`, `0x00C0FE40`, `0x00C0FEF0`.

/// `DAT_01BEA090` bit 15: Blade Mode refused.
pub const GLOBAL_NO_BLADE: u32 = 0x8000;
/// `DAT_01BEA090` bit 24.
pub const GLOBAL_NO_RUN_A: u32 = 0x100_0000;
/// `DAT_01BEA090` bit 4.
pub const GLOBAL_NO_RUN_B: u32 = 0x10;
/// Stick length squared above which the walk starts (`+0xD28`, 300 squared).
pub const WALK_LEN2: f32 = 90_000.0;
/// Stick length squared above which the run starts (900 squared).
pub const RUN_LEN2: f32 = 810_000.0;
/// The per-tick step passed to `vtable +0x320` (1/60).
pub const TICK: f32 = 0.016_666_668;

/// Engine calls, in the order the handlers make them.
pub trait InputEngine {
    /// `0x00A8C760(bit)`: a motion flag of Flag0 is up.
    fn motion_flag(&mut self, bit: u32) -> bool;
    /// `vtable +0x320(dt)`.
    fn step(&mut self, dt: f32);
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
    /// `0x00C070A0`: the attack chooser (starts the attack when it returns true).
    fn chooser(&mut self) -> bool;
    /// `0x00B94500(a, b, c)`: the jump input.
    fn jump_input(&mut self, a: bool, b: bool, c: bool) -> bool;
    /// `vtable +0x3EC`: free run allowed.
    fn free_run_allowed(&mut self) -> bool;
    /// `0x00B8A510`: start the free run.
    fn start_free_run(&mut self);
    /// `0x00A8CAF0(id, 0, 0, 0)`: change action (2 walk, 3 run).
    fn change_action(&mut self, id: u32);
    /// `vtable +0x34C`: forced event pending.
    fn forced_event(&mut self) -> bool;
    /// `vtable +0x388(0)`: leave the action.
    fn leave(&mut self);
}

/// Player fields and globals the handlers read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputParams {
    /// `DAT_01BEA090`.
    pub global_flags: u32,
    /// `+0x341C` (slow-running / hit-stop time).
    pub slow_time: f32,
    /// `+0xD28` stick length squared.
    pub stick_len2: f32,
    /// `+0x61C` (get-up handlers only).
    pub w_61c: u32,
}

/// The common start: `+0xB78` = 1 (0 while flag 0 is up), then `vtable +0x320(1/60)`.
fn start<E: InputEngine>(e: &mut E) {
    e.store(0xB78, 1);
    if e.motion_flag(0) {
        e.store(0xB78, 0);
    }
    e.step(TICK);
}

/// Blade Mode from the ground inputs: no global bit 15 and (flag 23, flag 1 or `+0x341C` > 0)
/// and `0x00B89E20`.
fn blade_ground<E: InputEngine>(e: &mut E, p: &InputParams) -> bool {
    if p.global_flags & GLOBAL_NO_BLADE != 0 {
        return false;
    }
    let wanted = e.motion_flag(0x17) || e.motion_flag(1) || p.slow_time > 0.0;
    if wanted && e.blade_allowed() {
        e.start_blade();
        return true;
    }
    false
}

/// The shared tail after the chooser failed: the jump input, then (in the move-cancel
/// window, flag 0) the chooser again, the free run, then walk / run past the stick limits.
fn tail<E: InputEngine>(e: &mut E, p: &InputParams) {
    let a = e.motion_flag(0x1C);
    let b = e.motion_flag(0x11);
    let c = e.motion_flag(0x1C);
    if e.jump_input(c, b, a) {
        return;
    }
    if e.motion_flag(0) {
        if e.chooser() {
            return;
        }
        if e.free_run_allowed() {
            e.start_free_run();
            return;
        }
    }
    if e.motion_flag(0) && p.stick_len2 > WALK_LEN2 {
        if p.global_flags & GLOBAL_NO_RUN_A == 0
            && p.global_flags & GLOBAL_NO_RUN_B == 0
            && p.stick_len2 > RUN_LEN2
        {
            e.change_action(3);
            return;
        }
        e.change_action(2);
    }
}

/// Original: 0x00C09F70 (input 0x66), 0x00C0AB70 (0x6F / 0x70), 0x00C0AF10 (0x71)
pub fn parry_first<E: InputEngine>(e: &mut E, p: &InputParams) {
    start(e);
    if e.parry() {
        return;
    }
    if blade_ground(e, p) {
        return;
    }
    if e.chooser() {
        return;
    }
    tail(e, p);
}

/// Original: 0x00C0B0E0 (input 0x73), 0x00C0B2B0 (0x74), 0x00C0B480 (0x75), 0x00C0B650 (0x76)
pub fn blade_first<E: InputEngine>(e: &mut E, p: &InputParams) {
    start(e);
    if blade_ground(e, p) {
        return;
    }
    if e.parry() || e.chooser() {
        return;
    }
    tail(e, p);
}

/// Original: 0x00C0BC80 (input 0x7C), 0x00C0C270 (0x80), 0x00C0C410 (0x81),
/// 0x00C0C5B0 (0x82), 0x00C0C750 (0x86)
pub fn air<E: InputEngine>(e: &mut E, p: &InputParams) {
    start(e);
    e.store(0x26D8, 1);
    e.store(0xB94, 1);
    if e.forced_event() {
        e.leave();
        return;
    }
    if e.parry() {
        return;
    }
    if e.blade_air() {
        e.start_blade();
        return;
    }
    if e.chooser() {
        return;
    }
    tail(e, p);
}

/// Original: 0x00C0FD90 (input 0xCC), 0x00C0FE40 (0xCD), 0x00C0FEF0 (0xCE)
///
/// With `+0x61C` set, no parry and no attack, flag 0 off or the jump input (1, 1, 1)
/// refused, then flag 0 up starts the parry.
pub fn get_up<E: InputEngine>(e: &mut E, p: &InputParams) {
    e.step(TICK);
    if p.w_61c == 0 || e.parry() || e.chooser() {
        return;
    }
    if e.motion_flag(0) && e.jump_input(true, true, true) {
        return;
    }
    if e.motion_flag(0) {
        e.parry();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        flags: Vec<u32>,
        parry: bool,
        chooser: bool,
        blade_ok: bool,
        blade_air: bool,
        jump: bool,
        free_run: bool,
        forced: bool,
    }
    impl InputEngine for Mock {
        fn motion_flag(&mut self, bit: u32) -> bool {
            self.flags.contains(&bit)
        }
        fn step(&mut self, _: f32) {
            self.log.push("step".into());
        }
        fn store(&mut self, o: u32, v: u32) {
            self.log.push(format!("store {o:x}={v}"));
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
        fn chooser(&mut self) -> bool {
            self.log.push("chooser".into());
            self.chooser
        }
        fn jump_input(&mut self, a: bool, b: bool, c: bool) -> bool {
            self.log.push(format!("jump {a}{b}{c}"));
            self.jump
        }
        fn free_run_allowed(&mut self) -> bool {
            self.free_run
        }
        fn start_free_run(&mut self) {
            self.log.push("freerun".into());
        }
        fn change_action(&mut self, id: u32) {
            self.log.push(format!("act {id}"));
        }
        fn forced_event(&mut self) -> bool {
            self.forced
        }
        fn leave(&mut self) {
            self.log.push("leave".into());
        }
    }

    #[test]
    fn parry_first_stops_on_parry() {
        let mut m = Mock { parry: true, ..Default::default() };
        parry_first(&mut m, &InputParams::default());
        assert_eq!(m.log, ["store b78=1", "step", "parry"]);
    }

    #[test]
    fn flag0_clears_b78() {
        let mut m = Mock { flags: vec![0], parry: true, ..Default::default() };
        parry_first(&mut m, &InputParams::default());
        assert_eq!(m.log, ["store b78=1", "store b78=0", "step", "parry"]);
    }

    #[test]
    fn blade_first_blade_before_parry() {
        let mut m = Mock { flags: vec![1], blade_ok: true, ..Default::default() };
        blade_first(&mut m, &InputParams::default());
        assert_eq!(m.log, ["store b78=1", "step", "blade"]);
        let mut m = Mock { flags: vec![1], blade_ok: true, ..Default::default() };
        let p = InputParams { global_flags: GLOBAL_NO_BLADE, ..Default::default() };
        blade_first(&mut m, &p);
        assert!(m.log.contains(&"parry".to_string()));
        assert!(!m.log.contains(&"blade".to_string()));
    }

    #[test]
    fn tail_walk_and_run() {
        let base = InputParams { stick_len2: 100_000.0, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        blade_first(&mut m, &base);
        assert_eq!(m.log.last().unwrap(), "act 2");
        let fast = InputParams { stick_len2: 900_000.0, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        blade_first(&mut m, &fast);
        assert_eq!(m.log.last().unwrap(), "act 3");
        let duel = InputParams { global_flags: GLOBAL_NO_RUN_B, ..fast };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        blade_first(&mut m, &duel);
        assert_eq!(m.log.last().unwrap(), "act 2");
    }

    #[test]
    fn free_run_before_walk() {
        let mut m = Mock { flags: vec![0], free_run: true, ..Default::default() };
        air(&mut m, &InputParams { stick_len2: 1e6, ..Default::default() });
        assert_eq!(m.log.last().unwrap(), "freerun");
    }

    #[test]
    fn air_forced_event_leaves() {
        let mut m = Mock { forced: true, ..Default::default() };
        air(&mut m, &InputParams::default());
        assert_eq!(m.log, ["store b78=1", "step", "store 26d8=1", "store b94=1", "leave"]);
    }

    #[test]
    fn get_up_parry_on_flag0() {
        let p = InputParams { w_61c: 1, ..Default::default() };
        let mut m = Mock { flags: vec![0], ..Default::default() };
        get_up(&mut m, &p);
        assert_eq!(m.log.iter().filter(|s| *s == "parry").count(), 2);
        let mut m = Mock { flags: vec![0], jump: true, ..Default::default() };
        get_up(&mut m, &p);
        assert_eq!(m.log.iter().filter(|s| *s == "parry").count(), 1);
        let mut m = Mock::default();
        get_up(&mut m, &InputParams::default());
        assert_eq!(m.log, ["step"]);
    }
}
