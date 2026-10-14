//! Em0010 group message, gun motion, dissolve and hold steps
//! (`0x00B34E20`, `0x00B34FD0`, `0x00B36B60`, `0x00B37B20`).
//! Engine calls come back as values; field names are object offsets.

use super::b34_request::is_class_20170;
use super::b38_steps::Play;

const B_1_6: f32 = 0.16666667;

/// Area block of `0x00B34E20`: `this+0x330`, or `obj+0x330` when the vt+4 cast
/// to `0x01BE9C78` succeeds and handle `+0xA4C` resolves (`0x00A81330` then
/// `0x00A7C8A0`) to `obj`.
pub fn area_b34e20(this: u32, cast_ok: bool, a4c_obj: Option<u32>) -> u32 {
    match (cast_ok, a4c_obj) {
        (true, Some(obj)) => obj + 0x330,
        _ => this + 0x330,
    }
}

/// `0x0093C1F0` group message; the result goes to `+0x1B48`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupMsg {
    pub corps: i32,
    /// `+0x4F0`
    pub w4f0: u32,
    /// always 2
    pub mode: i32,
    /// `[2,3][0x00DDE2D0(0,1)]`
    pub kind: i32,
    /// both vector arguments are zero vectors
    pub a: f32,
    pub b: f32,
    pub c: f32,
}

/// Original: 0x00B34E20 (Em0010 armour off: group message)
///
/// `a10040` is `0x00A10040(area, 0x3C)` on the area from [`area_b34e20`];
/// `rand01` is the `0x00DDE2D0(0,1)` draw, made only past the gate.
pub fn group_msg_b34e20(
    a10040: i32,
    wbab: i8,
    w4a8: u32,
    w4f0: u32,
    rand01: impl FnOnce() -> i16,
) -> Option<GroupMsg> {
    if a10040 == 2 {
        return None;
    }
    let mut corps = wbab as i32;
    if w4a8 & 0x100 != 0 {
        corps = 0;
    }
    if w4a8 & 0x200 != 0 {
        corps = 6;
    }
    let kind = if rand01() != 0 { 3 } else { 2 };
    Some(GroupMsg { corps, w4f0, mode: 2, kind, a: 10.0, b: 0.5, c: -1.0 })
}

/// Gun motion of `0x00B34FD0`: `gun.0x00A9E290(data,0,0.0,1.0,0x8000000,0.0,1.0)`,
/// then `gun+0x618 = 0`, `gun+0x8C0 = arg`, `gun+0x8C4 = 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunPlay {
    pub data: u32,
    pub flags: u32,
    pub w8c0: i32,
}

/// Original: 0x00B34FD0 (Em0010 gun motion for class 0x20170)
///
/// `gun_ok`: handle `+0x10B0` resolves and the object casts to `0x01BE9D28`.
pub fn gun_b34fd0(w4b0: u32, gun_ok: bool, data: u32, arg: i32) -> Option<GunPlay> {
    if !is_class_20170(w4b0) || !gun_ok {
        return None;
    }
    Some(GunPlay { data, flags: 0x0800_0000, w8c0: arg })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DissolveIn {
    pub w61c: i32,
    pub w910: f32,
    pub w920: f32,
    pub w924: f32,
    pub w940: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DissolveOut {
    pub w61c: i32,
    pub w920: f32,
    pub w924: f32,
    pub w940: i32,
    /// `0x00DDE2D0` draws (lo,hi) in order; results are unused
    pub draws: Vec<(i16, i16)>,
    /// step 0: `0x00B30B70()`, `0x00A17A40()`, `(this+0x1170).0x00EAA6E0(9.0,0.0)`
    pub start: bool,
    /// `0x004066F0` / `0x00406760` dissolve effect on a stack temp
    pub dissolve_fx: bool,
    /// step 2: `0x00C4D1A0(+0x4F0,0)` on `0x01BEB908`,
    /// `(this+0x10C0).0x00EAA6E0(10.0,0.0)`, `+0x6BC = 1`, `vt+0x20()`
    pub vanish: bool,
    /// step 3: `0x009FDDE0()` once `+0x920` runs out
    pub end: bool,
    /// `0x00AC80A0(1,1)` calls
    pub updates: u32,
}

/// Original: 0x00B36B60 (Em0010 death dissolve step machine)
///
/// `rand(lo,hi)` is `0x00DDE2D0`; step 0 only draws, the values are dropped.
pub fn dissolve_b36b60(i: &DissolveIn, mut rand: impl FnMut(i16, i16) -> i16) -> DissolveOut {
    let mut o = DissolveOut {
        w61c: i.w61c,
        w920: i.w920,
        w924: i.w924,
        w940: i.w940,
        ..Default::default()
    };
    let mut s = i.w61c;
    if !(0..=3).contains(&s) {
        return o;
    }
    if s == 0 {
        let mut draw = |lo, hi, o: &mut DissolveOut| {
            o.draws.push((lo, hi));
            rand(lo, hi)
        };
        draw(0, 2, &mut o);
        if draw(0, 1, &mut o) != 0 {
            draw(0, 1, &mut o);
        }
        draw(0, 1, &mut o);
        s = 1;
        o.start = true;
        o.w920 = 2.0;
        o.w940 = 0;
        o.updates += 1;
        o.w924 = 180.0;
    }
    if s == 1 {
        if o.w940 == 0 {
            o.w920 -= 1.0;
            if o.w920 < 0.0 {
                o.dissolve_fx = true;
                o.w940 = 1;
            }
        }
        o.updates += 1;
        o.w924 -= i.w910;
        if o.w924 < 0.0 {
            s += 1;
        }
        o.w61c = s;
        return o;
    }
    if s == 2 {
        s = 3;
        o.vanish = true;
        o.w924 = 120.0;
    }
    o.w920 -= i.w910;
    if o.w920 < 0.0 {
        o.end = true;
    }
    o.updates += 1;
    o.w61c = s;
    o
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldIn {
    pub w61c: i32,
    pub w13dc: i32,
    pub wddc: u32,
    pub wf8c: i32,
    pub w4b0: u32,
    pub w1744: i32,
    pub w1748: u8,
    pub wdc8: i32,
    pub w910: f32,
    pub w920: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoldOut {
    pub w61c: i32,
    pub w920: f32,
    pub play: Option<Play>,
    /// `0x00B34FD0(0x0163B604, 1)` data address
    pub start_data: Option<u32>,
    pub update: bool,
}

/// Motion and flags picked at step 0 of `0x00B37B20`.
pub fn hold_motion_b37b20(i: &HoldIn) -> (i32, u32) {
    let mut flags = 0;
    let mut id = 0x508;
    if i.w13dc == 2 {
        id = 0x509;
    }
    if i.w13dc == 3 {
        id = 0x50A;
    }
    if i.w13dc == 6 {
        id = 0x27D;
    }
    if i.wddc & 0x8000 != 0 && i.wf8c != 0 {
        id = 0x465;
    }
    if is_class_20170(i.w4b0) {
        id = 0x535;
    }
    if i.w1744 == 2 {
        id = if is_class_20170(i.w4b0) { 0x576 } else { 0x37B };
        if i.w1748 & 2 != 0 {
            flags = 0x40;
        }
    }
    if i.w1744 == 1 {
        id = 0x366;
        if i.wdc8 == 8 {
            flags = 0x40;
            id = 0x490;
        } else if i.wdc8 == 9 {
            id = 0x490;
        }
    }
    (id, flags)
}

/// Original: 0x00B37B20 (Em0010 hold step machine)
///
/// `rand12` is `0x00DDE300(1.0, 2.0)`, drawn at step 0 only.
pub fn hold_b37b20(i: &HoldIn, rand12: impl FnOnce() -> f32) -> HoldOut {
    let mut o = HoldOut { w61c: i.w61c, w920: i.w920, ..Default::default() };
    if i.w61c == 0 {
        let (id, flags) = hold_motion_b37b20(i);
        o.play = Some(Play { id, blend: B_1_6, flags });
        o.start_data = Some(0x0163_B604);
        o.w61c = 1;
        o.w920 = (rand12() + 1.0) * 60.0;
    } else if i.w61c != 1 {
        return o;
    }
    o.update = true;
    o.w920 -= i.w910;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_msg_corps() {
        assert_eq!(group_msg_b34e20(2, 4, 0, 0, || 0), None);
        let m = group_msg_b34e20(0, 4, 0x300, 7, || 1).unwrap();
        assert_eq!((m.corps, m.kind, m.w4f0), (6, 3, 7));
        assert_eq!(group_msg_b34e20(0, -1, 0x100, 0, || 0).unwrap().corps, 0);
        assert_eq!(area_b34e20(0x1000, true, Some(0x2000)), 0x2330);
        assert_eq!(area_b34e20(0x1000, false, Some(0x2000)), 0x1330);
    }

    #[test]
    fn dissolve_steps() {
        let i = DissolveIn { w910: 1.0, ..Default::default() };
        let o = dissolve_b36b60(&i, |_, _| 1);
        assert_eq!(o.draws, vec![(0, 2), (0, 1), (0, 1), (0, 1)]);
        assert_eq!((o.w61c, o.w920, o.w924, o.updates), (1, 1.0, 179.0, 2));
        let i = DissolveIn { w61c: 2, w910: 1.0, w920: 0.5, ..Default::default() };
        let o = dissolve_b36b60(&i, |_, _| 0);
        assert_eq!((o.w61c, o.vanish, o.end, o.w924), (3, true, true, 120.0));
    }

    #[test]
    fn hold_motion() {
        let mut i = HoldIn { w13dc: 3, ..Default::default() };
        assert_eq!(hold_motion_b37b20(&i), (0x50A, 0));
        i.w1744 = 1;
        i.wdc8 = 8;
        assert_eq!(hold_motion_b37b20(&i), (0x490, 0x40));
        let o = hold_b37b20(&HoldIn { w910: 1.0, ..Default::default() }, || 1.5);
        assert_eq!((o.w61c, o.w920, o.play.unwrap().id), (1, 149.0, 0x508));
    }
}
