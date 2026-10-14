//! Em0010 per-state gate checks and small approach / aim steps
//! (`0x00B41630..0x00B42C20`, `0x00B458C0`, `0x00B46240`, `0x00B463F0`,
//! `0x00B47060`). `hit` below is the result of `0x00B35500`.

use super::b3b_chains::ThinkRng;
use super::eff::*;

/// Original: 0x00B41630 (gate: cast hit, ledge flag, weapon request)
pub fn gate_b41630(step: i32, hit: bool, w1b18: i32, a82e80: bool, wfa4: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if step == 0 {
        return v;
    }
    if hit {
        return cast_react();
    }
    if w1b18 != 0 {
        v.push(Eff::Set(0x1AEC, 0));
        v.push(Eff::Set(0x1AF0, 1));
        v.push(Eff::Request(0x1000A));
    }
    if a82e80 && wfa4 != 0 {
        v.push(Eff::Request(0x23));
    }
    v
}

/// Original: 0x00B418E0 (same body as 0x00B41EF0 and 0x00B42060: past step 0, a
/// cast hit requests 6)
pub fn gate_b418e0(step: i32, hit: bool) -> Vec<Eff> {
    if step != 0 && hit {
        cast_react()
    } else {
        Vec::new()
    }
}

/// Original: 0x00B41EF0 (identical to `gate_b418e0`)
pub fn gate_b41ef0(step: i32, hit: bool) -> Vec<Eff> {
    gate_b418e0(step, hit)
}

/// Original: 0x00B42060 (identical to `gate_b418e0`)
pub fn gate_b42060(step: i32, hit: bool) -> Vec<Eff> {
    gate_b418e0(step, hit)
}

/// Original: 0x00B42B80
pub fn gate_b42b80(hit: bool, w13b8: i32, step: i32, a82e60: bool, wb08: i32, a82e80: bool, wfa4: i32) -> Vec<Eff> {
    if hit {
        return cast_react();
    }
    let mut v = Vec::new();
    if w13b8 != 0 && step > 0 {
        if a82e60 && wb08 != -1 {
            v.push(Eff::Request(0));
        }
        if a82e80 && wfa4 != 0 {
            v.push(Eff::Request(0x23));
        }
    }
    v
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B42c20In {
    pub w618: i32,
    pub hit: bool,
    /// `+0xA84 != 0`
    pub have_obj: bool,
    /// `|0x00DDBA30(0x00A8EC30(obj+0x50) - +0x94)|`
    pub angle_abs: f32,
    /// `0x00A8CAC0()`
    pub a8cac0: i32,
    /// `+0xA8C`
    pub wa8c: f32,
    pub a82e60: bool,
    pub wb08: i32,
}

/// Original: 0x00B42C20
pub fn gate_b42c20(i: &B42c20In) -> Vec<Eff> {
    let mut v = Vec::new();
    if i.w618 == 0 {
        v.push(Eff::Set(0x13A0, 1));
    }
    if i.hit {
        v.extend(cast_react());
        return v;
    }
    if !i.have_obj {
        return v;
    }
    let ok = (i.a8cac0 != 3 || i.angle_abs <= 2.3561945) && (i.a8cac0 != 3 || 9.0 <= i.wa8c);
    if ok {
        if i.a82e60 && i.wb08 != -1 {
            v.push(Eff::Request(0));
        }
    } else {
        v.push(Eff::CallI(0x00A8_CB60, 4));
    }
    v
}

/// Original: 0x00B463F0
pub fn gate_b463f0(hit: bool, w13b8: i32, a82e60: bool, wb08: i32, a82e80: bool, wfa4: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if w13b8 == 0 {
        return v;
    }
    if hit {
        return cast_react();
    }
    if a82e60 && wb08 != -1 {
        v.push(Eff::Request(0));
    }
    if a82e80 && wfa4 != 0 {
        v.push(Eff::Request(0x23));
    }
    v
}

/// Original: 0x00B47060
pub fn gate_b47060(hit: bool, w13b8: i32, a82d50: i32, wb08: i32, wfa4: i32) -> Vec<Eff> {
    if w13b8 == 0 {
        return Vec::new();
    }
    if hit {
        return cast_react();
    }
    if a82d50 == 1 && wb08 != -1 {
        return vec![Eff::Request(0)];
    }
    if a82d50 == 4 && wfa4 != 0 {
        return vec![Eff::Request(0x1F)];
    }
    Vec::new()
}

/// Original: 0x00B458C0 (`differs`: both group objects resolve and their ids differ)
pub fn gate_b458c0(wdd8: u32, w18f0: i32, w1914: i32, w4a8: u32, differs: bool) -> Vec<Eff> {
    if wdd8 & 0x8000_0000 != 0 {
        return Vec::new();
    }
    if w18f0 != 0 {
        if w1914 != 0 && w4a8 & 0x40_0000 == 0 {
            return vec![Eff::Request(0x1000C)];
        }
        return vec![Eff::EndState];
    }
    if differs {
        return vec![Eff::Request(0x14)];
    }
    Vec::new()
}

/// Original: 0x00B46240 (returns whether it fired, plus the effects)
pub fn gate_b46240(w13dc: i32, wf74: i32) -> (bool, Vec<Eff>) {
    if w13dc == 1 && wf74 == 0 {
        (true, vec![Eff::Request(0x23), Eff::Set(0xFC0, 0), Eff::CallF(0x00EA_A6E0, 10.0)])
    } else {
        (false, Vec::new())
    }
}

/// Original: 0x00B42180
pub fn react_b42180(step: i32, wddc: u32, b2ea70: bool, b2e920: bool, b2e9b0: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::Set(0x13A0, 1));
        if wddc & 0x8000 != 0 {
            o.step = 2;
        }
        if o.step == 0 {
            return o;
        }
    }
    if b2ea70 {
        o.push(Eff::Request(0x12_0000));
        o.push(Eff::Set(0x1ADC, 4));
    } else if b2e920 {
        o.push(Eff::Request(0x12_0004));
        o.push(Eff::Set(0x1ADC, 4));
    } else if b2e9b0 {
        o.push(Eff::Request(0x12_0001));
        o.push(Eff::Set(0x1ADC, 4));
    }
    o
}

/// Original: 0x00B420B0 (motion 0x2E9 loop)
pub fn loop_b420b0(step: i32, finished: bool, a85630: i32, a82e70: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Set(0x168C, 1));
    if step == 0 {
        o.push(play(0x2E9, B_1_6, MOT));
        o.step = 1;
    } else if step == 1 {
        o.push(Eff::Update);
        o.push(Eff::CallI(0x00A9_4CE0, 0));
        if finished {
            o.step = 0;
            if a85630 != 3 && a82e70 {
                o.push(Eff::Request(2));
            }
        }
    }
    o
}

/// Original: 0x00B41F40 (motion 0x2E3, or 0x2E7 when `0x00A82D50()` is 2)
pub fn loop_b41f40(step: i32, finished: bool, a82d50: i32, rng: &mut impl ThinkRng) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Set(0x168C, 1));
    if step == 0 {
        let mut m = 0x2E3;
        if a82d50 == 2 {
            let table = [0x2E7];
            m = table[(rng.short(0, 0).max(0) as usize).min(0)];
        }
        o.push(play(m, B_1_6, MOT));
        o.step = 1;
    } else if step == 1 {
        o.push(Eff::Update);
        o.push(Eff::CallI(0x00A9_4CE0, 0));
        if finished {
            o.step = 0;
            if a82d50 < 2 {
                o.push(Eff::Copy4 { from: 0x1750, to: 0x16C0 });
                o.push(Eff::Request(7));
            }
        }
    }
    o
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B41930In {
    pub step: i32,
    pub w13dc: i32,
    pub w628: i32,
    pub a82d50: i32,
    pub wddc: u32,
    pub finished: bool,
    pub w808: i32,
    /// squared distance from `+0x40` to the `+0x1750` vector
    pub d2: f32,
    pub a82e60: bool,
}

/// Original: 0x00B41930 (aim-in loop, motions 0x2E3 / 0x2E5 / 0x2E7 / 0x2E4 / 0x454)
pub fn loop_b41930(i: &B41930In, rng: &mut impl ThinkRng) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    let table = [0x2E7, 0x2E3, 0x2E5];
    if i.step == 0 {
        let mut m = 5;
        if i.w13dc == 2 {
            m = table[(rng.short(0, 1).clamp(0, 1) + 1) as usize];
            if i.w628 != 2 {
                let r = rng.int(0, 100);
                if (r as u32 & 0xFFFF) % 0x14 == 0 {
                    m = 0x2E4;
                }
            }
            if i.a82d50 == 2 {
                m = table[(rng.short(0, 0).max(0) as usize).min(2)];
            }
        }
        if i.wddc & 0x8000 != 0 {
            m = 0x454;
        }
        o.push(play(m, B_1_6, MOT));
        o.step = 1;
    } else if i.step == 1 {
        o.push(Eff::Update);
        o.push(Eff::CallI(0x00A9_4CE0, 0));
        if i.finished {
            if i.w808 == 0 {
                o.push(Eff::Copy4 { from: 0x1750, to: 0x16C0 });
                if i.d2 <= 2.25 {
                    o.step = 0;
                    return o;
                }
            }
            if i.a82e60 {
                o.push(Eff::RequestArg(0, 1));
            } else {
                o.push(Eff::RequestArg(0xC0005, 1));
            }
        }
    }
    o
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B416d0In {
    pub step: i32,
    /// `+0x4B0`
    pub class: u32,
    pub w13dc: i32,
    pub wddc: u32,
    pub w808: i32,
    /// squared distance from `+0x40` to the `+0x1750` vector
    pub d2: f32,
    /// `0x00C9DB20(0) != 0`
    pub c9db20: bool,
    /// `0x00A97E60(1.0, 0) != 0`
    pub a97e60: bool,
    pub a85630: i32,
}

/// Original: 0x00B416D0 (approach: motion 0x1FF / 0x525 / 0x3D / 0x468)
pub fn approach_b416d0(i: &B416d0In) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    let mut m = if i.class == 0x20170 { 0x525 } else { 0x1FF };
    let mut step = i.step;
    if step == 0 {
        o.push(Eff::Call(0x00A8_D6C0));
        step = 1;
    }
    if step == 1 {
        if i.w13dc == 2 {
            m = 0x3D;
        }
        if i.wddc & 0x8000 != 0 {
            m = 0x468;
        }
        o.push(Eff::Play { func: 0x00AA_4120, id: m, blend: 0.2, flags: 0, end: -1.0 });
        step = 2;
    }
    o.step = step;
    if step != 2 {
        return o;
    }
    o.push(Eff::Call(0x00A8_D790));
    if i.w808 == 0 {
        o.push(Eff::Copy4 { from: 0x1750, to: 0x16C0 });
        if i.d2 <= 2.25 {
            o.push(Eff::Request(1));
        }
    } else {
        if i.a97e60 && i.c9db20 {
            o.push(Eff::Request(1));
        }
        if i.a85630 == 1 {
            o.push(Eff::Request(1));
        }
    }
    o.push(Eff::Update);
    o.push(Eff::Call(0x00A8_E880));
    o.push(Eff::Turn { a: 0.1, b: 0.00017453292, c: 0.034906585 });
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R(i16, i32);
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            self.0
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            self.1
        }
    }

    #[test]
    fn gates() {
        assert!(gate_b418e0(0, true).is_empty());
        assert_eq!(gate_b42060(1, true).last(), Some(&Eff::Request(6)));
        assert_eq!(gate_b47060(false, 1, 4, 0, 1), vec![Eff::Request(0x1F)]);
        assert_eq!(gate_b458c0(0, 0, 0, 0, true), vec![Eff::Request(0x14)]);
        assert!(gate_b46240(1, 0).0);
        assert_eq!(gate_b41630(1, false, 1, true, 1).len(), 4);
        assert_eq!(gate_b463f0(false, 1, true, 3, false, 0), vec![Eff::Request(0)]);
        assert!(gate_b42b80(false, 1, 0, true, 3, true, 1).is_empty());
    }

    #[test]
    fn b42180_paths() {
        assert_eq!(react_b42180(0, 0x8000, true, false, false).step, 2);
        assert!(react_b42180(2, 0, false, true, false).effs.contains(&Eff::Request(0x12_0004)));
    }

    #[test]
    fn b41930_special_motion() {
        let i = B41930In { w13dc: 2, ..Default::default() };
        let o = loop_b41930(&i, &mut R(0, 40));
        assert!(matches!(o.effs[1], Eff::Play { id: 0x2E4, .. }));
        let i = B41930In { step: 1, finished: true, d2: 1.0, ..Default::default() };
        assert_eq!(loop_b41930(&i, &mut R(0, 0)).step, 0);
        assert_eq!(loop_b420b0(1, true, 3, true).step, 0);
        assert_eq!(loop_b41f40(1, true, 0, &mut R(0, 0)).effs.last(), Some(&Eff::Request(7)));
    }

    #[test]
    fn b416d0_and_b42c20() {
        let i = B416d0In { class: 0x20170, ..Default::default() };
        let o = approach_b416d0(&i);
        assert_eq!(o.step, 2);
        assert!(matches!(o.effs[2], Eff::Play { func: 0x00AA_4120, id: 0x525, .. }));
        let c = B42c20In { have_obj: true, a8cac0: 3, angle_abs: 3.0, ..Default::default() };
        assert!(gate_b42c20(&c).contains(&Eff::CallI(0x00A8_CB60, 4)));
    }
}
