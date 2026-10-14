//! Em0010 reaction / get-up / idle-turn steps (`0x00B441E0`, `0x00B44350`, `0x00B44550`,
//! `0x00B44E80`, `0x00B44FA0`).

use super::b3b_chains::ThinkRng;
use super::eff::*;

const D_B604: i32 = 0x0163_B604;

/// Inputs of `0x00B441E0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StunIn {
    pub step: i32,
    pub w13dc: i32,
    pub w4b0: u32,
    pub wddc: u32,
    pub w1744: i32,
    pub w1748: u32,
    pub wdc8: i32,
    pub wdd8: u32,
    pub b333b0: bool,
    pub finished: bool,
}

/// Original: 0x00B441E0 (stun reaction, steps 0-1)
pub fn stun_b441e0(i: &StunIn) -> Out {
    let mut o = Out::new(i.step);
    if i.step == 0 {
        let big = i.w4b0 == 0x20170;
        let mut id = if i.w13dc == 2 || i.w13dc == 3 {
            0x514
        } else if big {
            0x56e
        } else if i.wddc & 0x8000 != 0 {
            0x465
        } else {
            0x513
        };
        let mut flags = MOT;
        if i.w1744 == 2 {
            id = if big { 0x576 } else { 0x37b };
            if i.w1748 & 2 != 0 {
                flags = 0x0800_0040;
            }
        } else if i.w1744 == 1 {
            id = 0x366;
            if i.wdc8 == 8 {
                flags |= 0x40;
                id = 0x490;
            } else if i.wdc8 == 9 {
                id = 0x490;
            }
        }
        if i.wdd8 & 0x2000_0000 != 0 {
            o.push(Eff::And(0xDD8, !0x2000_0000));
            if i.b333b0 {
                o.push(Eff::CallN(0x00B2_BCA0, vec![D_B604, 0]));
            }
        }
        o.push(play(id, B_1_6, flags));
        o.push(Eff::CallN(0x00B3_4FD0, vec![D_B604, 1]));
        o.step = 1;
        o.push(Eff::Or(0xDD8, 0x0200_0000));
        o.push(Eff::Set16(0x824, 1));
        o.push(Eff::Set(0x828, 0x78));
    } else if i.step == 1 {
        o.push(Eff::Update);
        if i.finished {
            o.push(Eff::Request(0x25));
        }
    }
    o
}

/// Inputs shared by the get-up steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GetUpIn {
    pub step: i32,
    pub w4b0: u32,
    pub w4f7: i32,
    pub finished: bool,
    pub vt324: bool,
    pub ev_c: bool,
    pub w1aec: i32,
    pub w1af0: i32,
}

fn chain_out(o: &mut Out, w1aec: i32) {
    if w1aec == -1 {
        o.push(Eff::EndState);
    } else {
        o.push(Eff::Request(w1aec as u32));
        o.push(Eff::Set(0x1AEC, u32::MAX));
    }
}

/// Original: 0x00B44350 (get-up chain with three motions, steps 0-5)
pub fn getup_b44350(i: &GetUpIn) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Vt(0x314));
    let big = i.w4b0 == 0x20170;
    let mut s = i.step;
    if s == 0 {
        o.push(play(if big { 0x5b2 } else { 0x1b }, B_1_12, MOT));
        s = 1;
        o.push(Eff::Set(0x8A0, 0));
    }
    if s == 1 {
        o.push(Eff::Update);
        if i.finished {
            s = 2;
        }
    } else if s == 2 {
        o.push(play(if big { 0x5b3 } else { 0x1c }, B_1_12, 0));
        s = 3;
    } else if s == 3 {
        o.push(Eff::Update);
        if i.vt324 {
            s = 4;
        }
    } else if s == 4 {
        o.push(play(if big { 0x5b4 } else { 0x1d }, B_1_12, MOT));
        s = 5;
    } else if s == 5 {
        o.push(Eff::Update);
        if i.finished {
            chain_out(&mut o, i.w1aec);
        }
    }
    o.step = s;
    if i.ev_c {
        o.push(Eff::Vt(0x318));
    }
    o
}

/// Original: 0x00B44550 (short get-up, steps 0-1)
pub fn getup_b44550(i: &GetUpIn) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Vt(0x318));
    if i.step == 0 {
        let id = if i.w4f7 == 2 || i.w4f7 == 3 { 0x92 } else { 0x19 };
        o.push(play(id, B_1_12, MOT));
        o.step = 1;
        if i.w4b0 == 0x20170 {
            o.push(Eff::Call(0x00A9_2F90));
            o.push(Eff::CallN(0x00E3_6B50, vec![0, 8, 0]));
        }
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.finished {
        chain_out(&mut o, i.w1aec);
    }
    o
}

/// Original: 0x00B44E80 (idle turn, steps 0-1). `flag_20000` is bit 0x20000 of the global at 0x01BEA094.
pub fn idle_b44e80(i: &GetUpIn, flag_20000: bool, has_target: bool, ev0: bool) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Or(0xDB4, 2));
    let mut run = true;
    if i.step == 0 {
        o.push(play(0x9e, B_1_12, MOT));
        o.step = 1;
        o.push(Eff::Call(0x00A8_D280));
    } else if i.step != 1 {
        run = false;
    }
    if run {
        o.push(Eff::Update);
        if i.finished {
            if !flag_20000 {
                o.push(Eff::EndState);
            } else if i.w1aec == -1 {
                o.push(Eff::Request(0x20005));
            } else {
                o.push(Eff::RequestArg(i.w1aec as u32, i.w1af0));
            }
        }
    }
    if ev0 && has_target {
        o.push(Eff::Call(0x00A8_E880));
        o.push(Eff::Turn { a: 0.1, b: 0.0017453292, c: 0.08726646 });
    }
    o
}

/// Inputs of `0x00B44FA0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IdleIn {
    pub step: i32,
    pub w1988: i16,
    pub w197c: i16,
    pub w4f7: i32,
    pub w920: f32,
    pub dt: f32,
    pub owner_differs: bool,
    pub ev8: bool,
    pub ev_f: bool,
    pub w7d8: bool,
    pub has_target: bool,
    pub finished: bool,
    pub w18f0: i32,
    pub w1914: i32,
}

/// Original: 0x00B44FA0 (idle gesture loop, steps 0-5)
pub fn idle_b44fa0(i: &IdleIn, rng: &mut dyn ThinkRng) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Or(0xDB4, 2));
    let mut s = i.step;
    if s == 0 {
        o.push(play(i.w1988 as i32, 0.3, 0));
        o.push(Eff::SetF(0x920, 60.0));
        s = 1;
        o.push(Eff::Call(0x00A8_D280));
    }
    if s == 1 {
        o.push(Eff::Update);
        let n = i.w920 - i.dt;
        o.push(Eff::SetF(0x920, n));
        if n < 0.0 {
            if i.owner_differs {
                o.push(Eff::EndState);
            } else {
                s = 2;
            }
        }
    } else if s == 2 {
        let id = if i.w4f7 == 2 || i.w4f7 == 3 { 0x9a } else { 0x1f9 };
        o.push(play(id, 0.3, 0));
        s = 3;
    } else if s == 3 {
        o.push(Eff::Update);
        if i.ev8 {
            let (a, b, c): (f32, f32, f32) = if rng.short(0, 1) == 0 {
                (-0.7853982, 0.0, 18.0)
            } else {
                (-0.31415927, 0.10471976, 22.8)
            };
            o.push(Eff::CallN(
                0x00B3_7F40,
                vec![a.to_bits() as i32, b.to_bits() as i32, c.to_bits() as i32, 0, 1],
            ));
        }
        if i.ev_f && i.w7d8 && i.has_target && i.owner_differs {
            o.push(Eff::EndState);
        } else if i.finished {
            s = 4;
            o.push(Eff::SetF(0x920, 60.0));
        }
    } else if s == 4 {
        o.push(play(i.w197c as i32, 0.3, 0));
        s = 5;
    } else if s == 5 {
        o.push(Eff::Update);
        let n = i.w920 - i.dt;
        o.push(Eff::SetF(0x920, n));
        if n < 0.0 {
            if i.w18f0 == 0 {
                o.push(Eff::Request(0x1e));
            } else if i.w1914 != 0 {
                s = 2;
            } else {
                o.push(Eff::EndState);
            }
        }
    }
    o.step = s;
    if i.has_target {
        o.push(Eff::Call(0x00A8_E880));
        o.push(Eff::Turn { a: 0.2, b: 0.0017453292, c: 0.17453292 });
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    struct R;
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            1
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            0
        }
    }
    #[test]
    fn stun() {
        let o = stun_b441e0(&StunIn { w13dc: 2, ..Default::default() });
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&play(0x514, B_1_6, MOT)));
        let o = stun_b441e0(&StunIn { step: 1, finished: true, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::Request(0x25)));
    }
    #[test]
    fn getups() {
        let o = getup_b44350(&GetUpIn { step: 5, finished: true, w1aec: 4, ..Default::default() });
        assert!(o.effs.contains(&Eff::Request(4)));
        let o = getup_b44550(&GetUpIn { finished: true, w1aec: -1, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::EndState));
        let i = GetUpIn { step: 1, finished: true, w1aec: -1, ..Default::default() };
        let o = idle_b44e80(&i, true, false, false);
        assert_eq!(o.effs.last(), Some(&Eff::Request(0x20005)));
    }
    #[test]
    fn idle() {
        let i = IdleIn { step: 3, ev8: true, ..Default::default() };
        let o = idle_b44fa0(&i, &mut R);
        assert!(o.effs.iter().any(|e| matches!(e, Eff::CallN(0x00B3_7F40, _))));
        let i = IdleIn { step: 5, w920: 1.0, dt: 2.0, w18f0: 0, ..Default::default() };
        assert!(idle_b44fa0(&i, &mut R).effs.contains(&Eff::Request(0x1e)));
    }
}
