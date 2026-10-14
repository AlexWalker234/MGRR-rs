//! Em0010 weapon attach/detach, teardown and gate helpers of the block
//! `0x00B34D50..0x00B3DAC0`. Engine calls come back as `Eff` values in call order.
//!
//! `w4f0` is the `+0x4F0` handle of the held weapon object; `None` when the lookup chain
//! (`0x00A81330`, `0x00A7C8A0`, class check `0x00DD6D80`) does not yield one.

use super::b34_request::{CLASS_20150, CLASS_20152, CLASS_20170};
use super::eff::*;

const A9E290: u32 = 0x00A9_E290;
const AC8B80: u32 = 0x00AC_8B80;
const AC8AD0: u32 = 0x00AC_8AD0;
const AC8BE0: u32 = 0x00AC_8BE0;
const AC94E0: u32 = 0x00AC_94E0;
const AC9420: u32 = 0x00AC_9420;
const ONE: i32 = 0x3F80_0000;
const FLAG_8000000: i32 = 0x0800_0000;

/// `0x00A9E290(motion, 0, 0, 1.0, 0x8000000, 0, 1.0)` on the weapon, then the two weapon stores.
fn weapon_motion(v: &mut Vec<Eff>, motion: i32) {
    v.push(Eff::CallN(A9E290, vec![motion, 0, 0, ONE, FLAG_8000000, 0, ONE]));
    v.push(Eff::PSet(0x618, 0));
    v.push(Eff::PSet(0x8C4, 1));
}

fn attach(v: &mut Vec<Eff>, slot: i32, self4f0: i32, w4f0: i32, id: i32, tag: i32) {
    v.push(Eff::CallN(AC8B80, vec![w4f0]));
    v.push(Eff::CallN(AC8AD0, vec![slot, self4f0, w4f0, id, -1, tag]));
}

/// Original: 0x00B34DA0 (Em0010 gate: weapon exists and its byte at +0x4C0 has bit 0)
pub fn weapon_flag_gate_b34da0(has_a81330: bool, weapon_class_ok: bool, flag_4c0: u8) -> bool {
    has_a81330 && weapon_class_ok && flag_4c0 & 1 != 0
}

/// Original: 0x00B35500 (Em0010 gate: held object has class 0x310A1; `taken` is the answer of
/// `0x00A7C9B0(this+0xF44)`). Returns the gate result and the effects.
pub fn take_gate_b35500(has_a81330: bool, held_class: Option<u32>, taken: bool) -> (bool, Vec<Eff>) {
    if has_a81330 && held_class == Some(0x310A1) && taken {
        (true, vec![Eff::CallAt(0x00A7_C960, 0xF44)])
    } else {
        (false, vec![])
    }
}

/// Original: 0x00B355E0 (Em0010 gate: a linked object has class 0x12040)
///
/// `dd8` is the word at +0xDD8, `links` is `None` when +0x764 or its +300 list is null,
/// otherwise the class (`+0x4B0`) of every object the entries resolve to through `0x008F7780`
/// (`None` for entries with no object). The call `0x0112BCF0` has no effect on the result.
pub fn linked_class_gate_b355e0(dd8: u32, links: Option<&[Option<u32>]>) -> bool {
    if dd8 & 0x80000 == 0 {
        return false;
    }
    links.is_some_and(|l| l.iter().any(|c| *c == Some(0x12040)))
}

fn clear_67c(v: &mut Vec<Eff>, p67c: u32, p688: u32) {
    if p67c != 0 {
        v.push(Eff::Set(0x684, 0));
        if p688 != 0 {
            v.push(Eff::CallN(0x00DD_48D0, vec![p67c as i32, 0]));
            v.push(Eff::Set(0x688, 0));
        }
        v.push(Eff::Set(0x67C, 0));
        v.push(Eff::Set(0x680, 0));
    }
}

/// Fields the two teardown functions read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TearIn {
    pub p19bc: u32,
    pub p7b0: u32,
    pub p764: u32,
    pub p67c: u32,
    pub p688: u32,
    pub f4f0: i32,
    pub w4a0: i32,
    pub has_a81330: bool,
}

/// Original: 0x00B36D40 (Em0010 teardown)
pub fn teardown_b36d40(i: &TearIn) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x0098_3FD0), Eff::Call(0x00C1_CF50), Eff::Call(0x00C1_D1C0)];
    if i.p19bc != 0 {
        v.push(Eff::CallN(0x00D8_A1D0, vec![0x16, i.p19bc as i32]));
    }
    if i.p7b0 != 0 {
        v.push(Eff::ObjVtI { ptr: 0x7B0, vt: 4, arg: 1 });
        v.push(Eff::Set(0x7B0, 0));
    }
    v.push(Eff::Call(0x00A9_2A00));
    v.push(Eff::Call(0x00A9_44D0));
    if i.p764 != 0 {
        v.push(Eff::Call(0x008E_3C10));
        v.push(Eff::Call(0x008E_1C60));
    }
    clear_67c(&mut v, i.p67c, i.p688);
    v.push(Eff::Call(0x00A9_D8A0));
    v.push(Eff::Call(0x00A8_C820));
    v.push(Eff::CallN(0x00C5_7120, vec![i.f4f0]));
    for off in [0x18EC, 0x13D0, 0x191C, 0x1910, 0x1924, 0x1940, 0x1944, 0x1968] {
        v.push(Eff::CallAt(0x0090_5E50, off));
    }
    if i.has_a81330 {
        v.push(Eff::Call(0x00A8_05F0));
    }
    v.push(Eff::ObjVt { ptr: 0x10C0, vt: 4 });
    v.push(Eff::CallN(0x00A9_2A90, vec![0x20010]));
    v.push(Eff::Call(0x00AC_EC90));
    v
}

/// Original: 0x00B39250 (Em0010 teardown, short form)
pub fn teardown_b39250(i: &TearIn) -> Vec<Eff> {
    let mut v = Vec::new();
    clear_67c(&mut v, i.p67c, i.p688);
    v.push(Eff::Call(0x00A9_D8A0));
    v.push(Eff::Call(0x00AA_1C50));
    if i.w4a0 != 100 {
        v.push(Eff::Call(0x00A8_C820));
        v.push(Eff::Call(0x00A9_44D0));
    }
    v
}

fn is_rpg_class(c4b0: u32) -> bool {
    c4b0 == CLASS_20150 || c4b0 == CLASS_20152
}

/// Original: 0x00B3A290 (Em0010 attach the weapon, slot 0, `hand_mac` off / `hand_gun` on)
pub fn attach_b3a290(w4f0: Option<i32>, self4f0: i32, c4b0: u32) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        let id = if is_rpg_class(c4b0) { 0x520 } else { 0xA00 };
        attach(&mut v, 0, self4f0, w, id, 0x32);
        v.push(Eff::CallN(AC8BE0, vec![0, 1]));
        weapon_motion(&mut v, 0x0163_B5F4);
        v.push(Eff::Set(0xF74, 0));
        v.push(Eff::CallStr(AC94E0, "hand_mac"));
        v.push(Eff::CallStr(AC9420, "hand_gun"));
    }
    v
}

/// Original: 0x00B3A3A0 (Em0010 attach the weapon, slot 2, id 9)
pub fn attach_b3a3a0(w4f0: Option<i32>, self4f0: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        attach(&mut v, 2, self4f0, w, 9, 4);
        weapon_motion(&mut v, 0x0163_B604);
        v.push(Eff::CallStr(AC94E0, "hand_mac"));
        v.push(Eff::CallStr(AC9420, "hand_gun"));
        v.push(Eff::Set(0xF84, 1));
    }
    v
}

/// Original: 0x00B3A480 (Em0010 attach the weapon, slot 2, `hand_mac` on)
pub fn attach_b3a480(w4f0: Option<i32>, self4f0: i32, c4b0: u32) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        let id = if c4b0 == CLASS_20170 { 0 } else { 0x520 };
        attach(&mut v, 2, self4f0, w, id, 0x35);
        weapon_motion(&mut v, 0x0163_B5F4);
        if is_rpg_class(c4b0) {
            weapon_motion(&mut v, 0x0164_3658);
        }
        v.push(Eff::CallStr(AC9420, "hand_mac"));
        v.push(Eff::CallStr(AC94E0, "hand_mac2"));
        v.push(Eff::CallStr(AC94E0, "hand_gun"));
        v.push(Eff::Set(0xF84, 0));
    }
    v
}

/// Original: 0x00B3A5D0 (Em0010 weapon motion with state value; `motion` is the first argument)
pub fn weapon_state_b3a5d0(w_ok: bool, motion: i32, state: u32) -> Vec<Eff> {
    if !w_ok {
        return vec![];
    }
    vec![
        Eff::CallN(A9E290, vec![motion, 0, 0, ONE, FLAG_8000000, 0, ONE]),
        Eff::PSet(0x618, 0),
        Eff::PSet(0x8C0, state),
        Eff::PSet(0x8C4, 1),
    ]
}

/// Original: 0x00B3A840 (Em0010 attach slot 3, id 0xD)
pub fn attach_b3a840(w4f0: Option<i32>, self4f0: i32) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        attach(&mut v, 3, self4f0, w, 0xD, 7);
        v.push(Eff::Call(0x00B2_DE70));
        v.push(Eff::Set(0xF8C, 1));
    }
    v
}

/// Original: 0x00B3A8D0 (Em0010 detach, clears +0xF8C)
pub fn detach_b3a8d0(w4f0: Option<i32>) -> Vec<Eff> {
    match w4f0 {
        Some(w) => vec![Eff::CallN(AC8B80, vec![w]), Eff::Call(0x00B2_DED0), Eff::Set(0xF8C, 0)],
        None => vec![],
    }
}

/// Original: 0x00B3AA30 (Em0010 weapon on, `alt` picks slot 4/id 0xD or slot 0/id 9)
pub fn weapon_on_b3aa30(w4f0: Option<i32>, self4f0: i32, alt: bool) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        let (slot, id, tag) = if alt { (4, 0xD, 7) } else { (0, 9, 4) };
        attach(&mut v, slot, self4f0, w, id, tag);
        v.push(Eff::CallN(AC8BE0, vec![slot, 0]));
        weapon_motion(&mut v, 0x0163_B604);
        v.push(Eff::Set(0xFA0, 1));
        v.push(Eff::CallStr(AC94E0, "hand_gun"));
        if alt {
            v.push(Eff::CallStr(AC9420, "hand_mac2"));
        } else {
            v.push(Eff::CallStr(0x00AC_9210, "RM_hand_mac"));
        }
        v.push(Eff::Set(0xFA4, 0));
    }
    v
}

/// Original: 0x00B3ABA0 (Em0010 weapon off, `alt` picks slot 4/id 0xA01 or slot 0/id 0xA00)
pub fn weapon_off_b3aba0(w4f0: Option<i32>, self4f0: i32, alt: bool) -> Vec<Eff> {
    let mut v = Vec::new();
    if let Some(w) = w4f0 {
        let (slot, id, tag) = if alt { (4, 0xA01, 0x33) } else { (0, 0xA00, 0x32) };
        attach(&mut v, slot, self4f0, w, id, tag);
        v.push(Eff::CallN(AC8BE0, vec![slot, 1]));
        weapon_motion(&mut v, 0x0163_B5F4);
        v.push(Eff::Set(0xFA0, 0));
        v.push(Eff::CallStr(AC9420, "hand_gun"));
        v.push(Eff::CallStr(AC94E0, if alt { "hand_mac2" } else { "hand_mac" }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gates() {
        assert!(weapon_flag_gate_b34da0(true, true, 3));
        assert!(!weapon_flag_gate_b34da0(true, true, 2));
        assert!(!weapon_flag_gate_b34da0(false, true, 1));
        assert!(take_gate_b35500(true, Some(0x310A1), true).0);
        assert!(take_gate_b35500(true, Some(0x310A2), true).1.is_empty());
        assert!(!linked_class_gate_b355e0(0, Some(&[Some(0x12040)])));
        assert!(linked_class_gate_b355e0(0x80000, Some(&[None, Some(0x12040)])));
        assert!(!linked_class_gate_b355e0(0x80000, None));
    }

    #[test]
    fn teardown() {
        let v = teardown_b36d40(&TearIn { p67c: 5, p688: 1, has_a81330: true, ..Default::default() });
        assert!(v.contains(&Eff::CallN(0x00DD_48D0, vec![5, 0])));
        assert!(v.contains(&Eff::Call(0x00A8_05F0)));
        assert_eq!(v.last(), Some(&Eff::Call(0x00AC_EC90)));
        assert_eq!(v.iter().filter(|e| matches!(e, Eff::CallAt(0x0090_5E50, _))).count(), 8);
        assert_eq!(teardown_b39250(&TearIn { w4a0: 100, ..Default::default() }).len(), 2);
        assert_eq!(teardown_b39250(&TearIn::default()).len(), 4);
    }

    #[test]
    fn attach_variants() {
        let v = attach_b3a290(Some(7), 9, CLASS_20152);
        assert_eq!(v[1], Eff::CallN(AC8AD0, vec![0, 9, 7, 0x520, -1, 0x32]));
        assert!(attach_b3a290(None, 9, 0).is_empty());
        let v = attach_b3a480(Some(7), 9, CLASS_20150);
        assert_eq!(v.iter().filter(|e| matches!(e, Eff::PSet(0x8C4, 1))).count(), 2);
        assert_eq!(attach_b3a480(Some(1), 2, CLASS_20170)[1], Eff::CallN(AC8AD0, vec![2, 2, 1, 0, -1, 0x35]));
        assert_eq!(weapon_off_b3aba0(Some(1), 2, true).last(), Some(&Eff::CallStr(AC94E0, "hand_mac2")));
        assert_eq!(weapon_on_b3aa30(Some(1), 2, false)[1], Eff::CallN(AC8AD0, vec![0, 2, 1, 9, -1, 4]));
        assert_eq!(detach_b3a8d0(Some(3)).len(), 3);
        assert_eq!(weapon_state_b3a5d0(true, 1, 2)[2], Eff::PSet(0x8C0, 2));
        assert_eq!(attach_b3a840(Some(1), 2).len(), 4);
        assert_eq!(attach_b3a3a0(Some(1), 2).last(), Some(&Eff::Set(0xF84, 1)));
    }
}
