//! Sam (`Em0020`): pure decisions of the helpers in 0x0041F470..0x00422410.
#![allow(dead_code)]

/// Original: 0x0041F470 (guard-break check). True when the state change
/// (`FUN_00a8cca0(1)`, `FUN_00a8cb60(0)`) is issued.
pub fn f470(v_a8c: f32, flag_f: bool) -> bool {
    v_a8c <= 6.25 && flag_f
}

/// Original: 0x0041F4B0. Same as `f470` with a `current state > 0` gate.
pub fn f4b0(v_a8c: f32, cur_state: i32, flag_f: bool) -> bool {
    v_a8c <= 6.25 && cur_state > 0 && flag_f
}

/// Original: 0x0041F500 (low-HP test). True when `+0x870 <= +0x874 / 10`;
/// the flag-10 effects follow, then `FUN_0041F350` always runs.
pub fn f500_low_hp(v870: i32, v874: i32) -> bool {
    v870 <= v874 / 10
}

/// Original: 0x0041F620. `kind` is `*param_2`, `damage_cap` is
/// `FUN_0041BB20() & 0xFFFF`.
pub fn f620(kind: i32, flag_10: bool, damage_cap: i32, v10cc: i32, flag_37: bool) -> bool {
    if kind == 0x4f {
        return false;
    }
    if !flag_10 && damage_cap <= v10cc {
        if !flag_37 {
            return false;
        }
        if kind == 0x2f {
            return false;
        }
    }
    true
}

/// Result of 0x0041F670.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct F670 {
    pub v12c8: i32,
    pub clear_10e4: bool,
    /// State requested through `FUN_0041BE30`.
    pub request: Option<u32>,
}

/// Original: 0x0041F670. `roll` is `FUN_00dde2a0(0, 1)`.
pub fn f670(param: i32, roll: i16) -> F670 {
    if param == 0 {
        return F670 { v12c8: 0, clear_10e4: false, request: None };
    }
    F670 {
        v12c8: 1,
        clear_10e4: true,
        request: match roll {
            0 => Some(0x80001),
            1 => Some(0x80002),
            _ => None,
        },
    }
}

/// One step of 0x0041F750 (`em0026_*` motion script on `+0x14B2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct F750 {
    pub motion: Option<&'static str>,
    /// Blend time passed with the motion.
    pub blend: f32,
    pub new_state: i16,
    /// The owner's virtual `+0x64` call is made.
    pub update: bool,
}

/// Original: 0x0041F750. `finished` is `FUN_00a94ce0(0)` (only used where the
/// original asks). Returns `None` for states with no case.
pub fn f750(state: i16, finished: bool) -> Option<F750> {
    let blend = if state != 0 { 0.016666668 } else { 0.16666667 };
    // (motion, next state, then-kind) kinds: 0 update only, 1 update + finished->0,
    // 2 update + finished->0x10.
    let (motion, next, kind): (Option<&'static str>, i16, u8) = match state {
        0 => (Some("em0026_0000"), 1, 0),
        1 => (None, 1, 0),
        2 => (Some("em0026_0001"), 3, 1),
        3 | 7 | 0xb | 0x13 => (None, state, 1),
        4 => (Some("em0026_0010"), 5, 1),
        5 | 9 | 0xd | 0x11 => (None, state, 1),
        6 => (Some("em0026_0002"), 7, 1),
        8 => (Some("em0026_0080"), 9, 1),
        10 => (Some("em0026_0081"), 0xb, 1),
        0xc => (Some("em0026_0082"), 0xd, 1),
        0xe => (Some("em0026_a600"), 0xf, 2),
        0xf => (None, 0xf, 2),
        0x10 => (Some("em0026_a6f0"), 0x11, 1),
        0x12 => (Some("em0026_a6f2"), 0x13, 1),
        _ => return None,
    };
    let new_state = match kind {
        1 if finished => 0,
        2 if finished => 0x10,
        _ => next,
    };
    Some(F750 { motion, blend, new_state, update: true })
}

/// Written fields of 0x00420370 (non-sub-phase part).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range420370 {
    pub v1108: i32,
    pub v10ac: f32,
    pub v10a4: f32,
    pub v10a8: f32,
}

/// Original: 0x00420370. `matched` = the `+0xA84` object exists and answers
/// the `DAT_01BE9DB8` query; `obj_2de` is `obj[0x2DE] != 0`.
pub fn range_420370(matched: bool, v1370: i32, v_a8c: f32, v910: f32, obj_2de: bool, cur: Range420370) -> Range420370 {
    let mut s = cur;
    if matched {
        let edge = if v1370 == 0 { 20.0 } else { 10.0 };
        if edge < v_a8c {
            s.v1108 = if v_a8c > 50.0 { 2 } else { 1 };
            s.v10ac = v910 + s.v10ac;
        } else {
            s.v1108 = 0;
            if obj_2de {
                s.v10ac = 0.0;
            }
        }
    }
    if s.v1108 != 2 {
        s.v10a8 = 0.0;
        s.v10a4 += 1.0;
    } else {
        s.v10a4 = 0.0;
        s.v10a8 += 1.0;
    }
    s
}

/// Inputs of the non-sub-phase part of 0x00420530 (request pre-state).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pre530In {
    /// Requested state, masked later with 0xFFFF0000.
    pub req: u32,
    /// `+0x618`, `+0x1084`.
    pub v618: u32,
    pub v1084: u32,
    pub vdc0: i32,
    pub v1370: i32,
    pub v12c8: i32,
    pub v10e8: i32,
    pub v108c: i32,
    pub v1390: i32,
    pub cur_state: u32,
    /// State read at the end (`FUN_00a8cab0` after the virtual calls).
    pub cur_after: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pre530Out {
    /// `+0x137C = (int)(rand(0, 4) * 10 + 150)`: needs the random draw.
    pub wants_137c_roll: bool,
    pub v10e4: Option<i32>,
    pub clear_12c8: bool,
    pub clear_10cc: bool,
    pub v108c: i32,
    pub v1380: f32,
    pub v10bc: i32,
    pub v1390: i32,
    pub d8b0: (bool, i32),
}

/// Original: 0x00420530.
pub fn pre_530(i: Pre530In) -> Pre530Out {
    let req = i.req & 0xffff_0000;
    let old = i.v618 & 0xffff_0000;
    let mut o = Pre530Out { v1380: 1.0, v10bc: 0, v1390: i.v1390, ..Default::default() };
    if req == 0x20000 && (i.v1084 & 0xffff_0000) != 0x20000 && i.vdc0 != 2 {
        o.wants_137c_roll = true;
    }
    if old == 0x30000 && req == 0x40000 && i.v10e8 == 0 {
        o.v10e4 = Some(150);
    }
    if i.v12c8 != 0
        && ((old == 0x30000 && req != 0x30000 && (i.v1084 & 0xffff_0000) == 0x80000) || req == 0x40000)
    {
        o.clear_12c8 = true;
    }
    o.d8b0 = super::setup::d8b0(req);
    o.clear_10cc = if i.v1370 == 0 { req == 0x30000 } else { req == 0x80000 };
    o.v108c = if i.req == i.cur_state { i.v108c + 1 } else { 0 };
    if i.v1390 == 0 && i.cur_after == 0x30025 && i.cur_state != i.req {
        o.v1390 = 1;
    }
    o
}

/// Original: 0x00421570. Each entry is `Some(obj[0x4B0])` when
/// `FUN_00a81330` accepts the slot.
pub fn scan_421570(entries: &[Option<i32>]) -> i32 {
    entries.iter().any(|e| *e == Some(0x10010)) as i32
}

/// Original: 0x00421A00. True when state 0x3001A is requested (and `+0x1380 = 1.0`).
pub fn a00(cur_state: i32, v_a90: f32) -> bool {
    cur_state > 0 && v_a90 <= 81.0
}

/// Tail of 0x00422050 (after the motion switch). Returns what happens:
/// `Tail422050::Timer(new)`, `Phase4`, or `Request(state)`/`None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tail422050 {
    Timer(f32),
    Phase4,
    Request(u32),
    Nothing,
}

/// Original: 0x00422050 (tail only). `v61c` is `+0x61C`, `timer` `+0x920`,
/// `delta` `+0x910`, `roll` `FUN_00dde2a0(0, 1)`.
pub fn tail_422050(v61c: i32, timer: f32, delta: f32, in_subphase: bool, roll: i16) -> Tail422050 {
    if v61c >= 4 {
        return Tail422050::Nothing;
    }
    if timer > 0.0 {
        return Tail422050::Timer(timer - delta);
    }
    if in_subphase {
        return Tail422050::Phase4;
    }
    match roll {
        0 => Tail422050::Request(0x20004),
        1 => Tail422050::Request(0x20003),
        _ => Tail422050::Nothing,
    }
}

/// Original: 0x00422410. State requested from the `FUN_0041DBB0` answer.
pub fn s422410(d_bb0: bool) -> u32 {
    if d_bb0 {
        0x10000
    } else {
        0x20000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_ones() {
        assert!(f470(6.25, true) && !f470(7.0, true) && !f4b0(1.0, 0, true));
        assert!(f500_low_hp(300, 3000) && !f500_low_hp(301, 3000));
        assert!(!f620(0x4f, false, 0, 0, true) && f620(1, true, 0, 0, false));
        assert!(!f620(1, false, 1, 5, false) && !f620(0x2f, false, 1, 5, true));
        assert_eq!(f670(1, 1).request, Some(0x80002));
        assert_eq!(f670(0, 1).v12c8, 0);
        assert!(a00(1, 81.0) && !a00(0, 1.0));
        assert_eq!(scan_421570(&[None, Some(0x10010)]), 1);
        assert_eq!(s422410(true), 0x10000);
    }

    #[test]
    fn motion_script() {
        let s = f750(0, false).unwrap();
        assert_eq!((s.motion, s.new_state), (Some("em0026_0000"), 1));
        assert_eq!(f750(2, true).unwrap().new_state, 0);
        assert_eq!(f750(0xf, true).unwrap().new_state, 0x10);
        assert_eq!(f750(0x14, true), None);
    }

    #[test]
    fn range_and_pre() {
        let cur = Range420370 { v1108: 0, v10ac: 1.0, v10a4: 0.0, v10a8: 0.0 };
        let r = range_420370(true, 0, 60.0, 2.0, false, cur);
        assert_eq!((r.v1108, r.v10ac, r.v10a8), (2, 3.0, 1.0));
        let r = range_420370(true, 1, 5.0, 2.0, true, cur);
        assert_eq!((r.v1108, r.v10ac, r.v10a4), (0, 0.0, 1.0));
        let o = pre_530(Pre530In { req: 0x40000, v618: 0x30001, v12c8: 1, cur_state: 0x40000, v108c: 2, ..Default::default() });
        assert_eq!((o.v10e4, o.clear_12c8, o.v108c), (Some(150), true, 3));
        assert_eq!(tail_422050(1, 0.0, 1.0, false, 1), Tail422050::Request(0x20003));
    }
}
