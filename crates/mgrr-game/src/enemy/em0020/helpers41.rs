//! Sam (`Em0020`): pure parts of the helpers and actions in 0x0041xxxx.
//!
//! Each function takes a small params struct (fields named by their `this`
//! offsets) and returns the decisions; engine calls come back as values.
#![allow(dead_code)]

/// Blend used by the simple actions' first `FUN_00aa4080` call.
pub const PLAY_BLEND: f32 = 0.2;

/// Names looked up by 0x00416F50, stored to `+0xF70/74/78`.
pub const DAM_BODY_NAMES: [&str; 3] = ["_dam1_CBODY", "_dam1_LBODY", "_dam1_RBODY"];

/// Original: 0x00416F50 (Sam damage-body lookup). Index of the first entry
/// matching each damage body name; the caller clears bit 0 of each found
/// entry's `+0x38`.
pub fn dam_body_slots(names: &[&str]) -> [Option<usize>; 3] {
    let mut out = [None; 3];
    for (slot, want) in DAM_BODY_NAMES.iter().enumerate() {
        out[slot] = names.iter().position(|n| n == want);
    }
    out
}

/// Original: 0x004171E0. True while `+0x10E4 > 0.0`.
pub fn v10e4_positive(v10e4: f32) -> bool {
    v10e4 > 0.0
}

/// Original: 0x00417210. `-1` when `p3 == 0` or the virtual `+0x17C`
/// answers 0, otherwise `5`.
pub fn mode_from_17c(p3: u32, vt_17c: impl FnOnce() -> i32) -> i32 {
    if p3 == 0 || vt_17c() == 0 {
        -1
    } else {
        5
    }
}

/// Inputs of the 0x00417250 gate.
pub struct ReticleGate {
    /// `DAT_01bea060`.
    pub global_flags: u32,
    /// `+0x1064`.
    pub v1064: u32,
    /// `FUN_00a8c760(0x13) != 0`.
    pub query_13: bool,
}

/// Original: 0x00417250 (gate only). True when the effect runs.
pub fn reticle_gate(g: &ReticleGate) -> bool {
    g.global_flags & 0x4200_0000 == 0 && g.v1064 & 0x3A00_0000 == 0 && !g.query_13
}

/// Inputs of 0x00417370; `cur_*`/`len_*` are the two reads of the motion's
/// current and total frame counts.
pub struct FrameAccum {
    pub v_a84: u32,
    pub v618: u32,
    pub v61c: i32,
    pub cur_a: i32,
    pub len_a: i32,
    pub cur_b: i32,
    pub len_b: i32,
    pub v13c0: i32,
    pub v13c4: i32,
    pub v13c8: i32,
    pub v13cc: i32,
    pub v11c8: f32,
}

/// Result of 0x00417370.
#[derive(Debug, PartialEq)]
pub struct FrameAccumOut {
    pub v13c0: i32,
    pub v13c4: i32,
    pub v13c8: i32,
    pub v13cc: i32,
    /// `(speed, mode)` for `FUN_00a93020(speed, mode, 0)`.
    pub call_a93020: (f32, u32),
}

/// Original: 0x00417370. Accumulate played frames; `None` when gated off.
pub fn frame_accum(p: &FrameAccum) -> Option<FrameAccumOut> {
    if p.v_a84 == 0 || (p.v618 == 0x70000 && p.v61c <= 1) {
        return None;
    }
    let mut o = FrameAccumOut {
        v13c0: p.v13c0,
        v13c4: p.v13c4,
        v13c8: p.v13c8,
        v13cc: p.v13cc,
        call_a93020: (1.0, 1),
    };
    if p.v13c0 < p.cur_a && p.cur_a < p.len_a {
        o.v13c8 += p.cur_a - p.v13c0;
        o.v13c0 = p.cur_a;
    }
    if p.v13c4 < p.cur_b && p.cur_b < p.len_b {
        o.v13cc += p.cur_b - p.v13c4;
        o.v13c4 = p.cur_b;
    }
    o.call_a93020 = if p.v11c8 == 1.0 { (1.0, 1) } else { (p.v11c8, 2) };
    Some(o)
}

/// What one tick of a unit-step action asks the engine to do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitOut {
    /// `FUN_00aa4080(motion, 0, blend, 1.0, 0, -1.0, 1.0)`.
    pub play: Option<(u32, f32)>,
    /// `FUN_00aa3f60(motion)` (plain play).
    pub play_plain: Option<u32>,
    /// `FUN_00a96070(0, 0x8000000, 1)`.
    pub set_flag: bool,
    /// `FUN_00a8ccb0(1)`.
    pub advance: bool,
    /// `FUN_00ac80a0(1.0, 1.0)`.
    pub update: bool,
    /// Added to `+0x94`.
    pub yaw_add: f32,
    pub clear_10c0: bool,
    pub clear_13e0: bool,
    pub set_11fc: bool,
    /// `+0x13D0 += FUN_00a957b0(0)`.
    pub add_len_13d0: bool,
}

/// A simple unit-0 / unit-1 action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Simple {
    pub motion: u32,
    pub flag: bool,
    pub yaw_add: f32,
    pub clear_10c0: bool,
    pub add_len: bool,
    /// Unit 1 also clears `+0x13E0` (0x418D40, 0x418E10).
    pub clear_13e0_on_1: bool,
    /// Unit 0 also updates (0x4189B0).
    pub update_on_0: bool,
}

const fn simple(motion: u32, flag: bool) -> Simple {
    Simple {
        motion,
        flag,
        yaw_add: 0.0,
        clear_10c0: false,
        add_len: false,
        clear_13e0_on_1: false,
        update_on_0: false,
    }
}

const fn counted(motion: u32, e13e0: bool) -> Simple {
    Simple {
        motion,
        flag: true,
        yaw_add: 0.0,
        clear_10c0: true,
        add_len: true,
        clear_13e0_on_1: e13e0,
        update_on_0: false,
    }
}

/// Original: 0x004175D0, 0x00417690, 0x00418630, 0x004186B0, 0x00418730,
/// 0x004187B0, 0x00418830, 0x004188B0, 0x00418930, 0x004189B0, 0x00418A50,
/// 0x00418B00, 0x00418BB0, 0x00418C60, 0x00418D40, 0x00418E10, 0x0041B630.
/// Table of the simple actions by exe address.
pub fn simple_action(addr: u32) -> Option<Simple> {
    Some(match addr {
        0x4175D0 => simple(0x24, false),
        0x417690 => simple(0x20, true),
        0x418630 => simple(0x87, true),
        0x4186B0 => simple(0x88, true),
        0x418730 => simple(0x8A, true),
        0x4187B0 => simple(0x8C, true),
        0x418830 => simple(0x169, true),
        0x4188B0 => simple(0x8F, true),
        0x418930 => simple(0x90, true),
        0x41B630 => simple(0x5A, false),
        0x4189B0 => Simple { yaw_add: 1.570_796_4, update_on_0: true, ..simple(0x91, true) },
        0x418A50 => counted(0x94, false),
        0x418B00 => counted(0x97, false),
        0x418BB0 => counted(0x9A, false),
        0x418C60 => counted(0x9D, false),
        0x418D40 => counted(0xA4, true),
        0x418E10 => counted(0xA8, true),
        _ => return None,
    })
}

/// One tick of a simple action by unit (`FUN_00a8cac0`).
pub fn simple_step(a: &Simple, unit: u32) -> UnitOut {
    let mut o = UnitOut::default();
    match unit {
        0 => {
            o.play = Some((a.motion, PLAY_BLEND));
            o.set_flag = a.flag;
            o.advance = true;
            o.yaw_add = a.yaw_add;
            o.clear_10c0 = a.clear_10c0;
            o.add_len_13d0 = a.add_len;
            o.update = a.update_on_0;
        }
        1 => {
            o.clear_13e0 = a.clear_13e0_on_1;
            o.update = true;
        }
        _ => {}
    }
    o
}

/// Original: 0x004185B0. Unit 0 advances; unit 1 sets `+0x11FC`, plays
/// 0xA2, flags, advances and adds the length; units 1 and 2 update.
pub fn step_4185b0(unit: u32) -> UnitOut {
    let mut o = UnitOut::default();
    match unit {
        0 => o.advance = true,
        1 => {
            o.set_11fc = true;
            o.play_plain = Some(0xA2);
            o.set_flag = true;
            o.advance = true;
            o.add_len_13d0 = true;
            o.update = true;
        }
        2 => o.update = true,
        _ => {}
    }
    o
}

/// Result of 0x0041C0D0: motion 0xB3 then the look-at.
#[derive(Debug, PartialEq)]
pub struct LookOut {
    pub unit: UnitOut,
    /// Virtual `+0x308(0.8, 0.00017453292, 0.34906584, 0)` when set.
    pub look_at: Option<(f32, f32, f32)>,
}

/// Original: 0x0041C0D0. `v2a1` is `param_1[0x2A1]`.
pub fn step_41c0d0(unit: u32, v2a1: u32) -> LookOut {
    let mut o = UnitOut::default();
    match unit {
        0 => {
            o.play = Some((0xB3, PLAY_BLEND));
            o.set_flag = true;
            o.advance = true;
        }
        1 => o.update = true,
        _ => {}
    }
    LookOut {
        unit: o,
        look_at: if v2a1 != 0 { Some((0.8, 0.000_174_532_92, 0.349_065_84)) } else { None },
    }
}

/// The two six-unit lock-on actions.
pub struct LockCfg {
    /// Motions for units 0/1, 2, 5.
    pub motions: [u32; 3],
    /// +1 adds the aim step, -1 subtracts it.
    pub aim_sign: f32,
}

/// Original: 0x004178E0.
pub const LOCK_4178E0: LockCfg = LockCfg { motions: [0x31, 0x28, 0x32], aim_sign: 1.0 };
/// Original: 0x00417B70.
pub const LOCK_417B70: LockCfg = LockCfg { motions: [0x34, 0x29, 0x35], aim_sign: -1.0 };

pub struct LockIn {
    pub unit: u32,
    /// `FUN_00a94ce0(0)`: motion ended.
    pub anim_end: bool,
    /// `FUN_00a95540(0, FUN_00a957b0(0)) != 0` (unit 4).
    pub motion_done: bool,
    /// `param_1[0x2A1] != 0`.
    pub has_target: bool,
    /// `param_1[0x248]` and `param_1[0x244]`.
    pub v248: f32,
    pub v244: f32,
}

#[derive(Debug, Default, PartialEq)]
pub struct LockOut {
    /// `(motion, blend)` played.
    pub play: Option<(u32, f32)>,
    pub set_flag: bool,
    pub update: bool,
    /// New `param_1[0x187]`.
    pub step: Option<u32>,
    /// Virtual `+0x34C` called.
    pub call_34c: bool,
    /// Added to `param_1[0x23C..=0x23F]` before the look-at call.
    pub aim_add: Option<f32>,
    /// `+0x308(0.1, 0.00017453292, 0.08726646, 0)`.
    pub look_at: bool,
    pub v248: f32,
}

/// Aim step used by the lock actions.
pub const AIM_STEP: f32 = 0.349_065_84;

/// Original: 0x004178E0 / 0x00417B70 tick, by `cfg`.
pub fn lock_step(c: &LockCfg, i: &LockIn) -> LockOut {
    let mut o = LockOut { v248: i.v248, ..Default::default() };
    match i.unit {
        0 | 1 => {
            if i.unit == 0 {
                o.play = Some((c.motions[0], PLAY_BLEND));
                o.set_flag = true;
                o.step = Some(1);
            }
            o.update = true;
            if i.anim_end {
                o.step = Some(2);
            }
        }
        2 => {
            o.play = Some((c.motions[1], 0.0));
            o.v248 = 150.0;
            o.step = Some(3);
            o.update = true;
        }
        3 => o.update = true,
        4 => {
            if i.motion_done {
                o.step = Some(5);
            } else {
                o.update = true;
            }
        }
        5 | 6 => {
            if i.unit == 5 {
                o.play = Some((c.motions[2], 0.0));
                o.set_flag = true;
                o.step = Some(6);
            }
            o.update = true;
            o.call_34c = i.anim_end;
        }
        _ => {}
    }
    if i.has_target && i.unit < 5 {
        o.aim_add = Some(c.aim_sign * AIM_STEP);
        o.look_at = true;
    }
    if o.v248 > 0.0 {
        o.v248 -= i.v244;
    }
    o
}

/// Original: 0x00418090. The four dwords copied to `+0x10F0..=0x10FC`,
/// plus the value written to `+0x1100`.
pub fn copy_10f0(src: [u32; 4]) -> ([u32; 4], u32) {
    (src, 0)
}

/// Original: 0x004180D0. 0 when the angle (`+0x1E4` of the global, radians)
/// is within 30..=150 degrees of either sign, otherwise 1.
pub fn angle_outside_bands(rad_1e4: f32) -> u32 {
    let a = (rad_1e4 * 57.295_78).abs();
    if (30.0..=150.0).contains(&a) {
        0
    } else {
        1
    }
}

/// Original: 0x00418220. Dash speed from the distance of two points:
/// `max(0.4, dist * 0.08 * (dt * 0.49))` with `dt` = `+0x910`.
pub fn dash_speed(a: [f32; 3], b: [f32; 3], dt_910: f32) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let v = dist * 0.08 * (dt_910 * 0.49);
    if 0.4 <= v {
        v
    } else {
        0.4
    }
}

/// A value written by the 0x00418280 init.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitVal {
    F(f32),
    I(u32),
}

/// Original: 0x00418280 (init). `(this offset, value)` pairs. `+0x127C`,
/// `+0x128C`, `+0x129C` and `+0x12AC` come from an uninitialised stack
/// local in the exe and are omitted.
pub fn init_fields() -> Vec<(u32, InitVal)> {
    use InitVal::{F, I};
    vec![
        (0x1204, I(1)),
        (0x1414, F(200.0)),
        (0x1098, I(0)),
        (0x1480, F(7.6)),
        (0x1214, I(0)),
        (0x1270, F(0.0)),
        (0x1274, F(0.0)),
        (0x1278, F(0.6)),
        (0x1280, F(0.0)),
        (0x1284, F(0.0)),
        (0x1288, F(0.0)),
        (0x1290, F(0.0)),
        (0x1294, F(0.0)),
        (0x1298, F(0.0)),
        (0x12A0, F(0.0)),
        (0x12A4, F(0.0)),
        (0x12A8, F(-1.0)),
        (0x13C0, I(0)),
        (0x13C8, I(0)),
        (0x12B0, F(2.0)),
        (0x13D0, I(0)),
        (0x13E4, I(0)),
        (0x1228, F(0.0)),
        (0x11FC, I(0)),
        (0x123C, F(0.0)),
        (0x11F8, I(0)),
        (0x121C, I(0)),
        (0x1220, I(0)),
        (0x13AC, I(0)),
        (0x1208, I(0)),
        (0x120C, I(0)),
        (0x11F0, I(0)),
    ]
}

/// Shared inputs of the two combo tickers.
pub struct ComboIn {
    pub unit: u32,
    /// `FUN_00a94ce0(0)`.
    pub anim_end: bool,
    /// `+0x10C0 != 0`.
    pub v10c0: bool,
    /// `+0x1110 != 0`.
    pub v1110: bool,
    /// `+0x13D4 != 0`.
    pub v13d4: bool,
    /// `+0x13E0 != 0`.
    pub v13e0: bool,
    /// `param_1[0x1D9] != 0`.
    pub v1d9: bool,
    /// `FUN_00a8cab0()` action id.
    pub action_id: u32,
    /// `FUN_00416910(6) != 0`.
    pub q416910_6: bool,
    /// `FUN_00a81330() != 0`.
    pub q_a81330: bool,
    /// `FUN_00a7c8a0() != 0`.
    pub q_a7c8a0: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct ComboOut {
    /// Calls of the virtual `+0x388(0)`.
    pub vt388: u32,
    /// `FUN_00a8cb60(n)`.
    pub next_unit: Option<u32>,
    /// `FUN_00dc1270(0,0)` then virtual `+0x30C(100, 0)`.
    pub end_fx: bool,
    /// `FUN_008e6d00` called.
    pub call_8e6d00: bool,
    /// `+0x13E0 = 0`.
    pub clear_13e0: bool,
}

/// Original: 0x00418EF0 (first combo ticker). The `+0x10C0`/`+0x1110`
/// bases are read off the `FUN_00a7c8a0()` result, interpreted as `this`.
pub fn combo_418ef0(i: &ComboIn) -> ComboOut {
    let mut o = ComboOut::default();
    if !i.q_a81330 {
        o.vt388 += 2;
    }
    if !i.q_a7c8a0 {
        o.vt388 += 1;
    }
    if !i.anim_end {
        return o;
    }
    let hit = i.v10c0;
    let next = match (i.unit, hit) {
        (2, _) => Some(3),
        (4, true) => Some(if i.v1110 { 5 } else { 9 }),
        (4, false) => Some(0xB),
        (6, true) => Some(if i.v1110 { 0x15 } else { 9 }),
        (6, false) => Some(0xD),
        (8, true) => Some(9),
        (8, false) => Some(0xF),
        (10, true) => Some(0x11),
        (10, false) => Some(0x13),
        (0x16, true) => Some(0x17),
        (0x16, false) => Some(0xB),
        (0x18, true) => Some(7),
        (0x18, false) => Some(0xD),
        _ => None,
    };
    if next.is_some() {
        o.next_unit = next;
        return o;
    }
    match i.unit {
        0xC | 0xE | 0x10 => {
            o.vt388 += 1;
            o.end_fx = true;
            o.call_8e6d00 = i.v1d9;
        }
        0x12 | 0x14 => {
            o.vt388 += 1;
            o.call_8e6d00 = i.v1d9;
        }
        _ => {}
    }
    o
}

/// Original: 0x00419560 (second combo ticker). Returns the outputs plus
/// whether `+0x13C4` must be reset (the unit changed during the call).
pub fn combo_419560(i: &ComboIn) -> (ComboOut, bool) {
    let mut o = ComboOut::default();
    if !i.q_a81330 {
        o.vt388 = 2;
        return (o, false);
    }
    if !i.q_a7c8a0 {
        o.vt388 = 1;
        return (o, false);
    }
    enum Go {
        Done,
        Next(u32),
        Reset416910,
        Clear13e0,
    }
    let end = i.anim_end;
    let on_end = |n: u32| if end { Go::Next(n) } else { Go::Done };
    // Units that wait for the buffered input flag `+0x13E0`.
    let waiting = |n: u32| {
        if !i.v13e0 {
            Go::Reset416910
        } else if !i.v10c0 {
            Go::Clear13e0
        } else {
            Go::Next(n)
        }
    };
    let go = match i.unit {
        2 => on_end(3),
        4 => waiting(5),
        6 => on_end(7),
        8 | 0x25 | 0x2D => on_end(9),
        10 => {
            if !i.v13e0 && i.v13d4 {
                Go::Done
            } else {
                waiting(0xB)
            }
        }
        0xC => on_end(0xD),
        0xE => on_end(0xF),
        0x10 => {
            if end {
                match i.action_id {
                    0x70014 => Go::Next(0x11),
                    0x7001B => Go::Next(0x1E),
                    0x7001F => Go::Next(0x26),
                    _ => Go::Reset416910,
                }
            } else {
                Go::Reset416910
            }
        }
        0x12 => on_end(0x13),
        0x14 => on_end(0x15),
        0x16 => on_end(0x17),
        0x18 => on_end(0x19),
        0x1A => waiting(0x1B),
        0x1B => on_end(0x1C),
        0x1D => {
            if end {
                o.vt388 += 1;
            }
            Go::Done
        }
        0x1F => on_end(0x20),
        0x21 => waiting(0x22),
        0x23 => on_end(0x24),
        0x27 => on_end(0x28),
        0x29 => waiting(0x2A),
        0x2B => on_end(0x2C),
        _ => Go::Done,
    };
    match go {
        Go::Done => {}
        Go::Next(n) => o.next_unit = Some(n),
        Go::Clear13e0 => {
            o.clear_13e0 = true;
            o.vt388 += 1;
        }
        Go::Reset416910 => {
            if !i.q416910_6 {
                o.clear_13e0 = true;
                o.vt388 += 1;
            }
        }
    }
    let changed = o.next_unit.map_or(false, |n| n != i.unit);
    (o, changed)
}

/// Original: 0x00419E00. When `+0x13AC != 0`, the arguments of
/// `FUN_00a8c9b0` (and the field is then cleared).
pub fn release_13ac(v13ac: u32) -> Option<(u32, u32, f32, f32)> {
    if v13ac != 0 {
        Some((0, 6, 20.0, 1.0))
    } else {
        None
    }
}

/// Original: 0x0041B200. BGM cue for `+0x14B8`; `(cue, new value)`.
pub fn bgm_sword(v14b8: i16) -> Option<(&'static str, i16)> {
    match v14b8 {
        0 => Some(("bgm_Samuel_Stage6_Sword_Lost", 1)),
        1 => Some(("bgm_Samuel_Stage6_Sword_Pickedup", 2)),
        _ => None,
    }
}

/// Original: 0x0041B240. BGM cue for `+0x14BA`; `(cue, new value)`.
pub fn bgm_finish(v14ba: i16) -> Option<(&'static str, i16)> {
    match v14ba {
        0 => Some(("bgm_Samuel_Stage6_Finish_etaer1", 2)),
        1 => Some(("bgm_Samuel_Stage6_Finish_failed", 0)),
        2 => Some(("bgm_Samuel_Stage6_Finish_succeeded", 3)),
        _ => None,
    }
}

/// Original: 0x0041B760. Virtual slot called on `*(this+0x754)` for the
/// `FUN_00ac4780()` mode, and whether `FUN_00fdbc60` follows.
pub fn mode_slot(mode: u32) -> (u32, bool) {
    match mode {
        0 => (0x5C, true),
        2 => (0x64, true),
        3 => (0x6C, true),
        4 => (0x74, true),
        _ => (0x24, false),
    }
}

/// Original: 0x0041BAB0. The two ids looked up through vt `+0x24` for the
/// health tier (`FUN_00a8eea0()`).
pub fn health_tier_ids(health: i32, v12b4: i32, v12b8: i32) -> (u32, u32) {
    if health < v12b8 {
        (0x4E, 0x52)
    } else if health < v12b4 {
        (0x4D, 0x51)
    } else {
        (0x4C, 0x50)
    }
}

/// State of 0x0041C500: `+0x14B2` (short) and the `+0x14B4` timer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub state: u16,
    pub timer: f32,
}

/// Original: 0x0041C500. `rng(lo, hi)` is `FUN_00dde300`; `q_3b`/`q_3c` are
/// `FUN_00a8c760(0x3B/0x3C) != 0`; `dt` is `+0x910`.
pub fn mood_tick(m: &mut Mood, q_3b: bool, q_3c: bool, dt: f32, mut rng: impl FnMut(f32, f32) -> f32) {
    let enter = if q_3b && m.state != 2 && m.state != 3 {
        Some(3)
    } else if q_3c && m.state != 6 && m.state != 7 {
        Some(6)
    } else {
        None
    };
    if let Some(s) = enter {
        m.state = s;
        m.timer = rng(0.0, 2.0) * 10.0 + 30.0;
    } else if m.state < 8 {
        m.timer -= dt;
        if m.timer <= 0.0 {
            m.state = 4;
            m.timer = rng(1.0, 2.0) * 60.0;
        }
    }
}

/// Original: 0x0041C730. `Some(set_flag)` when the motion plays (blend
/// 1/60): `+0xF84 != 0` and the `FUN_00a7c8a0` query holds.
pub fn play_f84(v_f84: u32, query: bool, p3: u32) -> Option<bool> {
    if v_f84 != 0 && query {
        Some(p3 == 0)
    } else {
        None
    }
}

/// Original: 0x0041C810. `+0xF7C` for id `0x20026`, else 0.
pub fn id_to_f7c(id: u32, v_f7c: u32) -> u32 {
    if id == 0x20026 {
        v_f7c
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(unit: u32) -> ComboIn {
        ComboIn {
            unit,
            anim_end: true,
            v10c0: false,
            v1110: false,
            v13d4: false,
            v13e0: false,
            v1d9: false,
            action_id: 0,
            q416910_6: true,
            q_a81330: true,
            q_a7c8a0: true,
        }
    }

    #[test]
    fn body_names() {
        let n = ["x", "_dam1_RBODY", "_dam1_CBODY"];
        assert_eq!(dam_body_slots(&n), [Some(2), None, Some(1)]);
    }

    #[test]
    fn bands() {
        assert_eq!(angle_outside_bands(0.0), 1);
        assert_eq!(angle_outside_bands(1.0), 0);
        assert_eq!(angle_outside_bands(-1.0), 0);
        assert_eq!(angle_outside_bands(3.0), 1);
    }

    #[test]
    fn speed_floor() {
        assert_eq!(dash_speed([0.0; 3], [1.0, 0.0, 0.0], 1.0), 0.4);
        assert!(dash_speed([0.0; 3], [100.0, 0.0, 0.0], 1.0) > 0.4);
    }

    #[test]
    fn simple_actions() {
        let a = simple_action(0x418A50).unwrap();
        let o = simple_step(&a, 0);
        assert_eq!(o.play, Some((0x94, 0.2)));
        assert!(o.clear_10c0 && o.add_len_13d0 && o.advance && !o.update);
        assert!(simple_step(&a, 1).update);
        assert!(simple_action(0x418E10).unwrap().clear_13e0_on_1);
        assert_eq!(simple_step(&simple_action(0x4189B0).unwrap(), 0).yaw_add, 1.570_796_4);
    }

    #[test]
    fn lock_machine() {
        let i = LockIn { unit: 2, anim_end: false, motion_done: false, has_target: true, v248: 0.0, v244: 1.0 };
        let o = lock_step(&LOCK_4178E0, &i);
        assert_eq!(o.play, Some((0x28, 0.0)));
        assert_eq!(o.v248, 149.0);
        assert_eq!(o.step, Some(3));
        assert_eq!(o.aim_add, Some(AIM_STEP));
        let o = lock_step(&LOCK_417B70, &LockIn { unit: 4, motion_done: true, ..i });
        assert_eq!(o.step, Some(5));
        assert_eq!(o.aim_add, Some(-AIM_STEP));
    }

    #[test]
    fn combo_first() {
        let mut c = combo(4);
        c.v10c0 = true;
        c.v1110 = true;
        assert_eq!(combo_418ef0(&c).next_unit, Some(5));
        c.v1110 = false;
        assert_eq!(combo_418ef0(&c).next_unit, Some(9));
        c.v10c0 = false;
        assert_eq!(combo_418ef0(&c).next_unit, Some(0xB));
        assert_eq!(combo_418ef0(&combo(10)).next_unit, Some(0x13));
        assert_eq!(combo_418ef0(&combo(0x18)).next_unit, Some(0xD));
    }

    #[test]
    fn combo_second() {
        let mut c = combo(0x10);
        c.action_id = 0x7001B;
        assert_eq!(combo_419560(&c), (ComboOut { next_unit: Some(0x1E), ..Default::default() }, true));
        c.action_id = 1;
        c.q416910_6 = false;
        let (o, changed) = combo_419560(&c);
        assert!(o.clear_13e0 && o.vt388 == 1 && !changed);
        let mut w = combo(10);
        w.v13e0 = true;
        w.v10c0 = true;
        assert_eq!(combo_419560(&w).0.next_unit, Some(0xB));
    }

    #[test]
    fn mood() {
        let mut m = Mood { state: 0, timer: 0.5 };
        mood_tick(&mut m, false, false, 1.0, |a, _| a);
        assert_eq!((m.state, m.timer), (4, 60.0));
        mood_tick(&mut m, true, false, 1.0, |_, b| b);
        assert_eq!((m.state, m.timer), (3, 50.0));
    }

    #[test]
    fn frames() {
        let p = FrameAccum {
            v_a84: 1,
            v618: 0,
            v61c: 0,
            cur_a: 5,
            len_a: 9,
            cur_b: 3,
            len_b: 2,
            v13c0: 2,
            v13c4: 0,
            v13c8: 10,
            v13cc: 0,
            v11c8: 1.0,
        };
        let o = frame_accum(&p).unwrap();
        assert_eq!((o.v13c0, o.v13c8, o.v13c4, o.v13cc), (5, 13, 0, 0));
        assert_eq!(o.call_a93020, (1.0, 1));
    }

    #[test]
    fn misc() {
        assert_eq!(health_tier_ids(5, 50, 20), (0x4E, 0x52));
        assert_eq!(health_tier_ids(30, 50, 20), (0x4D, 0x51));
        assert_eq!(health_tier_ids(60, 50, 20), (0x4C, 0x50));
        assert_eq!(mode_slot(1), (0x24, false));
        assert_eq!(bgm_finish(1), Some(("bgm_Samuel_Stage6_Finish_failed", 0)));
        assert_eq!(mode_from_17c(1, || 3), 5);
        assert_eq!(id_to_f7c(0x20026, 7), 7);
        assert!(!reticle_gate(&ReticleGate { global_flags: 0x4000_0000, v1064: 0, query_13: false }));
    }
}
