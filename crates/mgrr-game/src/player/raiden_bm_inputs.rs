//! Raiden's per-action input handlers from the `0x00BBED70`–`0x00BC3FA0`
//! range (functions.md "Raiden: inputs, Blade Mode energy, effect zones,
//! multipliers"): action 1, action 10, `0xC5`, `0xDC` and `0x46`.
//!
//! Same shape as [`super::raiden_action_inputs`]: the handler calls the
//! engine in exe order through [`BmInputEngine`], so a test can record the
//! exact call sequence. The live controller (`controller/tick.rs`) keeps its
//! own `Act` routing; these are the exe-faithful references.

/// `+0xD28` (stick length squared) thresholds of action 1: 300² and 900².
pub const WALK_LEN2: f32 = 90_000.0;
pub const RUN_LEN2: f32 = 810_000.0;
/// The fixed step the handlers pass to `vtable+0x320`.
pub const TICK: f32 = 0.016_666_668;

/// The engine calls the handlers make, each named after its exe callee.
pub trait BmInputEngine {
    /// `+0x2644 = 0` (word `0x991`).
    fn clear_2644(&mut self);
    /// `vtable+0x320(dt)`.
    fn step(&mut self, dt: f32);
    /// `vtable+0x3F0()` (action 10's pre-step).
    fn pre_step(&mut self);
    /// `vtable+0x34C()`: a forced event is pending.
    fn forced_event(&mut self) -> bool;
    /// `0x00B89E20`: Blade Mode may start.
    fn blade_allowed(&mut self) -> bool;
    /// `0x00B7E090(0)`: start Blade Mode.
    fn start_blade(&mut self);
    /// `0x00B94500(1,1,1)`: jump / dodge / attack tail.
    fn action_tail(&mut self) -> bool;
    /// `0x00416D50(n)`: game/mode flag query (meaning not identified).
    fn mode_flag(&mut self, n: u32) -> bool;
    /// `0x00A8CAF0(id,0,0,0)`: change action.
    fn change_action(&mut self, id: u32);
    /// `0x00B8CD60`: parry input.
    fn parry(&mut self) -> bool;
    /// `0x00B86B00(1,1,1,1)`.
    fn attack_input(&mut self) -> bool;
    /// `0x00B95E80`: wall action from the free-run button (0/1/3/4/5).
    fn wall_action(&mut self) -> u32;
    /// `0x00B8A510`: start free run.
    fn start_free_run(&mut self);
    /// `0x00A8C760(0)`: motion flag 0.
    fn motion_flag0(&mut self) -> bool;
    /// `0x00A81330`: the held handle resolves to a process.
    fn held_process(&mut self) -> bool;
    /// `0x00A7C8A0`: that process has an object.
    fn held_object(&mut self) -> bool;
    /// `vtable+0x388(0)`: leave the action.
    fn leave(&mut self);
    /// `0x00B95140`: event-QTE return.
    fn event_qte_return(&mut self);
}

/// The fields the handlers read directly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BmInputParams {
    /// `+0xCFC & +0xE20` (pressed-buttons & light-attack mask) is nonzero.
    pub light_pressed: bool,
    /// `+0x2568` (light-attack buffer).
    pub light_buffer: u32,
    /// `+0xD28` stick length squared.
    pub stick_len2: f32,
    /// `+0x4194` (free-run cooldown; action 10 waits for it to reach 0).
    pub free_run_cooldown: f32,
    /// `+0x61C` (phase).
    pub phase: u32,
}

/// Original: 0x00BBED70 (Raiden: action 1 input)
pub fn action1_input<E: BmInputEngine>(e: &mut E, p: &BmInputParams) {
    e.clear_2644();
    e.step(TICK);
    if e.forced_event() {
        e.change_action(0x21);
        return;
    }
    if e.blade_allowed() {
        e.start_blade();
        return;
    }
    if p.light_pressed || p.light_buffer != 0 {
        e.change_action(0x78);
        return;
    }
    if e.action_tail() || p.stick_len2 <= WALK_LEN2 {
        return;
    }
    // `0x1B` is only asked when `7` is clear; either one keeps it a walk.
    if !e.mode_flag(7) && !e.mode_flag(0x1B) && p.stick_len2 > RUN_LEN2 {
        e.change_action(3);
        return;
    }
    e.change_action(2);
}

/// Original: 0x00BC0180 (Raiden: action 10 input)
pub fn action10_input<E: BmInputEngine>(e: &mut E, p: &BmInputParams) {
    e.pre_step();
    if e.blade_allowed() {
        e.start_blade();
        return;
    }
    if e.parry() || e.attack_input() {
        return;
    }
    if e.wall_action() == 5 && p.free_run_cooldown <= 0.0 {
        e.start_free_run();
    }
}

/// Original: 0x00BC15F0 (Raiden: input 0xC5)
pub fn input_c5<E: BmInputEngine>(e: &mut E, p: &BmInputParams) {
    e.step(TICK);
    if p.phase == 0 {
        return;
    }
    if e.motion_flag0() && e.action_tail() {
        return;
    }
    e.parry();
}

/// Original: 0x00BC1D10 (Raiden: input 0xDC)
pub fn input_dc<E: BmInputEngine>(e: &mut E) {
    if !e.held_process() {
        // The exe's branch falls through into the second leave too: a lost
        // handle calls `vtable+0x388(0)` twice.
        e.leave();
        e.leave();
    } else if !e.held_object() {
        e.leave();
    }
    if e.motion_flag0() {
        e.action_tail();
    }
}

/// The `+0x7D0` work object [`input_46`] reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work46 {
    /// The RTTI cast to type `DAT_01BE9EF4` (`0x00DD6D80`) succeeds.
    pub is_type: bool,
    /// Word `0xCB` (`+0x32C`).
    pub w_32c: u32,
}

/// Original: 0x00BC3FA0 (Raiden: input 0x46)
pub fn input_46<E: BmInputEngine>(e: &mut E, phase: u32, work: Option<&mut Work46>) {
    if phase == 0 {
        return;
    }
    let Some(w) = work else { return };
    if w.is_type && w.w_32c != 0 {
        w.w_32c = 0;
        e.event_qte_return();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Clone, Copy)]
    enum C {
        Clear,
        Step,
        Pre,
        Forced,
        BladeOk,
        Blade,
        Tail,
        Mode(u32),
        Action(u32),
        Parry,
        Attack,
        Wall,
        FreeRun,
        Motion,
        Proc,
        Obj,
        Leave,
        Qte,
    }

    #[derive(Default)]
    struct Eng {
        log: Vec<C>,
        forced: bool,
        blade: bool,
        tail: bool,
        modes: Vec<u32>,
        parry: bool,
        attack: bool,
        wall: u32,
        motion: bool,
        proc_: bool,
        obj: bool,
    }

    impl BmInputEngine for Eng {
        fn clear_2644(&mut self) {
            self.log.push(C::Clear)
        }
        fn step(&mut self, dt: f32) {
            assert_eq!(dt, TICK);
            self.log.push(C::Step)
        }
        fn pre_step(&mut self) {
            self.log.push(C::Pre)
        }
        fn forced_event(&mut self) -> bool {
            self.log.push(C::Forced);
            self.forced
        }
        fn blade_allowed(&mut self) -> bool {
            self.log.push(C::BladeOk);
            self.blade
        }
        fn start_blade(&mut self) {
            self.log.push(C::Blade)
        }
        fn action_tail(&mut self) -> bool {
            self.log.push(C::Tail);
            self.tail
        }
        fn mode_flag(&mut self, n: u32) -> bool {
            self.log.push(C::Mode(n));
            self.modes.contains(&n)
        }
        fn change_action(&mut self, id: u32) {
            self.log.push(C::Action(id))
        }
        fn parry(&mut self) -> bool {
            self.log.push(C::Parry);
            self.parry
        }
        fn attack_input(&mut self) -> bool {
            self.log.push(C::Attack);
            self.attack
        }
        fn wall_action(&mut self) -> u32 {
            self.log.push(C::Wall);
            self.wall
        }
        fn start_free_run(&mut self) {
            self.log.push(C::FreeRun)
        }
        fn motion_flag0(&mut self) -> bool {
            self.log.push(C::Motion);
            self.motion
        }
        fn held_process(&mut self) -> bool {
            self.log.push(C::Proc);
            self.proc_
        }
        fn held_object(&mut self) -> bool {
            self.log.push(C::Obj);
            self.obj
        }
        fn leave(&mut self) {
            self.log.push(C::Leave)
        }
        fn event_qte_return(&mut self) {
            self.log.push(C::Qte)
        }
    }

    fn a1(e: &mut Eng, len2: f32) -> Vec<C> {
        let p = BmInputParams { stick_len2: len2, ..Default::default() };
        action1_input(e, &p);
        e.log.clone()
    }

    #[test]
    fn action1_forced_and_blade_first() {
        let mut e = Eng { forced: true, blade: true, ..Default::default() };
        assert_eq!(a1(&mut e, 0.0), [C::Clear, C::Step, C::Forced, C::Action(0x21)]);
        let mut e = Eng { blade: true, ..Default::default() };
        assert_eq!(a1(&mut e, 0.0), [C::Clear, C::Step, C::Forced, C::BladeOk, C::Blade]);
    }

    #[test]
    fn action1_light_attack_skips_tail() {
        let mut e = Eng::default();
        let p = BmInputParams { light_buffer: 1, stick_len2: 1e6, ..Default::default() };
        action1_input(&mut e, &p);
        assert_eq!(*e.log.last().unwrap(), C::Action(0x78));
        assert!(!e.log.contains(&C::Tail));
    }

    #[test]
    fn action1_walk_run_thresholds() {
        // At or below 300²: nothing.
        let mut e = Eng::default();
        assert_eq!(*a1(&mut e, WALK_LEN2).last().unwrap(), C::Tail);
        // Walk.
        let mut e = Eng::default();
        assert_eq!(*a1(&mut e, 100_000.0).last().unwrap(), C::Action(2));
        // Run past 900².
        let mut e = Eng::default();
        let log = a1(&mut e, 1e6);
        assert_eq!(&log[log.len() - 3..], [C::Mode(7), C::Mode(0x1B), C::Action(3)]);
        // Flag 7 keeps a walk and skips the 0x1B query.
        let mut e = Eng { modes: vec![7], ..Default::default() };
        let log = a1(&mut e, 1e6);
        assert_eq!(&log[log.len() - 2..], [C::Mode(7), C::Action(2)]);
        let mut e = Eng { modes: vec![0x1B], ..Default::default() };
        assert_eq!(*a1(&mut e, 1e6).last().unwrap(), C::Action(2));
        // A taken tail action ends it.
        let mut e = Eng { tail: true, ..Default::default() };
        assert_eq!(*a1(&mut e, 1e6).last().unwrap(), C::Tail);
    }

    #[test]
    fn action10_order_and_free_run() {
        let mut e = Eng { wall: 5, ..Default::default() };
        action10_input(&mut e, &BmInputParams::default());
        assert_eq!(e.log, [C::Pre, C::BladeOk, C::Parry, C::Attack, C::Wall, C::FreeRun]);
        let mut e = Eng { wall: 5, ..Default::default() };
        let p = BmInputParams { free_run_cooldown: 0.5, ..Default::default() };
        action10_input(&mut e, &p);
        assert!(!e.log.contains(&C::FreeRun));
        let mut e = Eng { wall: 5, parry: true, ..Default::default() };
        action10_input(&mut e, &BmInputParams::default());
        assert_eq!(e.log, [C::Pre, C::BladeOk, C::Parry]);
        let mut e = Eng { blade: true, ..Default::default() };
        action10_input(&mut e, &BmInputParams::default());
        assert_eq!(e.log, [C::Pre, C::BladeOk, C::Blade]);
    }

    #[test]
    fn input_c5_paths() {
        let mut e = Eng::default();
        input_c5(&mut e, &BmInputParams::default());
        assert_eq!(e.log, [C::Step]);
        let p = BmInputParams { phase: 1, ..Default::default() };
        let mut e = Eng::default();
        input_c5(&mut e, &p);
        assert_eq!(e.log, [C::Step, C::Motion, C::Parry]);
        let mut e = Eng { motion: true, tail: true, ..Default::default() };
        input_c5(&mut e, &p);
        assert_eq!(e.log, [C::Step, C::Motion, C::Tail]);
        let mut e = Eng { motion: true, ..Default::default() };
        input_c5(&mut e, &p);
        assert_eq!(e.log, [C::Step, C::Motion, C::Tail, C::Parry]);
    }

    #[test]
    fn input_dc_leaves() {
        let mut e = Eng::default();
        input_dc(&mut e);
        assert_eq!(e.log, [C::Proc, C::Leave, C::Leave, C::Motion]);
        let mut e = Eng { proc_: true, ..Default::default() };
        input_dc(&mut e);
        assert_eq!(e.log, [C::Proc, C::Obj, C::Leave, C::Motion]);
        let mut e = Eng { proc_: true, obj: true, motion: true, ..Default::default() };
        input_dc(&mut e);
        assert_eq!(e.log, [C::Proc, C::Obj, C::Motion, C::Tail]);
    }

    #[test]
    fn input_46_clears_word_once() {
        let mut e = Eng::default();
        let mut w = Work46 { is_type: true, w_32c: 7 };
        input_46(&mut e, 0, Some(&mut w));
        assert_eq!(w.w_32c, 7);
        input_46(&mut e, 2, Some(&mut w));
        assert_eq!(w.w_32c, 0);
        input_46(&mut e, 2, Some(&mut w));
        assert_eq!(e.log, [C::Qte]);
        let mut w = Work46 { is_type: false, w_32c: 7 };
        input_46(&mut e, 2, Some(&mut w));
        input_46(&mut e, 2, None);
        assert_eq!(e.log, [C::Qte]);
    }
}
