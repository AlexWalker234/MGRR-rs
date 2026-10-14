//! Em0010 caught / death / dissolve steps and the weapon-drop switch
//! (`0x00B3EBE0`, `0x00B3F750`, `0x00B3F9E0`, `0x00B3FB60`, `0x00B3FBA0`).

use super::b3b_chains::ThinkRng;
use super::eff::*;

/// Original: 0x00B3EBE0 (caught: motion 0x309, leaves when `vt+0x190` is false)
pub fn caught_b3ebe0(step: i32, vt190: bool) -> Out {
    let mut o = Out::new(step);
    o.push(Eff::Vt(0x318));
    o.push(Eff::Or(0xDB4, 8));
    o.push(Eff::Set(0x19A8, 1));
    if step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x309, blend: B_1_30, flags: 0, end: 0.0 });
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    o.push(Eff::CallI(0x00A9_4CE0, 0));
    if !vt190 {
        o.push(Eff::EndState);
        o.push(Eff::VtF(0x220, 4.0));
        o.push(Eff::SetF(0x914, std::f32::consts::PI));
        o.push(Eff::Request(0xA0004));
        o.push(Eff::Vt(0x314));
    }
    o.push(Eff::Update);
    o
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DeathIn {
    pub step: i32,
    /// `+0x914`
    pub w914: f32,
    /// `0x00AC82F0() != 0`
    pub fast_blend: bool,
    /// `+0x920`
    pub w920: f32,
    /// `+0x910`
    pub dt: f32,
    /// `0x00A94CE0(0) != 0`
    pub finished: bool,
    /// `0x00AC8410() == 0`
    pub idle: bool,
    /// `+0xDD4`
    pub wdd4: u32,
}

/// Original: 0x00B3F750 (death fall: motion 0x1BB/0x1BC, then 3 s dissolve timer)
pub fn death_b3f750(i: &DeathIn, rng: &mut impl ThinkRng) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    let mut step = i.step;
    let mut t = i.w920;
    if step == 0 {
        let blend = if i.fast_blend { B_1_30 } else { 0.0 };
        let table = [0x1BB, 0x1BC];
        let mut m = table[(rng.short(0, 0).max(0) as usize).min(1)];
        if i.w914 * i.w914 < 2.4674013 {
            m = 0x1BC;
        }
        o.push(Eff::Play { func: PLAY, id: m, blend, flags: MOT, end: -1.0 });
        o.push(Eff::Call(0x00E2_6E90));
        for off in [0xE4, 0xE8, 0xEC] {
            o.push(Eff::ObjSetF { ptr: 0x918, off, val: 1.0 });
        }
        step = 1;
        o.push(Eff::CallF(0x00B3_45B0, -1.0));
    }
    if step == 1 {
        o.push(Eff::Update);
        if i.finished && i.idle {
            step = 2;
            o.push(Eff::CallF(0x00EA_A6E0, 10.0));
            o.push(Eff::Set(0x6BC, 1));
            o.push(Eff::Set(0x15C0, 0));
        }
        o.step = step;
        return o;
    }
    if step == 2 {
        t = 180.0;
        o.push(Eff::SetF(0x920, t));
        step = 3;
        o.push(Eff::Call(0x00B3_46D0));
        if i.wdd4 & 0x100 != 0 {
            o.push(Eff::Request(0xB000B));
        }
    }
    if step == 3 {
        t -= i.dt;
        o.push(Eff::SetF(0x920, t));
        if t < 0.0 {
            o.push(Eff::Call(0x009F_DDE0));
        }
        o.push(Eff::Update);
    }
    o.step = step;
    o
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DissolveIn {
    pub step: i32,
    /// `+0x920`
    pub w920: f32,
    /// `+0x910`
    pub dt: f32,
    /// `+0xDD4`
    pub wdd4: u32,
    /// `+0x764 != 0`
    pub w764: bool,
    /// `0x00AC8F80()`
    pub ac8f80: f32,
}

/// Original: 0x00B3F9E0 (dissolve: 60-frame timer, then 1/90 fade steps)
///
/// The expiry branch of step 2 calls `0x00B2EDC0` with an argument that the
/// decompile leaves as an unresolved register; it is emitted without a value.
pub fn dissolve_b3f9e0(i: &DissolveIn) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Or(0xDD4, 0x0400_0000));
    o.push(Eff::Set(0x4E4, 1));
    o.push(Eff::Set(0x168C, 1));
    let mut t = i.w920;
    match i.step {
        0 => {
            o.step = 1;
            o.push(Eff::Call(0x00B3_0B70));
            o.push(Eff::CallF(0x00EA_A6E0, 9.0));
            o.push(Eff::CallF(0x00EA_A6E0, 10.0));
            t = 60.0;
            o.push(Eff::SetF(0x920, t));
            o.push(Eff::Set(0x6BC, 1));
            o.push(Eff::Call(0x00C4_D1A0));
            o.push(Eff::And(0x364, 0xFFEF_FFFF));
            if i.w764 {
                o.push(Eff::CallI(0x008E_5C50, 5));
            }
        }
        1 => {}
        2 => {
            let f = i.ac8f80 - 0.011111111;
            if f >= 0.0 {
                o.push(Eff::CallF(0x00B2_EDC0, f));
            } else {
                o.push(Eff::VtI(0x364, 0x20010));
                o.push(Eff::Vt(0x20));
                o.push(Eff::Call(0x009F_DDE0));
                o.push(Eff::Call(0x00B2_EDC0));
            }
            return o;
        }
        _ => return o,
    }
    t -= i.dt;
    o.push(Eff::SetF(0x920, t));
    if t < 0.0 {
        o.step += 1;
        if i.wdd4 & 0x100 != 0 {
            o.push(Eff::Request(0xB000B));
        }
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B3FB60 (cast the group handle, then request 6)
pub fn hit_react_b3fb60() -> Vec<Eff> {
    cast_react()
}

/// Original: 0x00B3FBA0 (weapon-drop switch on `kind`)
pub fn drop_switch_b3fba0(kind: u32) -> Vec<Eff> {
    match kind {
        0 => vec![Eff::Request(0xB)],
        1 | 2 => vec![
            Eff::Request(if kind == 1 { 0x23 } else { 0x13 }),
            Eff::Call(0x00B3_A190),
            Eff::Set(0xFA4, 0),
        ],
        3 => vec![Eff::Call(0x00B3_A190), Eff::Set(0xFA4, 0), Eff::EndState],
        _ => vec![Eff::EndState, Eff::Call(0x00DD_5650)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R(i16);
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            self.0
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            0
        }
    }

    #[test]
    fn caught_leaves() {
        let o = caught_b3ebe0(0, false);
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&Eff::Request(0xA0004)));
        assert!(!caught_b3ebe0(1, true).effs.contains(&Eff::EndState));
    }

    #[test]
    fn death_motion_and_timer() {
        let mut i = DeathIn { w914: 3.0, ..Default::default() };
        let o = death_b3f750(&i, &mut R(0));
        assert!(matches!(o.effs[1], Eff::Play { id: 0x1BB, .. }));
        i.w914 = 1.0;
        let o = death_b3f750(&i, &mut R(0));
        assert!(matches!(o.effs[1], Eff::Play { id: 0x1BC, .. }));
        let i = DeathIn { step: 3, w920: 1.0, dt: 2.0, ..Default::default() };
        assert!(death_b3f750(&i, &mut R(0)).effs.contains(&Eff::Call(0x009F_DDE0)));
        let i = DeathIn { step: 1, finished: true, idle: true, ..Default::default() };
        assert_eq!(death_b3f750(&i, &mut R(0)).step, 2);
    }

    #[test]
    fn dissolve_and_switch() {
        let i = DissolveIn { step: 0, dt: 61.0, ..Default::default() };
        assert_eq!(dissolve_b3f9e0(&i).step, 2);
        assert_eq!(drop_switch_b3fba0(0), vec![Eff::Request(0xB)]);
        assert_eq!(drop_switch_b3fba0(9).len(), 2);
    }
}
