//! Em0010 weapon-style thinks (`0x00B598D0..0x00B5CA00`). Only the functions
//! below are ported; the engine answers (`0x00B52800`, `0x00B35500`, ...) come
//! in as booleans and every request or store comes out as an `Eff` in order.

use super::b3b_chains::ThinkRng;
use super::eff::*;

const REQ_CLOSE: u32 = 0x1_0016;

/// Request id plus a sign-extended short (`0x00B39F00(base + short)`).
fn req_add(base: u32, s: i16) -> Eff {
    Eff::Request(base.wrapping_add(s as i32 as u32))
}

/// Fields shared by the thinks. Offsets are byte offsets into the object.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W {
    pub w61c: i32,
    pub wa84: i32,
    pub wa8c: f32,
    pub wa94: f32,
    pub wa9c: f32,
    pub waa0: f32,
    pub w910: f32,
    pub w920: f32,
    pub w924: f32,
    pub w13c4: i32,
    pub w13c8: i32,
    pub w18f0: i32,
    pub w194c: i32,
    pub w1950: i32,
    pub w1958: i32,
    pub w18e4: i32,
    pub wfac: i32,
    pub wfb0: i32,
    pub wfb4: i32,
    pub wdd4: u32,
    pub wdd8: u32,
    pub tgt_2660: i32,
    pub g_1bea060: u32,
    pub w1088: f32,
    pub w1824: f32,
    pub wa90: f32,
    pub w1b4c: f32,
}

/// Original: 0x00B598D0 (`wdda_bit0` is bit 0 of the byte at `+0xDDA`)
pub fn think_b598d0(
    w: &W,
    wdda_bit0: bool,
    b52800: bool,
    a82e80: bool,
    b35500: bool,
    q464930: bool,
    w1b4c: f32,
    rng: &mut dyn ThinkRng,
) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.g_1bea060 & 0x0200_0000 != 0 {
        return v;
    }
    if !wdda_bit0 {
        if w.w61c != 0 && w.wa84 != 0 {
            if b52800 && w.wa8c < 12.25 {
                v.push(req_add(REQ_CLOSE, rng.short(0, 3)));
                return v;
            }
            let far = (w.wdd8 & 0x8000 == 0 && w.wdd4 & 0x40_0000 == 0 && a82e80 && 64.0 < w.wa8c)
                || (64.0 < w.wa8c && w.waa0 < 0.5235988 && w.w18f0 != 0)
                || (144.0 < w.wa8c && w.waa0 < 0.7853982);
            if far {
                v.push(Eff::Request(0x13));
            }
            if w.wdd4 & 0x40_0000 != 0 {
                if w.wa9c > 0.7853982 {
                    v.push(Eff::Request(0x18));
                }
                if w.wa9c > 2.1816616 {
                    v.push(Eff::Request(0x16));
                }
                if w.wa9c < -0.7853982 {
                    v.push(Eff::Request(0x17));
                }
                if w.wa9c < -2.1816616 {
                    v.push(Eff::Request(0x16));
                }
            }
            if w.w13c4 == 0 || w.w18f0 == 0 {
                if w.w194c != 0 && w.w1958 != 0 {
                    v.push(Eff::Request(REQ_CLOSE));
                    return v;
                }
                if w.w920 < 0.0 || w.w18f0 == 0 {
                    match rng.short(0, 2) {
                        0 if w.wfb0 != 0 => {
                            v.push(Eff::Request(0x10));
                            return v;
                        }
                        1 if w.wfb4 != 0 => {
                            v.push(Eff::Request(0x11));
                            return v;
                        }
                        2 if w.wfac != 0 => {
                            v.push(Eff::Request(0x12));
                            return v;
                        }
                        _ => {}
                    }
                }
                if w.w924 >= 120.0 {
                    if q464930 {
                        v.push(Eff::Set(0xDB0, 1));
                    }
                    v.push(Eff::Set(0x924, 0));
                }
            } else {
                v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                v.push(req_add(0x19, rng.short(0, 2)));
                if w.w13c8 != 0 {
                    v.push(req_add(REQ_CLOSE, rng.short(0, 3)));
                }
            }
        }
    } else if w.w61c == 0 {
        v.push(Eff::Call(0x00B2_EFD0));
    } else if b35500 {
        v.extend(cast_react());
    } else if w1b4c <= 0.0 {
        v.push(Eff::Request(0x21));
    }
    v
}

/// Inputs of `0x00B5BD50`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BdIn {
    pub a85630_is2: bool,
    pub b2ea70: bool,
    pub b2e920: bool,
    pub b2e9b0: bool,
    pub ac4d60_4: bool,
    pub ac4d60_3: bool,
    pub b52b60: bool,
    pub b52db0: bool,
    pub b34da0: bool,
    pub b52800: bool,
    /// words at `+0x40..+0x4C` of the `0x00A7C8A0` result
    pub a7c8a0_words: [u32; 4],
}

/// Original: 0x00B5BD50
pub fn think_b5bd50(w: &W, i: &BdIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if i.a85630_is2 {
        return v;
    }
    if i.b2ea70 {
        v.push(Eff::Request(0x12_0000));
        v.push(Eff::Set(0x1ADC, u32::MAX));
        return v;
    }
    if i.b2e920 {
        v.push(Eff::Request(0x12_0004));
        v.push(Eff::Set(0x1ADC, u32::MAX));
        return v;
    }
    if i.b2e9b0 {
        v.push(Eff::Request(0x12_0001));
        v.push(Eff::Set(0x1ADC, u32::MAX));
        return v;
    }
    if w.wdd4 & 4 != 0 {
        v.push(Eff::And(0xDD4, 0xFFFF_FFFB));
        if w.w1950 == 0 {
            if i.ac4d60_4 {
                v.push(Eff::Request(0x27));
                return v;
            }
            if i.ac4d60_3 {
                v.push(Eff::Request(0x26));
                return v;
            }
        }
        if i.b52b60 {
            v.push(Eff::Request(0x1_000C));
            return v;
        }
        let id = if rng.short(0, 1) == 0 { 0x11 } else { 0x10 };
        v.push(Eff::Request(id));
    }
    if i.b52db0 {
        return v;
    }
    if i.b34da0 {
        v.push(Eff::Call(0x00A8_1330));
        v.push(Eff::Call(0x00A7_C8A0));
        for (k, word) in i.a7c8a0_words.iter().enumerate() {
            v.push(Eff::Set(0x960 + 4 * k as u32, *word));
        }
        v.push(Eff::Or(0xDD8, 0x4000_0000));
        v.push(Eff::Request(0x19));
        return v;
    }
    if w.w61c != 0 {
        if w.wa84 != 0 && i.b52800 && w.wa8c < 16.0 {
            v.push(Eff::Request(0x1_000E));
            if w.wa8c < 12.25 {
                v.push(Eff::Request(0x1_000F));
            }
            if w.wa8c < 6.25 {
                v.push(Eff::Request(0x1_000D));
            }
            v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
            return v;
        }
        if w.w18f0 == 0 {
            let sum = w.w910 + w.w924;
            v.push(Eff::SetF(0x924, sum));
            if 30.0 < sum && w.wdd4 & 0x40_0000 != 0 {
                let id = if rng.short(0, 1) == 0 { 0x11 } else { 0x10 };
                v.push(Eff::Request(id));
            }
        } else {
            let d = w.w924 - w.w910;
            v.push(Eff::SetF(0x924, d));
            if d < 0.0 {
                v.push(Eff::SetF(0x924, 0.0));
            }
        }
    }
    if w.w18f0 == 0 || w.tgt_2660 == 0 {
        if w.wa8c < 4.0 && w.wa94 < 2.0 {
            v.push(Eff::EndState);
        }
    } else if w.w13c8 != 0 && w.wa8c < 20.25 && 6.25 < w.wa8c && w.waa0 < 0.7853982 {
        match rng.int(0, 1) {
            0 => v.push(Eff::Request(0x1_000D)),
            1 => v.push(Eff::Request(0x1_000F)),
            _ => {}
        }
    }
    v
}

/// Inputs of `0x00B5C110`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C110In {
    pub wf8c: i32,
    pub w13dc: i32,
    pub w13b8: i32,
    pub w18e8: i32,
    pub wbe8: i32,
    pub b52800: bool,
    pub q464930: bool,
    pub c15850: bool,
}

/// Original: 0x00B5C110
pub fn think_b5c110(w: &W, i: &C110In, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c == 0 {
        return v;
    }
    if i.wf8c == 0 {
        v.push(Eff::Request(0x7_000B));
        return v;
    }
    if w.wa84 == 0 {
        return v;
    }
    let c27260 = Eff::CallN(0x00C2_7260, vec![w.w18e4]);
    let near_ok = i.b52800 && i.w13dc == 1 && i.w13b8 != 0;
    // Some(true): finish with request 0x70008 then the call; Some(false): just the call.
    let mut tail: Option<bool> = None;
    if near_ok {
        if w.wa8c >= 25.0 || rng.int(1, 100) & 3 != 0 {
            v.push(c27260.clone());
        } else {
            v.push(Eff::Request(0x1_0002));
            v.push(c27260.clone());
            if w.wa8c >= 6.25 || w.waa0 <= 1.0471976 {
                return v;
            }
            tail = Some(true);
        }
    }
    if tail.is_none() {
        let far = (64.0 < w.wa8c && w.waa0 < 0.5235988 && w.w18f0 != 0)
            || (144.0 < w.wa8c && w.waa0 < 0.7853982);
        if far {
            v.push(Eff::Request(0x13));
            return v;
        }
        let wide = w.wa8c <= 25.0 || w.waa0 >= 0.7853982 || i.w13dc != 1 || i.w13b8 == 0;
        if wide {
            let narrow = w.wa8c >= 9.0 || w.waa0 >= 0.7853982 || i.w13dc != 1 || i.w13b8 == 0;
            if narrow {
                if w.wa9c > 0.7853982 {
                    v.push(Eff::Request(0x18));
                }
                if w.wa9c <= 2.1816616 {
                    if w.wa9c < -0.7853982 {
                        v.push(Eff::Request(0x17));
                    }
                    if w.wa9c >= -2.1816616 {
                        if w.w920 < 0.0 || w.w18f0 == 0 {
                            match rng.short(0, 2) {
                                0 if w.wfb0 != 0 => {
                                    v.push(Eff::Request(0x10));
                                    return v;
                                }
                                1 if w.wfb4 != 0 => {
                                    v.push(Eff::Request(0x11));
                                    return v;
                                }
                                2 if w.wfac != 0 => {
                                    v.push(Eff::Request(0x12));
                                    return v;
                                }
                                _ => {}
                            }
                        }
                        if w.w924 >= 120.0 {
                            if i.q464930 {
                                v.push(Eff::Set(0xDB0, 1));
                            }
                            v.push(Eff::Set(0x924, 0));
                        }
                        return v;
                    }
                }
                v.push(Eff::Request(0x16));
                return v;
            }
            v.push(Eff::Request(0x12));
            if rng.short(0, 3) != 0
                || !i.c15850
                || i.w18e8 == 0
                || w.w18f0 == 0
                || i.wbe8 != 0
            {
                return v;
            }
            tail = Some(w.waa0 > 1.0471976);
        } else {
            v.push(Eff::Request(0xF));
            if rng.short(0, 3) != 0
                || !i.c15850
                || i.w18e8 == 0
                || w.w18f0 == 0
                || i.wbe8 != 0
            {
                return v;
            }
            v.push(Eff::Request(0x1_0002));
            v.push(c27260);
            return v;
        }
    }
    if tail == Some(true) {
        v.push(Eff::Request(0x7_0008));
    }
    v.push(c27260);
    v
}

/// Extra inputs of the `0x00B5C530..0x00B5C900` family.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NearIn {
    pub w13dc: i32,
    pub w13b8: i32,
    pub b52800: bool,
}

impl NearIn {
    fn ok(&self) -> bool {
        self.b52800 && self.w13dc == 1 && self.w13b8 != 0
    }
}

/// The close-range kick shared by `0x00B5C530`, `0x00B5C800` and `0x00B5C900`.
/// Returns true when the function returned early.
fn kick(v: &mut Vec<Eff>, w: &W, limit: f32, rng: &mut dyn ThinkRng) -> bool {
    if w.wa8c < limit && rng.int(1, 100) & 3 == 0 {
        v.push(Eff::Request(0x1_0002));
        if w.wa8c < 6.25 && 1.0471976 < w.waa0 {
            v.push(Eff::Request(0x7_0008));
        }
        v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
        return true;
    }
    v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
    false
}

/// Original: 0x00B5C530
pub fn think_b5c530(w: &W, n: &NearIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 && w.wa84 != 0 {
        if n.ok() && kick(&mut v, w, 25.0, rng) {
            return v;
        }
        let mut accumulate = true;
        if w.wa8c <= 64.0 || 0.5235988 <= w.waa0 {
            if w.w18f0 != 0 {
                let d = w.w924 - w.w910;
                v.push(Eff::SetF(0x924, d));
                if d < 0.0 {
                    v.push(Eff::SetF(0x924, 0.0));
                }
                accumulate = false;
            }
        } else if w.w18f0 != 0 {
            v.push(Eff::Request(0x13));
            return v;
        }
        if accumulate {
            let sum = w.w910 + w.w924;
            v.push(Eff::SetF(0x924, sum));
            if 60.0 < sum {
                if rng.short(0, 1) == 0 {
                    if w.wfb4 != 0 {
                        v.push(Eff::Request(0x11));
                    }
                } else if w.wfb0 != 0 {
                    v.push(Eff::Request(0x10));
                }
            }
        }
    }
    if w.wa8c < 16.0 {
        v.push(Eff::EndState);
    }
    v
}

/// Original: 0x00B5C720
pub fn think_b5c720(w: &W, n: &NearIn) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 {
        if w.wa84 != 0 && n.ok() {
            if w.wa8c < 6.25 {
                if 1.0471976 < w.waa0 {
                    v.push(Eff::Request(0x7_0008));
                }
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                return v;
            }
            v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
        }
        if 25.0 < w.wa8c {
            v.push(Eff::EndState);
            return v;
        }
    }
    if w.wfac != 0 {
        return v;
    }
    v.push(Eff::EndState);
    v
}

fn kick_then_end(w: &W, n: &NearIn, held: i32, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 && w.wa84 != 0 && n.ok() && kick(&mut v, w, 36.0, rng) {
        return v;
    }
    if held == 0 {
        v.push(Eff::EndState);
    }
    v
}

/// Original: 0x00B5C800
pub fn think_b5c800(w: &W, n: &NearIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    kick_then_end(w, n, w.wfb0, rng)
}

/// Original: 0x00B5C900
pub fn think_b5c900(w: &W, n: &NearIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    kick_then_end(w, n, w.wfb4, rng)
}

/// Original: 0x00B5CA00
pub fn think_b5ca00() -> Vec<Eff> {
    vec![Eff::Call(0x00A9_D2F0), Eff::Call(0x00B5_2220)]
}

fn close_req(v: &mut Vec<Eff>, rng: &mut dyn ThinkRng) {
    v.push(req_add(REQ_CLOSE, rng.short(0, 3)));
}

/// Decay the charge counter (`+0x924 -= +0x910`, floored at zero).
fn decay(v: &mut Vec<Eff>, w: &W) {
    let d = w.w924 - w.w910;
    v.push(Eff::SetF(0x924, d));
    if d < 0.0 {
        v.push(Eff::SetF(0x924, 0.0));
    }
}

/// Window used by the closing-in tails: `6.25 < dist < 20.25`, angle < 45 deg.
fn in_close_window(w: &W) -> bool {
    w.wa8c < 20.25 && 6.25 < w.wa8c && w.waa0 < 0.7853982
}

/// Original: 0x00B59C00
pub fn think_b59c00(w: &W, b52800: bool, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 && w.wa84 != 0 {
        if b52800 && w.wa8c < 12.25 {
            close_req(&mut v, rng);
            return v;
        }
        if w.w13c4 != 0 && w.w18f0 != 0 {
            v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
            v.push(req_add(0x19, rng.short(0, 2)));
            if w.w13c8 != 0 {
                v.push(Eff::Request(REQ_CLOSE));
            }
            return v;
        }
        let mut accumulate = true;
        if w.wa8c <= 64.0 || 0.5235988 <= w.waa0 {
            if w.w18f0 != 0 {
                decay(&mut v, w);
                accumulate = false;
            }
        } else if w.w18f0 != 0 {
            v.push(Eff::Request(0x13));
            return v;
        }
        if accumulate {
            let sum = w.w910 + w.w924;
            v.push(Eff::SetF(0x924, sum));
            if 60.0 < sum {
                if rng.short(0, 1) == 0 {
                    if w.wfb4 != 0 {
                        v.push(Eff::Request(0x11));
                    }
                } else if w.wfb0 != 0 {
                    v.push(Eff::Request(0x10));
                }
            }
        }
    }
    if w.wa8c >= 16.0 {
        if w.w18f0 != 0 && w.tgt_2660 != 0 && w.w13c8 != 0 && in_close_window(w) {
            close_req(&mut v, rng);
        }
        return v;
    }
    v.push(Eff::EndState);
    v
}

/// Shared body of `0x00B59E40` (`hold = wfb0`) and `0x00B5A0B0` (`hold = wfb4`).
fn weapon_think_e40(w: &W, b52800: bool, hold: i32, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    let mut to_hold = false;
    if w.w61c != 0 && w.wa84 != 0 {
        if b52800 && w.wa8c < 12.25 {
            close_req(&mut v, rng);
            return v;
        }
        if w.w13c4 != 0 && w.w18f0 != 0 {
            v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
            v.push(req_add(0x19, rng.short(0, 2)));
            if w.w13c8 != 0 {
                v.push(Eff::Request(REQ_CLOSE));
            }
            return v;
        }
        if w.w18f0 == 0 {
            let sum = w.w910 + w.w924;
            v.push(Eff::SetF(0x924, sum));
            if 60.0 < sum {
                if rng.short(0, 1) == 0 && w.wfb0 != 0 {
                    v.push(Eff::Request(0x1A));
                } else if w.wfb4 != 0 {
                    v.push(Eff::Request(0x1B));
                }
            }
        } else {
            decay(&mut v, w);
        }
        if 64.0 < w.wa8c && w.waa0 < 0.5235988 && w.w18f0 != 0 {
            v.push(Eff::Request(0x13));
            return v;
        }
        if w.w1088 < 0.0 && 25.0 < w.wa8c && w.waa0 < 0.7853982 {
            if w.w18f0 != 0 {
                v.push(Eff::Request(0xF));
                return v;
            }
            to_hold = true;
        }
    }
    if to_hold || w.w18f0 == 0 || w.tgt_2660 == 0 {
        if hold == 0 {
            v.push(Eff::EndState);
        }
        return v;
    }
    if w.w13c8 != 0 && in_close_window(w) {
        close_req(&mut v, rng);
    }
    v
}

/// Original: 0x00B59E40
pub fn think_b59e40(w: &W, b52800: bool, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    weapon_think_e40(w, b52800, w.wfb0, rng)
}

/// Original: 0x00B5A0B0
pub fn think_b5a0b0(w: &W, b52800: bool, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    weapon_think_e40(w, b52800, w.wfb4, rng)
}

/// Original: 0x00B5A320
pub fn think_b5a320(w: &W, b52800: bool, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 {
        if w.wa84 != 0 {
            if b52800 && w.wa8c < 12.25 {
                close_req(&mut v, rng);
                return v;
            }
            if w.w1088 < 0.0 && 25.0 < w.wa8c && w.waa0 < 0.7853982 && w.w18f0 != 0 {
                v.push(Eff::Request(0xF));
                return v;
            }
            if w.w13c4 != 0 && w.w18f0 != 0 {
                v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                v.push(req_add(0x19, rng.short(0, 2)));
                if w.w13c8 != 0 {
                    v.push(Eff::Request(REQ_CLOSE));
                }
                return v;
            }
        }
        if 25.0 < w.wa8c {
            v.push(Eff::EndState);
            return v;
        }
    }
    if w.w18f0 == 0 || w.tgt_2660 == 0 {
        if w.wfac == 0 {
            v.push(Eff::EndState);
        }
        return v;
    }
    if w.w13c8 != 0 && in_close_window(w) {
        close_req(&mut v, rng);
    }
    v
}

/// Original: 0x00B5A510
pub fn think_b5a510(w: &W, i: &BdIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if i.a85630_is2 {
        return v;
    }
    let reply = if i.b2ea70 {
        Some(0x12_0000)
    } else if i.b2e920 {
        Some(0x12_0004)
    } else if i.b2e9b0 {
        Some(0x12_0001)
    } else {
        None
    };
    if let Some(id) = reply {
        v.push(Eff::Request(id));
        v.push(Eff::Set(0x1ADC, u32::MAX));
        return v;
    }
    if w.wdd4 & 4 != 0 {
        v.push(Eff::And(0xDD4, 0xFFFF_FFFB));
        if w.w1950 == 0 {
            if i.ac4d60_4 {
                v.push(Eff::Request(0x27));
                return v;
            }
            if i.ac4d60_3 {
                v.push(Eff::Request(0x26));
                return v;
            }
            if w.w1958 != 0 {
                v.push(Eff::Request(REQ_CLOSE));
                return v;
            }
        }
        v.push(Eff::EndState);
    }
    if i.b52db0 {
        return v;
    }
    if w.w61c != 0 {
        if w.wa84 != 0 && i.b52800 && w.wa8c < 12.25 {
            close_req(&mut v, rng);
            return v;
        }
        if w.w18f0 == 0 {
            let sum = w.w910 + w.w924;
            v.push(Eff::SetF(0x924, sum));
            if 30.0 < sum && w.wdd4 & 0x40_0000 != 0 {
                if rng.short(0, 1) == 0 {
                    if w.wfb4 != 0 {
                        v.push(Eff::Request(0x11));
                    }
                } else if w.wfb0 != 0 {
                    v.push(Eff::Request(0x10));
                }
            }
        } else {
            decay(&mut v, w);
        }
    }
    if w.w18f0 == 0 || w.tgt_2660 == 0 {
        if w.wa8c < 4.0 {
            v.push(Eff::EndState);
        }
        return v;
    }
    if w.w13c8 != 0 && in_close_window(w) {
        close_req(&mut v, rng);
    }
    v
}

/// Inputs of `0x00B5A7E0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct A7In {
    pub wdda_bit0: bool,
    pub b35500: bool,
    pub b34da0: bool,
    pub a82e80: bool,
    pub b52800: bool,
    pub b52b60: bool,
    pub b52c90: bool,
    pub b529e0: bool,
    pub q464930: bool,
    pub a7c8a0_words: [u32; 4],
}

/// The cast-start sequence shared by the `b34da0` branches.
fn cast_start(v: &mut Vec<Eff>, words: &[u32; 4]) {
    v.push(Eff::Call(0x00A8_1330));
    v.push(Eff::Call(0x00A7_C8A0));
    for (k, word) in words.iter().enumerate() {
        v.push(Eff::Set(0x960 + 4 * k as u32, *word));
    }
    v.push(Eff::Or(0xDD8, 0x4000_0000));
    v.push(Eff::Request(0x19));
}

fn pick_hold(v: &mut Vec<Eff>, w: &W, rng: &mut dyn ThinkRng) {
    if rng.short(0, 1) == 0 {
        if w.wfb4 != 0 {
            v.push(Eff::Request(0x11));
        }
    } else if w.wfb0 != 0 {
        v.push(Eff::Request(0x10));
    }
}

/// Original: 0x00B5A7E0
pub fn think_b5a7e0(w: &W, i: &A7In, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.g_1bea060 & 0x0200_0000 != 0 {
        return v;
    }
    if i.wdda_bit0 {
        if w.w61c == 0 {
            v.push(Eff::Call(0x00B2_EFD0));
        } else if !i.b35500 {
            if w.w1b4c <= 0.0 {
                v.push(Eff::Request(0x21));
            }
        } else {
            v.push(Eff::Call(0x00B3_FB60));
        }
        return v;
    }
    if w.w61c != 0 {
        if i.b34da0 {
            cast_start(&mut v, &i.a7c8a0_words);
            return v;
        }
        if w.wa84 != 0 {
            let bit22 = w.wdd4 & 0x40_0000 != 0;
            if w.wdd4 & 4 != 0 {
                let r = (rng.int(0, 100) as u32 & 0xFFFF) % 3;
                match r {
                    0 if w.wfac != 0 => {
                        v.push(Eff::Request(0x12));
                        return v;
                    }
                    1 if w.wfb0 != 0 => {
                        v.push(Eff::Request(0x10));
                        return v;
                    }
                    2 if w.wfb4 != 0 => {
                        v.push(Eff::Request(0x11));
                        return v;
                    }
                    _ => {}
                }
            }
            if i.a82e80 && w.w1824 < 0.0 && ((w.w18f0 == 0 && 12.25 < w.wa8c) || !bit22) {
                v.push(Eff::Request(0x14));
                return v;
            }
            if i.b52800 && w.wa8c < 16.0 {
                v.push(Eff::Request(0x1_000E));
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                if w.wa8c < 12.25 {
                    v.push(Eff::Request(0x1_000F));
                    v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                }
                if 4.0 <= w.wa8c {
                    return v;
                }
                v.push(Eff::Request(0x1_000D));
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                return v;
            }
            if w.wa8c <= 36.0 && w.w18f0 != 0 {
                pick_hold(&mut v, w, rng);
            }
            if w.wa8c <= 4.0 {
                v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                v.push(req_add(0x19, rng.short(0, 2)));
            }
            if (36.0 < w.wa8c && w.waa0 < 0.5235988 && w.w18f0 != 0)
                || (100.0 < w.wa8c && w.waa0 < 0.7853982)
            {
                v.push(Eff::Request(0x13));
                return v;
            }
            if bit22 {
                for (cond, id) in [
                    (w.wa9c > 0.7853982, 0x18),
                    (w.wa9c > 2.1816616, 0x16),
                    (w.wa9c < -0.7853982, 0x17),
                    (w.wa9c < -2.1816616, 0x16),
                ] {
                    if cond {
                        v.push(Eff::Request(id));
                        return v;
                    }
                }
            }
            if w.w13c4 != 0 && w.w18f0 != 0 {
                v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                v.push(req_add(0x19, rng.short(0, 2)));
                if w.w13c8 != 0 {
                    match rng.int(0, 2) as i16 {
                        0 => v.push(Eff::Request(0x1_000D)),
                        1 => v.push(Eff::Request(0x11_0001)),
                        2 => v.push(Eff::Request(0x1_000F)),
                        _ => {}
                    }
                }
                if i.b52c90 {
                    v.push(Eff::Request(0x1_0008));
                }
                if i.b529e0 {
                    v.push(Eff::Request(0xA_0021));
                }
                return v;
            }
            if bit22 && (w.w920 < 0.0 || w.w18f0 == 0) {
                pick_hold(&mut v, w, rng);
                return v;
            }
            if w.wa90 < 10.0 && w.w18f0 != 0 && i.b52b60 {
                v.push(Eff::Request(0x1_000C));
            }
            if w.w924 >= 120.0 {
                if i.q464930 {
                    v.push(Eff::Set(0xDB0, 1));
                }
                v.push(Eff::Set(0x924, 0));
            }
        }
    }
    if w.wa8c >= 100.0 && w.waa0 < 1.3962633 {
        v.push(Eff::CallN(0x00B3_AD10, vec![-1]));
    }
    v
}

/// Inputs of the `0x00B5ADB0` family.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FamIn {
    pub b34da0: bool,
    pub a82e80: bool,
    pub b52800: bool,
    pub b52c90: bool,
    pub a7c8a0_words: [u32; 4],
}

/// Hold check and long-range lunge shared by the family tails.
fn fam_hold(v: &mut Vec<Eff>, w: &W, hold: i32) {
    if hold == 0 {
        v.push(Eff::EndState);
    }
    if w.wa8c >= 100.0 && w.waa0 < 1.3962633 {
        v.push(Eff::CallN(0x00B3_AD10, vec![-1]));
    }
}

/// Tail where the target is in reach: pick a short approach request.
fn fam_reach(v: &mut Vec<Eff>, w: &W, rng: &mut dyn ThinkRng) {
    if w.w13c8 == 0 || !in_close_window(w) {
        return;
    }
    match (rng.int(0, 1) as u32 & 0xFFFF) as u16 {
        0 => v.push(Eff::Request(0x1_000D)),
        1 => v.push(Eff::Request(0x1_000F)),
        _ => {}
    }
}

/// Original: 0x00B5ADB0
pub fn think_b5adb0(w: &W, i: &FamIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    if w.w61c != 0 {
        if i.b34da0 {
            cast_start(&mut v, &i.a7c8a0_words);
            return v;
        }
        if w.wa84 != 0 {
            if i.a82e80 && w.w18f0 == 0 && w.w1824 < 0.0 && 12.25 < w.wa8c {
                v.push(Eff::Request(0x14));
                return v;
            }
            if i.b52800 && w.wa8c < 16.0 {
                v.push(Eff::Request(0x1_000E));
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                if w.wa8c < 12.25 {
                    v.push(Eff::Request(0x1_000F));
                    v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                }
                if 4.0 <= w.wa8c {
                    return v;
                }
                v.push(Eff::Request(0x1_000D));
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                return v;
            }
            if w.w13c4 != 0 && w.w18f0 != 0 {
                v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                v.push(req_add(0x19, rng.short(0, 2)));
                if w.w13c8 != 0 {
                    match rng.int(0, 2) as i16 {
                        0 => v.push(Eff::Request(0x1_000D)),
                        1 => v.push(Eff::Request(0x11_0001)),
                        2 => v.push(Eff::Request(0x1_000F)),
                        _ => {}
                    }
                }
                if i.b52c90 {
                    v.push(Eff::Request(0x1_0008));
                }
                return v;
            }
            if i.a82e80 && w.wdd4 & 0x40_0000 != 0 && 25.0 <= w.wa8c {
                v.push(Eff::Request(0x13));
                return v;
            }
            let mut accumulate = true;
            if w.wa8c <= 64.0 || 0.5235988 <= w.waa0 {
                if w.w18f0 != 0 {
                    decay(&mut v, w);
                    accumulate = false;
                }
            } else if w.w18f0 != 0 {
                v.push(Eff::Request(0x13));
                return v;
            }
            if accumulate {
                let sum = w.w910 + w.w924;
                v.push(Eff::SetF(0x924, sum));
                if 60.0 < sum {
                    v.push(Eff::Request(if rng.short(0, 1) == 0 { 0x11 } else { 0x10 }));
                }
            }
        }
    }
    if w.wa8c < 16.0 {
        v.push(Eff::EndState);
        return v;
    }
    if w.w18f0 == 0 || w.tgt_2660 == 0 {
        if w.wa8c >= 100.0 && w.waa0 < 1.3962633 {
            v.push(Eff::CallN(0x00B3_AD10, vec![-1]));
        }
    } else {
        fam_reach(&mut v, w, rng);
    }
    v
}

/// Shared body of `0x00B5B1E0` (`hold = wfb0`) and `0x00B5B5E0` (`hold = wfb4`).
fn fam_b1e0(w: &W, i: &FamIn, hold: i32, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    let mut to_hold = false;
    if w.w61c != 0 {
        if hold == 0 {
            v.push(Eff::EndState);
            return v;
        }
        if i.b34da0 {
            cast_start(&mut v, &i.a7c8a0_words);
            return v;
        }
        if w.wa84 != 0 {
            if i.a82e80 && w.w18f0 == 0 && w.w1824 < 0.0 && 12.25 < w.wa8c {
                v.push(Eff::Request(0x14));
                return v;
            }
            if i.b52800 && w.wa8c < 16.0 {
                v.push(Eff::Request(0x1_000E));
                if w.wa8c < 12.25 {
                    v.push(Eff::Request(0x1_000F));
                }
                if w.wa8c < 4.0 {
                    v.push(Eff::Request(0x1_000D));
                }
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                return v;
            }
            let mut accumulate = w.w13c4 == 0 && w.w18f0 == 0;
            if w.w13c4 == 0 && w.w18f0 != 0 {
                decay(&mut v, w);
            } else if w.w13c4 != 0 {
                if w.w18f0 != 0 {
                    v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                    v.push(req_add(0x19, rng.short(0, 2)));
                    if w.w13c8 == 0 {
                        return v;
                    }
                    match rng.int(0, 2) as u32 & 0xFFFF {
                        0 => v.push(Eff::Request(0x1_000D)),
                        1 => v.push(Eff::Request(0x11_0001)),
                        2 => v.push(Eff::Request(0x1_000F)),
                        _ => {}
                    }
                    return v;
                }
                accumulate = true;
            }
            if accumulate {
                let sum = w.w910 + w.w924;
                v.push(Eff::SetF(0x924, sum));
                if 60.0 < sum {
                    if rng.short(0, 1) == 0 || w.wfb0 == 0 {
                        if w.wfb4 != 0 {
                            v.push(Eff::Request(0x1B));
                        }
                    } else {
                        v.push(Eff::Request(0x1A));
                    }
                }
            }
            if 64.0 < w.wa8c && w.waa0 < 0.5235988 && w.w18f0 != 0 {
                v.push(Eff::Request(0x13));
                return v;
            }
            if w.w1088 < 0.0 && 25.0 < w.wa8c && w.waa0 < 0.7853982 {
                if w.w18f0 != 0 {
                    v.push(Eff::Request(0x13));
                    return v;
                }
                to_hold = true;
            }
        }
    }
    if !to_hold && w.w18f0 != 0 && w.tgt_2660 != 0 {
        fam_reach(&mut v, w, rng);
        return v;
    }
    fam_hold(&mut v, w, hold);
    v
}

/// Original: 0x00B5B1E0
pub fn think_b5b1e0(w: &W, i: &FamIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    fam_b1e0(w, i, w.wfb0, rng)
}

/// Original: 0x00B5B5E0
pub fn think_b5b5e0(w: &W, i: &FamIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    fam_b1e0(w, i, w.wfb4, rng)
}

/// Original: 0x00B5B9E0
pub fn think_b5b9e0(w: &W, i: &FamIn, rng: &mut dyn ThinkRng) -> Vec<Eff> {
    let mut v = Vec::new();
    let mut to_hold = false;
    if w.w61c != 0 {
        if w.wfac == 0 {
            v.push(Eff::EndState);
            return v;
        }
        if i.b34da0 {
            cast_start(&mut v, &i.a7c8a0_words);
            return v;
        }
        if w.wa84 != 0 {
            if i.a82e80 && w.w18f0 == 0 && w.w1824 < 0.0 && 12.25 < w.wa8c {
                v.push(Eff::Request(0x14));
                return v;
            }
            if i.b52800 && w.wa8c < 16.0 {
                v.push(Eff::Request(0x1_000E));
                if w.wa8c < 12.25 {
                    v.push(Eff::Request(0x1_000F));
                }
                if w.wa8c < 4.0 {
                    v.push(Eff::Request(0x1_000D));
                }
                v.push(Eff::CallN(0x00C2_7260, vec![w.w18e4]));
                return v;
            }
            if w.w1088 < 0.0 && 25.0 < w.wa8c && w.waa0 < 0.7853982 && w.w18f0 != 0 {
                v.push(Eff::Request(0x13));
                return v;
            }
            if w.w13c4 != 0 {
                if w.w18f0 == 0 {
                    to_hold = true;
                } else {
                    v.push(Eff::And(0xDD8, 0xBFFF_FFFF));
                    v.push(req_add(0x19, rng.short(0, 2)));
                    if w.w13c8 != 0 {
                        match rng.int(0, 2) as i16 {
                            0 => v.push(Eff::Request(0x1_000D)),
                            1 => v.push(Eff::Request(0x11_0001)),
                            2 => v.push(Eff::Request(0x1_000F)),
                            _ => {}
                        }
                    }
                    if i.b52c90 {
                        v.push(Eff::Request(0x1_0008));
                    }
                    return v;
                }
            }
        }
    }
    if !to_hold && w.w18f0 != 0 && w.tgt_2660 != 0 {
        fam_reach(&mut v, w, rng);
        return v;
    }
    fam_hold(&mut v, w, w.wfac);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R(Vec<i32>);
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            self.0.remove(0) as i16
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            self.0.remove(0)
        }
    }

    fn base() -> W {
        W { w61c: 1, wa84: 1, ..W::default() }
    }

    #[test]
    fn b598d0_close_request() {
        let w = W { wa8c: 5.0, ..base() };
        let v = think_b598d0(&w, false, true, false, false, false, 1.0, &mut R(vec![2]));
        assert_eq!(v, vec![Eff::Request(0x1_0018)]);
    }

    #[test]
    fn b598d0_global_flag_blocks() {
        let w = W { g_1bea060: 0x0200_0000, ..base() };
        assert!(think_b598d0(&w, false, true, false, false, false, 0.0, &mut R(vec![])).is_empty());
    }

    #[test]
    fn b598d0_idle_timer_requests_21() {
        let v = think_b598d0(&base(), true, false, false, false, false, 0.0, &mut R(vec![]));
        assert_eq!(v, vec![Eff::Request(0x21)]);
    }

    #[test]
    fn b5bd50_rolls_forward() {
        let w = W { w61c: 1, w18f0: 0, w910: 10.0, w924: 25.0, wdd4: 0x40_0000, ..W::default() };
        let v = think_b5bd50(&w, &BdIn::default(), &mut R(vec![0]));
        assert_eq!(v, vec![Eff::SetF(0x924, 35.0), Eff::Request(0x11), Eff::EndState]);
    }

    #[test]
    fn c110_far_request() {
        let w = W { wa8c: 70.0, waa0: 0.1, w18f0: 1, ..base() };
        let i = C110In { wf8c: 1, ..C110In::default() };
        assert_eq!(think_b5c110(&w, &i, &mut R(vec![])), vec![Eff::Request(0x13)]);
    }

    #[test]
    fn c720_end_state_when_far() {
        let w = W { wa8c: 30.0, ..base() };
        assert_eq!(think_b5c720(&w, &NearIn::default()), vec![Eff::EndState]);
    }

    #[test]
    fn ca00_calls() {
        assert_eq!(think_b5ca00().len(), 2);
    }

    #[test]
    fn c00_close_request() {
        let w = W { wa8c: 9.0, ..base() };
        let v = think_b59c00(&w, true, &mut R(vec![1]));
        assert_eq!(v, vec![Eff::Request(0x1_0017)]);
    }

    #[test]
    fn c00_far_ends_state_only_when_close() {
        let w = W { wa8c: 10.0, w18f0: 1, w910: 1.0, w924: 0.5, ..base() };
        let v = think_b59c00(&w, false, &mut R(vec![]));
        assert_eq!(v, vec![Eff::SetF(0x924, -0.5), Eff::SetF(0x924, 0.0), Eff::EndState]);
    }

    #[test]
    fn e40_and_a0b0_use_their_own_hold() {
        let w = W { wa8c: 30.0, wfb0: 1, wfb4: 0, w18f0: 0, w13c4: 0, ..base() };
        let a = think_b59e40(&w, false, &mut R(vec![]));
        let b = think_b5a0b0(&w, false, &mut R(vec![]));
        assert!(!a.contains(&Eff::EndState));
        assert!(b.contains(&Eff::EndState));
    }

    #[test]
    fn a320_far_ends_state() {
        let w = W { wa8c: 30.0, ..base() };
        assert_eq!(think_b5a320(&w, false, &mut R(vec![])), vec![Eff::EndState]);
    }

    #[test]
    fn a510_reply_path() {
        let i = BdIn { b2e920: true, ..BdIn::default() };
        let v = think_b5a510(&base(), &i, &mut R(vec![]));
        assert_eq!(v, vec![Eff::Request(0x12_0004), Eff::Set(0x1ADC, u32::MAX)]);
    }

    #[test]
    fn a7e0_idle_requests_21() {
        let i = A7In { wdda_bit0: true, ..A7In::default() };
        let v = think_b5a7e0(&base(), &i, &mut R(vec![]));
        assert_eq!(v, vec![Eff::Request(0x21)]);
    }

    #[test]
    fn a7e0_bit0_with_b35500_calls_fb60() {
        let i = A7In { wdda_bit0: true, b35500: true, ..A7In::default() };
        let v = think_b5a7e0(&base(), &i, &mut R(vec![]));
        assert_eq!(v, vec![Eff::Call(0x00B3_FB60)]);
    }

    #[test]
    fn adb0_cast_start() {
        let i = FamIn { b34da0: true, a7c8a0_words: [1, 2, 3, 4], ..FamIn::default() };
        let v = think_b5adb0(&base(), &i, &mut R(vec![]));
        assert_eq!(v.first(), Some(&Eff::Call(0x00A8_1330)));
        assert_eq!(v.last(), Some(&Eff::Request(0x19)));
    }

    #[test]
    fn adb0_near_ends_state() {
        let w = W { wa8c: 8.0, ..base() };
        let v = think_b5adb0(&w, &FamIn::default(), &mut R(vec![0]));
        assert_eq!(v.last(), Some(&Eff::EndState));
    }

    #[test]
    fn b1e0_guard_and_b5e0_guard() {
        let w = W { wfb0: 0, wfb4: 1, ..base() };
        assert_eq!(think_b5b1e0(&w, &FamIn::default(), &mut R(vec![])), vec![Eff::EndState]);
        assert_ne!(think_b5b5e0(&w, &FamIn::default(), &mut R(vec![0])), vec![Eff::EndState]);
    }

    #[test]
    fn b9e0_guard_uses_fac() {
        let w = base();
        assert_eq!(think_b5b9e0(&w, &FamIn::default(), &mut R(vec![])), vec![Eff::EndState]);
    }

    #[test]
    fn b9e0_lunge_far() {
        let w = W { wfac: 1, wa8c: 120.0, waa0: 0.1, ..base() };
        let v = think_b5b9e0(&w, &FamIn::default(), &mut R(vec![]));
        assert_eq!(v.last(), Some(&Eff::CallN(0x00B3_AD10, vec![-1])));
    }
}
