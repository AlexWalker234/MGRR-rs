//! Em0010 state-start / per-state dispatchers, the squad-slot predicates and
//! the think variants in `0x00B52750..0x00B59580`.
//!
//! Engine calls are recorded as [`Eff`]s in exe order. Predicate calls whose
//! results only gate behaviour are passed in as booleans; `0x00DDE2D0(lo,hi)`
//! rolls go through [`ThinkRng::short`], consumed in exe order.

use super::b3b_chains::ThinkRng;
use super::eff::*;

/// Original: 0x00B52750 (two `0x00A7C950` calls, then the weapon-kind
/// `+0x13E0` tick on the weapon block at `this+0x109C`; kind 6 also ticks the
/// second block at `this+0x10A0`)
pub fn weapon_tick_b52750(kind: i32) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00A7_C950), Eff::Call(0x00A7_C950)];
    let f = match kind {
        1 | 7 => 0x00B4_D020,
        2 => 0x00B4_D140,
        3 => 0x00B3_A660,
        4 => 0x00B3_34C0,
        5 => 0x00B3_A940,
        6 => {
            v.push(Eff::CallAtI(0x00B4_D360, 0x109C, 0));
            v.push(Eff::CallAtI(0x00B4_D360, 0x10A0, 1));
            return v;
        }
        _ => return v,
    };
    v.push(Eff::CallAt(f, 0x109C));
    v
}

/// Inputs of the `0x00B529E0` group-attack slot test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B529e0In {
    /// `+0x4B0` enemy kind
    pub w4b0: u32,
    /// `+0x13C8 != 0`
    pub w13c8: bool,
    /// `+0xFBC`
    pub wfbc: f32,
    /// `+0xA8C` squared distance to the target
    pub a8c: f32,
    /// `+0xAA0` absolute bearing to the target
    pub aa0: f32,
    /// `0x00C27750(target+0x40, 7.0, -1)` count of nearby enemies
    pub near: i32,
    /// `+0xDDC`
    pub wddc: u32,
    /// another listed (`0x00C27C10`) Em0010 sits in request 0xA0021 or 0xA0022
    pub other_busy: bool,
}

/// Original: 0x00B529E0 (may this soldier take the 0xA0021 group slot; one
/// `0x00DDE2D0(0,100)` roll, 1 in 4)
pub fn group_slot_b529e0(i: &B529e0In, rng: &mut dyn ThinkRng) -> bool {
    if matches!(i.w4b0, 0x20150 | 0x20152 | 0x20170) {
        return false;
    }
    let r = rng.short(0, 100) as i32;
    let dist_ok = i.wfbc.is_nan() || (i.wfbc < 0.0 && i.a8c < 30.25 && i.a8c > 2.25);
    if !(r % 4 == 0 && i.w13c8 && dist_ok && i.aa0 < 0.5235988) {
        return false;
    }
    if i.near <= 1 || i.wddc & 0x8000 != 0 {
        return false;
    }
    !i.other_busy
}

/// Inputs of the `0x00B52B60` 0x1000C test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B52b60In {
    /// `0x00AC8120()` returned a player
    pub player: bool,
    /// player `+0x2664 != 0`
    pub p2664: bool,
    /// `+0x4B0`
    pub w4b0: u32,
    /// `+0x4A8`
    pub w4a8: u32,
    /// `+0xA94` height above the target
    pub a94: f32,
    /// `+0x18F0 != 0`
    pub w18f0: bool,
    /// `+0x1718 != 0`
    pub w1718: bool,
    /// `+0xDD8`
    pub wdd8: u32,
    /// another listed entity passing the `0x00DD6D80` class test is in 0x1000C
    pub other_1000c: bool,
}

/// Original: 0x00B52B60 (may this soldier start request 0x1000C; only one
/// listed soldier holds it at a time)
pub fn req_1000c_b52b60(i: &B52b60In) -> bool {
    if !i.player || i.w4b0 == 0x20170 || i.w4a8 & 0x40_0000 != 0 {
        return false;
    }
    let mut b = false;
    if !i.p2664 && i.a94 >= 1.5 {
        b = i.w18f0 || i.w1718;
    }
    if i.wdd8 & 0x8000 != 0 {
        b = true;
    } else if !b {
        return false;
    }
    if i.other_1000c {
        return false;
    }
    b
}

/// Inputs of the `0x00B52C90` 0x10008 test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B52c90In {
    pub w4b0: u32,
    pub w4a8: u32,
    /// `+0x1978` cooldown
    pub w1978: f32,
    /// `+0x13C8 != 0`
    pub w13c8: bool,
    pub a8c: f32,
    pub aa0: f32,
    /// `+0xF64`
    pub wf64: i32,
    /// `+0xF60`
    pub wf60: i32,
    /// `+0x196C != 0`
    pub w196c: bool,
    /// another listed Em0010 is in request 0x10008
    pub other_10008: bool,
}

/// Original: 0x00B52C90 (may this soldier start request 0x10008: 2.5..4.5 m,
/// within 45 degrees, `+0xF64 < +0xF60`, no other soldier in it)
pub fn req_10008_b52c90(i: &B52c90In) -> bool {
    if i.w4b0 == 0x20170 || i.w4a8 & 0x40_0000 != 0 || i.w1978 > 0.0 {
        return false;
    }
    i.w13c8
        && i.a8c <= 20.25
        && i.a8c >= 6.25
        && i.aa0 <= 0.7853982
        && i.wf64 < i.wf60
        && !i.w196c
        && !i.other_10008
}

/// `(request, vt+0x1D4(1) first, handler)` for `0x00B52E40`.
const START_B52E40: &[(u32, bool, u32)] = &[
    (0xB0002, false, 0x00B3_F940),
    (0xA0000, false, 0x00B5_0B00),
    (0xA0001, false, 0x00B3_CC60),
    (0xA0002, false, 0x00B3_CE80),
    (0xA0003, false, 0x00B3_D190),
    (0xA0004, false, 0x00B3_D300),
    (0xA0005, true, 0x00B3_D760),
    (0xA0006, true, 0x00B3_D940),
    (0xA0008, true, 0x00B3_DBC0),
    (0xA0009, false, 0x00B3_DC20),
    (0xA000A, false, 0x00B3_DDB0),
    (0xA000B, false, 0x00B3_DFA0),
    (0xA000C, false, 0x00B3_E070),
    (0xA000D, false, 0x00B3_E180),
    (0xA000E, false, 0x00B3_6870),
    (0xA000F, false, 0x00B3_E4C0),
    (0xA0010, false, 0x00B3_E5B0),
    (0xA0011, false, 0x00B3_E5B0),
    (0xA0012, true, 0x00B3_D700),
    (0xA0013, false, 0x00B3_E740),
    (0xA0019, false, 0x00B3_E740),
    (0xA0014, false, 0x00B3_EAC0),
    (0xA0015, false, 0x00B3_6970),
    (0xA0016, false, 0x00B3_EBE0),
    (0xA0017, false, 0x00B3_ECC0),
    (0xA0018, false, 0x00B3_ED70),
    (0xC0000, false, 0x00B3_56F0),
    (0xC0001, false, 0x00B3_BB60),
    (0xC0002, false, 0x00B3_58D0),
    (0xC0003, false, 0x00B3_59E0),
    (0xC0004, false, 0x00B2_F270),
];

fn route(v: &mut Vec<Eff>, table: &[(u32, bool, u32)], req: u32) {
    if let Some(&(_, vt1, f)) = table.iter().find(|e| e.0 == req) {
        if vt1 {
            v.push(Eff::VtI(0x1D4, 1));
        }
        if f != 0 {
            v.push(Eff::Call(f));
        }
    }
}

/// Original: 0x00B52E40 (state start for the 0xA/0xB/0xC request families
/// in `+0x618`; afterwards `0x00A8C760(0x1A)` sets `+0x824 = 2`,
/// `+0x828 = 120`)
pub fn start_b52e40(req: u32, a8c760_1a: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AC_ED80), Eff::VtI(0x1D4, 0)];
    route(&mut v, START_B52E40, req);
    if a8c760_1a {
        v.push(Eff::Set16(0x824, 2));
        v.push(Eff::Set(0x828, 0x78));
    }
    v
}

/// `(request, vt+0x1D4(1) first, handler or 0)` for `0x00B530A0`.
/// Requests 0x10001..=0x20009 have no entry in the exe.
const STATE_B530A0: &[(u32, bool, u32)] = &[
    (0x00, false, 0x00B4_1630),
    (0x01, false, 0x00B4_18E0),
    (0x02, false, 0x00B4_1EF0),
    (0x03, false, 0x00B4_2060),
    (0x06, false, 0x00B4_25B0),
    (0x0B, false, 0x00B4_2B80),
    (0x0C, false, 0x00B4_2C20),
    (0x0D, false, 0x00B3_0330),
    (0x0E, false, 0x00B3_BF00),
    (0x0F, false, 0x00B3_C270),
    (0x10, false, 0x00B3_C430),
    (0x11, false, 0x00B3_C5D0),
    (0x12, false, 0x00B3_C750),
    (0x13, false, 0x00B4_DC70),
    (0x16, false, 0x00B4_3350),
    (0x17, false, 0x00B4_33F0),
    (0x18, false, 0x00B4_3490),
    (0x25, false, 0x00B2_A4E0),
    (0xA0000, false, 0x00B3_CA20),
    (0xA0004, false, 0x00B2_F6A0),
    (0xA0005, true, 0x00B3_D700),
    (0xA0012, true, 0x00B3_D700),
    (0xA0006, true, 0x00B2_F6C0),
    (0xA0008, true, 0x00B2_F6E0),
    (0xA000A, false, 0x00B3_DD80),
    (0xA0013, false, 0x00B2_F770),
    (0xA0014, true, 0),
    (0xA0022, false, 0x00B4_7C80),
];

/// Original: 0x00B530A0 (per-frame state dispatcher on `+0x618`, after
/// `vt+0x1D4(0)`)
pub fn state_b530a0(req: u32) -> Vec<Eff> {
    let mut v = vec![Eff::VtI(0x1D4, 0)];
    route(&mut v, STATE_B530A0, req);
    v
}

/// Original: 0x00B53330 (hit handler wrapper: `+0xDD4 |= 0x10` around
/// `0x00B4F530(arg)` (kind 0x20170) or `0x00B4DDD0(arg)`; a non-zero result
/// sets bit 1 of `+0xDB4` unless bit 8 is set). `hit` is that result.
pub fn hit_b53330(w4b0: u32, arg: i32, hit: bool, wdb4: u8) -> Vec<Eff> {
    let f = if w4b0 == 0x20170 { 0x00B4_F530 } else { 0x00B4_DDD0 };
    let mut v = vec![Eff::Or(0xDD4, 0x10), Eff::CallI(f, arg), Eff::And(0xDD4, 0xFFFF_FFEF)];
    if hit && wdb4 & 8 == 0 {
        v.push(Eff::OrB(0xDB4, 1));
    }
    v
}

/// `(request, handler)` for `0x00B585E0`.
const STATE_B585E0: &[(u32, bool, u32)] = &[
    (0x1000_0002, false, 0x00B5_2180),
    (0x1000_000A, false, 0x00B2_C940),
    (0x1000_000B, false, 0x00B2_C940),
    (0x1000_000C, false, 0x00B2_C940),
    (0x1000_000D, false, 0x00B2_C940),
    (0x1000_0012, false, 0x00B2_C9E0),
    (0x1000_0013, false, 0x00B2_C9E0),
];

/// Original: 0x00B585E0 (`vt+0x1D4(1)`, then the 0x10000000-family state
/// handlers)
pub fn state_b585e0(req: u32) -> Vec<Eff> {
    let mut v = vec![Eff::VtI(0x1D4, 1)];
    route(&mut v, STATE_B585E0, req);
    v
}

/// Fields and predicate results read by the think variants.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThinkIn5 {
    /// `+0x61C`
    pub step: i32,
    /// `+0xA84 != 0`
    pub target: bool,
    /// target `+0x2660 != 0`
    pub t2660: bool,
    /// `+0xA8C` squared distance
    pub a8c: f32,
    /// `+0xA90`
    pub a90: f32,
    /// `+0xA94` height difference
    pub a94: f32,
    /// `+0xA9C` signed bearing
    pub a9c: f32,
    /// `+0xAA0` absolute bearing
    pub aa0: f32,
    /// `+0x910` frame time
    pub dt: f32,
    /// `+0x924` idle timer
    pub timer: f32,
    /// `+0x920`
    pub w920: f32,
    /// `+0x1088`
    pub w1088: f32,
    /// `+0x1824`
    pub w1824: f32,
    /// `+0x1B4C`
    pub w1b4c: f32,
    pub wdd4: u32,
    pub wdd8: u32,
    /// `+0x13B8 != 0`
    pub w13b8: bool,
    /// `+0x13C4 != 0`
    pub w13c4: bool,
    /// `+0x13C8 != 0`
    pub w13c8: bool,
    /// `+0x13DC`
    pub w13dc: i32,
    /// `+0x18F0 != 0`
    pub w18f0: bool,
    /// `+0x18E4` (passed to `0x00C27260`)
    pub w18e4: i32,
    /// `+0x1AD8` last attack request
    pub w1ad8: i32,
    /// `+0xFAC != 0`
    pub wfac: bool,
    /// `+0xFB0 != 0`
    pub wfb0: bool,
    /// `+0xFB4 != 0`
    pub wfb4: bool,
    /// `+0x1950 != 0`
    pub w1950: bool,
    /// held object `+0x40..+0x4C` (read by `0x00B55410`)
    pub held_pos: [f32; 4],
    /// `DAT_01BEA060 & 0x2000000 != 0`
    pub g_pause: bool,
    /// `0x00B52800() != 0`
    pub b52800: bool,
    /// `0x00A82E80() != 0`
    pub a82e80: bool,
    /// `0x00AC8190() != 0`
    pub ac8190: bool,
    /// `0x00B34DA0() != 0`
    pub b34da0: bool,
    /// `0x00B35500() != 0`
    pub b35500: bool,
    /// `0x00B52DB0() != 0`
    pub b52db0: bool,
    /// `0x00B52B60() != 0` (see [`req_1000c_b52b60`])
    pub b52b60: bool,
    /// `0x00B52C90() != 0` (see [`req_10008_b52c90`])
    pub b52c90: bool,
    /// `0x00464930() != 0`
    pub f464930: bool,
    /// `0x00A85630()`
    pub a85630: i32,
    /// `0x00B2EA70() != 0`
    pub b2ea70: bool,
    /// `0x00B2E920() != 0`
    pub b2e920: bool,
    /// `0x00B2E9B0() != 0`
    pub b2e9b0: bool,
    /// `0x00AC4D60(4) != 0`
    pub ac4d60_4: bool,
    /// `0x00AC4D60(3) != 0`
    pub ac4d60_3: bool,
    /// inputs of the `0x00B529E0` call (rolled at its exe position)
    pub g529: B529e0In,
}

/// Think result: effects in order and the new `+0x924` timer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThinkOut5 {
    pub timer: f32,
    pub effs: Vec<Eff>,
}

impl ThinkOut5 {
    fn new(i: &ThinkIn5) -> Self {
        ThinkOut5 { timer: i.timer, effs: Vec::new() }
    }
    fn req(&mut self, id: u32) {
        self.effs.push(Eff::Request(id));
    }
    fn timer_down(&mut self, dt: f32) {
        let t = self.timer - dt;
        self.timer = if t < 0.0 { 0.0 } else { t };
    }
    /// adds `dt`, returns the new value
    fn timer_up(&mut self, dt: f32) -> f32 {
        self.timer += dt;
        self.timer
    }
}

/// Melee attack request 0x10010..=0x10014, re-rolled until it differs from
/// `+0x1AD8`.
fn pick_attack(last: i32, rng: &mut dyn ThinkRng) -> u32 {
    loop {
        let r = rng.short(0, 4) as i32 + 0x10010;
        if r != last {
            return r as u32;
        }
    }
}

/// Shared "squad attack" block: clears `+0xDD8` bit 0x40000000 and requests
/// 0x19 + rand(0,2).
fn squad_start(o: &mut ThinkOut5, rng: &mut dyn ThinkRng) {
    o.effs.push(Eff::And(0xDD8, 0xBFFF_FFFF));
    o.req(0x19 + rng.short(0, 2) as u32);
}

fn close_attack_ok(i: &ThinkIn5) -> bool {
    i.b52800 && i.w13dc == 7 && i.w13b8 && i.a8c < 12.25 && -2.0 < i.a94 && i.a94 < 2.0
}

fn mid_range_pick(i: &ThinkIn5) -> bool {
    i.w13c8 && i.a8c < 20.25 && 6.25 < i.a8c && i.aa0 < 0.7853982
}

/// Original: 0x00B55410 (think for weapon kind 1: grab-swap 0x19, the
/// 0x10002 combo with group slot 0xA0021, squad 0x19..0x1D / 0x110001,
/// approach 0x13/0x14 and the 60 s idle 0x10/0x11; ends the state inside 4 m)
pub fn think_b55410(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    'body: {
        if i.step == 0 {
            break 'body;
        }
        if i.b34da0 {
            o.effs.push(Eff::Call(0x00A8_1330));
            o.effs.push(Eff::Call(0x00A7_C8A0));
            for (k, v) in i.held_pos.iter().enumerate() {
                o.effs.push(Eff::SetF(0x960 + 4 * k as u32, *v));
            }
            o.effs.push(Eff::Or(0xDD8, 0x4000_0000));
            o.req(0x19);
            return o;
        }
        if !i.target {
            break 'body;
        }
        if i.a82e80 && !i.w18f0 && i.w1824 < 0.0 && i.a8c > 12.25 {
            o.req(0x14);
            return o;
        }
        if i.b52800 && i.w13dc == 1 && i.w13b8 && i.a8c < 25.0 {
            o.req(0x10002);
            if group_slot_b529e0(&i.g529, rng) {
                o.req(0xA0021);
            }
            if i.a8c < 4.0 {
                o.req(0x10000);
                if i.aa0 > 2.0943952 {
                    o.req(0x10005);
                }
            }
            if i.a8c < 6.25 {
                if i.aa0 > 1.0471976 {
                    o.req(0x10001);
                }
                if i.aa0 > 2.0943952 {
                    o.req(0x10005);
                }
            }
            o.effs.push(Eff::CallI(0x00C2_7260, i.w18e4));
            return o;
        }
        if i.w13c4 && i.w18f0 {
            squad_start(&mut o, rng);
            if i.w13c8 {
                o.req(0x1C + rng.short(0, 1) as u32);
                if rng.short(0, 3) == 1 {
                    o.req(0x110001);
                }
            }
            if i.b52c90 {
                o.req(0x10008);
            }
            if group_slot_b529e0(&i.g529, rng) {
                o.req(0xA0021);
            }
            return o;
        }
        if i.a82e80 && i.wdd4 & 0x40_0000 != 0 && i.a8c >= 25.0 {
            o.req(0x13);
            return o;
        }
        if i.a8c <= 64.0 || i.aa0 >= 0.5235988 {
            if i.w18f0 {
                o.timer_down(i.dt);
                break 'body;
            }
        } else if i.w18f0 {
            o.req(0x13);
            return o;
        }
        if o.timer_up(i.dt) > 60.0 {
            o.req(if rng.short(0, 1) == 0 { 0x11 } else { 0x10 });
        }
    }
    if i.a8c < 16.0 {
        o.effs.push(Eff::EndState);
        return o;
    }
    if !i.w18f0 || !i.t2660 {
        if i.a8c >= 100.0 && i.aa0 < 1.3962634 {
            o.effs.push(Eff::CallI(0x00B3_AD10, -1));
        }
    } else if i.b52c90 {
        o.req(0x10008);
    }
    o
}

/// Original: 0x00B58670 (think for weapon kind 7: close attacks 0x10010..14,
/// approach 0x13, side steps 0x16..0x18, squad 0x19.., guard/shot 0x10..0x12,
/// 0x1000C, the 120 s `0x00464930` check; with `+0xDDA` bit 1 the recovery
/// path 0xB2EFD0 / 0xB3FB60 / 0x21 instead)
pub fn think_b58670(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    if i.g_pause {
        return o;
    }
    if i.wdd8 & 0x1_0000 != 0 {
        if i.step == 0 {
            o.effs.push(Eff::Call(0x00B2_EFD0));
        } else if i.b35500 {
            o.effs.push(Eff::Call(0x00B3_FB60));
        } else if i.w1b4c <= 0.0 {
            o.req(0x21);
        }
        return o;
    }
    if i.step != 0 && i.target {
        if i.b52800 && i.w13dc == 7 && i.w13b8 {
            if i.a8c < 12.25 && i.ac8190 {
                o.req(0x10014);
                return o;
            }
            if i.a8c < 16.0 && -2.0 < i.a94 && i.a94 < 2.0 {
                o.req(pick_attack(i.w1ad8, rng));
                return o;
            }
        }
        let far_run = i.wdd8 & 0x8000 == 0 && i.wdd4 & 0x40_0000 == 0 && i.a82e80 && i.a8c > 64.0;
        if far_run
            || (i.a8c > 64.0 && i.aa0 < 0.5235988 && i.w18f0)
            || (i.a8c > 144.0 && i.aa0 < 0.7853982)
        {
            o.req(0x13);
            return o;
        }
        if i.wdd4 & 0x40_0000 != 0 {
            if i.a9c > 0.7853982 {
                o.req(0x18);
                return o;
            }
            if i.a9c > 2.1816616 {
                o.req(0x16);
                return o;
            }
            if i.a9c < -0.7853982 {
                o.req(0x17);
                return o;
            }
            if i.a9c < -2.1816616 {
                o.req(0x16);
                return o;
            }
        }
        if i.w13c4 && i.w18f0 {
            squad_start(&mut o, rng);
            if i.w13c8 {
                o.req(pick_attack(i.w1ad8, rng));
            }
            if i.b52c90 {
                o.req(0x10008);
            }
            return o;
        }
        if i.w920 < 0.0 || !i.w18f0 {
            match rng.short(0, 2) {
                0 if i.wfb0 => {
                    o.req(0x10);
                    return o;
                }
                1 if i.wfb4 => {
                    o.req(0x11);
                    return o;
                }
                2 if i.wfac => {
                    o.req(0x12);
                    return o;
                }
                _ => {}
            }
        }
        if i.a90 < 10.0 && i.w18f0 && i.b52b60 {
            o.req(0x1000C);
        }
        if i.timer >= 120.0 {
            if i.f464930 {
                o.effs.push(Eff::Set(0xDB0, 1));
            }
            o.timer = 0.0;
        }
    }
    if i.a8c >= 100.0 && i.aa0 < 1.3962634 {
        o.effs.push(Eff::CallI(0x00B3_AD10, -1));
    }
    o
}

/// Original: 0x00B58A90 (think: close attack, squad 0x19.. / 0x10008,
/// approach 0x13, 60 s idle 0x11/0x10; mid-range attack pick while the target
/// is engaged, else ends the state inside 4 m)
pub fn think_b58a90(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    'body: {
        if i.step == 0 || !i.target {
            break 'body;
        }
        if close_attack_ok(i) {
            o.req(pick_attack(i.w1ad8, rng));
            return o;
        }
        if i.w13c4 && i.w18f0 {
            squad_start(&mut o, rng);
            if i.w13c8 {
                o.req(pick_attack(i.w1ad8, rng));
            }
            if i.b52c90 {
                o.req(0x10008);
            }
            return o;
        }
        if i.a8c <= 64.0 || i.aa0 >= 0.5235988 {
            if i.w18f0 {
                o.timer_down(i.dt);
                break 'body;
            }
        } else if i.w18f0 {
            o.req(0x13);
            return o;
        }
        if o.timer_up(i.dt) > 60.0 {
            if rng.short(0, 1) == 0 {
                if i.wfb4 {
                    o.req(0x11);
                }
            } else if i.wfb0 {
                o.req(0x10);
            }
        }
    }
    if i.a8c >= 16.0 {
        if i.w18f0 && i.t2660 && mid_range_pick(i) {
            o.req(pick_attack(i.w1ad8, rng));
        }
        return o;
    }
    o.effs.push(Eff::EndState);
    o
}

/// Shared body of `0x00B58D50` / `0x00B59030`; `keep` is the flag that
/// keeps the state alive at the end.
fn think_b58d50_like(i: &ThinkIn5, keep: bool, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    let mut skip_mid = false;
    if i.step != 0 && i.target {
        if close_attack_ok(i) {
            o.req(pick_attack(i.w1ad8, rng));
            return o;
        }
        if i.w13c4 && i.w18f0 {
            squad_start(&mut o, rng);
            if i.w13c8 {
                o.req(pick_attack(i.w1ad8, rng));
            }
            return o;
        }
        if !i.w18f0 {
            if o.timer_up(i.dt) > 60.0 {
                if rng.short(0, 1) == 0 || !i.wfb0 {
                    if i.wfb4 {
                        o.req(0x1B);
                    }
                } else {
                    o.req(0x1A);
                }
            }
        } else {
            o.timer_down(i.dt);
        }
        if i.a8c > 64.0 && i.aa0 < 0.5235988 && i.w18f0 {
            o.req(0x13);
            return o;
        }
        if i.w1088 < 0.0 && i.a8c > 25.0 && i.aa0 < 0.7853982 {
            if i.w18f0 {
                o.req(0x13);
                return o;
            }
            skip_mid = true;
        }
    }
    if !skip_mid && i.w18f0 && i.t2660 {
        if mid_range_pick(i) {
            o.req(pick_attack(i.w1ad8, rng));
        }
        return o;
    }
    if !keep {
        o.effs.push(Eff::EndState);
    }
    o
}

/// Original: 0x00B58D50 (think: close attack, squad, 60 s idle 0x1A/0x1B,
/// approach 0x13; ends the state unless `+0xFB0` is set)
pub fn think_b58d50(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    think_b58d50_like(i, i.wfb0, rng)
}

/// Original: 0x00B59030 (as 0x00B58D50, but `+0xFB4` keeps the state)
pub fn think_b59030(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    think_b58d50_like(i, i.wfb4, rng)
}

/// Original: 0x00B59310 (think: close attack, approach 0x13, squad; ends the
/// state beyond 5 m, or when not engaged and `+0xFAC` is clear)
pub fn think_b59310(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    if i.step != 0 {
        if i.target {
            if close_attack_ok(i) {
                o.req(pick_attack(i.w1ad8, rng));
                return o;
            }
            if i.w1088 < 0.0 && i.a8c > 25.0 && i.aa0 < 0.7853982 && i.w18f0 {
                o.req(0x13);
                return o;
            }
            if i.w13c4 && i.w18f0 {
                squad_start(&mut o, rng);
                if i.w13c8 {
                    o.req(pick_attack(i.w1ad8, rng));
                }
                if i.b52c90 {
                    o.req(0x10008);
                }
                return o;
            }
        }
        if i.a8c > 25.0 {
            o.effs.push(Eff::EndState);
            return o;
        }
    }
    if !i.w18f0 || !i.t2660 {
        if !i.wfac {
            o.effs.push(Eff::EndState);
        }
    } else if mid_range_pick(i) {
        o.req(pick_attack(i.w1ad8, rng));
    }
    o
}

/// Original: 0x00B59580 (think: hold requests 0x120000/0x120004/0x120001
/// (`+0x1ADC = -1`), the `+0xDD4` bit 4 reaction 0x27/0x26/0x1000C/0x11/0x10,
/// then unless `0x00B52DB0`: close attack, 30 s alert idle, mid-range pick, or
/// ending the state inside 2 m)
pub fn think_b59580(i: &ThinkIn5, rng: &mut dyn ThinkRng) -> ThinkOut5 {
    let mut o = ThinkOut5::new(i);
    if i.a85630 == 2 {
        return o;
    }
    for (hit, id) in [(i.b2ea70, 0x120000), (i.b2e920, 0x120004), (i.b2e9b0, 0x120001)] {
        if hit {
            o.req(id);
            o.effs.push(Eff::Set(0x1ADC, 0xFFFF_FFFF));
            return o;
        }
    }
    let mut wdd4 = i.wdd4;
    if wdd4 & 4 != 0 {
        wdd4 &= !4;
        o.effs.push(Eff::And(0xDD4, 0xFFFF_FFFB));
        if !i.w1950 {
            if i.ac4d60_4 {
                o.req(0x27);
                return o;
            }
            if i.ac4d60_3 {
                o.req(0x26);
                return o;
            }
        }
        if i.b52b60 {
            o.req(0x1000C);
            return o;
        }
        if rng.short(0, 1) == 0 {
            if i.wfb4 {
                o.req(0x11);
            }
        } else if i.wfb0 {
            o.req(0x10);
        }
    }
    if i.b52db0 {
        return o;
    }
    if i.step != 0 {
        if i.target && i.b52800 && i.a8c < 12.25 && -2.0 < i.a94 && i.a94 < 2.0 {
            o.req(pick_attack(i.w1ad8, rng));
            return o;
        }
        if !i.w18f0 {
            if o.timer_up(i.dt) > 30.0 && wdd4 & 0x40_0000 != 0 {
                if rng.short(0, 1) == 0 {
                    if i.wfb4 {
                        o.req(0x11);
                    }
                } else if i.wfb0 {
                    o.req(0x10);
                }
            }
        } else {
            o.timer_down(i.dt);
        }
    }
    if !i.w18f0 || !i.t2660 {
        if i.a8c < 4.0 && i.a94 < 2.0 {
            o.effs.push(Eff::EndState);
        }
    } else if mid_range_pick(i) {
        o.req(pick_attack(i.w1ad8, rng));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seq(Vec<i16>, usize);
    impl ThinkRng for Seq {
        fn short(&mut self, _lo: i16, _hi: i16) -> i16 {
            let v = self.0[self.1 % self.0.len()];
            self.1 += 1;
            v
        }
        fn int(&mut self, _lo: i32, _hi: i32) -> i32 {
            0
        }
    }

    #[test]
    fn weapon_tick_kind6_ticks_both_blocks() {
        let v = weapon_tick_b52750(6);
        assert_eq!(v[2], Eff::CallAtI(0x00B4_D360, 0x109C, 0));
        assert_eq!(v[3], Eff::CallAtI(0x00B4_D360, 0x10A0, 1));
        assert_eq!(weapon_tick_b52750(7)[2], Eff::CallAt(0x00B4_D020, 0x109C));
        assert_eq!(weapon_tick_b52750(9).len(), 2);
    }

    #[test]
    fn dispatchers_route() {
        let v = start_b52e40(0xA0005, true);
        assert_eq!(&v[2..], &[Eff::VtI(0x1D4, 1), Eff::Call(0x00B3_D760), Eff::Set16(0x824, 2), Eff::Set(0x828, 0x78)]);
        assert_eq!(state_b530a0(0xA0014), vec![Eff::VtI(0x1D4, 0), Eff::VtI(0x1D4, 1)]);
        assert_eq!(state_b530a0(0x10005).len(), 1);
        assert_eq!(state_b585e0(0x1000_000C)[1], Eff::Call(0x00B2_C940));
    }

    #[test]
    fn predicates() {
        let mut g = B529e0In { w13c8: true, wfbc: -1.0, a8c: 9.0, aa0: 0.1, near: 2, ..Default::default() };
        assert!(group_slot_b529e0(&g, &mut Seq(vec![8], 0)));
        assert!(!group_slot_b529e0(&g, &mut Seq(vec![7], 0)));
        g.other_busy = true;
        assert!(!group_slot_b529e0(&g, &mut Seq(vec![0], 0)));
        let b = B52b60In { player: true, a94: 1.5, w1718: true, ..Default::default() };
        assert!(req_1000c_b52b60(&b));
        assert!(!req_1000c_b52b60(&B52b60In { a94: 1.4, ..b }));
        assert!(req_1000c_b52b60(&B52b60In { a94: 1.4, wdd8: 0x8000, ..b }));
        let c = B52c90In { w13c8: true, a8c: 10.0, aa0: 0.5, wf60: 1, ..Default::default() };
        assert!(req_10008_b52c90(&c));
        assert!(!req_10008_b52c90(&B52c90In { w1978: 0.1, ..c }));
    }

    #[test]
    fn attack_pick_rerolls_last() {
        let i = ThinkIn5 { step: 1, target: true, b52800: true, w13dc: 7, w13b8: true, a8c: 4.0, w1ad8: 0x10012, ..Default::default() };
        let o = think_b58a90(&i, &mut Seq(vec![2, 2, 3], 0));
        assert_eq!(o.effs, vec![Eff::Request(0x10013)]);
    }

    #[test]
    fn idle_timer_and_end() {
        let i = ThinkIn5 { step: 1, target: true, a8c: 9.0, aa0: 1.0, dt: 1.0, timer: 60.0, wfb4: true, ..Default::default() };
        let o = think_b58a90(&i, &mut Seq(vec![0], 0));
        assert_eq!(o.timer, 61.0);
        assert_eq!(o.effs, vec![Eff::Request(0x11), Eff::EndState]);
        let o = think_b55410(&ThinkIn5 { w18f0: true, timer: 0.5, dt: 1.0, ..i }, &mut Seq(vec![0], 0));
        assert_eq!(o.timer, 0.0);
        assert_eq!(o.effs, vec![Eff::EndState]);
        let o = think_b58d50(&ThinkIn5 { a8c: 30.0, timer: 0.0, ..i }, &mut Seq(vec![0], 0));
        assert_eq!(o.effs, vec![Eff::EndState]);
        let o = think_b59030(&ThinkIn5 { a8c: 30.0, timer: 0.0, ..i }, &mut Seq(vec![0], 0));
        assert!(o.effs.is_empty());
    }

    #[test]
    fn b59580_hold_and_recovery() {
        let i = ThinkIn5 { b2e920: true, ..Default::default() };
        assert_eq!(think_b59580(&i, &mut Seq(vec![0], 0)).effs, vec![Eff::Request(0x120004), Eff::Set(0x1ADC, 0xFFFF_FFFF)]);
        let i = ThinkIn5 { wdd8: 0x1_0000, step: 1, w1b4c: 0.0, ..Default::default() };
        assert_eq!(think_b58670(&i, &mut Seq(vec![0], 0)).effs, vec![Eff::Request(0x21)]);
    }
}
