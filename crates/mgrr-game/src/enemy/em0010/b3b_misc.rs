//! Em0010 guard roll, cut-reaction pick, get-up requests, the killed entry and the
//! post-death vanish tick (block `0x00B3AF80..0x00B3BAF0`). Engine calls come back as
//! `Eff` values in call order; engine query results are inputs.

use super::b3b_chains::ThinkRng;
use super::eff::*;

/// Inputs of `0x00B3AF80`. `wNNN` = word index of the field; `pNN` = `0x00AC8660(0, NN)`
/// tuning params; `ac8a50`, `vt274`, `ac82f0`, `b34d30` = results of those calls;
/// `g_bea094` = the global at `0x01BEA094`.
#[derive(Clone, Debug, Default)]
pub struct GuardIn {
    pub w3e9: i32,
    pub w4f7: i32,
    pub w372: i32,
    pub ac8a50: bool,
    pub vt274: bool,
    pub w12a: u32,
    pub w4f2: i32,
    pub g_bea094: u32,
    pub w6d8: i32,
    pub w375: u32,
    pub w376: u32,
    pub ac82f0: bool,
    pub b34d30: bool,
    pub w6b2: i32,
    pub w6b3: i32,
    pub p62: i32,
    pub p66: i32,
    pub p69: i32,
    pub p6a: i32,
    pub p6d: i32,
    pub p6e: i32,
}

/// Result of `0x00B3AF80`: whether to guard and the new counter fields `w6B2` / `w6B3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardOut {
    pub guard: bool,
    pub w6b2: i32,
    pub w6b3: i32,
}

/// Original: 0x00B3AF80. Guard roll. Only for `w3E9 == 0` and kind `w4F7` in {1, 5, 6, 7};
/// refused while the player-side check (`w372 != 0x1E`, `0x00AC8A50`, vt+0x274) holds or any
/// blocking flag is set. Without `0x00AC82F0` it is a counter: every `w6B2`-th call guards and
/// re-rolls the period as `p69 + rand(p6a)` (or `p6d + rand(p6e)` when `0x00B34D30`). With it,
/// a 1-in-`p62` (or `p66`) roll of `rand(1000)`.
pub fn guard_b3af80(i: &GuardIn, rng: &mut impl ThinkRng) -> GuardOut {
    let mut o = GuardOut { guard: false, w6b2: i.w6b2, w6b3: i.w6b3 };
    if i.w3e9 != 0 || !matches!(i.w4f7, 1 | 5 | 6 | 7) {
        return o;
    }
    if i.w372 != 0x1E && i.ac8a50 && i.vt274 {
        return o;
    }
    let open = i.w12a & 0x800 == 0
        && i.w4f2 != 0
        && i.g_bea094 & 0x20000 == 0
        && (i.w6d8 != 0 || i.w375 & 0x0800_0000 == 0)
        && i.w376 & 0x400 == 0
        && i.w376 & 0x0200_0000 == 0;
    if !open {
        return o;
    }
    if !i.ac82f0 {
        o.w6b3 += 1;
        if o.w6b3 == o.w6b2 {
            o.w6b3 = 0;
            o.w6b2 = i.p69 + rng.short(0, i.p6a as i16) as i32;
            if i.b34d30 {
                o.w6b2 = i.p6d + rng.short(0, i.p6e as i16) as i32;
            }
            o.guard = true;
        }
    } else {
        let n = if i.b34d30 { i.p66 } else { i.p62 };
        let r = rng.int(0, 1000) & 0xFFFF;
        o.guard = n != 0 && r % n == 0;
    }
    o
}

/// Original: 0x00B3B110. Reaction to a cut while in state `w372 == 0x10`, by sub-state `w373`.
/// `flag5` / `flag6` = `0x00A8C760(5)` / `0x00A8C760(6)` (motion flags). Returns whether the
/// state was handled, and the effects.
pub fn cut_reaction_b3b110(w372: i32, w373: i32, flag5: bool, flag6: bool) -> (bool, Vec<Eff>) {
    let clear_targets = [Eff::Set(0x36A * 4, u32::MAX), Eff::Set(0x36C * 4, u32::MAX)];
    if w372 != 0x10 {
        return (false, vec![]);
    }
    match w373 {
        1..=3 | 0xA..=0xD | 0x13..=0x1A => (
            true,
            vec![Eff::Set(0x139 * 4, 1), Eff::Request(0xB0002), Eff::CallN(0x00B3_54B0, vec![1, 1])],
        ),
        4 | 5 | 8 | 9 => {
            let mut v = vec![];
            if flag5 {
                v.push(Eff::Set(0x5D1 * 4, 1));
                v.push(Eff::EndState);
            }
            if flag6 {
                v.push(Eff::Request(0xA001D));
                v.extend(clear_targets);
                return (true, v);
            }
            if flag5 {
                v.extend(clear_targets);
                return (true, v);
            }
            (false, v)
        }
        6 | 7 | 0x11 | 0x12 | 0x1B | 0x1E => {
            let mut v = vec![];
            if flag5 {
                v.push(Eff::Request(0xA0010));
            }
            if flag6 {
                v.push(Eff::Request(0xA0011));
            }
            (flag5 || flag6, v)
        }
        0xE => {
            let mut v = vec![Eff::Set(0x5D1 * 4, 1), Eff::EndState];
            v.extend(clear_targets);
            (true, v)
        }
        0xF => (true, vec![Eff::Request(0xA001D)]),
        _ => (false, vec![]),
    }
}

/// Original: 0x00B3B400. Get-up request: the legless get-up `0xA001D` when the `+0xDD4` bit
/// `0x20000` is set (cleared here) or `+0x1744 == 1`, otherwise the normal get-up `0xA0011`.
pub fn get_up_b3b400(dd4: u32, f1744: i32) -> Vec<Eff> {
    if dd4 & 0x20000 != 0 {
        vec![Eff::And(0xDD4, !0x20000), Eff::Request(0xA001D)]
    } else if f1744 != 1 {
        vec![Eff::Request(0xA0011)]
    } else {
        vec![Eff::Request(0xA001D)]
    }
}

/// Original: 0x00B3B440. Get-up from hold: ends the state (vt+0x34C) when `w375` bit
/// `0x20000` is set (cleared here) or `w5D1 == 1`, otherwise requests `0xA0010`.
pub fn get_up_hold_b3b440(w375: u32, w5d1: i32) -> Vec<Eff> {
    if w375 & 0x20000 != 0 {
        vec![Eff::And(0x375 * 4, !0x20000), Eff::EndState]
    } else if w5d1 == 1 {
        vec![Eff::EndState]
    } else {
        vec![Eff::Request(0xA0010)]
    }
}

/// Inputs of `0x00B3B5C0`. `w300` = the motion id at word 300; `vt1d8`, `ac8a50` = results.
#[derive(Clone, Copy, Debug, Default)]
pub struct KilledIn {
    pub w294: bool,
    pub w300: u32,
    pub vt1d8: bool,
    pub w5d1: i32,
    pub ac8a50: bool,
}

/// Original: 0x00B3B5C0. Killed entry: vt+0x344(kind, 1, 1) when `w294` (kind 1 for motions
/// `0x20150`/`0x20152`, 2 for `0x20170`, else 0), `0x00C1A1C0(w13C, w2E7)`, sets the dead bit
/// `0x10000000` in `w375` and resets the death fields, then picks the death: `0x00B345B0(0,
/// [0x0163B73C])` when vt+0x1D8, the legless death `0x60008` when `w5D1 == 1`, nothing more
/// when `0x00AC8A50` and `w5D1 != 2`, else `0xB0000` (after `0x00B345B0` when `w5D1 == 2`).
pub fn killed_b3b5c0(i: &KilledIn) -> Vec<Eff> {
    let mut v = vec![];
    if i.w294 {
        let kind = match i.w300 {
            0x20150 | 0x20152 => 1,
            0x20170 => 2,
            _ => 0,
        };
        v.push(Eff::VtN(0x344, vec![kind, 1, 1]));
    }
    v.push(Eff::CallFields(0x00C1_A1C0, vec![0x13C * 4, 0x2E7 * 4]));
    v.push(Eff::Or(0x375 * 4, 0x1000_0000));
    v.push(Eff::Set(0x6B7 * 4, u32::MAX));
    v.push(Eff::Set(0x6BB * 4, u32::MAX));
    v.push(Eff::Set(0x139 * 4, 1));
    v.push(Eff::Set(0x21C * 4, 0));
    for w in [0x6B8, 0x6B9, 0x6BA, 0x6BC, 0x6BD, 0x6BE] {
        v.push(Eff::Set(w * 4, 0));
    }
    let b345b0 = Eff::CallIGlobal(0x00B3_45B0, 0, 0x0163_B73C);
    if i.vt1d8 {
        v.push(b345b0);
        return v;
    }
    if i.w5d1 == 1 {
        v.push(Eff::Request(0x60008));
        return v;
    }
    if i.ac8a50 {
        if i.w5d1 != 2 {
            return v;
        }
        v.push(b345b0);
    }
    v.push(Eff::Request(0xB0000));
    v
}

/// Original: 0x00B3BAF0. Dead tick: `0x00AC7E90`, then while `w570` is set and `0x00AC8410`
/// is 0 the float timer `w56F` counts down by `dt` (`w244`); when it goes below 0, `w570` is
/// cleared, `0xB0002` requested and vt+0x220([0x0163B618]) called. Returns the new timer.
pub fn dead_tick_b3baf0(w570: bool, ac8410: bool, timer: f32, dt: f32) -> (f32, Vec<Eff>) {
    let mut v = vec![Eff::Call(0x00AC_7E90)];
    if !w570 || ac8410 {
        return (timer, v);
    }
    let t = timer - dt;
    if t < 0.0 {
        v.push(Eff::Set(0x570 * 4, 0));
        v.push(Eff::Request(0xB0002));
        v.push(Eff::VtGlobal(0x220, 0x0163_B618));
    }
    (t, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(i16, i32);
    impl ThinkRng for Fixed {
        fn short(&mut self, _lo: i16, _hi: i16) -> i16 {
            self.0
        }
        fn int(&mut self, _lo: i32, _hi: i32) -> i32 {
            self.1
        }
    }

    fn open_guard() -> GuardIn {
        GuardIn { w4f7: 1, w4f2: 1, w6b2: 3, w6b3: 1, p62: 4, p66: 7, p69: 10, p6a: 5, p6d: 20, p6e: 5, ..Default::default() }
    }

    #[test]
    fn guard_counter_rerolls_period() {
        let mut i = open_guard();
        let o = guard_b3af80(&i, &mut Fixed(2, 0));
        assert_eq!(o, GuardOut { guard: false, w6b2: 3, w6b3: 2 });
        i.w6b3 = 2;
        assert_eq!(guard_b3af80(&i, &mut Fixed(2, 0)), GuardOut { guard: true, w6b2: 12, w6b3: 0 });
        i.b34d30 = true;
        assert_eq!(guard_b3af80(&i, &mut Fixed(2, 0)).w6b2, 22);
    }

    #[test]
    fn guard_roll_and_blocks() {
        let mut i = open_guard();
        i.ac82f0 = true;
        assert!(guard_b3af80(&i, &mut Fixed(0, 8)).guard);
        assert!(!guard_b3af80(&i, &mut Fixed(0, 9)).guard);
        i.b34d30 = true;
        assert!(guard_b3af80(&i, &mut Fixed(0, 14)).guard);
        let mut b = open_guard();
        b.w4f7 = 2;
        assert_eq!(guard_b3af80(&b, &mut Fixed(0, 0)).w6b3, 1);
        let mut b = open_guard();
        b.w376 = 0x0200_0000;
        assert_eq!(guard_b3af80(&b, &mut Fixed(0, 0)).w6b3, 1);
        let mut b = open_guard();
        b.ac8a50 = true;
        b.vt274 = true;
        assert_eq!(guard_b3af80(&b, &mut Fixed(0, 0)).w6b3, 1);
        b.w372 = 0x1E;
        assert_eq!(guard_b3af80(&b, &mut Fixed(0, 0)).w6b3, 2);
    }

    #[test]
    fn cut_reaction_cases() {
        assert_eq!(cut_reaction_b3b110(0xF, 1, false, false), (false, vec![]));
        let (h, v) = cut_reaction_b3b110(0x10, 0x14, false, false);
        assert!(h);
        assert_eq!(v[1], Eff::Request(0xB0002));
        let (h, v) = cut_reaction_b3b110(0x10, 4, true, true);
        assert!(h);
        assert_eq!(&v[..3], &[Eff::Set(0x5D1 * 4, 1), Eff::EndState, Eff::Request(0xA001D)]);
        assert_eq!(cut_reaction_b3b110(0x10, 8, false, false), (false, vec![]));
        let (h, v) = cut_reaction_b3b110(0x10, 0x1E, true, true);
        assert!(h);
        assert_eq!(v, vec![Eff::Request(0xA0010), Eff::Request(0xA0011)]);
        assert_eq!(cut_reaction_b3b110(0x10, 0xF, false, false), (true, vec![Eff::Request(0xA001D)]));
        assert_eq!(cut_reaction_b3b110(0x10, 0xE, false, false).1.len(), 4);
    }

    #[test]
    fn get_up_requests() {
        assert_eq!(get_up_b3b400(0x20000, 0), vec![Eff::And(0xDD4, !0x20000), Eff::Request(0xA001D)]);
        assert_eq!(get_up_b3b400(0, 0), vec![Eff::Request(0xA0011)]);
        assert_eq!(get_up_b3b400(0, 1), vec![Eff::Request(0xA001D)]);
        assert_eq!(get_up_hold_b3b440(0x20000, 0), vec![Eff::And(0x375 * 4, !0x20000), Eff::EndState]);
        assert_eq!(get_up_hold_b3b440(0, 1), vec![Eff::EndState]);
        assert_eq!(get_up_hold_b3b440(0, 0), vec![Eff::Request(0xA0010)]);
    }

    #[test]
    fn killed_picks_death() {
        let v = killed_b3b5c0(&KilledIn { w294: true, w300: 0x20170, ..Default::default() });
        assert_eq!(v[0], Eff::VtN(0x344, vec![2, 1, 1]));
        assert_eq!(*v.last().unwrap(), Eff::Request(0xB0000));
        let v = killed_b3b5c0(&KilledIn { w5d1: 1, ..Default::default() });
        assert_eq!(*v.last().unwrap(), Eff::Request(0x60008));
        let v = killed_b3b5c0(&KilledIn { ac8a50: true, ..Default::default() });
        assert_eq!(*v.last().unwrap(), Eff::Set(0x6BE * 4, 0));
        let v = killed_b3b5c0(&KilledIn { ac8a50: true, w5d1: 2, ..Default::default() });
        assert_eq!(v[v.len() - 2], Eff::CallIGlobal(0x00B3_45B0, 0, 0x0163_B73C));
        let v = killed_b3b5c0(&KilledIn { vt1d8: true, w5d1: 1, ..Default::default() });
        assert_eq!(*v.last().unwrap(), Eff::CallIGlobal(0x00B3_45B0, 0, 0x0163_B73C));
    }

    #[test]
    fn dead_tick_counts_down() {
        assert_eq!(dead_tick_b3baf0(false, false, 1.0, 0.5), (1.0, vec![Eff::Call(0x00AC_7E90)]));
        assert_eq!(dead_tick_b3baf0(true, true, 1.0, 0.5).0, 1.0);
        let (t, v) = dead_tick_b3baf0(true, false, 1.0, 0.5);
        assert_eq!((t, v.len()), (0.5, 1));
        let (_, v) = dead_tick_b3baf0(true, false, 0.25, 0.5);
        assert_eq!(v[2], Eff::Request(0xB0002));
        assert_eq!(v[3], Eff::VtGlobal(0x220, 0x0163_B618));
    }
}
