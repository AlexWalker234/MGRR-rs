//! Pure decisions of the Em0010 soldier block `0x00B34D50..0x00B3DAC0`
//! (class tests, armor break, request gates, motion id choices).
//!
//! Offsets are object offsets; engine calls are returned as values.

pub const CLASS_20170: u32 = 0x20170;
pub const CLASS_20152: u32 = 0x20152;
pub const CLASS_20150: u32 = 0x20150;
pub const CLASS_20144: u32 = 0x20144;

/// Original: 0x00B34D50 (Em0010 is class 20170)
pub fn is_class_20170(c4b0: u32) -> bool {
    c4b0 == CLASS_20170
}

/// Original: 0x00B34D70 (Em0010 is class 20144/20152/20170)
pub fn is_class_20144_52_70(c4b0: u32) -> bool {
    c4b0 == CLASS_20144 || c4b0 == CLASS_20152 || c4b0 == CLASS_20170
}

/// Original: 0x00B354B0 (Em0010 weapon kind for vt+0x344)
pub fn weapon_kind_b354b0(c4b0: u32) -> i32 {
    weapon_kind(c4b0)
}

/// Original: 0x00B35560 (Em0010 weapon kind for vt+0x344)
pub fn weapon_kind_b35560(c4b0: u32) -> i32 {
    weapon_kind(c4b0)
}

fn weapon_kind(c: u32) -> i32 {
    if c == CLASS_20150 || c == CLASS_20152 {
        1
    } else if c == CLASS_20170 {
        2
    } else {
        0
    }
}

pub const ARMOR_CHEST: u32 = 0x40000;
pub const ARMOR_R_LEG: u32 = 0x80000;
pub const ARMOR_L_LEG: u32 = 0x100000;
pub const ARMOR_R_ARM: u32 = 0x200000;
pub const ARMOR_L_ARM: u32 = 0x400000;

pub(crate) const FX_TABLE: [i32; 8] = [0x149, 0x14F, 0x148, 0x14E, 0x14A, 0x150, 0x14B, 0x151];

/// One armor piece to shed: flag bit set in int 0x377 and the effect id
/// (spawned through vt+0x358 only when `flag_effect != 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmorBreak {
    pub bit: u32,
    pub effect: Option<i32>,
}

/// Original: 0x00B35070 (Em0010 armor break by part)
///
/// `part` 0x4D chest, 0x4C R leg, 0x4B L leg, 0x4A R arm, 0x49 L arm; the
/// cases fall through in that order unless `break_only`. `armor` is int 0x377.
pub fn armor_break_b35070(part: u32, break_only: bool, c4b0: u32, armor: u32) -> Vec<ArmorBreak> {
    let mut out = Vec::new();
    let is70 = c4b0 == CLASS_20170;
    let u = (c4b0 == CLASS_20152) as usize;
    if !(0x49..=0x4D).contains(&part) {
        return out;
    }
    let mut p = part;
    loop {
        let (bit, eff) = match p {
            0x4D => (ARMOR_CHEST, if is70 { Some(0x156) } else { None }),
            0x4C => (ARMOR_R_LEG, Some(if is70 { 0x157 } else { FX_TABLE[u + 4] })),
            0x4B => (ARMOR_L_LEG, Some(if is70 { 0x158 } else { FX_TABLE[u + 6] })),
            0x4A => (ARMOR_R_ARM, Some(if is70 { 0x154 } else { FX_TABLE[u] })),
            _ => (ARMOR_L_ARM, Some(if is70 { 0x155 } else { FX_TABLE[u + 2] })),
        };
        if armor & bit == 0 {
            out.push(ArmorBreak { bit, effect: eff });
        }
        if break_only || p == 0x49 {
            break;
        }
        p -= 1;
    }
    out
}

/// Inputs of the health-fraction armor break at `0x00B36020`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HealthBreakIn {
    pub c4b0: u32,
    /// int 0x377
    pub armor: u32,
    pub cur: f32,
    pub max: f32,
    /// floats at int 0x6C0..=0x6C4
    pub frac: [f32; 5],
}

/// Which `armor_break_b35070` call `0x00B36020` makes: `(part, break_only)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthBreak {
    None,
    Part(u32, bool),
}

/// Original: 0x00B36020 (Em0010 armor break by health fraction)
pub fn health_break_b36020(i: &HealthBreakIn) -> HealthBreak {
    let ok = i.c4b0 == CLASS_20150 || i.c4b0 == CLASS_20152 || i.c4b0 == CLASS_20170;
    if !ok || i.armor & ARMOR_CHEST != 0 {
        return HealthBreak::None;
    }
    let t = |k: usize| i.frac[k] * i.max;
    if i.cur < t(4) {
        HealthBreak::Part(0x4D, false)
    } else if i.cur < t(3) {
        HealthBreak::Part(0x4C, false)
    } else if i.cur >= t(2) {
        if i.cur < t(1) {
            HealthBreak::Part(0x4A, false)
        } else if i.cur >= t(0) {
            HealthBreak::None
        } else {
            HealthBreak::Part(0x49, false)
        }
    } else {
        HealthBreak::Part(0x4B, false)
    }
}

/// Original: 0x00B374D0 (Em0010 motion id and rate)
///
/// Returns `(motion id, rate)`; `rng7` is RNG(0,7).
pub fn motion_b374d0(armor: u32, c4f7: i32, c4b0: u32, rng7: usize) -> (i32, f32) {
    const RATE: [f32; 8] = [1.15, 1.1, 0.85, 0.9, 1.0, 0.98, 1.05, 0.95];
    let mut id = 0x240;
    if c4f7 == 2 || c4f7 == 3 {
        id = 0x31;
    }
    if armor & 0x8000 != 0 {
        id = if c4b0 == CLASS_20150 || c4b0 == CLASS_20152 { 0x460 } else { 0x453 };
    }
    (id, RATE[rng7 & 7])
}

/// Original: 0x00B37970 (Em0010 timer after motion 0x1F2)
pub fn timer_b37970(w639: i32, c4a8: u32) -> f32 {
    let mut t = w639 as f32 * 60.0;
    if c4a8 & 0x40 != 0 {
        t += 120.0;
    }
    t
}

/// Original: 0x00B3AD10 (Em0010 transition table lookup)
///
/// `w19d0` is the float at +0x19D0 and `both_players` the two player-exists
/// tests.
pub fn transition_b3ad10(w19d0: f32, w13dc: i32, w13e0: i32, both_players: bool) -> Option<i32> {
    if !(w19d0 <= 0.0) || !both_players {
        return None;
    }
    match (w13dc, w13e0) {
        (1, 2) => Some(0x2000B),
        (2, 1) => Some(0x20009),
        (6, 2) => Some(0x40000),
        (2, 6) => Some(0x40001),
        (1, 3) => Some(0x3000A),
        (3, 1) => Some(0x30009),
        (7, 3) => Some(0xD0002),
        (3, 7) => Some(0xD0003),
        _ => None,
    }
}

/// Inputs of `0x00B3B2B0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct B3b2b0In {
    pub w4e4: i32,
    pub wfa4: i32,
    pub ddc: u32,
    pub dd8: u32,
    /// `0x00B2EB60() != 0`
    pub can: bool,
    pub action: u32,
    pub wf8c: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct B3b2b0Out {
    /// new +0xDD8
    pub dd8: u32,
    /// Some(request id) when the request (and +0xD44 |= 0x4000000) fires.
    pub request: Option<i32>,
}

/// Original: 0x00B3B2B0 (Em0010 guard request 0x24/0x25)
pub fn guard_b3b2b0(i: &B3b2b0In) -> B3b2b0Out {
    let none = |dd8| B3b2b0Out { dd8, request: None };
    if i.w4e4 != 0 || i.wfa4 != 0 || i.ddc & 0x2000 != 0 || i.dd8 & 0x800 != 0 {
        return none(i.dd8);
    }
    if !i.can {
        return none(i.dd8 & 0xFDFF_FFFF);
    }
    let hi = i.action & 0xFFFF_0000;
    let blocked_hi = hi == 0xA0000
        || hi == 0xB0000
        || hi == 0x100000
        || (i.ddc & 0x8000 != 0 && i.wf8c != 0 && hi == 0x110000);
    if i.dd8 & 0x0200_0000 == 0 {
        let dd8 = i.dd8 | 0x0200_0000;
        if i.action == 0x1F || i.action == 0x23 || blocked_hi {
            return none(dd8);
        }
        B3b2b0Out { dd8, request: Some(0x24) }
    } else {
        if matches!(i.action, 0x1F | 0x23 | 0x24 | 0x25) || blocked_hi {
            return none(i.dd8);
        }
        B3b2b0Out { dd8: i.dd8, request: Some(0x25) }
    }
}

/// Attach/detach helper chosen by `0x00B3B490`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attach {
    /// 0x00B3A3A0
    A3a3a0,
    /// 0x00B3A190
    A3a190,
    /// 0x00B3AA30(1) then 0x00B3AA30(0)
    Aa30Both,
}

/// Original: 0x00B3B490 (Em0010 attach choice by weapon type)
pub fn attach_b3b490(w13dc: i32) -> Attach {
    match w13dc {
        5 => Attach::A3a3a0,
        6 => Attach::Aa30Both,
        _ => Attach::A3a190,
    }
}

/// Calls made by `0x00B3B4E0`, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct B3b4e0Out {
    /// Function addresses called in order.
    pub calls: Vec<u32>,
    /// `+0xDD8 &= 0xDFFFFFFF` then (if 0x00B333B0 != 0) 0x00B2BCA0.
    pub clear_dd8_bit: bool,
}

/// Original: 0x00B3B4E0 (Em0010 attach by transition id)
pub fn attach_b3b4e0(id: i32) -> B3b4e0Out {
    let mut o = B3b4e0Out::default();
    match id {
        0x40000 => o.calls = vec![0xB3ABA0, 0xB3ABA0, 0xB3A3A0],
        0x30009 | 0x20009 | 0xD0003 => o.calls = vec![0xB3A190, 0xB3A480],
        0x2000B | 0x3000A | 0xD0002 => o.calls = vec![0xB3A290, 0xB3A3A0],
        0x40001 => o.calls = vec![0xB3AA30, 0xB3AA30, 0xB3A480],
        0xD0000 | 0xD0001 => o.clear_dd8_bit = true,
        _ => {}
    }
    o
}

/// Original: 0x00B3C880 (Em0010 hit-flag to reaction request ids)
///
/// `flags` is hit word 0x24, `b93` the byte at +0x93, `kind` the first hit
/// word, `vt1d8` the vt+0x1D8 result. Returns `(handled, requests,
/// set_4e9)`.
pub fn reactions_b3c880(flags: u32, b93: u8, kind: i32, vt1d8: bool) -> (bool, Vec<i32>, bool) {
    let mut r = Vec::new();
    let mut any = false;
    let mut push = |hit: bool, id: i32, r: &mut Vec<i32>| {
        if hit {
            r.push(id);
            any = true;
        }
    };
    push(flags & 0x1000_0000 != 0, 0xA000F, &mut r);
    push(flags & 0x0800_0000 != 0, 0xA0012, &mut r);
    push(flags & 0x0200_0000 != 0, 0xA0004, &mut r);
    push(b93 & 1 != 0, 0xA000C, &mut r);
    push(flags & 0x0080_0000 != 0, 0xA0005, &mut r);
    push(flags & 0x8000_0000 != 0, 0xA0017, &mut r);
    push(flags & 0x4000_0000 != 0, 0xA0018, &mut r);
    push(flags & 0x2000_0000 != 0, 0xA0019, &mut r);
    push(kind == 0x4C || kind == 0x4B, 0xA0014, &mut r);
    if vt1d8 {
        r.push(0xA0006);
        let set = b93 & 1 != 0;
        if set {
            r.push(0xA0007);
        }
        return (true, r, set);
    }
    (any, r, false)
}

/// Motion for `0x00B3D940` step 0: `rng` is RNG(1,1000); `w1748` flag byte.
/// Returns `(motion, flags)`.
pub fn motion_b3d940(rng: u32, w1748: u8) -> (i32, u32) {
    let id = if rng & 1 != 0 { 0x1E4 } else { 0x1E3 };
    (id, flags_b3dac0(w1748))
}

/// Original: 0x00B3DAC0 (Em0010 step 0 motion flags; motion 0x1A8)
pub fn flags_b3dac0(w1748: u8) -> u32 {
    if w1748 & 1 != 0 {
        0x8000040
    } else {
        0x8000000
    }
}

/// Original: 0x00B3CE80 (Em0010 step 2 motion id)
pub fn motion_b3ce80(armor: u32) -> i32 {
    if armor & 0x8000 != 0 {
        0x481
    } else {
        0x1D5
    }
}

/// Original: 0x00B3D300 (Em0010 turn-around motion ids)
///
/// Motion ids for `0x00B3D300` steps. `step` 0/2/4, `side` = int 0x250.
pub fn motion_b3d300(step: u32, c4b0: u32, side: i32) -> Option<i32> {
    let is70 = c4b0 == CLASS_20170;
    match step {
        0 => Some(if side == 1 { 0x4C7 } else if is70 { 0x550 } else { 0x4C3 }),
        2 => Some(if side == 1 { 0x4C8 } else if is70 { 0x551 } else { 0x4C4 }),
        4 => Some(if side == 1 { 0x4C9 } else if is70 { 0x552 } else { 0x4C5 }),
        _ => None,
    }
}

/// Inputs shared by the idle/approach request gates (`0x00B3C430/C5D0`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ReqIn {
    /// `+0x61C != 0 && +0xA84 != 0`
    pub active: bool,
    /// +0x1088 (float cooldown)
    pub cool: f32,
    /// `0x00C15850() != 0`
    pub c15850: bool,
    pub w18e8: i32,
    pub w18f0: i32,
    pub w13dc: i32,
    pub w13b8: i32,
    /// +0xA8C (squared distance)
    pub dist2: f32,
    /// +0xDDC low byte
    pub ddc: u8,
    /// +0x924 timer, +0x910 frame step
    pub t924: f32,
    pub t910: f32,
    pub wfb0: i32,
    pub wfb4: i32,
    /// RNG(0,1) != 0 for the 0x1A/0x1B pick
    pub rng_a: bool,
    /// RNG(0,100) & 1
    pub rng_b: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReqOut {
    pub requests: Vec<i32>,
    /// `0x00C27260(2.5)` is called.
    pub cooldown_call: bool,
    pub t924: f32,
}

fn near_ok(i: &ReqIn) -> bool {
    i.cool < 0.0
        && i.c15850
        && i.w18e8 != 0
        && i.w18f0 != 0
        && i.w13dc == 1
        && i.w13b8 != 0
        && i.dist2 < 36.0
}

fn close_branch(i: &ReqIn, out: &mut ReqOut) {
    if i.ddc & 0x20 == 0 {
        if i.dist2 < 4.0 {
            out.requests.push(0x10000);
            if i.rng_b {
                out.requests.push(0x10001);
            }
        }
    } else {
        out.requests.push(0x10002);
    }
    out.cooldown_call = true;
}

fn timer_branch(i: &ReqIn, out: &mut ReqOut, gate_fb0: bool) {
    if i.w18f0 != 0 {
        let t = i.t924 - i.t910;
        out.t924 = if t >= 0.0 { t } else { 0.0 };
        return;
    }
    let t = i.t910 + i.t924;
    out.t924 = t;
    if t <= 60.0 {
        return;
    }
    if gate_fb0 {
        if i.rng_a && i.wfb0 != 0 {
            out.requests.push(0x1A);
        } else if i.wfb4 != 0 {
            out.requests.push(0x1B);
        }
    } else if i.rng_a {
        out.requests.push(0x1A);
    } else {
        out.requests.push(0x1B);
    }
}

/// Original: 0x00B3C430 (Em0010 idle/approach request, gated by +0xFB0/+0xFB4)
pub fn req_b3c430(i: &ReqIn) -> ReqOut {
    let mut o = ReqOut { t924: i.t924, ..Default::default() };
    if !i.active {
        return o;
    }
    if near_ok(i) {
        close_branch(i, &mut o);
        return o;
    }
    timer_branch(i, &mut o, true);
    o
}

/// Original: 0x00B3C5D0 (Em0010 idle/approach request)
pub fn req_b3c5d0(i: &ReqIn) -> ReqOut {
    let mut o = ReqOut { t924: i.t924, ..Default::default() };
    if !i.active {
        return o;
    }
    if near_ok(i) {
        close_branch(i, &mut o);
        return o;
    }
    timer_branch(i, &mut o, false);
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_tests() {
        assert!(is_class_20170(0x20170));
        assert!(is_class_20144_52_70(0x20152));
        assert!(!is_class_20144_52_70(0x20150));
        assert_eq!(weapon_kind_b354b0(0x20150), 1);
        assert_eq!(weapon_kind_b35560(0x20170), 2);
        assert_eq!(weapon_kind_b35560(0x20010), 0);
    }

    #[test]
    fn armor_fallthrough() {
        let v = armor_break_b35070(0x4D, false, 0x20170, 0);
        assert_eq!(v.len(), 5);
        assert_eq!(v[0], ArmorBreak { bit: ARMOR_CHEST, effect: Some(0x156) });
        assert_eq!(v[4].effect, Some(0x155));
        let v = armor_break_b35070(0x4A, true, 0x20152, 0);
        assert_eq!(v, vec![ArmorBreak { bit: ARMOR_R_ARM, effect: Some(0x14F) }]);
        assert_eq!(armor_break_b35070(0x4C, false, 0x20150, ARMOR_R_LEG).len(), 3);
    }

    #[test]
    fn health_thresholds() {
        let mut i = HealthBreakIn {
            c4b0: 0x20150,
            cur: 30.0,
            max: 100.0,
            frac: [0.8, 0.6, 0.4, 0.2, 0.05],
            ..Default::default()
        };
        assert_eq!(health_break_b36020(&i), HealthBreak::Part(0x4B, false));
        i.cur = 3.0;
        assert_eq!(health_break_b36020(&i), HealthBreak::Part(0x4D, false));
        i.cur = 90.0;
        assert_eq!(health_break_b36020(&i), HealthBreak::None);
        i.c4b0 = 0x20010;
        assert_eq!(health_break_b36020(&i), HealthBreak::None);
    }

    #[test]
    fn motions() {
        assert_eq!(motion_b374d0(0x8000, 0, 0x20152, 2), (0x460, 0.85));
        assert_eq!(motion_b374d0(0, 3, 0, 0).0, 0x31);
        assert_eq!(timer_b37970(2, 0x40), 240.0);
        assert_eq!(motion_b3d300(2, 0x20170, 1), Some(0x4C8));
        assert_eq!(motion_b3d940(1, 1), (0x1E4, 0x8000040));
        assert_eq!(motion_b3ce80(0x8000), 0x481);
    }

    #[test]
    fn transitions_and_guard() {
        assert_eq!(transition_b3ad10(0.0, 1, 2, true), Some(0x2000B));
        assert_eq!(transition_b3ad10(1.0, 1, 2, true), None);
        let i = B3b2b0In { can: true, action: 5, ..Default::default() };
        assert_eq!(guard_b3b2b0(&i), B3b2b0Out { dd8: 0x0200_0000, request: Some(0x24) });
        let j = B3b2b0In { dd8: 0x0200_0000, ..i };
        assert_eq!(guard_b3b2b0(&j).request, Some(0x25));
        assert_eq!(attach_b3b490(6), Attach::Aa30Both);
        assert_eq!(attach_b3b4e0(0x40001).calls.len(), 3);
    }

    #[test]
    fn reactions_and_requests() {
        let (h, r, s) = reactions_b3c880(0x1000_0000, 1, 0x4C, true);
        assert!(h && s);
        assert_eq!(r, vec![0xA000F, 0xA000C, 0xA0014, 0xA0006, 0xA0007]);
        let i = ReqIn {
            active: true,
            cool: -1.0,
            c15850: true,
            w18e8: 1,
            w18f0: 1,
            w13dc: 1,
            w13b8: 1,
            dist2: 1.0,
            ddc: 0x20,
            ..Default::default()
        };
        assert_eq!(req_b3c430(&i).requests, vec![0x10002]);
        let j = ReqIn { active: true, t924: 59.0, t910: 2.0, rng_a: true, wfb0: 1, ..Default::default() };
        assert_eq!(req_b3c430(&j).requests, vec![0x1A]);
        let k = ReqIn { active: true, t924: 60.0, t910: 1.0, ..Default::default() };
        assert_eq!(req_b3c5d0(&k).requests, vec![0x1B]);
    }
}
