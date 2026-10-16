//! Em0010 hit reactions, the stun/shock state, the knock-down get-up and the grab
//! states (block `0x00B3DC20..0x00B3EAC0`). Every state ORs bit 3 into byte `+0xDB4`
//! first; the step lives at `+0x61C`, the state id at `+0x618`. Engine calls come back
//! as `Eff` values in call order; engine query results and exe globals are inputs.

use super::eff::*;

const OR_DB4: Eff = Eff::OrB(0xDB4, 8);

/// Inputs shared by the states in this block. `a94ce0` = motion end (`0x00A94CE0(0)`),
/// `b3b110` / `ac82f0` / `c15850` = results of those calls, `vt320` / `vt324` = results of
/// those virtual calls; `g_XXXX` = the global at `0x0163XXXX`.
#[derive(Clone, Debug, Default)]
pub struct ReactIn {
    /// `+0x61C` step
    pub w187: i32,
    /// `+0x618` state id
    pub w186: u32,
    /// `+0x4B0` variant
    pub w12c: u32,
    /// `+0x1748` low bit: motion flag 0x40
    pub b1748: u8,
    /// `+0x4E4`
    pub w4e4: i32,
    /// `+0x18E4`
    pub f18e4: f32,
    /// `+0x4A8` low byte
    pub b4a8: u8,
    /// `+0x764`
    pub w764: i32,
    /// `+0xFA4`
    pub wfa4: i32,
    /// `+0x13DC`
    pub w13dc: i32,
    /// `+0xA84`
    pub wa84: i32,
    /// `+0xA8C`
    pub fa8c: f32,
    /// `+0xAA0`
    pub faa0: f32,
    /// `+0x15CC` reaction id passed to vt+0x358
    pub w15cc: i32,
    /// `+0x920` timer
    pub f920: f32,
    /// `+0x910` frame delta
    pub f910: f32,
    /// `+0x914`
    pub f914: f32,
    pub a94ce0: bool,
    pub b3b110: bool,
    pub ac82f0: bool,
    pub c15850: bool,
    pub vt320: bool,
    pub vt324: bool,
    pub g_bb98: f32,
    pub g_b958: f32,
    pub g_cb98: f32,
    pub g_cf70: f32,
    pub g_b73c: f32,
    pub g_cce8: f32,
    pub g_c7b0: f32,
    pub g_d214: f32,
    pub g_d8f8: f32,
    pub g_cfa4: f32,
    pub g_cce0: u32,
    pub g_b740: f32,
    pub g_d190: f32,
    pub g_dac8: f32,
    pub g_dac4: f32,
    /// `0x00A8E520()` answer
    pub a8e520: bool,
    /// `0x0163B728` (copied raw to `+0x894`)
    pub g_b728: u32,
    pub g_d194: f32,
}

impl ReactIn {
    fn mot(&self) -> u32 {
        if self.b1748 & 1 != 0 { 0x0800_0040 } else { MOT }
    }
    fn play(&self, id: i32, blend: f32, flags: u32) -> Eff {
        Eff::Play { func: PLAY, id, blend, flags, end: self.g_b73c }
    }
    /// `+0x1088` = `+0x18E4` scaled, plus the extra when bit 6 of `+0x4A8` is set.
    fn set_1088(&self) -> Eff {
        let mut v = self.f18e4 * self.g_b958;
        if self.b4a8 & 0x40 != 0 {
            v += self.g_cb98;
        }
        Eff::SetF(0x1088, v)
    }
}

/// Original: 0x00B3DC20. Light hit reaction: motion 0x1A9 (0x54E for variant 0x20170).
/// On motion end it stores the recovery time `+0x1088`; unless `0x00B3B110` holds, it goes
/// to the hold step 3 when `+0x4E4` is set, else back to the default state (`0x00B3B400`).
pub fn react_b3dc20(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    match o.step {
        0 => {
            let id = if i.w12c == 0x20170 { 0x54E } else { 0x1A9 };
            o.push(i.play(id, i.g_bb98, i.mot()));
            o.step += 1;
            o.push(Eff::Call(0x00B3_0B70));
        }
        1 | 2 => {}
        _ => return o,
    }
    if i.a94ce0 {
        o.push(i.set_1088());
        if !i.b3b110 {
            if i.w4e4 != 0 {
                o.step = 3;
            } else {
                o.push(Eff::Call(0x00B3_B400));
            }
        }
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B3E070. Hit reaction 0x1AD: resets the three scale floats of the object at
/// `+0x918`, calls `0x008E6D00` when `+0x764` is set, then waits for the motion end and
/// returns via `0x00B3B440` (or holds at step 2 while `+0x4E4` is set).
pub fn react_b3e070(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    match o.step {
        0 => {
            let blend = if i.ac82f0 { i.g_cf70 } else { 0.0 };
            o.push(i.play(0x1AD, blend, i.mot()));
            o.push(Eff::Call(0x00E2_6E90));
            for off in [0xE4, 0xE8, 0xEC] {
                o.push(Eff::ObjSetF { ptr: 0x918, off, val: 1.0 });
            }
            o.step += 1;
            if i.w764 != 0 {
                o.push(Eff::Call(0x008E_6D00));
            }
            o.push(Eff::Call(0x00B3_0B70));
        }
        1 => {}
        2 => {
            o.push(Eff::Update);
            return o;
        }
        _ => return o,
    }
    if i.a94ce0 {
        if i.w4e4 == 0 {
            o.push(Eff::Call(0x00B3_B440));
        } else {
            o.step += 1;
        }
    }
    o.push(Eff::Update);
    o
}

/// One tick of the `+0x920` countdown: returns the store and whether it ran out.
fn tick_920(i: &ReactIn, o: &mut Out) -> bool {
    let t = i.f920 - i.f910;
    o.push(Eff::SetF(0x920, t));
    t < 0.0
}

/// Original: 0x00B3E180. Stun / electric shock. Sets `+0x824 = 4`, `+0x828 = 0x78` every
/// frame. Steps 0-1: motion 0x1BE (calls `0x00B34FD0` unless `+0xFA4`, starts reaction
/// `+0x15CC` via vt+0x358 and `0x00C27F40(5, [0x0163EAA8])`). Steps 2-3: loop motion 0x1BF
/// for `[0x0163C7B0]` seconds, then stops the effect (`0x00EAA6E0`), remaps reaction
/// 200 -> 0xCA / 0xC9 -> 0xCB and plays it. Steps 4-5: motion 0x1C0, end state.
/// Steps 6-7: motion 0x1C2 for the same time, then the default state.
pub fn stun_b3e180(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    o.push(Eff::Set16(0x824, 4));
    o.push(Eff::Set(0x828, 0x78));
    let mut s = o.step;
    loop {
        match s {
            0 => {
                o.push(i.play(0x1BE, i.g_cce8, i.mot()));
                if i.wfa4 == 0 {
                    o.push(Eff::CallN(0x00B3_4FD0, vec![0x0163_B604, 1]));
                }
                o.step += 1;
                o.push(Eff::Call(0x00B3_0B70));
                o.push(Eff::VtIAt(0x358, i.w15cc, 0x15D0));
                o.push(Eff::CallIGlobal(0x00C2_7F40, 5, 0x0163_EAA8));
                s = 1;
            }
            1 => {
                o.push(Eff::Update);
                if i.a94ce0 {
                    o.step += 1;
                }
                return o;
            }
            2 => {
                let flags = if i.b1748 & 1 != 0 { 0x40 } else { 0 };
                o.push(i.play(0x1BF, 0.0, flags));
                o.step += 1;
                o.push(Eff::SetF(0x920, i.g_c7b0));
                s = 3;
            }
            3 => {
                o.push(Eff::Update);
                let t = if s == o.step && i.w187 == 2 { i.g_c7b0 } else { i.f920 };
                let left = t - i.f910;
                o.push(Eff::SetF(0x920, left));
                if left < 0.0 {
                    o.push(Eff::CallFI(0x00EA_A6E0, 1.0, 0));
                    let mut r = i.w15cc;
                    if r == 200 {
                        r = 0xCA;
                        o.push(Eff::Set(0x15CC, r as u32));
                    }
                    if r == 0xC9 {
                        r = 0xCB;
                        o.push(Eff::Set(0x15CC, r as u32));
                    }
                    o.push(Eff::VtII(0x358, r, 0));
                    o.step += 1;
                }
                return o;
            }
            4 => {
                o.push(i.play(0x1C0, i.g_d214, i.mot()));
                o.step += 1;
                s = 5;
            }
            5 => {
                o.push(Eff::Update);
                if i.a94ce0 {
                    o.push(Eff::EndState);
                }
                return o;
            }
            6 => {
                o.push(i.play(0x1C2, i.g_d8f8, 0));
                o.push(Eff::SetF(0x920, i.g_c7b0));
                o.push(Eff::VtIAt(0x358, i.w15cc, 0x15D0));
                o.step += 1;
                s = 7;
            }
            7 => {
                o.push(Eff::Update);
                let t = if i.w187 == 6 { i.g_c7b0 } else { i.f920 };
                let left = t - i.f910;
                o.push(Eff::SetF(0x920, left));
                if left < 0.0 {
                    o.push(Eff::CallFI(0x00EA_A6E0, 1.0, 0));
                    o.push(Eff::Call(0x00B3_B400));
                }
                return o;
            }
            _ => return o,
        }
    }
}

/// Original: 0x00B3E4C0. Hit reaction 0x1D9 (0x554 for variant 0x20170); on motion end,
/// unless `0x00B3B110` holds, back to the default state or hold at step 2 (`+0x4E4`).
pub fn react_b3e4c0(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    match o.step {
        0 => {
            let blend = if i.ac82f0 { i.g_cf70 } else { 0.0 };
            let id = if i.w12c == 0x20170 { 0x554 } else { 0x1D9 };
            o.push(i.play(id, blend, MOT));
            o.push(Eff::Call(0x00B3_0B70));
            o.step += 1;
        }
        1 => {}
        2 => {
            o.push(Eff::Update);
            return o;
        }
        _ => return o,
    }
    if i.a94ce0 && !i.b3b110 {
        if i.w4e4 == 0 {
            o.push(Eff::Call(0x00B3_B400));
        } else {
            o.step += 1;
        }
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B3E5B0. Knock-down get-up: motion 0x1AA (0x557 for variant 0x20170,
/// 0x1AB in state 0xA0010). On motion end stores `+0x1088`; with `+0xFA4` and `+0x13DC`
/// set requests state 0x23, otherwise ends the state and, for kind 1 with `+0xA84` set,
/// `0x00C15850` true and `+0xA8C` under `[0x0163D190]`, requests 0x10001 when `+0xAA0`
/// exceeds `[0x0163DAC8]` and 0x10005 when it exceeds `[0x0163DAC4]`.
pub fn getup_b3e5b0(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    match o.step {
        0 => {
            let mut id = if i.w12c == 0x20170 { 0x557 } else { 0x1AA };
            if i.w186 == 0xA0010 {
                id = 0x1AB;
            }
            o.push(i.play(id, i.g_cf70, i.mot()));
            o.step += 1;
        }
        1 => {}
        _ => return o,
    }
    if i.a94ce0 {
        o.push(i.set_1088());
        if i.wfa4 != 0 && i.w13dc != 0 {
            o.push(Eff::Request(0x23));
        } else {
            o.push(Eff::EndState);
            if i.w13dc == 1 && i.wa84 != 0 && i.c15850 && i.fa8c < i.g_d190 {
                if i.faa0 > i.g_dac8 {
                    o.push(Eff::Request(0x10001));
                }
                if i.faa0 > i.g_dac4 {
                    o.push(Eff::Request(0x10005));
                }
            }
        }
    }
    o.push(Eff::Update);
    o
}

/// Original: 0x00B3E740. Grab states. Outside state 0xA0013 (vt+0x1D4(1) first): grab
/// start 0x4CB (vt+0x318, clears `+0x8A0`, raises `+0x94` by `+0x914 + [0x0163CFA4]`),
/// the hold loop 0x4CC until vt+0x324 reports release, then release 0x4CD with
/// `0x00AA92C0(0x3D)` and the usual default-state exit. In state 0xA0013: motion 0x1DD
/// (`+0x894 = [0x0163CCE0]`, end `[0x0163B740]`) watched by vt+0x320, then reaction 0x3D.
pub fn grab_b3e740(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    if i.w186 != 0xA0013 {
        o.push(Eff::VtI(0x1D4, 1));
        let mut s = o.step;
        loop {
            match s {
                0 => {
                    o.push(Eff::Vt(0x318));
                    o.push(Eff::Set(0x8A0, 0));
                    o.push(i.play(0x4CB, i.g_cf70, MOT));
                    o.step += 1;
                    o.push(Eff::AddF(0x94, i.f914 + i.g_cfa4));
                    s = 1;
                }
                1 => {
                    o.push(Eff::Update);
                    if i.a94ce0 {
                        o.step += 1;
                        o.push(Eff::Vt(0x324));
                        if i.vt324 {
                            o.step = 4;
                        }
                    }
                    return o;
                }
                2 => {
                    o.push(i.play(0x4CC, i.g_cf70, 0));
                    o.step += 1;
                    o.push(Eff::Vt(0x314));
                    s = 3;
                }
                3 => {
                    o.push(Eff::Update);
                    o.push(Eff::Vt(0x324));
                    if i.vt324 {
                        o.step += 1;
                    }
                    return o;
                }
                4 => {
                    o.push(i.play(0x4CD, i.g_cf70, MOT));
                    o.step += 1;
                    o.push(Eff::CallI(0x00AA_92C0, 0x3D));
                    s = 5;
                }
                5 => {
                    o.push(Eff::Update);
                    if !i.a94ce0 {
                        return o;
                    }
                    o.push(Eff::CallFields(0x00B2_E200, vec![0x18E4]));
                    if i.b3b110 {
                        return o;
                    }
                    if i.w4e4 != 0 {
                        o.step += 1;
                    } else {
                        o.push(Eff::Call(0x00B3_B400));
                    }
                    return o;
                }
                6 => {
                    o.push(Eff::Update);
                    return o;
                }
                _ => return o,
            }
        }
    }
    let mut s = o.step;
    loop {
        match s {
            0 => {
                o.push(Eff::Set(0x894, i.g_cce0));
                o.push(Eff::Play { func: PLAY, id: 0x1DD, blend: i.g_cf70, flags: MOT, end: i.g_b740 });
                o.step += 1;
                s = 1;
            }
            1 => {
                if i.a94ce0 {
                    o.push(Eff::CallFields(0x00B2_E200, vec![0x18E4]));
                    if i.w4e4 != 0 {
                        o.step = 4;
                    } else {
                        o.push(Eff::Call(0x00B3_B400));
                    }
                    return o;
                }
                o.push(Eff::Vt(0x320));
                if i.vt320 {
                    o.step += 1;
                }
                o.push(Eff::Update);
                return o;
            }
            2 => {
                o.step = 3;
                o.push(Eff::VtII(0x358, 0x3D, 0));
                if i.w4e4 != 0 {
                    o.step = 4;
                    return o;
                }
                s = 3;
            }
            3 => {
                if i.a94ce0 {
                    o.push(Eff::CallFields(0x00B2_E200, vec![0x18E4]));
                    if i.w4e4 == 0 {
                        o.push(Eff::Call(0x00B3_B400));
                    } else {
                        o.step += 1;
                    }
                }
                o.push(Eff::Update);
                return o;
            }
            4 => {
                o.push(Eff::Update);
                return o;
            }
            _ => return o,
        }
    }
}

/// Original: 0x00B3EAC0. Down hold: motion 0x1DB (0x555 for variant 0x20170), no end
/// time. While `0x00A8E520` holds, `+0x54` drifts by `+0x910` scaled. On motion end it
/// stores `+0x1088`; unless `0x00B3B110` holds it steps on when `+0x4E4` is set, else
/// returns to the default state (`0x00B3B400`).
pub fn hold_b3eac0(i: &ReactIn) -> Out {
    let mut o = Out::new(i.w187);
    o.push(Eff::VtI(0x1D4, 1));
    o.push(OR_DB4);
    match o.step {
        0 => {
            let id = if i.w12c == 0x20170 { 0x555 } else { 0x1DB };
            o.push(Eff::Set(0x894, i.g_b728));
            o.push(Eff::Play { func: PLAY, id, blend: i.g_cf70, flags: MOT, end: 0.0 });
            o.step += 1;
            o.push(Eff::Call(0x00B3_0B70));
        }
        1 => {}
        _ => return o,
    }
    if i.a8e520 {
        o.push(Eff::AddF(0x54, i.f910 * i.g_d194));
    }
    if !i.a94ce0 {
        o.push(Eff::Update);
        return o;
    }
    o.push(i.set_1088());
    if !i.b3b110 {
        if i.w4e4 == 0 {
            o.push(Eff::Call(0x00B3_B400));
        } else {
            o.step += 1;
        }
    }
    o
}

/// Shared body of `0x00B3ECC0` / `0x00B3ED70`: play `id`, update, and on motion end
/// (unless `0x00B3B110` holds) step on when `+0x4E4` is set, else `0x00B3B440`.
fn rise(i: &ReactIn, id: i32) -> Out {
    let mut o = Out::new(i.w187);
    o.push(OR_DB4);
    match o.step {
        0 => {
            o.push(i.play(id, i.g_cf70, MOT));
            o.step += 1;
        }
        1 => {}
        2 => {
            o.push(Eff::Update);
            return o;
        }
        _ => return o,
    }
    o.push(Eff::Update);
    if i.a94ce0 && !i.b3b110 {
        if i.w4e4 == 0 {
            o.push(Eff::Call(0x00B3_B440));
        } else {
            o.step += 1;
        }
    }
    o
}

/// Original: 0x00B3ECC0. Get-up motion 0x191, then step 2 (plain update) or `0x00B3B440`.
pub fn rise_b3ecc0(i: &ReactIn) -> Out {
    rise(i, 0x191)
}

/// Original: 0x00B3ED70. Same as `0x00B3ECC0` with motion 0x192.
pub fn rise_b3ed70(i: &ReactIn) -> Out {
    rise(i, 0x192)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc20_variant_and_hold() {
        let i = ReactIn { w12c: 0x20170, a94ce0: true, w4e4: 1, ..Default::default() };
        let o = react_b3dc20(&i);
        assert!(matches!(o.effs[1], Eff::Play { id: 0x54E, flags: MOT, .. }));
        assert_eq!(o.step, 3);
        assert_eq!(*o.effs.last().unwrap(), Eff::Update);
        let o = react_b3dc20(&ReactIn { w187: 5, ..Default::default() });
        assert_eq!(o.effs, vec![OR_DB4]);
    }

    #[test]
    fn dc20_recovery_time() {
        let i = ReactIn { w187: 1, a94ce0: true, f18e4: 2.0, g_b958: 3.0, b4a8: 0x40, g_cb98: 1.0, ..Default::default() };
        let o = react_b3dc20(&i);
        assert_eq!(o.effs[1], Eff::SetF(0x1088, 7.0));
        assert_eq!(o.effs[2], Eff::Call(0x00B3_B400));
    }

    #[test]
    fn e070_resets_scale() {
        let o = react_b3e070(&ReactIn { w764: 1, ..Default::default() });
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&Eff::Call(0x008E_6D00)));
        assert_eq!(o.effs.iter().filter(|e| matches!(e, Eff::ObjSetF { .. })).count(), 3);
    }

    #[test]
    fn stun_timer_remaps_reaction() {
        let i = ReactIn { w187: 3, f920: 0.5, f910: 1.0, w15cc: 200, ..Default::default() };
        let o = stun_b3e180(&i);
        assert_eq!(o.step, 4);
        assert!(o.effs.contains(&Eff::Set(0x15CC, 0xCA)));
        assert!(o.effs.contains(&Eff::VtII(0x358, 0xCA, 0)));
    }

    #[test]
    fn stun_step2_falls_into_timer() {
        let i = ReactIn { w187: 2, g_c7b0: 2.0, f910: 0.5, ..Default::default() };
        let o = stun_b3e180(&i);
        assert_eq!(o.step, 3);
        assert!(o.effs.contains(&Eff::SetF(0x920, 1.5)));
    }

    #[test]
    fn getup_requests() {
        let i = ReactIn {
            w187: 1, a94ce0: true, w13dc: 1, wa84: 1, c15850: true, fa8c: 0.0, g_d190: 1.0,
            faa0: 5.0, g_dac8: 1.0, g_dac4: 2.0, ..Default::default()
        };
        let o = getup_b3e5b0(&i);
        assert!(o.effs.contains(&Eff::EndState));
        assert!(o.effs.contains(&Eff::Request(0x10001)));
        assert!(o.effs.contains(&Eff::Request(0x10005)));
        let o = getup_b3e5b0(&ReactIn { w186: 0xA0010, ..Default::default() });
        assert!(matches!(o.effs[1], Eff::Play { id: 0x1AB, .. }));
    }

    #[test]
    fn grab_paths() {
        let o = grab_b3e740(&ReactIn { w187: 1, a94ce0: true, vt324: true, ..Default::default() });
        assert_eq!(o.step, 4);
        let o = grab_b3e740(&ReactIn { w186: 0xA0013, w187: 2, w4e4: 1, ..Default::default() });
        assert_eq!(o.step, 4);
        assert_eq!(*o.effs.last().unwrap(), Eff::VtII(0x358, 0x3D, 0));
    }

    #[test]
    fn hold_and_rise() {
        let i = ReactIn { w12c: 0x20170, g_b728: 7, ..Default::default() };
        let o = hold_b3eac0(&i);
        assert_eq!(o.step, 1);
        assert!(o.effs.iter().any(|e| matches!(e, Eff::Play { id: 0x555, .. })));
        assert!(o.effs.contains(&Eff::Set(0x894, 7)));
        let i = ReactIn { w187: 1, a94ce0: true, a8e520: true, f910: 2.0, g_d194: 0.5, ..Default::default() };
        let o = hold_b3eac0(&i);
        assert!(o.effs.contains(&Eff::AddF(0x54, 1.0)));
        assert!(o.effs.contains(&Eff::Call(0x00B3_B400)));
        let i = ReactIn { w187: 1, a94ce0: true, w4e4: 1, ..Default::default() };
        assert_eq!(rise_b3ed70(&i).step, 2);
        let o = rise_b3ecc0(&ReactIn::default());
        assert!(o.effs.iter().any(|e| matches!(e, Eff::Play { id: 0x191, .. })));
        assert_eq!(rise_b3ecc0(&ReactIn { w187: 3, ..Default::default() }).effs, vec![OR_DB4]);
    }
}
