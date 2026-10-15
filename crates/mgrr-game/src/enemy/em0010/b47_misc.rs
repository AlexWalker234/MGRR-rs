//! Em0010 small state steps in `0x00B47500..0x00B47C80`.

use super::eff::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct B47500In {
    pub step: i32,
    /// `0x00A94CE0(0) != 0`
    pub finished: bool,
    /// `0x00A8C760(0x30) != 0`
    pub a8c760: bool,
    /// `+0x19CC`
    pub w19cc: i32,
}

/// Original: 0x00B47500 (motion 0x15, then leaves to the stored state or 0x30000)
pub fn step_b47500(i: &B47500In) -> Out {
    let mut o = Out::new(i.step);
    o.push(Eff::Set(0x168C, 1));
    o.push(Eff::Or(0xDD4, 0x0100_0000));
    if i.step == 0 {
        o.push(Eff::Play { func: PLAY, id: 0x15, blend: B_2_15, flags: MOT, end: -1.0 });
        o.step = 1;
        o.push(Eff::Set(0x1590, 0));
        o.push(Eff::Set(0xFC0, 0));
        o.push(Eff::CallF(0x00EA_A6E0, 10.0));
        o.push(Eff::Call(0x00B3_A3A0));
        o.push(Eff::Set(0xF78, 0));
        o.push(Eff::CallI(0x00B3_A5D0, 0));
    } else if i.step != 1 {
        return o;
    }
    o.push(Eff::Update);
    if i.a8c760 {
        o.push(Eff::Call(0x00B3_A290));
    }
    if i.finished {
        if i.w19cc != -1 {
            o.push(Eff::Request(i.w19cc as u32));
        } else {
            o.push(Eff::Request(0x30000));
        }
    }
    o
}

/// Original: 0x00B47C80 (`group_flag`: the group cast resolved and its vtable
/// test passed; `wddb_bit0`: `+0xDDB & 1`)
pub fn step_b47c80(step: i32, group_flag: bool, wddb_bit0: bool, a8cab0: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if step == 0 {
        return v;
    }
    if !group_flag && !wddb_bit0 {
        v.push(Eff::EndState);
        v.push(Eff::Call(0x00B2_B450));
        return v;
    }
    if step != 5 && a8cab0 != 0x10B {
        v.push(Eff::EndState);
        v.push(Eff::Call(0x00B2_B450));
        v.push(Eff::Request(0xA0001));
    }
    v
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B48F90In {
    pub dd4: u32,
    pub dd8: u32,
    pub ddc: u32,
    pub d44: u32,
    pub w618: i32,
    /// `+0x1744`
    pub w1744: i32,
    /// `+0xFA4`
    pub wfa4: i32,
    /// vt+0x274 result
    pub vt274: i32,
    /// `0x00A85630()`
    pub a85630: i32,
    /// `0x00A8CAB0()`
    pub a8cab0: i32,
    /// `DAT_01D64270 != 0`
    pub g70: bool,
}

/// Original: 0x00B48F90 (Em0010 alert-state entry: flag cleanup, then the
/// state request for the current situation, the hint flag and the voice line)
pub fn b48f90(i: &B48F90In) -> Vec<Eff> {
    let mut v = vec![Eff::And(0xDD4, 0xFFFF_FFDF), Eff::Or(0xDD4, 0x40), Eff::And(0xDD8, 0x7FFE_FFFF)];
    let dd4 = (i.dd4 & !0x20) | 0x40;
    let dd8 = i.dd8 & 0x7FFE_FFFF;
    if i.ddc & 0x3000 != 0 || dd4 & 0x10 != 0 {
        return v;
    }
    if i.vt274 != 0 || i.w1744 == 1 || i.a85630 == 5 {
        return v;
    }
    let hi_a0000 = (i.w618 as u32) & 0xFFFF_0000 == 0xA_0000;
    if !hi_a0000 {
        if i.a8cab0 == 8 {
            v.push(Eff::Request(9));
            return v;
        }
        if dd8 & 0x2000_0000 != 0 {
            v.push(Eff::Request(0xD_0001));
            return v;
        }
        if i.wfa4 == 0 {
            v.push(Eff::EndState);
        } else {
            v.push(Eff::Request(0x1F));
        }
    }
    if dd8 & 0x8_0000 != 0 {
        if i.g70 {
            v.push(Eff::Or(0xDD8, 0x10_0000));
        }
        v.push(Eff::CallI(0x00AC_4710, 10));
        v.push(Eff::CallAt(0x00A8_D710, 0x40));
    }
    if i.d44 & 0x80_0000 != 0 && !hi_a0000 {
        v.push(Eff::CallStr(0x00E5_E0C0, "em0010_vo_line_found_1st"));
    }
    v
}

/// Original: 0x00B388B0 and 0x00B388C0 are two exe thunks (identical code
/// bodies) of 0x00B32100, ported as `b30_helpers::b32100`.
pub const B388B0_ALIASES_B32100: [u32; 2] = [0x00B3_88B0, 0x00B3_88C0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b47500_leaves() {
        let o = step_b47500(&B47500In { w19cc: -1, finished: true, step: 1, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::Request(0x30000)));
        let o = step_b47500(&B47500In::default());
        assert_eq!(o.step, 1);
        assert_eq!(step_b47500(&B47500In { step: 3, ..Default::default() }).effs.len(), 2);
    }

    #[test]
    fn b47c80_paths() {
        assert!(step_b47c80(0, true, true, 0).is_empty());
        assert_eq!(step_b47c80(1, false, false, 0).len(), 2);
        assert_eq!(step_b47c80(1, true, false, 5).len(), 3);
        assert!(step_b47c80(5, true, false, 5).is_empty());
    }

    #[test]
    fn b48f90_paths() {
        let base = B48F90In { w618: 0x10001, wfa4: 0, ..Default::default() };
        let v = b48f90(&B48F90In { a8cab0: 8, ..base });
        assert_eq!(v.last(), Some(&Eff::Request(9)));
        let v = b48f90(&B48F90In { dd8: 0x2000_0000, ..base });
        assert_eq!(v.last(), Some(&Eff::Request(0xD_0001)));
        assert!(b48f90(&B48F90In { vt274: 1, ..base }).len() == 3);
        let v = b48f90(&B48F90In { wfa4: 1, dd8: 0x8_0000, g70: true, d44: 0x80_0000, ..base });
        assert_eq!(v.len(), 8);
        assert_eq!(v[3], Eff::Request(0x1F));
    }
}
