//! Batch 10 Raiden rows: input deciders, state choosers, the message -> action table,
//! forced actions, camera helpers, light-group scales and small shared helpers.
//!
//! Same style as `raiden_inputs.rs`: engine calls come in as query structs, decisions go
//! out as enums / output structs. Offsets are byte offsets on the Raiden actor.
#![allow(dead_code)]

use crate::player::controller::wrap_angle;

// ---------------------------------------------------------------------------------------
// Shared query / result types
// ---------------------------------------------------------------------------------------

/// `DAT_01BEA090` bit that blocks Blade Mode entry.
pub const GFLAG_BLADE_LOCK: u32 = 0x8000;
/// `DAT_01BEA090` bit 0x10 (no-ninja-run / restricted mode).
pub const GFLAG_10: u32 = 0x10;
/// `DAT_01BEA090` bit 0x0100_0000 (blocks the long dash, action 3).
pub const GFLAG_1000000: u32 = 0x0100_0000;

/// What an input handler tells the caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum B10Tail {
    /// Nothing; fall through.
    None,
    /// `0x00A8CAF0(action, sub, 0, 0)`.
    SetAction { action: u32, sub: u32 },
    /// `0x00B7E090(0)`; `call_da0f50` is the `0x00DA0F50(0,0,0)` call made first when
    /// `+0x27D0 & 1` is clear.
    BladeMode { call_da0f50: bool },
    /// An attack chooser / mode handler picked something (return value non-zero).
    Chosen,
    /// Call the idle handler `0x00C0EB60`.
    Idle,
}

/// Engine answers the input handlers read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B10Queries {
    /// `0x00A8C760(n)` for n = 0, 1, 0xB, 0x11, 0x12, 0x17, 0x1C.
    pub btn0: bool,
    pub btn1: bool,
    pub btn_b: bool,
    pub btn_11: bool,
    pub btn_12: bool,
    pub btn_17: bool,
    pub btn_1c: bool,
    /// `vtable +0x320(1/60)` returned non-zero.
    pub step_done: bool,
    /// `0x00B8CD60` common input returned non-zero.
    pub common_input: bool,
    /// `0x00B89E20` Blade Mode allowed.
    pub blade_allowed: bool,
    /// `0x00B89F30` Blade Mode check.
    pub blade_check: bool,
    /// `0x00B94500(..)` / `0x00C0CC20` etc. returned non-zero.
    pub chooser: bool,
    /// `0x00B80980`.
    pub b80980: bool,
    /// `0x00C070A0`.
    pub c070a0: bool,
    /// `vtable +0x34C`.
    pub vt34c: bool,
    /// `0x00A81330` lock-on target exists.
    pub target: bool,
    /// `0x00A7C8A0` target object non-null.
    pub target_obj: bool,
}

/// `+0xB78` written by every "button 0 held" opener: 0 when held, else 1.
pub fn b78_from_button0(btn0: bool) -> u32 {
    if btn0 {
        0
    } else {
        1
    }
}

/// The shared Blade Mode gate:
/// `!(G & 0x8000) && (btn 0x17 || btn 1 || +0x341C > 0) && 0x00B89E20()`.
pub fn blade_gate(gflags: u32, q: &B10Queries, f341c: f32) -> bool {
    gflags & GFLAG_BLADE_LOCK == 0 && (q.btn_17 || q.btn1 || f341c > 0.0) && q.blade_allowed
}

// ---------------------------------------------------------------------------------------
// Casts / tiny helpers
// ---------------------------------------------------------------------------------------

/// RTTI class tags used by the three casts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastClass {
    /// `DAT_01BE9EF4`.
    C01BE9EF4,
    /// `DAT_01B35300`.
    C01B35300,
    /// `DAT_01BE9C20`.
    C01BE9C20,
}

/// Original: 0x00606DE0 (cast to DAT_01BE9EF4)
/// Original: 0x00606E40 (cast to DAT_01B35300)
/// Original: 0x0065F570 (cast to DAT_01BE9C20)
/// A null object stays null; otherwise the dynamic cast succeeds when the class matches.
pub fn dyn_cast(obj: Option<CastClass>, want: CastClass) -> Option<CastClass> {
    obj.filter(|c| *c == want)
}

/// Original: 0x00601C30 (copy 4 words into +0x1220..+0x122C)
pub fn copy_1220(dst: &mut [u32; 4], src: [u32; 4]) {
    *dst = src;
}

/// Original: 0x00602DC0 (destroy step)
/// Returns (call `0x00D7B0F0` on +0x870, new +0x870). The base `0x00A805F0` always runs.
pub fn destroy_870(f870: u32) -> (bool, u32) {
    (f870 != 0, 0)
}

/// Original: 0x00860DE0 (TLS lock enter) / 0x00860E40 (TLS lock leave)
/// The per-thread nesting counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockCounter(pub i32);
impl LockCounter {
    pub fn enter(&mut self) {
        self.0 += 1;
    }
    pub fn leave(&mut self) {
        self.0 -= 1;
    }
}

// ---------------------------------------------------------------------------------------
// Input handlers
// ---------------------------------------------------------------------------------------

/// Original: 0x00B036D0 (action 0x10C input)
pub fn input_10c(phase: i32, q: &B10Queries) -> B10Tail {
    if phase > 1 && q.btn_b {
        B10Tail::Idle
    } else {
        B10Tail::None
    }
}

/// Original: 0x00B95270 (action 0x45 input)
/// Returns (+0x26D8 = 1 always, Some(+0x3188) when `0x00B89F80` fired). When it fires the
/// engine also calls `vt+0x388(0)` and `0x00B8A040(0,0,0)`.
pub fn input_45(b89f80: bool) -> (u32, Option<f32>) {
    (1, if b89f80 { Some(180.0) } else { None })
}

/// Writes every opener makes before deciding.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpenerWrites {
    /// +0x2644.
    pub f2644: u32,
    /// +0xB78.
    pub fb78: u32,
    /// +0x2574.
    pub f2574: u32,
}

/// Original: 0x00B97230 (stance input)
pub fn input_b97230(
    phase: i32,
    gflags: u32,
    f341c: f32,
    f27d0: u32,
    q: &B10Queries,
) -> (OpenerWrites, B10Tail) {
    let w = OpenerWrites { f2644: 0, fb78: b78_from_button0(q.btn0), f2574: 0 };
    if phase == 0 {
        return (w, B10Tail::None);
    }
    // 0x00B8CD60 is called here; its result is not used by this handler.
    if q.step_done && !q.btn_12 {
        return (w, B10Tail::SetAction { action: 0xC, sub: 0 });
    }
    if blade_gate(gflags, q, f341c) {
        return (w, B10Tail::BladeMode { call_da0f50: f27d0 & 1 == 0 });
    }
    (w, B10Tail::None)
}

/// Original: 0x00B8D3B0 (action 0x60 input)
/// Ported: the +0xF50 / +0xB78 writes, the phase-4 end, the Blade Mode gate and the
/// "target object vanished" end. The grab/struggle tail (phase > 2, ids 0x26/0x3B/0x35/
/// 0x3E via the target's vt+0x14C / vt+0x150) is engine work and reported by
/// [`STRUGGLE_IDS_B8D3B0`] only.
pub fn input_60(phase: i32, gflags: u32, f341c: f32, q: &B10Queries) -> (u32, B10Tail) {
    let fb78 = b78_from_button0(q.btn0);
    if phase == 4 && q.step_done {
        return (fb78, B10Tail::SetAction { action: 0xB, sub: 0 });
    }
    if blade_gate(gflags, q, f341c) {
        return (fb78, B10Tail::BladeMode { call_da0f50: false });
    }
    if phase > 2 && q.target && !q.target_obj {
        return (fb78, B10Tail::SetAction { action: 0xB, sub: 0 });
    }
    (fb78, B10Tail::None)
}

/// Struggle ids 0x00B8D3B0 checks on the target, in order. For 0x26 and 0x3B Raiden's
/// height is set to target y + target vt+0x140; for 0x35 / 0x3E it is the target's y.
pub const STRUGGLE_IDS_B8D3B0: [u32; 4] = [0x26, 0x3B, 0x35, 0x3E];

/// Original: 0x00BA1840 (aerial follow-up input)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ba1840State {
    pub phase: i32,
    pub fdc: f32,
    pub e24: u32,
    pub cf8: u32,
    pub cfc: u32,
    pub f256c: u32,
    /// `tgt+0x980` (target ready to be followed).
    pub tgt_980: bool,
}

/// Result of 0x00BA1840: new state + tail. `zero_velocity` is set with the vt+0x34C end;
/// `clear_256c_2620` with action 0xA2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ba1840Out {
    pub state: Ba1840State,
    pub tail: B10Tail,
    pub zero_velocity: bool,
    pub clear_256c_2620: bool,
}

pub fn input_ba1840(mut s: Ba1840State, dt: f32, q: &B10Queries) -> Ba1840Out {
    if q.vt34c {
        return Ba1840Out {
            state: s,
            tail: B10Tail::SetAction { action: 0xB, sub: 0 },
            zero_velocity: true,
            clear_256c_2620: false,
        };
    }
    if s.e24 & s.cf8 != 0 {
        s.fdc += dt;
    }
    let mut out = Ba1840Out { state: s, tail: B10Tail::None, zero_velocity: false, clear_256c_2620: false };
    if q.target && (1..=3).contains(&s.phase) && s.tgt_980 {
        out.state.phase = 4;
        return out;
    }
    if q.blade_check {
        out.tail = B10Tail::BladeMode { call_da0f50: false };
    } else if q.btn1 && (s.e24 & s.cfc != 0 || s.f256c != 0) {
        out.tail = B10Tail::SetAction { action: 0xA2, sub: 0 };
        out.clear_256c_2620 = true;
        out.state.f256c = 0;
    } else if q.chooser {
        out.tail = B10Tail::Chosen;
    } else {
        out.tail = B10Tail::SetAction { action: if q.b80980 { 0xB1 } else { 0x5B }, sub: 0 };
    }
    out
}

/// Original: 0x00BA1AF0 (landing input for actions 0xA0..0xA3)
/// `chooser` is `0x00B94500(btn 0x1C, btn 0x11, 1)`. Returns (tail, clear +0x2568/+0x2620).
pub fn input_ba1af0(
    action: u32,
    f268c: u32,
    f2654: u32,
    cfc: u32,
    e20: u32,
    f2568: u32,
    q: &B10Queries,
) -> (B10Tail, bool) {
    if q.step_done {
        let a = if action == 0xA3 { 0xA4 } else { 0xA0 };
        return (B10Tail::SetAction { action: a, sub: 0 }, false);
    }
    if q.common_input || action == 0 {
        return (B10Tail::None, false);
    }
    if q.blade_check {
        return (B10Tail::BladeMode { call_da0f50: false }, false);
    }
    if q.chooser {
        return (B10Tail::Chosen, false);
    }
    if q.btn1 && f268c == 0 && f2654 & 2 == 0 && (cfc & e20 != 0 || f2568 != 0) {
        let a = if q.b80980 { 0xB1 } else { 0x5B };
        return (B10Tail::SetAction { action: a, sub: 0 }, true);
    }
    (B10Tail::None, false)
}

/// Original: 0x00C0FC40 (input, needs button 0) / 0x00C0FCF0 (input)
/// `chooser` is `0x00B94500(1,1,1)`. Returns whether the common input `0x00B8CD60` runs.
pub fn input_c0fc(phase: i32, needs_btn0: bool, q: &B10Queries) -> bool {
    if needs_btn0 && !q.btn0 {
        return false;
    }
    phase != 0 && !q.c070a0 && (!q.btn0 || !q.chooser)
}

/// Manager-mode handlers chosen by 0x00C10120.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeHandler {
    C08CA0,
    C09F10,
    C0CC20,
    /// Unknown mode: skip straight to the chooser.
    None,
}

/// Original: 0x00C10120 (mode switch part)
pub fn mode_handler_c10120(mode: i32, b80980: bool) -> ModeHandler {
    match mode {
        0 => ModeHandler::C08CA0,
        1 | 3 | 4 => ModeHandler::C09F10,
        2 => ModeHandler::C0CC20,
        5 => {
            if b80980 {
                ModeHandler::C09F10
            } else {
                ModeHandler::C08CA0
            }
        }
        _ => ModeHandler::None,
    }
}

/// Free-run / dash tail shared by 0x00C10120 and 0x00C10320 (after every chooser said 0).
/// Returns (call `0x00B8A510`, tail). `free_run` is `vt+0x3EC`; when it fires the
/// handler calls `0x00B8A510` and returns without the dash.
pub fn dash_tail(gflags: u32, dist2: f32, free_run: bool, q: &B10Queries) -> (bool, B10Tail) {
    if !q.btn0 {
        return (false, B10Tail::None);
    }
    if q.c070a0 {
        return (false, B10Tail::None);
    }
    if free_run {
        return (true, B10Tail::None);
    }
    if dist2 > 90000.0 {
        let long = gflags & GFLAG_1000000 == 0 && gflags & GFLAG_10 == 0 && dist2 > 810000.0;
        return (false, B10Tail::SetAction { action: if long { 3 } else { 2 }, sub: 0 });
    }
    (false, B10Tail::None)
}

/// Original: 0x00C10120 (move input)
/// Returns (+0xB78, call 0x00B8A510, tail). `mode_result` is the [`mode_handler_c10120`]
/// handler's return; `chooser` is `0x00B94500(btn 0x1C, btn 0x11, btn 0x1C)`.
pub fn input_c10120(
    gflags: u32,
    f341c: f32,
    mode_result: bool,
    dist2: f32,
    free_run: bool,
    q: &B10Queries,
) -> (u32, bool, B10Tail) {
    let fb78 = b78_from_button0(q.btn0);
    if blade_gate(gflags, q, f341c) {
        return (fb78, false, B10Tail::BladeMode { call_da0f50: false });
    }
    if q.common_input || mode_result || q.chooser {
        return (fb78, false, B10Tail::Chosen);
    }
    let (b, t) = dash_tail(gflags, dist2, free_run, q);
    (fb78, b, t)
}

/// Original: 0x00C10320 (move input, mode-2 handler variant)
/// Returns (+0xB78, call vt+0x388(0), call 0x00B8A510, tail). `c0cc20` is `0x00C0CC20()`,
/// `chooser` is `0x00B94500(btn 0x1C, btn 0x11, 1)`.
pub fn input_c10320(c0cc20: bool, dist2: f32, gflags: u32, free_run: bool, q: &B10Queries) -> (u32, bool, bool, B10Tail) {
    let fb78 = b78_from_button0(q.btn0);
    if q.vt34c {
        return (fb78, true, false, B10Tail::None);
    }
    if q.common_input {
        return (fb78, false, false, B10Tail::Chosen);
    }
    if q.blade_check {
        return (fb78, false, false, B10Tail::BladeMode { call_da0f50: false });
    }
    if c0cc20 || q.chooser {
        return (fb78, false, false, B10Tail::Chosen);
    }
    let (b, t) = dash_tail(gflags, dist2, free_run, q);
    (fb78, false, b, t)
}

// ---------------------------------------------------------------------------------------
// Predicates / state choosers
// ---------------------------------------------------------------------------------------

/// Original: 0x00B7F9E0 (+0x26D4 reader)
pub fn pred_26d4(f26d4: u32, manager_mode: i32, gflags: u32, q: &B10Queries) -> bool {
    f26d4 != 0 && q.target && q.target_obj && manager_mode == 2 && gflags & GFLAG_10 == 0
}

/// Original: 0x00DB34C0 (stage 0x470 target-kind predicate)
pub fn pred_db34c0(
    stage: u32,
    d45a70: bool,
    gflags094: u32,
    manager_vt28: bool,
    f378: u32,
    target: bool,
    target_kind: u32,
) -> bool {
    stage == 0x470
        && d45a70
        && !(gflags094 & 0x20000 != 0 && manager_vt28)
        && f378 != 0
        && target
        && target_kind == 0x20120
}

/// Writes of 0x00B7FC20 (tower start). Action 0xF9 sub 0 is set between the two groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowerStart {
    pub f3ee0: u32,
    pub f3ee4: u32,
    pub f3f80: u32,
    pub action: u32,
    pub f3ed0: f32,
    pub f3ed4: f32,
    pub f3ed8: f32,
}

/// Original: 0x00B7FC20 (send to action 0xF9, tower start)
pub fn tower_start() -> TowerStart {
    TowerStart { f3ee0: 1, f3ee4: 0, f3f80: 0, action: 0xF9, f3ed0: 0.0, f3ed4: 1.0, f3ed8: 0.0 }
}

/// Original: 0x00BA5D30 (action-end chooser)
/// `last_entry` is the `0x00C196A0` / `0x00C19C00` test (target is the list's last entry).
/// Returns the action list in call order, empty when the gate fails.
pub fn chooser_ba5d30(
    mode: i32,
    f920: f32,
    f924: f32,
    cfc: u32,
    e18: u32,
    f40cc: u32,
    dist2: f32,
    target: bool,
    last_entry: bool,
) -> Vec<u32> {
    let mode_ok = mode == 2 || (mode == 1 && f924 < f920);
    let input_ok = cfc & e18 != 0 || (f40cc != 0 && dist2 > 90000.0);
    if !(mode_ok && input_ok) {
        return Vec::new();
    }
    if target {
        vec![0x80003, if last_entry { 0x43 } else { 0x41 }]
    } else {
        vec![0x43]
    }
}

/// Original: 0x00BF6B80 (missile run phase-3 chooser)
/// `cond_e18` = (+0xCFC & +0xE18) / distance condition, `cond_cf8` = (+0xCF8 & +0xE18) one.
pub fn chooser_missile_run(
    phase: i32,
    f920: f32,
    cond_e18: bool,
    cond_cf8: bool,
    target: bool,
    target_obj: bool,
    tgt_4e4: u32,
    b8fc60: bool,
    stage: u32,
) -> Option<u32> {
    // Batch 13: the exe tests phase 3 and `f920 >= 2` here (`raiden_b13::missile_input_3d`
    // is the full port with the handles).
    if phase == 3 && f920 >= 2.0 && cond_e18 && target {
        return Some(0x3E);
    }
    if phase == 3 && (!target || !target_obj || tgt_4e4 != 0) {
        if !b8fc60 && cond_cf8 && target {
            return Some(0x3E);
        }
        return Some(if stage == 0xA15 { 0x3F } else { 0xD5 });
    }
    None
}

/// Output of 0x00BF54E0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForcedAction {
    pub action: u32,
    /// Some(phase) when the action is forced into phase 2.
    pub phase: Option<i32>,
    /// New +0x940 (None = untouched; `Rand` means the engine's random value).
    pub f940: Option<F940>,
    /// New yaw (+0x27EC + π wrapped).
    pub yaw: Option<f32>,
    /// Weapon scale for 0xCA.
    pub weapon_scale: Option<f32>,
    /// `vt+0x220(10.0)` for 0xCB.
    pub vt220: Option<f32>,
    /// `0x00BE86F0` call.
    pub be86f0: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum F940 {
    Rand,
    Zero,
}

/// Original: 0x00BF54E0 (forced action)
pub fn forced_action(action: u32, immediate: bool, f27ec: f32) -> ForcedAction {
    let mut o = ForcedAction {
        action,
        phase: None,
        f940: None,
        yaw: None,
        weapon_scale: None,
        vt220: None,
        be86f0: false,
    };
    if immediate {
        return o;
    }
    let yaw = wrap_angle(f27ec + std::f32::consts::PI);
    if action == 0xC9 || action == 0xCA {
        o.f940 = Some(F940::Rand);
        o.yaw = Some(yaw);
        o.be86f0 = true;
        if action == 0xCA {
            o.weapon_scale = Some(0.7);
        }
    } else if action == 0xCB {
        o.f940 = Some(F940::Zero);
        o.yaw = Some(yaw);
        o.vt220 = Some(10.0);
        o.be86f0 = true;
    }
    o.phase = Some(2);
    o
}

/// Original: 0x00BF5600 (special position for target kind 0x2020A)
pub fn special_pos(flag: bool, target_kind: u32) -> [f32; 3] {
    if flag && target_kind == 0x2020A {
        [310.78, 20.41, 96.59]
    } else {
        [0.0; 3]
    }
}

/// One entry of the 0x00BF5690 message table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsgAction {
    pub action: u32,
    pub sub: u32,
    /// Extra write: (+0x3418 value) for messages 5 and 7.
    pub f3418: Option<f32>,
    /// `vt+0x220(10.0)` for message 0x10.
    pub vt220: Option<f32>,
}

/// Original: 0x00BF5690 (message -> action table)
/// Partial: only the message -> action mapping. The header resets, the 0x00BEE830 calls,
/// the camera work for messages 0/2, the 0x6B forward to the target and the
/// 0x00B7B380 fallthrough are engine work.
pub fn message_action(msg: u32) -> Option<MsgAction> {
    let (action, sub) = match msg {
        0 => (0x54, 0),
        2 => (0x54, 4),
        3 => (0x56, 0),
        4 => (0x57, 0),
        5 => (0x58, 0),
        6 => (0x59, 0),
        7 => (0x5A, 0),
        0xB => (0xDC, 0),
        0xE => (0xF8, 0),
        0xF => (0xFC, 0),
        0x10 => (0xDF, 0),
        0x11 => (0xFB, 0),
        0x1A => (0xEC, 0),
        0x1B => (0xED, 0),
        0x1C => (0xEE, 0),
        0x1D => (0xF2, 0),
        0x1E => (0xF0, 0),
        0x1F => (0xF1, 0),
        0x20 => (0xF4, 0),
        0x21 => (0xF5, 0),
        0x22 => (0xF6, 0),
        0x23 => (0xF7, 0),
        0x25 => (0xFD, 0),
        0x26 => (0xFE, 0),
        0x27 => (0xFF, 0),
        0x28 => (0x10B, 0),
        0x29 => (0x10B, 6),
        0x2A => (0x10C, 0),
        0x2D => (0xE2, 0),
        0x31 => (0xE3, 0),
        0x32 => (0xE4, 0),
        0x34 => (0x10D, 0),
        0x35 => (0x10E, 0),
        0x36 => (0x10F, 0),
        0x37..=0x3F => (0x110 + (msg - 0x37), 0),
        0x40 => (0x119, 0),
        0x41 => (0x11A, 0),
        0x42 => (0x11B, 0),
        0x44 => (0x102, 0),
        0x45 => (0x103, 0),
        0x46 => (0x104, 0),
        0x49 => (0x105, 0),
        0x4A => (0xE6, 0),
        0x4B => (0xE5, 0),
        0x4C => (0xE7, 0),
        0x51 => (0x100, 0),
        0x52 => (0x101, 0),
        0x57..=0x5A => (0x11C + (msg - 0x57), 0),
        0x5C => (0x123, 0),
        0x5D => (0x12A, 0),
        0x5E => (0x125, 0),
        0x5F => (0x12C, 0),
        0x60 => (0x12E, 0),
        0x61 => (0x12D, 0),
        0x62 => (0x12F, 0),
        99 => (0x130, 0),
        100 => (0x131, 0),
        0x65 => (0x137, 0),
        0x66 => (0x139, 0),
        0x67 => (0x13A, 0),
        0x68 => (0x13B, 0),
        0x69 => (0x13C, 0),
        0x6A => (0x13E, 0),
        0x6B => (0x13F, 0),
        0x70..=0x74 => (0x106 + (msg - 0x70), 0),
        0x75 => (0x140, 0),
        0x76 => (0x13D, 0),
        _ => return None,
    };
    Some(MsgAction {
        action,
        sub,
        f3418: match msg {
            5 => Some(40.0),
            7 => Some(60.0),
            _ => None,
        },
        vt220: if msg == 0x10 { Some(10.0) } else { None },
    })
}

/// Message 99 teleport: position and y rotation.
pub const MSG99_POS: [f32; 3] = [-198.5, -7.11, 494.66];
pub const MSG99_ROT_Y: f32 = std::f32::consts::FRAC_PI_2;

/// Original: 0x00BF88F0 (Raiden constants)
/// `+0x168` comes from the constant at `0x0163B728`, passed in. The trailing
/// "constant" property parse is engine work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaidenConsts {
    pub f14c: i32,
    pub f150: i32,
    pub f154: i32,
    pub f158: i32,
    pub f15c: f32,
    pub f160: f32,
    pub f164: f32,
    pub f168: f32,
    pub f16c: f32,
    pub f170: f32,
    pub f174: f32,
}

/// `DAT_0163B728` (0.1).
pub const C_0163B728: f32 = 0.1;

pub fn raiden_consts(c163b728: f32) -> RaidenConsts {
    RaidenConsts {
        f14c: 300,
        f150: 300,
        f154: 7,
        f158: 7,
        f15c: 0.12,
        f160: 0.5,
        f164: 0.8,
        f168: c163b728,
        f16c: 15.0,
        f170: 0.05,
        f174: 10.0,
    }
}

/// Original: 0x00B954D0 (part 0x720 stick-direction chooser)
/// Partial: only the direction pick; the motion calls and 0x00C11AC0 / 0x00C11BE0 are
/// visual engine work. Later tests override earlier ones; no match keeps `prev`.
pub fn stick_dir_b954d0(prev: u32, x: f32, y: f32) -> u32 {
    let mut d = prev;
    if (-0.01..=0.01).contains(&x) && (-0.01..=0.01).contains(&y) {
        d = 0;
    }
    if x < -0.09 {
        d = 1;
    }
    if x > 0.09 {
        d = 2;
    }
    if y > 0.09 {
        d = 3;
    }
    if y < -0.09 {
        d = 4;
    }
    d
}

/// Motion id per direction for 0x00B954D0 (`0x00A8C5F0(4, id)`).
pub fn motion_b954d0(dir: u32) -> u32 {
    [0x700, 0x700, 0x701, 0x702, 0x703][dir.min(4) as usize]
}

// ---------------------------------------------------------------------------------------
// Radar / properties / shared helpers
// ---------------------------------------------------------------------------------------

/// Values 0x00C12690 writes after its engine calls (byte offsets).
pub const RADAR_INIT_F32: [(u32, f32); 2] = [(0x5BE * 4, -1.0), (0x5C1 * 4, 1.0)];
pub const RADAR_INIT_I32: [(u32, i32); 7] = [
    (0x404 * 4, 0),
    (0x4DC * 4, 0),
    (0x5B8 * 4, 0),
    (0x5B9 * 4, 0),
    (0x5BF * 4, 0),
    (0x5C0 * 4, 0),
    (0x5BD * 4, -1),
];

/// Original: 0x00C13030 (spawn-object property reader)
/// (property name, byte offset written), in read order. The second name is the string at
/// `DAT_016A31D8`, which is not in the file image (empty here). `soFlag` goes through
/// reader `+0x6C`, `soParentPartsNo` through `+0x5C`, the rest through `+0x70`.
pub const SO_PROPS: [(&str, u32); 7] = [
    ("soFlag", 0x0),
    ("", 0x5),
    ("soLinkId", 0x6),
    ("soModeNo", 0x7),
    ("soActionNo", 0x8),
    ("soParentPartsNo", 0x2),
    ("soDir", 0x4),
];

/// Original: 0x00C1CFD0 (handle valid-or-ready)
/// `a00ca0` is `0x00A00CA0(handle, 0)`.
pub fn handle_ready(handle: i32, a00ca0: impl FnOnce(i32) -> bool) -> bool {
    handle == -1 || a00ca0(handle)
}

/// Original: 0x00C1D1C0 (clear id in list, mark dirty)
/// Returns true when the id was found (and cleared; `+0x58` is set to 1).
pub fn clear_id(list_ready: bool, ids: &mut [u32], id: u32, dirty: &mut u32) -> bool {
    if !list_ready {
        return false;
    }
    if let Some(slot) = ids.iter_mut().find(|v| **v == id) {
        *slot = 0;
        *dirty = 1;
        return true;
    }
    false
}

/// Original: 0x00C1D6C0 (DAT_01BE9F94 != -1)
pub fn global_set(v: i32) -> bool {
    v != -1
}

/// Original: 0x00C1D6D0 (value in 3..=6)
pub fn in_3_6(v: i32) -> bool {
    (v.wrapping_sub(3) as u32) < 4
}

/// Original: 0x00C1D710 (value in 1..=7)
pub fn in_1_7(v: i32) -> bool {
    (v.wrapping_sub(1) as u32) < 7
}

/// Original: 0x00C1E240 (flag mask test)
/// True when word0 is 0, the `DAT_01BEA060 & 0x10` override is set, or none of the four
/// words share a bit with the 4-word mask `DAT_01D64178`.
pub fn mask_clear(word0: u32, words: [u32; 4], g060: u32, mask: [u32; 4]) -> bool {
    if word0 == 0 || g060 & 0x10 != 0 {
        return true;
    }
    !words.iter().zip(mask.iter()).any(|(w, m)| w & m != 0)
}

// ---------------------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------------------

/// Original: 0x00BBC8F0 (camera gate)
pub fn camera_gate(owner_40c8: u32, obj_e8: u32) -> u32 {
    if owner_40c8 == 8 {
        obj_e8
    } else {
        1
    }
}

/// Camera fields 0x00C783E0 writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CamTarget {
    pub f660: [f32; 4],
    pub f650: u32,
    pub f670: f32,
    pub f674: f32,
    pub f678: u32,
}

/// Original: 0x00C783E0 (camera set target)
pub fn cam_set_target(c: &mut CamTarget, v: [f32; 4], p3: f32, p4: f32) {
    c.f660 = v;
    c.f650 |= 4;
    c.f678 = 0;
    c.f670 = p3;
    c.f674 = p4;
}

/// Engine calls 0x00C7FA10 makes for a camera command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CamCmd {
    /// `0x00DA57A0` then `0x00DA5790` (handshake off).
    HandshakeOff,
    /// `0x00DA5780(0, 5 deg)` when `0x00DA5770()` is 0.
    HandshakeOn { amp: f32 },
    /// `0x00DA5000(enable)`.
    AnimOff { enable: bool },
    Unknown,
}

/// Original: 0x00C7FA10 (camera command)
/// `arg` None is the null-argument log path (returns 0).
pub fn cam_command(name: &str, arg: Option<i32>, da5770: bool) -> (u32, Option<CamCmd>) {
    let Some(a) = arg else { return (0, None) };
    let cmd = match name {
        "HANDSHAKE" => {
            if a == 0 {
                Some(CamCmd::HandshakeOff)
            } else if !da5770 {
                Some(CamCmd::HandshakeOn { amp: 0.087_266_46 })
            } else {
                None
            }
        }
        "ANIMOFF" => Some(CamCmd::AnimOff { enable: a == 0 }),
        _ => Some(CamCmd::Unknown),
    };
    (1, cmd)
}

/// Original: 0x00DA6920 (closest point on a line)
/// `o + d * ((p.d - o.d) / d.d)` over all four components.
pub fn closest_on_line(p: [f32; 4], d: [f32; 4], o: [f32; 4]) -> [f32; 4] {
    let dot = |a: [f32; 4], b: [f32; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let t = (dot(p, d) - dot(o, d)) / dot(d, d);
    [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t, o[3] + d[3] * t]
}

// ---------------------------------------------------------------------------------------
// Light groups
// ---------------------------------------------------------------------------------------

/// The four light-group scale slots (+0x3C + g*0x10 .. +0x48 + g*0x10) plus +0x7C.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightGroups {
    /// Per group: [set (+0x3C), cur (+0x44 slot), factor (+0x40), result (+0x48)].
    pub g: [[f32; 4]; 4],
    /// +0x7C base factor.
    pub f7c: f32,
}

impl LightGroups {
    /// Original: 0x00E03A70 (set group scale)
    pub fn set(&mut self, group: u32, v: f32) {
        if group < 4 {
            self.g[group as usize][0] = v;
        }
    }
    /// Original: 0x00E03A90 (get group result)
    pub fn get(&self, group: u32) -> f32 {
        if group > 3 {
            1.0
        } else {
            self.g[group as usize][3]
        }
    }
    /// Original: 0x00E087F0 (scale cascade part)
    /// Each group's result is the running product of every earlier group's set value, the
    /// base factor and its own factor.
    pub fn cascade(&mut self) {
        let mut f = self.f7c;
        for gi in 0..4 {
            let set = self.g[gi][0];
            self.g[gi][1] = set;
            f *= set;
            self.g[gi][3] = f * self.g[gi][2];
        }
    }
}

/// One light node (fade countdown part of 0x00E087F0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightNode {
    /// +4 group.
    pub group: u32,
    /// +8 life; nodes with < 1 are unlinked.
    pub life: f32,
    pub f0c: f32,
    pub f10: f32,
    pub f14: f32,
    pub f18: f32,
    pub f1c: u32,
    pub f20: f32,
    pub f24: f32,
}

/// Original: 0x00E03BD0 (node final value)
pub fn node_value(n: &mut LightNode, groups: &LightGroups) {
    n.f18 = n.f10 * n.f0c * groups.get(n.group);
}

/// Original: 0x00E087F0 (per-node fade step)
/// Returns false when the node should be unlinked and pooled.
pub fn node_step(n: &mut LightNode, groups: &LightGroups) -> bool {
    // The `+0x24` hold belongs inside the `+0x1C` test (batch 13 fix).
    if n.f1c != 0 {
        if n.f24 < 1.0 {
            n.f20 -= 1.0;
            if n.f20 < 1.0 {
                n.f14 = 1.0;
                n.f20 = 0.0;
                n.f1c = 0;
            }
            n.f10 = n.f14;
        } else {
            n.f10 = 1.0;
            n.f24 -= 1.0;
        }
    }
    node_value(n, groups);
    n.life >= 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q() -> B10Queries {
        B10Queries::default()
    }

    #[test]
    fn blade_gate_and_b97230() {
        let mut qq = q();
        qq.btn1 = true;
        qq.blade_allowed = true;
        assert!(blade_gate(0, &qq, 0.0));
        assert!(!blade_gate(GFLAG_BLADE_LOCK, &qq, 0.0));
        let (_, t) = input_b97230(1, 0, 0.0, 1, &qq);
        assert_eq!(t, B10Tail::BladeMode { call_da0f50: false });
        qq.step_done = true;
        let (w, t) = input_b97230(1, 0, 0.0, 0, &qq);
        assert_eq!(t, B10Tail::SetAction { action: 0xC, sub: 0 });
        assert_eq!(w.fb78, 1);
    }

    #[test]
    fn ba1af0_landing() {
        let mut qq = q();
        qq.step_done = true;
        assert_eq!(input_ba1af0(0xA3, 0, 0, 0, 0, 0, &qq).0, B10Tail::SetAction { action: 0xA4, sub: 0 });
        assert_eq!(input_ba1af0(0xA1, 0, 0, 0, 0, 0, &qq).0, B10Tail::SetAction { action: 0xA0, sub: 0 });
        qq.step_done = false;
        qq.btn1 = true;
        assert_eq!(input_ba1af0(0xA1, 0, 0, 0, 0, 1, &qq), (B10Tail::SetAction { action: 0x5B, sub: 0 }, true));
        assert_eq!(input_ba1af0(0xA1, 0, 2, 0, 0, 1, &qq).0, B10Tail::None);
    }

    #[test]
    fn ba1840_phase4_and_a2() {
        let mut qq = q();
        qq.target = true;
        let s = Ba1840State { phase: 2, tgt_980: true, ..Default::default() };
        assert_eq!(input_ba1840(s, 1.0 / 60.0, &qq).state.phase, 4);
        qq.target = false;
        qq.btn1 = true;
        let s = Ba1840State { f256c: 1, e24: 1, cf8: 1, ..Default::default() };
        let o = input_ba1840(s, 0.5, &qq);
        assert_eq!(o.tail, B10Tail::SetAction { action: 0xA2, sub: 0 });
        assert!(o.clear_256c_2620);
        assert_eq!(o.state.fdc, 0.5);
    }

    #[test]
    fn dash_tail_distances() {
        let mut qq = q();
        qq.btn0 = true;
        assert_eq!(dash_tail(0, 1_000_000.0, false, &qq).1, B10Tail::SetAction { action: 3, sub: 0 });
        assert_eq!(dash_tail(GFLAG_10, 1_000_000.0, false, &qq).1, B10Tail::SetAction { action: 2, sub: 0 });
        assert_eq!(dash_tail(0, 100_000.0, true, &qq), (true, B10Tail::None));
        assert_eq!(dash_tail(0, 100_000.0, false, &qq).1, B10Tail::SetAction { action: 2, sub: 0 });
        let mut v = q();
        v.vt34c = true;
        assert_eq!(input_c10320(false, 0.0, 0, false, &v), (1, true, false, B10Tail::None));
        assert_eq!(dash_tail(0, 50_000.0, false, &qq).1, B10Tail::None);
        assert_eq!(mode_handler_c10120(5, true), ModeHandler::C09F10);
        assert_eq!(mode_handler_c10120(9, true), ModeHandler::None);
    }

    #[test]
    fn choosers() {
        assert_eq!(chooser_ba5d30(2, 0.0, 0.0, 1, 1, 0, 0.0, true, false), vec![0x80003, 0x41]);
        assert_eq!(chooser_ba5d30(1, 1.0, 2.0, 1, 1, 0, 0.0, false, false), Vec::<u32>::new());
        assert_eq!(chooser_ba5d30(1, 3.0, 2.0, 0, 0, 1, 100_000.0, false, false), vec![0x43]);
        assert_eq!(chooser_missile_run(3, 0.0, false, false, false, false, 0, false, 0xA15), Some(0x3F));
        assert_eq!(chooser_missile_run(3, 0.0, false, true, true, false, 0, false, 0), Some(0x3E));
        assert_eq!(chooser_missile_run(3, 0.0, false, true, true, false, 0, true, 0), Some(0xD5));
        assert_eq!(chooser_missile_run(3, 3.0, true, false, true, true, 0, false, 0), Some(0x3E));
        assert_eq!(chooser_missile_run(2, 3.0, true, false, true, true, 0, false, 0), None);
        assert_eq!(chooser_missile_run(2, 0.0, false, false, true, true, 0, false, 0), None);
    }

    #[test]
    fn message_table() {
        assert_eq!(message_action(2).unwrap().sub, 4);
        assert_eq!(message_action(0x3B).unwrap().action, 0x114);
        assert_eq!(message_action(0x59).unwrap().action, 0x11E);
        assert_eq!(message_action(0x74).unwrap().action, 0x10A);
        assert_eq!(message_action(7).unwrap().f3418, Some(60.0));
        assert!(message_action(0x24).is_none());
    }

    #[test]
    fn forced_and_misc() {
        let f = forced_action(0xCA, false, 0.0);
        assert_eq!(f.weapon_scale, Some(0.7));
        assert_eq!(f.phase, Some(2));
        assert_eq!(forced_action(0xCA, true, 0.0).phase, None);
        assert_eq!(forced_action(0xCB, false, 0.0).f940, Some(F940::Zero));
        assert!(in_3_6(3) && in_3_6(6) && !in_3_6(7) && !in_3_6(2));
        assert!(in_1_7(1) && in_1_7(7) && !in_1_7(0) && !in_1_7(-1));
        assert!(mask_clear(1, [1, 0, 0, 0], 0, [2, 0, 0, 0]));
        assert!(!mask_clear(1, [1, 0, 0, 0], 0, [1, 0, 0, 0]));
        assert!(mask_clear(1, [1, 0, 0, 0], 0x10, [1, 0, 0, 0]));
        assert_eq!(stick_dir_b954d0(7, 0.0, 0.0), 0);
        assert_eq!(stick_dir_b954d0(7, 0.05, 0.0), 7);
        assert_eq!(stick_dir_b954d0(0, -0.5, -0.5), 4);
        assert_eq!(special_pos(true, 0x2020A), [310.78, 20.41, 96.59]);
        let mut d = 0;
        let mut ids = [5, 6];
        assert!(clear_id(true, &mut ids, 6, &mut d));
        assert_eq!((ids, d), ([5, 0], 1));
    }

    #[test]
    fn camera_and_lights() {
        let p = closest_on_line([1.0, 5.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0; 4]);
        assert_eq!(p, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(cam_command("ANIMOFF", Some(0), false), (1, Some(CamCmd::AnimOff { enable: true })));
        assert_eq!(cam_command("HANDSHAKE", None, false), (0, None));
        assert_eq!(camera_gate(3, 0), 1);
        let mut g = LightGroups { f7c: 2.0, ..Default::default() };
        for i in 0..4 {
            g.set(i, 0.5);
            g.g[i as usize][2] = 1.0;
        }
        g.cascade();
        assert_eq!(g.get(0), 1.0);
        assert_eq!(g.get(1), 0.5);
        assert_eq!(g.get(9), 1.0);
        let mut n = LightNode { group: 0, life: 1.0, f0c: 2.0, f1c: 1, f20: 1.0, f14: 0.3, ..Default::default() };
        assert!(node_step(&mut n, &g));
        assert_eq!((n.f14, n.f1c, n.f10, n.f18), (1.0, 0, 1.0, 2.0));
    }
}
