//! Distance/angle "goto" chains of the Em0010 soldier think states
//! (`0x00B3BF00`, `0x00B3C270`, `0x00B3C750`). Engine calls come back as
//! values; field names are object offsets.
//!
//! x87 polarity: `FLD c; FCOMP m; TEST AH,0x41; JNZ` falls through only when
//! `c > m`, and `TEST AH,0x5; JP` falls through only when `c < m`; both are
//! false for NaN, the same as strict float comparisons here.

/// Squared distances compared against `+0xA8C`.
const D4: f32 = 4.0;
const D9: f32 = 9.0;
const D16: f32 = 16.0;
const D25: f32 = 25.0;
const D64: f32 = 64.0;
const D144: f32 = 144.0;
/// Angles compared against `+0xAA0` / `+0xA9C`.
const A30: f32 = 0.5235988;
const A45: f32 = 0.7853982;
const A125: f32 = 2.1816616;
/// `+0x924` limit (`0x0163B958`).
const T60: f32 = 60.0;
/// `0x00C27260` argument (`0x0163D2A0`).
const ATTACK_WAIT: f32 = 2.5;

/// `0x00DDE2D0(lo,hi)` short and `0x00DDE2A0(lo,hi)` int random draws, in call order.
pub trait ThinkRng {
    fn short(&mut self, lo: i16, hi: i16) -> i16;
    fn int(&mut self, lo: i32, hi: i32) -> i32;
}

/// Fields read by the think chains.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThinkIn {
    pub w61c: i32,
    pub wa84: i32,
    pub wbe8: i32,
    pub w1088: f32,
    /// `0x00C15850()` on `0x01BEBD80`
    pub c15850: bool,
    pub w18e8: i32,
    pub w18f0: i32,
    pub w13dc: i32,
    pub w13b8: i32,
    pub wddc: u32,
    /// squared distance
    pub wa8c: f32,
    pub wa9c: f32,
    pub waa0: f32,
    pub w910: f32,
    pub w920: f32,
    pub w924: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThinkOut {
    /// `0x00B39F00(id,0,0,0)` in call order
    pub requests: Vec<u32>,
    /// `0x00C27260(v)` on `0x01BEBD80`
    pub c27260: Option<f32>,
    /// `vt+0x34C` tail call
    pub vt34c: bool,
    /// new `+0x924`
    pub w924: f32,
}

impl ThinkIn {
    /// shared gate: `0 > +0x1088`, global check, `+0x18E8`, `+0x18F0`,
    /// `+0x13DC == 1`, `+0x13B8`
    fn attack_gate(&self) -> bool {
        0.0 > self.w1088
            && self.c15850
            && self.w18e8 != 0
            && self.w18f0 != 0
            && self.w13dc == 1
            && self.w13b8 != 0
    }
}

fn out(i: &ThinkIn) -> ThinkOut {
    ThinkOut { w924: i.w924, ..Default::default() }
}

/// `0x10000`, then `0x10001` on an odd `0x00DDE2A0(0,100)`, then the wait reset.
fn attack_10000(o: &mut ThinkOut, rng: &mut dyn ThinkRng) {
    o.requests.push(0x10000);
    if rng.int(0, 100) & 1 != 0 {
        o.requests.push(0x10001);
    }
    o.c27260 = Some(ATTACK_WAIT);
}

fn attack_10002(o: &mut ThinkOut) {
    o.requests.push(0x10002);
    o.c27260 = Some(ATTACK_WAIT);
}

/// Original: 0x00B3BF00 (Em0010 blade think: move/turn/attack choice)
pub fn think_b3bf00(i: &ThinkIn, rng: &mut dyn ThinkRng) -> ThinkOut {
    let mut o = out(i);
    if i.wbe8 != 0 || i.w61c == 0 || i.wa84 == 0 {
        return o;
    }
    if i.attack_gate() && D25 > i.wa8c {
        if i.wddc & 0x40 == 0 {
            attack_10002(&mut o);
            return o;
        }
        if D4 > i.wa8c {
            attack_10000(&mut o, rng);
            return o;
        }
    }
    // 0x00B3BFFE
    if (D64 < i.wa8c && A30 > i.waa0 && i.w18f0 != 0) || (D144 < i.wa8c && A45 > i.waa0) {
        o.requests.push(0x13);
        return o;
    }
    if D25 < i.wa8c && A45 > i.waa0 && i.w13dc == 1 && i.w13b8 != 0 {
        o.requests.push(0xF);
        if i.wddc & 0x20 != 0
            && rng.short(0, 3) == 0
            && i.c15850
            && i.w18e8 != 0
            && i.w18f0 != 0
        {
            attack_10002(&mut o);
        }
        return o;
    }
    if D9 > i.wa8c && A45 > i.waa0 && i.w13dc == 1 && i.w13b8 != 0 {
        o.requests.push(0x12);
        if i.wddc & 0x40 != 0
            && rng.short(0, 3) == 0
            && i.c15850
            && i.w18e8 != 0
            && i.w18f0 != 0
        {
            attack_10000(&mut o, rng);
        }
        return o;
    }
    // 0x00B3C1AD: turn requests on `+0xA9C`
    if A45 < i.wa9c {
        o.requests.push(0x18);
    }
    if A125 < i.wa9c {
        o.requests.push(0x16);
        return o;
    }
    if -A45 > i.wa9c {
        o.requests.push(0x17);
    }
    if -A125 > i.wa9c {
        o.requests.push(0x16);
        return o;
    }
    if !(0.0 > i.w920) && i.w18f0 != 0 {
        return o;
    }
    o.requests.push(if rng.short(0, 1) != 0 { 0x10 } else { 0x11 });
    o
}

/// Original: 0x00B3C270 (Em0010 run think: attack / dash / wait)
pub fn think_b3c270(i: &ThinkIn, rng: &mut dyn ThinkRng) -> ThinkOut {
    let mut o = out(i);
    if i.w61c != 0 && i.wa84 != 0 {
        if i.attack_gate() && i.wddc & 0x20 != 0 && D25 > i.wa8c {
            attack_10002(&mut o);
            return o;
        }
        let far = D64 < i.wa8c && A30 > i.waa0;
        if far && i.w18f0 != 0 {
            o.requests.push(0x13);
            return o;
        }
        if !far && i.w18f0 != 0 {
            // 0x00B3C3AF
            o.w924 = i.w924 - i.w910;
            if o.w924 < 0.0 {
                o.w924 = 0.0;
            }
        } else {
            // 0x00B3C361
            o.w924 = i.w910 + i.w924;
            if o.w924 > T60 {
                o.requests.push(if rng.short(0, 1) != 0 { 0x10 } else { 0x11 });
            }
        }
    }
    // 0x00B3C3D4
    let lim = if i.wddc & 0x40 != 0 { D4 } else { D16 };
    o.vt34c = lim > i.wa8c;
    o
}

/// Original: 0x00B3C750 (Em0010 approach think: attack in range, else wait out of range)
pub fn think_b3c750(i: &ThinkIn, rng: &mut dyn ThinkRng) -> ThinkOut {
    let mut o = out(i);
    if i.w61c == 0 {
        return o;
    }
    if i.wa84 != 0 && i.attack_gate() && D25 > i.wa8c {
        if i.wddc & 0x20 != 0 {
            o.requests.push(0x10002);
        } else if D4 > i.wa8c {
            o.requests.push(0x10000);
            if rng.int(0, 100) & 1 != 0 {
                o.requests.push(0x10001);
            }
        }
        o.c27260 = Some(ATTACK_WAIT);
        return o;
    }
    // 0x00B3C84E
    o.vt34c = D25 < i.wa8c;
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Q {
        s: VecDeque<i16>,
        i: VecDeque<i32>,
    }
    impl ThinkRng for Q {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            self.s.pop_front().unwrap()
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            self.i.pop_front().unwrap()
        }
    }

    fn base() -> ThinkIn {
        ThinkIn {
            w61c: 1,
            wa84: 1,
            w1088: -1.0,
            c15850: true,
            w18e8: 1,
            w18f0: 1,
            w13dc: 1,
            w13b8: 1,
            w910: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn bf00_attack_and_turns() {
        let mut i = base();
        i.wa8c = 3.0;
        let o = think_b3bf00(&i, &mut Q::default());
        assert_eq!((o.requests, o.c27260), (vec![0x10002], Some(2.5)));
        i.wddc = 0x40;
        let mut q = Q { i: [3].into(), ..Default::default() };
        assert_eq!(think_b3bf00(&i, &mut q).requests, vec![0x10000, 0x10001]);
        i.wa8c = 200.0;
        assert_eq!(think_b3bf00(&i, &mut Q::default()).requests, vec![0x13]);
        i.wa8c = 1.0;
        i.w1088 = 0.0;
        i.waa0 = 1.0;
        i.wa9c = 3.0;
        assert_eq!(think_b3bf00(&i, &mut Q::default()).requests, vec![0x18, 0x16]);
        i.wa9c = 0.0;
        i.w920 = 1.0;
        assert!(think_b3bf00(&i, &mut Q::default()).requests.is_empty());
    }

    #[test]
    fn c270_timer_and_wait() {
        let mut i = base();
        i.w18f0 = 0;
        i.wa8c = 10.0;
        i.w924 = 59.5;
        let mut q = Q { s: [0].into(), ..Default::default() };
        let o = think_b3c270(&i, &mut q);
        assert_eq!((o.requests, o.w924, o.vt34c), (vec![0x11], 60.5, true));
        i.w18f0 = 1;
        i.w924 = 0.5;
        let o = think_b3c270(&i, &mut Q::default());
        assert_eq!((o.w924, o.vt34c), (0.0, true));
        i.wa84 = 0;
        i.wddc = 0x40;
        assert!(!think_b3c270(&i, &mut Q::default()).vt34c);
    }

    #[test]
    fn c750_paths() {
        let mut i = base();
        i.wa8c = 9.0;
        let o = think_b3c750(&i, &mut Q::default());
        assert_eq!((o.requests.len(), o.c27260), (0, Some(2.5)));
        i.wa8c = 30.0;
        assert!(think_b3c750(&i, &mut Q::default()).vt34c);
    }
}
