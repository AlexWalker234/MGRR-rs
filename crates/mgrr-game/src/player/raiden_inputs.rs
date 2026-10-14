//! Raiden input handlers (actions 0xAD, 0xAE, 0xB1, 0xB2), the button-condition table, the
//! grab start, and the small setup/teardown helpers around `0x00B8EF50`..`0x00B91780`.
//! Engine calls come back as values in a result; offsets are byte offsets on the Raiden actor.

use crate::player::controller::wrap_angle;

/// What the shared tail of a handler asks the engine to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTail {
    None,
    /// `0x00B7E090(0)`: enter Blade Mode (the handler returns right after).
    BladeMode,
    /// `0x00B86B00(a, b, c, d)`: the attack chooser.
    Attack([u8; 4]),
}

/// Results of the engine queries the handlers make.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputQueries {
    /// `0x00A8C760(0)`: button 0 held.
    pub button0: bool,
    /// `vtable +0x320(1/60)` returned non-zero (step done).
    pub step_done: bool,
    /// `0x00B8CD60`: parry.
    pub parry: bool,
    /// `0x00B89F30`: Blade Mode request.
    pub blade_request: bool,
    /// `0x00A8C760(1)`: button 1 held.
    pub button1: bool,
}

/// Fields of the actor the hold-time handlers read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldState {
    /// `+0x61C` phase.
    pub phase: i32,
    /// `+0xFDC` hold time.
    pub hold: f32,
    /// `+0xCF8` button mask.
    pub mask_cf8: u32,
    /// `+0xE24` held buttons.
    pub held_e24: u32,
    /// `+0x910` frame dt.
    pub dt: f32,
    /// `+0x764` proxy's `+0x120` air frames.
    pub air_frames: i32,
}

/// Result of an input handler.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputOut {
    /// `+0xB78`: 1, or 0 while button 0 is held.
    pub flag_b78: u32,
    /// `vtable +0x1D4(1)` was called.
    pub wide_set: bool,
    pub phase: i32,
    pub hold: f32,
    /// Action change `(id, sub)` via `0x00A8CAF0(id, sub, 0, 0)`.
    pub action: Option<(u32, u32)>,
    /// `+0x2C5C` = 20.0 was written (together with action 4).
    pub jump_speed_set: bool,
    pub tail: InputTail,
    /// The handler returned before its tail.
    pub early_return: bool,
}

impl Default for InputTail {
    fn default() -> Self {
        InputTail::None
    }
}

fn hold_update(s: &HoldState) -> f32 {
    if s.held_e24 & s.mask_cf8 == 0 {
        0.0
    } else {
        s.dt + s.hold
    }
}

fn tail(q: &InputQueries, args: [u8; 4], o: &mut InputOut) {
    if o.phase != 0 && !q.parry {
        if q.blade_request {
            o.tail = InputTail::BladeMode;
            o.early_return = true;
        } else if q.button1 {
            o.tail = InputTail::Attack(args);
        }
    }
}

fn begin(q: &InputQueries, s: &HoldState) -> InputOut {
    InputOut {
        flag_b78: if q.button0 { 0 } else { 1 },
        wide_set: true,
        phase: s.phase,
        hold: s.hold,
        ..Default::default()
    }
}

/// Original: 0x00B8EF50 (input handler for action 0xAD)
pub fn input_ad(s: &HoldState, q: &InputQueries) -> InputOut {
    let mut o = begin(q, s);
    if s.phase == 3 {
        if s.air_frames > 0x3C {
            o.action = Some((4, 0));
            o.jump_speed_set = true;
        }
        if q.step_done {
            o.phase = s.phase + 1;
            o.early_return = true;
            return o;
        }
    }
    o.hold = hold_update(s);
    tail(q, [1, 1, 1, 1], &mut o);
    o
}

/// Original: 0x00B8F060 (input handler for action 0xAE)
pub fn input_ae(s: &HoldState, q: &InputQueries) -> InputOut {
    let mut o = begin(q, s);
    o.hold = hold_update(s);
    if o.hold == 0.0 {
        if s.phase == 1 {
            o.action = Some((0xAD, 2));
            o.early_return = true;
            return o;
        }
        if s.phase == 3 {
            o.phase = 4;
        }
    }
    if o.phase == 7 {
        if s.air_frames > 0x78 {
            o.action = Some((4, 0));
            o.jump_speed_set = true;
        }
        if q.step_done {
            o.phase += 1;
            o.early_return = true;
            return o;
        }
    }
    tail(q, [1, 1, 1, 1], &mut o);
    o
}

/// Original: 0x00B90A20 (input handler for action 0xB1)
pub fn input_b1(q: &InputQueries) -> InputOut {
    let mut o = begin(q, &HoldState::default());
    if !q.parry {
        if q.step_done {
            o.action = Some((0xC, 0));
            o.early_return = true;
        } else if q.button1 {
            o.tail = InputTail::Attack([1, 0, 1, 1]);
        }
    }
    o
}

/// Result of [`input_b2`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputB2Out {
    pub base: InputOut,
    /// `+0x894` = 0.3 was written.
    pub set_894: bool,
}

/// Original: 0x00B90AB0 (input handler for action 0xB2)
///
/// `attack_ok` is the return value of `0x00B86B00(1, 1, 1, 1)`; `flag_27c0` is `+0x27C0`.
pub fn input_b2(q: &InputQueries, attack_ok: bool, flag_27c0: bool) -> InputB2Out {
    let mut o = begin(q, &HoldState::default());
    if q.step_done {
        o.action = Some((0xC, 0));
        o.early_return = true;
        return InputB2Out { base: o, set_894: false };
    }
    if q.parry {
        return InputB2Out { base: o, set_894: false };
    }
    if q.button1 {
        o.tail = InputTail::Attack([1, 1, 1, 1]);
        if attack_ok {
            return InputB2Out { base: o, set_894: false };
        }
    }
    InputB2Out { base: o, set_894: flag_27c0 }
}

/// Fields read by the button-condition table.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonCond {
    pub mask_cf8: u32,
    pub mask_cfc: u32,
    pub held_e50: u32,
    pub held_e4c: u32,
    pub held_e24: u32,
    pub pushed_e30: u32,
    pub counter_f5c: i32,
    pub counter_f60: i32,
    /// `+0xD28` squared stick.
    pub stick_sq_d28: f32,
    pub f_2580: u32,
    pub f_e74: u32,
    /// `DAT_01BEA094`.
    pub g_flags_94: u32,
}

/// Original: 0x00B90770 (button-condition table)
///
/// `has_target` is the `param_3` argument. The angle computed for kind 6 is discarded by the
/// original, so only `+0x2580` matters.
pub fn button_condition(c: &ButtonCond, kind: u32, has_target: bool) -> bool {
    match kind {
        0 => {
            c.held_e50 & c.mask_cf8 != 0
                && c.held_e4c & c.mask_cf8 != 0
                && c.counter_f60 <= 14
                && c.counter_f5c <= 14
        }
        1 | 4 | 5 => c.mask_cf8 & c.held_e50 != 0 && c.counter_f5c <= 14,
        2 => c.mask_cf8 & c.held_e24 != 0,
        3 => c.mask_cf8 & c.held_e24 != 0 && c.stick_sq_d28 > 90000.0,
        6 => has_target && c.f_2580 != 0,
        7 => c.mask_cfc & c.pushed_e30 != 0,
        8 => c.g_flags_94 & 0x8000_0000 == 0 && c.f_e74 != 0,
        9 => c.f_e74 != 0,
        _ => false,
    }
}

/// Original: 0x00B90920 (grab start: enters action 0x60 and calls 0x00B8A620 when true)
///
/// `handle_alive` is `0x00A81330() != 0` (queried twice, same value); `target_f34` is the held
/// target's `+0x34`.
pub fn grab_start(
    g_flags_94: u32,
    mask_cfc: u32,
    pushed_e30: u32,
    target_12b4: u32,
    handle_alive: bool,
    target_f34: u32,
) -> bool {
    g_flags_94 & 0x2000_0000 == 0
        && mask_cfc & pushed_e30 != 0
        && target_12b4 != 0
        && handle_alive
        && target_f34 != 0
}

/// Original: 0x00B8F1B0 (weapon-usable check used by the custom-weapon attack)
///
/// `costume_word` is `DAT_01BEA010` (signed remainder by 4); `ctrl_kind` is the controller's
/// vtable `+0x6C` result; `weapon_valid` is `0x0094E5E0(0x00B7F840())`; `f940`/`f980` are
/// `0x00B7F940` / `0x00B7F980`.
pub fn weapon_usable(
    costume_word: i32,
    ctrl_kind: i32,
    weapon_valid: bool,
    f940: bool,
    f980: bool,
) -> bool {
    if costume_word % 4 == 1 || ctrl_kind == 8 || ctrl_kind == 9 {
        return true;
    }
    weapon_valid && (f940 || f980)
}

/// Inputs of [`wing_toggle`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WingIn {
    /// Held object exists (`0x00A81330` and `0x00A7C8A0` both non-null).
    pub object_ok: bool,
    /// `+0x27A4` timer.
    pub timer_27a4: f32,
    /// `+0x910` dt.
    pub dt: f32,
    /// `0x00A8C760(0x24)`.
    pub button_24: bool,
    /// `0x00A8C760(0x25)`.
    pub button_25: bool,
    /// `+0x27A8` state (0 idle, 1 wing out).
    pub state_27a8: i32,
    /// `0x00AD0020(0x31002, ..)` returned an effect.
    pub wing_spawned: bool,
    /// `0x00A81330() != 0` in the release branch.
    pub handle_alive: bool,
}

/// Result of [`wing_toggle`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WingOut {
    pub timer_27a4: f32,
    pub state_27a8: i32,
    /// Set bit 0 of the flags of every `wo1001_` part (hide).
    pub hide_wo1001: bool,
    /// Clear bit 0 of the flags of every `wo1001_` part (show).
    pub show_wo1001: bool,
    /// Spawn the effect `0x31002` (id 0x700, at the actor's `+0x4F0`).
    pub spawn_wing: bool,
    /// Clear bit 0 on the spawned effect's `wing` parts, then `0x00A7C7F0` / `0x00A7C960`.
    pub show_wing_parts: bool,
    /// State went back to 0: `0x00A805F0` (when `handle_alive`) then `0x00A7C950`.
    pub release_wing: bool,
}

/// Original: 0x00B8F340 (wing / `wo1001_` part visibility toggle)
pub fn wing_toggle(i: &WingIn) -> WingOut {
    let mut o = WingOut {
        timer_27a4: i.timer_27a4,
        state_27a8: i.state_27a8,
        ..Default::default()
    };
    if !i.object_ok {
        return o;
    }
    o.hide_wo1001 = true;
    if o.timer_27a4 > 0.0 {
        o.timer_27a4 -= i.dt;
    }
    if o.timer_27a4 > 0.0 || i.button_24 {
        o.show_wo1001 = true;
    }
    if o.state_27a8 == 0 {
        if i.button_25 {
            o.state_27a8 = 1;
            o.spawn_wing = true;
            o.show_wing_parts = i.wing_spawned;
        }
    } else if o.state_27a8 == 1 && !i.button_25 {
        o.state_27a8 = 0;
        o.release_wing = true;
    }
    o
}

/// Result of [`zangeki_idle_enter`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZangekiIdleEnter {
    /// `+0x3F80` = 1.
    pub f_3f80: u32,
    /// `+0x3EE0` = 0.
    pub f_3ee0: u32,
    /// Action `0x3D` with sub 0.
    pub action: (u32, u32),
    /// `+0x3EC0` vector (x, y, z), also stored at `+0x3ED0`.
    pub vec_3ec0: [f32; 3],
    pub vec_3ed0: [f32; 3],
    /// `0x00B893E0(&+0x3EC0, 1)`.
    pub call_b893e0: bool,
}

/// Original: 0x00B8FB40 (enter the Zangeki idle action 0x3D)
pub fn zangeki_idle_enter() -> ZangekiIdleEnter {
    ZangekiIdleEnter {
        f_3f80: 1,
        f_3ee0: 0,
        action: (0x3D, 0),
        vec_3ec0: [0.0, 1.0, 0.0],
        vec_3ed0: [0.0, 1.0, 0.0],
        call_b893e0: true,
    }
}

/// Original: 0x00B8FC60 (held object's `+0x4E4`, or 1 when there is none)
pub fn held_object_flag(obj_4e4: Option<u32>) -> u32 {
    obj_4e4.unwrap_or(1)
}

/// Result of [`zangeki_exit_flags`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZangekiExit {
    /// `+0x26D4` = 0.
    pub f_26d4: u32,
    /// `vtable +0x220(10.0)`.
    pub vtable_220_arg: f32,
    /// `0x00DB3E80(5.0, 0, &DAT_01BEA1D0)`.
    pub db3e80_arg: f32,
    /// `+0x3F94` = 0.
    pub f_3f94: u32,
    pub g_flags_90: u32,
    pub g_flags_94: u32,
    /// `+0x764` proxy present: `0x008E6C60(0)`, `0x008E0AE0(0)`, `0x008E0AF0(0)`.
    pub reset_proxy: bool,
    /// `0x00A6DD90()` object's vtable `+0x44(0)`.
    pub call_a6dd90_44: bool,
}

/// Original: 0x00B8FDA0 (Zangeki exit: reset slots and set global flags)
pub fn zangeki_exit_flags(g_flags_90: u32, g_flags_94: u32, has_proxy_764: bool) -> ZangekiExit {
    ZangekiExit {
        f_26d4: 0,
        vtable_220_arg: 10.0,
        db3e80_arg: 5.0,
        f_3f94: 0,
        g_flags_90: g_flags_90 | 0xC000,
        g_flags_94: g_flags_94 | 0x100,
        reset_proxy: has_proxy_764,
        call_a6dd90_44: true,
    }
}

/// Original: 0x00B8FE40 (per-candidate test: does an entity of type 10 count as a target)
///
/// `pos`/`entity_pos` are x,y,z; the actor position is lifted by 1.0 on y. `heading_to` is
/// `0x00A8EC30(entity_pos)`, `facing_yaw` the yaw read from the vtable `+0x84` result and
/// `yaw_offset` the `param_2` argument. Both `range_check` and `angle_check` are the
/// `param_3` / `param_4` flags. True means the entity is accepted (action `0x00A7C960`).
pub fn zangeki_candidate_ok(
    pos: [f32; 3],
    entity_pos: [f32; 3],
    range_check: bool,
    angle_check: bool,
    heading_to: f32,
    facing_yaw: f32,
    yaw_offset: f32,
) -> bool {
    if range_check {
        let dx = entity_pos[0] - pos[0];
        let dy = entity_pos[1] - (pos[1] + 1.0);
        let dz = entity_pos[2] - pos[2];
        if dx * dx + dy * dy + dz * dz > 144.0 {
            return false;
        }
    }
    if angle_check {
        let d = wrap_angle(heading_to - (facing_yaw - yaw_offset));
        if d.abs() > 1.221_730_5 {
            return false;
        }
    }
    true
}

/// Fields written by [`zangeki_init`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZangekiInit {
    pub f_a4c: u32,
    pub f_a48: u32,
    pub f_bd0: u32,
    pub f_a64: u32,
    pub f_a6c: u32,
    pub f_a68: u32,
    /// u16 at `+0xA70`.
    pub h_a70: u16,
    pub or_aec: u32,
    pub or_af0: u32,
    pub f_a60: u32,
    /// u16 at `+0xAE4`.
    pub h_ae4: u16,
}

/// Original: 0x00B8FF70 (Zangeki setup; None when `0x00B804F0` or `0x00AA4980` fail)
pub fn zangeki_init(ok_b804f0: bool, ok_aa4980: bool) -> Option<ZangekiInit> {
    if !(ok_b804f0 && ok_aa4980) {
        return None;
    }
    Some(ZangekiInit {
        f_a4c: 0,
        f_a48: 0,
        f_bd0: 0,
        f_a64: 3,
        f_a6c: 0x1E,
        f_a68: 0x96,
        h_a70: 0xA00,
        or_aec: 0x4000_0000,
        or_af0: 0x800,
        f_a60: 0x5F,
        h_ae4: 2,
    })
}

/// Inputs of [`cut_state_step`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutIn {
    /// `+0x61C` phase.
    pub phase: i32,
    /// `+0xDCC` timer.
    pub timer: f32,
    /// `+0xB74` dt.
    pub dt: f32,
    /// Held object (`0x00A81330` / `0x00A7C8A0`) exists.
    pub object_ok: bool,
    /// Proxy (`vtable +4` type check via `0x00DD6D80`) exists.
    pub proxy_ok: bool,
    /// Object `+0x4E4 == 0`.
    pub object_4e4_zero: bool,
    /// Object byte `+0x4C0` bit 0.
    pub object_bit0: bool,
    /// Proxy `+0x4E4 == 0`.
    pub proxy_4e4_zero: bool,
    /// Proxy vtable `+0x1FC()` returned 0.
    pub proxy_1fc_zero: bool,
    /// `0x00416910(6) == 0`.
    pub f416910_zero: bool,
}

/// Outcome of [`cut_state_step`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CutOut {
    /// Phase is neither 0 nor 1: nothing happens.
    Idle,
    /// Attach: multiply the matrices and call the object's vtable `+0x18C`.
    Attach { phase: i32, timer: f32, first_frame: bool },
    /// Leave through action `(1, 4)`.
    Leave { phase: i32, timer: f32, first_frame: bool },
}

/// Original: 0x00B90050 (hold-and-attach step: 180 s timer, falls out to action 1/4)
///
/// On the first frame (phase 0) the original also runs `0x00A8D280` and `0x00A9DD90(+0xA60)`
/// and sets the timer to 180.0.
pub fn cut_state_step(i: &CutIn) -> CutOut {
    let mut phase = i.phase;
    let mut timer = i.timer;
    let mut first_frame = false;
    if phase == 0 {
        phase = 1;
        timer = 180.0;
        first_frame = true;
    } else if phase != 1 {
        return CutOut::Idle;
    }
    if i.object_ok && i.proxy_ok {
        timer -= i.dt;
        if i.object_4e4_zero
            && i.object_bit0
            && timer >= 0.0
            && i.proxy_4e4_zero
            && i.proxy_1fc_zero
            && i.f416910_zero
        {
            return CutOut::Attach { phase, timer, first_frame };
        }
    }
    CutOut::Leave { phase, timer, first_frame }
}

/// Original: 0x00B901D0 (partial: only the flag part is expressed)
///
/// Returns `(+0xA71 byte, new +0xAEC)` for `+0xA40`.
pub fn pair_flag_setup(f_a40: u32, aec: u32) -> (u8, u32) {
    if f_a40 == 0 {
        (3, aec & 0xFFFD_FFFF)
    } else {
        (10, aec | 0x2_0000)
    }
}

/// Result of [`exit_refcount`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitRefcount {
    pub counter: i32,
    /// Call `0x00DD7320`.
    pub call_dd7320: bool,
}

/// Original: 0x00B90990 (tail of an exit: drops the thread-local counter)
///
/// The fixed part is `+0x111C = 0`, `0x004066F0`, `0x00A7C950`, `0x00901540(0x1F)` and
/// `0x0112C440(1.0)`; the counter is the TLS slot at offset 4, skipped when `DAT_01885D68 == 1`.
pub fn exit_refcount(counter: i32, g_885d68: i32, g_b35fac: u32, g_885db8: u32) -> ExitRefcount {
    if g_885d68 == 1 {
        return ExitRefcount { counter, call_dd7320: false };
    }
    let c = counter - 1;
    ExitRefcount { counter: c, call_dd7320: c == 0 && g_b35fac != 0 && g_885db8 == 0 }
}

/// Original: 0x00B91780 (state destructor hook)
///
/// Returns the argument of `0x005CA1A0` when it is called (`field_528 == 0`); the base
/// destructor `0x00D82220` runs either way.
pub fn state_release_hook(
    field_20: u32,
    object_ok: bool,
    type_ok: bool,
    field_528: u32,
) -> Option<bool> {
    if field_20 == 0 && object_ok && type_ok {
        Some(field_528 == 0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q() -> InputQueries {
        InputQueries::default()
    }

    #[test]
    fn ad_phase3_jump_and_advance() {
        let s = HoldState { phase: 3, air_frames: 0x3D, ..Default::default() };
        let o = input_ad(&s, &InputQueries { step_done: true, ..q() });
        assert_eq!(o.action, Some((4, 0)));
        assert!(o.jump_speed_set && o.early_return);
        assert_eq!(o.phase, 4);
        assert_eq!(o.flag_b78, 1);
    }

    #[test]
    fn ad_hold_and_tail() {
        let s = HoldState { phase: 1, hold: 0.5, mask_cf8: 1, held_e24: 1, dt: 0.25, ..Default::default() };
        let o = input_ad(&s, &InputQueries { button1: true, ..q() });
        assert_eq!(o.hold, 0.75);
        assert_eq!(o.tail, InputTail::Attack([1, 1, 1, 1]));
        let o = input_ad(&s, &InputQueries { blade_request: true, button1: true, ..q() });
        assert_eq!(o.tail, InputTail::BladeMode);
        let o = input_ad(&s, &InputQueries { parry: true, button1: true, ..q() });
        assert_eq!(o.tail, InputTail::None);
    }

    #[test]
    fn ae_release_and_phase_rules() {
        let s = HoldState { phase: 1, ..Default::default() };
        assert_eq!(input_ae(&s, &q()).action, Some((0xAD, 2)));
        let s = HoldState { phase: 3, ..Default::default() };
        let o = input_ae(&s, &InputQueries { button1: true, ..q() });
        assert_eq!(o.phase, 4);
        assert_eq!(o.tail, InputTail::Attack([1, 1, 1, 1]));
        let s = HoldState { phase: 7, air_frames: 0x79, mask_cf8: 1, held_e24: 1, dt: 1.0, ..Default::default() };
        let o = input_ae(&s, &InputQueries { step_done: true, button0: true, ..q() });
        assert_eq!((o.phase, o.action, o.flag_b78), (8, Some((4, 0)), 0));
    }

    #[test]
    fn b1_b2() {
        assert_eq!(input_b1(&InputQueries { step_done: true, ..q() }).action, Some((0xC, 0)));
        assert_eq!(
            input_b1(&InputQueries { button1: true, ..q() }).tail,
            InputTail::Attack([1, 0, 1, 1])
        );
        let o = input_b2(&InputQueries { step_done: true, parry: true, ..q() }, false, true);
        assert_eq!(o.base.action, Some((0xC, 0)));
        assert!(!o.set_894);
        assert!(input_b2(&q(), false, true).set_894);
        assert!(!input_b2(&InputQueries { button1: true, ..q() }, true, true).set_894);
        assert!(input_b2(&InputQueries { button1: true, ..q() }, false, true).set_894);
        assert!(!input_b2(&InputQueries { parry: true, ..q() }, false, true).set_894);
    }

    #[test]
    fn conditions() {
        let c = ButtonCond {
            mask_cf8: 4,
            mask_cfc: 2,
            held_e50: 4,
            held_e4c: 4,
            held_e24: 4,
            pushed_e30: 2,
            counter_f5c: 14,
            counter_f60: 14,
            stick_sq_d28: 90001.0,
            f_2580: 1,
            f_e74: 1,
            g_flags_94: 0,
        };
        for k in 0..=9 {
            assert!(button_condition(&c, k, true), "kind {k}");
        }
        assert!(!button_condition(&c, 6, false));
        assert!(!button_condition(&ButtonCond { counter_f5c: 15, ..c }, 1, true));
        assert!(!button_condition(&ButtonCond { g_flags_94: 0x8000_0000, ..c }, 8, true));
        assert!(button_condition(&ButtonCond { g_flags_94: 0x8000_0000, ..c }, 9, true));
        assert!(!button_condition(&c, 10, true));
    }

    #[test]
    fn grab_and_weapon() {
        assert!(grab_start(0, 2, 2, 5, true, 1));
        assert!(!grab_start(0x2000_0000, 2, 2, 5, true, 1));
        assert!(!grab_start(0, 2, 2, 5, true, 0));
        assert!(weapon_usable(5, 0, false, false, false));
        assert!(weapon_usable(0, 9, false, false, false));
        assert!(!weapon_usable(0, 0, true, false, false));
        assert!(weapon_usable(0, 0, true, false, true));
        assert!(!weapon_usable(-3, 0, false, true, true));
    }

    #[test]
    fn wing() {
        let base = WingIn { object_ok: true, ..Default::default() };
        let o = wing_toggle(&WingIn { button_25: true, wing_spawned: true, ..base });
        assert!(o.hide_wo1001 && o.spawn_wing && o.show_wing_parts && !o.show_wo1001);
        assert_eq!(o.state_27a8, 1);
        let o = wing_toggle(&WingIn { state_27a8: 1, timer_27a4: 1.0, dt: 0.25, ..base });
        assert!(o.release_wing && o.show_wo1001);
        assert_eq!((o.state_27a8, o.timer_27a4), (0, 0.75));
        assert_eq!(wing_toggle(&WingIn::default()), WingOut::default());
    }

    #[test]
    fn small_helpers() {
        assert_eq!(zangeki_idle_enter().action, (0x3D, 0));
        assert_eq!(held_object_flag(None), 1);
        assert_eq!(held_object_flag(Some(0)), 0);
        let e = zangeki_exit_flags(1, 2, true);
        assert_eq!((e.g_flags_90, e.g_flags_94), (0xC001, 0x102));
        assert!(zangeki_init(true, false).is_none());
        assert_eq!(zangeki_init(true, true).unwrap().f_a60, 0x5F);
        assert_eq!(pair_flag_setup(0, 0x2_0000), (3, 0));
        assert_eq!(pair_flag_setup(1, 0), (10, 0x2_0000));
        assert_eq!(
            exit_refcount(1, 0, 1, 0),
            ExitRefcount { counter: 0, call_dd7320: true }
        );
        assert!(!exit_refcount(1, 1, 1, 0).call_dd7320);
        assert_eq!(state_release_hook(0, true, true, 0), Some(true));
        assert_eq!(state_release_hook(1, true, true, 0), None);
    }

    #[test]
    fn candidate_and_cut() {
        let p = [0.0, 0.0, 0.0];
        assert!(zangeki_candidate_ok(p, [0.0, 1.0, 12.0], true, false, 0.0, 0.0, 0.0));
        assert!(!zangeki_candidate_ok(p, [0.0, 1.0, 12.1], true, false, 0.0, 0.0, 0.0));
        assert!(!zangeki_candidate_ok(p, p, false, true, 2.0, 0.0, 0.0));
        let i = CutIn {
            phase: 1,
            timer: 1.0,
            dt: 0.5,
            object_ok: true,
            proxy_ok: true,
            object_4e4_zero: true,
            object_bit0: true,
            proxy_4e4_zero: true,
            proxy_1fc_zero: true,
            f416910_zero: true,
        };
        assert!(matches!(cut_state_step(&i), CutOut::Attach { timer, .. } if timer == 0.5));
        assert!(matches!(cut_state_step(&CutIn { dt: 2.0, ..i }), CutOut::Leave { .. }));
        assert!(matches!(
            cut_state_step(&CutIn { phase: 0, ..i }),
            CutOut::Attach { first_frame: true, .. }
        ));
        assert_eq!(cut_state_step(&CutIn { phase: 2, ..i }), CutOut::Idle);
    }
}
