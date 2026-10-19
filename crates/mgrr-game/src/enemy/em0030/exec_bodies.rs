//! The Gekko's state bodies around deaths, grabs, startup and thinks
//! (`0x00B6D2B0..0x00B741F0`), as pure step machines. Each body reads an
//! [`ExecIn`] snapshot and returns the step it leaves plus the engine calls
//! (`Eff`) in order, the same shape as the soldier bodies in `em0010`.
//! Helpers that touch the collision / bone world return their decisions and
//! leave the math to the caller.

use crate::enemy::em0010::eff::*;

/// Offset-named snapshot of the Gekko fields the bodies read.
#[derive(Default, Clone, Debug)]
pub struct ExecIn {
    /// `+0x61C` step.
    pub step: i32,
    /// `0x00A94CE0(0) != 0`: the motion finished.
    pub done: bool,
    /// Bit `n` set ⇔ `0x00A8C760(n) != 0` (motion event `n`).
    pub events: u64,
    /// `+0xE68` / `+0xE6C` flag words.
    pub e68: u32,
    pub e6c: u32,
    /// Byte `+0xE6A` (bit 0 picks the second death motions).
    pub e6a: u8,
    /// `+0xDC0` death kind.
    pub dc0: i32,
    /// `+0xA50`.
    pub a50: i32,
    /// `+0x910` frame delta.
    pub f910: f32,
    /// `+0x920` timer.
    pub f920: f32,
    /// `+0x924` curve time.
    pub t_924: f32,
    /// `+0x93C` counter (float).
    pub f93c: f32,
    /// `+0x940` loop count.
    pub f940: i32,
    /// `+0xAA0` angle to the target.
    pub aa0: f32,
    /// `+0xDF8` / `+0xDFC` / `+0xE00`: the request the jump ends with.
    pub df8: i32,
    pub dfc: i32,
    pub e00: i32,
    /// `+0xE50` extra motion flags.
    pub e50: u32,
    /// `+0x19EC` variant (2 picks the second jump set).
    pub e19ec: i32,
    /// `+0x19FC` (float).
    pub f19fc: f32,
    /// `+0x764`.
    pub e764: i32,
    /// `+0x1308`.
    pub f1308: i32,
    /// `+0x1810`.
    pub f1810: i32,
    /// `+0x4E4`.
    pub f4e4: i32,
    /// `+0xA84` link is set.
    pub link_a84: bool,
    /// The link resolves to the holder class (`0x00A81330` cast).
    pub link_is_holder: bool,
    /// `0x00A81330` + `0x00A7C8A0` + class cast succeeded.
    pub held: bool,
    /// `0x009F8B40()` result.
    pub r9f8b40: i32,
    /// `0x00A8CAC0() != 0 && 0x00A8CAB0() == 0xE3`.
    pub pose_ok: bool,
    /// `0x00E58ED0()` returned non-zero.
    pub e58ed0_ok: bool,
    /// `0x00AC8F80()` result.
    pub ac8f80: f32,
    /// `0x00A581B0` curve sample at the old `+0x924` (x, y, z).
    pub curve_sample: [f32; 3],
    /// `0x00A92F90() != 0 && 0x00E26E90() != 0` (B712A0 prefix).
    pub ctl_ok: bool,
}

impl ExecIn {
    fn ev(&self, n: u32) -> bool {
        self.events >> n & 1 != 0
    }
}

/// `0x00B66B20(a, b, c, 0, 0)`: request an action.
fn req(a: u32, b: u32, c: u32) -> Eff {
    Eff::CallN(0x00B6_6B20, vec![a as i32, b as i32, c as i32, 0, 0])
}

/// The time-group sync shared by the bodies: `0x00A92F90(0)`, `0x00407B40`,
/// `0x00A92F90(0)`, then `set_fn` (`0x00407B10`, or `0x004B4C60`).
fn frame_sync(o: &mut Out, set_fn: u32) {
    o.push(Eff::CallI(0x00A9_2F90, 0));
    o.push(Eff::Call(0x0040_7B40));
    o.push(Eff::CallI(0x00A9_2F90, 0));
    o.push(Eff::Call(set_fn));
}

/// Effect `_EFD03` once (`+0xE6C` bit 0x80000).
fn efd03(o: &mut Out, e6c: &mut u32) {
    if *e6c & 0x80000 == 0 {
        o.push(Eff::CallStrI(0x00AC_95A0, "_EFD03", 1));
        *e6c |= 0x80000;
        o.push(Eff::Or(0xE6C, 0x80000));
        o.push(Eff::CallN(0x00AC_8D80, vec![7, 1]));
        o.push(Eff::CallN(0x00AC_8D80, vec![8, 1]));
        if *e6c & 0x300000 == 0 {
            o.push(Eff::VtIAt(0x358, 0x194, 0x1740));
        }
    }
}

/// Effect `_EFD02` once (`+0xE6C` bit 0x100000).
fn efd02(o: &mut Out, e6c: &mut u32) {
    if *e6c & 0x100000 == 0 {
        o.push(Eff::CallStrI(0x00AC_95A0, "_EFD02", 1));
        *e6c |= 0x100000;
        o.push(Eff::Or(0xE6C, 0x100000));
        o.push(Eff::CallN(0x00AC_8D80, vec![2, 1]));
        o.push(Eff::CallN(0x00AC_8D80, vec![3, 1]));
        if *e6c & 0x280000 == 0 {
            o.push(Eff::VtIAt(0x358, 0x195, 0x1740));
        }
    }
}

/// Original: 0x00B6D2B0 (Em0030 death): the death motion by `+0xDC0`, then
/// the `+0x920` wait and the fade (`0x00AC8FD0`).
pub fn death(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    o.push(Eff::Or(0xE68, 0x2000_0000));
    o.push(Eff::Set(0x4E4, 1));
    let mut ph = c.step;
    loop {
        match ph {
            0 => {
                if c.link_a84 && c.link_is_holder {
                    o.push(Eff::ObjVtN { ptr: 0xA84, vt: 0x15C, args: vec![-1, 0] });
                }
                o.push(Eff::VtII(0x15C, -1, 0));
                let alt = c.e6a & 1 != 0;
                let m = match c.dc0 {
                    1 => 0x109,
                    2 => 0x10A,
                    3 => 0xEB,
                    4 => 0xF1,
                    5 => if alt { 0xCA } else { 199 },
                    6 => if alt { 0xCB } else { 200 },
                    _ => 0x108,
                };
                o.push(play(m, B_1_6, MOT));
                o.step = ph + 1;
                o.push(Eff::CallN(0x0043_F5B0, vec![9, 10.0f32.to_bits() as i32]));
                ph = 1;
                continue;
            }
            1 => {
                o.push(Eff::Update);
                if c.done {
                    o.push(Eff::Call(0x00B6_7710));
                    o.step = if c.a50 == 0 { 3 } else { 2 };
                    o.push(Eff::SetF(0x920, 50.0));
                }
            }
            2 => {
                o.push(Eff::SetF(0x920, c.f920 - c.f910));
                if !c.e58ed0_ok {
                    o.push(Eff::Call(0x009F_DDE0));
                }
            }
            3 => {
                let f = c.ac8f80 - 0.011111111;
                if f < 0.0 {
                    o.push(Eff::Call(0x009F_DDE0));
                    o.push(Eff::CallF(0x00AC_8FD0, 0.0));
                } else {
                    o.push(Eff::CallF(0x00AC_8FD0, f));
                }
            }
            _ => {}
        }
        break;
    }
    o
}

/// Original: 0x00B6DFE0 (Em0030 rush-block grab, action `0xA0000`): holds
/// Raiden through `RushBlock` layers, then the release / throw.
pub fn rush_block(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    o.push(Eff::OrB(0xDB4, 2));
    if !c.held {
        o.push(Eff::VtII(0x15C, 0x2D, 0));
        o.push(Eff::Call(0x009F_8B10));
        o.push(Eff::EndState);
        return o;
    }
    o.push(Eff::Or(0xE68, 0x2000_0000));
    o.push(Eff::And(0xE68, 0x7FFF_FFFF));
    o.push(Eff::CallFields(0x00C2_7260, vec![0x19FC]));
    let mut ph = c.step;
    loop {
        match ph {
            0 => {
                o.push(play(0x126, 0.0, MOT));
                o.step = 1;
                o.push(Eff::CallI(0x00AC_8A80, c.r9f8b40));
                ph = 1;
                continue;
            }
            1 => {
                o.push(Eff::Update);
                if c.done {
                    o.step = 2;
                }
            }
            2 => {
                o.push(Eff::CallStr(0x00A9_F4C0, "RushBlock"));
                o.push(Eff::Layer { ch: 0, id: 0x128, blend: 0.0, flags: 0 });
                o.push(Eff::Layer { ch: 1, id: 0x127, blend: 0.0, flags: 0 });
                o.step = 3;
                ph = 3;
                continue;
            }
            3 => {
                frame_sync(&mut o, 0x004B_4C60);
                o.push(Eff::Update);
                // the held object's +0x93C / +0x938 fields are passed through
                o.push(Eff::CallNHeld { func: 0x00A9_47E0, args: vec![0, 0, 0, 0], slot: 2, off: Some(0x93C) });
                o.push(Eff::CallNHeld { func: 0x00A9_6030, args: vec![0, 0], slot: 1, off: Some(0x938) });
            }
            4 => {
                o.push(play(0x129, B_1_12, MOT));
                o.step = 5;
                ph = 5;
                continue;
            }
            5 => {
                o.push(Eff::Or(0xE68, 0x40000));
                o.push(Eff::Update);
                if c.ev(0x19) {
                    o.push(Eff::Call(0x009F_8B10));
                    o.push(Eff::Call(0x00B6_79A0));
                }
                if c.done {
                    o.push(Eff::EndState);
                }
            }
            6 => {
                o.push(play(0x12A, B_1_12, MOT));
                o.step = 7;
                ph = 7;
                continue;
            }
            7 => {
                o.push(Eff::Update);
                if c.done {
                    o.push(Eff::Call(0x009F_8B10));
                    o.push(Eff::EndState);
                }
            }
            _ => {}
        }
        break;
    }
    o
}

/// Result of [`wire_grab`]: the body's calls plus the held object's pose
/// (`+0x94` yaw, `+0x50..0x5C` position) when it is copied this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WireGrabOut {
    pub out: Out,
    pub held_pose: Option<(f32, [f32; 4])>,
}

/// Original: 0x00B6E2F0 (Em0030 wire grab, action `0xA0001`). `pose` is the
/// `0x00A8CE90` vector, the `[1]` of its rotation, the Gekko's yaw `+0x94`
/// and its matrix (`+0x10..+0x4C`); used only while `pose_ok` and step != 0.
pub fn wire_grab(c: &ExecIn, pose: Option<([f32; 4], f32, f32, [[f32; 4]; 4])>) -> WireGrabOut {
    let mut o = Out::new(c.step);
    o.push(Eff::OrB(0xDB4, 2));
    if !c.held {
        o.push(Eff::VtII(0x15C, 0x31, 0));
        o.push(Eff::EndState);
        return WireGrabOut { out: o, held_pose: None };
    }
    let mut held_pose = None;
    if c.pose_ok && c.step != 0 {
        if let Some((v, rot_y, yaw, m)) = pose {
            held_pose = Some(crate::enemy::em0010::b47_armor::held_pose(v, rot_y, yaw, m));
        }
    }
    let mut e6c = c.e6c;
    o.push(Eff::Or(0xE68, 0x2000_0000));
    o.push(Eff::CallFields(0x00C2_7260, vec![0x19FC]));
    let mut f4e4 = c.f4e4;
    let mut ph = c.step;
    loop {
        match ph {
            0 => {
                o.push(play(0x164, B_1_30, MOT));
                o.step = 1;
                frame_sync(&mut o, 0x0040_7B10);
                if e6c & 0x800000 == 0 {
                    o.push(Eff::VtIAt(0x358, 0xFA, 0x1320));
                    e6c |= 0x800000;
                    o.push(Eff::Or(0xE6C, 0x800000));
                }
                ph = 1;
                continue;
            }
            1 => {
                o.push(Eff::Update);
                if c.ev(0x1F) {
                    if e6c & 0x200000 == 0 {
                        o.push(Eff::CallN(0x00B6_7A90, vec![0, 1, 1]));
                    } else {
                        f4e4 = 1;
                        o.push(Eff::Set(0x4E4, 1));
                    }
                }
                if c.done {
                    o.step += 1;
                    if f4e4 != 0 {
                        o.step = 3;
                    }
                }
            }
            2 => {
                o.push(play(0x166, B_1_30, MOT));
                o.step = 4;
                o.push(Eff::Update);
            }
            3 => {
                o.push(play(0x167, B_1_30, MOT));
                o.step = 4;
                ph = 4;
                continue;
            }
            4 => {
                o.push(Eff::Update);
                if c.done {
                    o.push(Eff::EndState);
                    if f4e4 != 0 {
                        o.push(Eff::CallFields(0x00C1_A1C0, vec![0x4F0, 0xB9C]));
                        o.push(req(0x80000, 0, 0));
                    }
                }
            }
            _ => {}
        }
        break;
    }
    WireGrabOut { out: o, held_pose }
}

/// Prefix shared by the three Zandatsu-death bodies (`0x00B6EC10` /
/// `0x00B6EF70` / `0x00B6F2B0` without the `+0x4E4` store for the last).
fn cut_prefix(o: &mut Out, set_4e4: bool) {
    o.push(Eff::Or(0xE68, 0x2000_0200));
    if set_4e4 {
        o.push(Eff::Set(0x4E4, 1));
    }
}

/// Phase 0 of `0x00B6EC10` / `0x00B6EF70`.
fn cut_start(o: &mut Out, c: &ExecIn, motion: i32, blend: f32) {
    o.push(play(motion, blend, MOT));
    o.step = 1;
    o.push(Eff::Set(0xD88, 1));
    if c.held {
        frame_sync(o, 0x0040_7B10);
    }
    o.push(Eff::Set(0xC04, 1));
    o.push(Eff::Or(0xE68, 0x40));
}

/// Original: 0x00B6EC10 (Em0030 cut-down, action `0xA0003`).
pub fn cut_down_a(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    let mut e6c = c.e6c;
    cut_prefix(&mut o, true);
    let mut ph = c.step;
    loop {
        match ph {
            0 => {
                cut_start(&mut o, c, 0x18C, B_1_6);
                ph = 1;
                continue;
            }
            1 => {
                o.push(Eff::Update);
                if c.done {
                    o.step += 1;
                }
            }
            2 => {
                o.push(play(0x18D, B_1_30, MOT));
                o.step = 3;
                ph = 3;
                continue;
            }
            3 => {
                o.push(Eff::Update);
                if c.ev(0x1F) {
                    o.push(Eff::CallN(0x00B6_7A90, vec![0, 1, 0]));
                    efd03(&mut o, &mut e6c);
                    efd02(&mut o, &mut e6c);
                }
                if c.done {
                    o.step += 1;
                }
            }
            4 | 7 => {
                o.push(play(if ph == 4 { 0x18E } else { 399 }, B_1_30, MOT));
                o.step = ph + 1;
                ph += 1;
                continue;
            }
            5 | 8 => {
                o.push(Eff::Update);
                if c.done {
                    o.push(req(0x80002, 0, 0));
                }
            }
            6 | 9 => {
                if c.f1308 == 0 {
                    o.push(Eff::Call(0x009F_DDE0));
                }
            }
            _ => {}
        }
        break;
    }
    o.push(Eff::CallHeld(0x00B6_26B0));
    o
}

/// Original: 0x00B6EF70 (Em0030 cut-down, action `0xA0004`).
pub fn cut_down_b(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    let mut e6c = c.e6c;
    cut_prefix(&mut o, true);
    let tail = |o: &mut Out, e6c: &mut u32| {
        o.push(Eff::Call(0x00A9_2F90));
        o.push(Eff::Call(0x00E2_6E90));
        o.push(Eff::CallI(0x00E2_2F10, 0));
        o.push(Eff::Update);
        if c.ev(0x1F) {
            o.push(Eff::CallN(0x00B6_7A90, vec![0, 1, 0]));
            efd03(o, e6c);
            efd02(o, e6c);
        }
        if c.done {
            o.step += 1;
        }
    };
    let upd_req = |o: &mut Out| {
        o.push(Eff::Update);
        if c.done {
            o.push(req(0x80002, 0, 0));
        }
    };
    match c.step {
        0 => {
            cut_start(&mut o, c, 0x197, 0.0);
            tail(&mut o, &mut e6c);
        }
        1 => tail(&mut o, &mut e6c),
        2 => {
            o.push(play(0x18E, 0.0, MOT));
            o.step = 3;
            upd_req(&mut o);
        }
        3 | 6 => upd_req(&mut o),
        4 | 5 => {
            if c.step == 4 && c.f1308 == 0 {
                o.push(Eff::Call(0x009F_DDE0));
            }
            o.push(play(399, B_1_30, MOT));
            o.step += 1;
            upd_req(&mut o);
        }
        7 => {
            if c.f1308 == 0 {
                o.push(Eff::Call(0x009F_DDE0));
            }
        }
        _ => {}
    }
    o.push(Eff::CallHeld(0x00B6_26B0));
    o
}

/// Original: 0x00B6F2B0 (Em0030 cut-down, action `0xA0005`): the cut events
/// `0x34` / `0x35` / `0x36` each end with `0x00AC4160`.
pub fn cut_down_c(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    let mut e6c = c.e6c;
    cut_prefix(&mut o, false);
    let mut ph = c.step;
    loop {
        match ph {
            0 => {
                o.push(play(0x19D, B_1_30, MOT));
                o.step = 1;
                if c.held {
                    frame_sync(&mut o, 0x0040_7B10);
                }
                o.push(Eff::RetVt { func: 0x00C1_B9A0, vt: 0x64 });
                o.push(Eff::Or(0xE68, 0x20));
                ph = 1;
                continue;
            }
            1 => {
                o.push(Eff::Update);
                if c.ev(0x34) {
                    o.push(Eff::CallN(0x00B6_7A90, vec![0, 1, 0]));
                    o.push(Eff::Call(0x00AC_4160));
                }
                if c.ev(0x35) {
                    efd03(&mut o, &mut e6c);
                    o.push(Eff::Call(0x00AC_4160));
                }
                if c.ev(0x36) {
                    efd02(&mut o, &mut e6c);
                    o.push(Eff::Call(0x00AC_4160));
                }
                if c.done {
                    o.push(Eff::CallI(0x00AC_8D40, 1));
                    o.step += 1;
                }
            }
            2 | 4 => {
                o.push(play(if ph == 2 { 0x19E } else { 0x19F }, B_1_30, MOT));
                o.step = ph + 1;
                ph += 1;
                continue;
            }
            3 => {
                o.push(Eff::Update);
                if c.done {
                    o.step += 1;
                }
            }
            5 => {
                o.push(Eff::Update);
                if c.done {
                    o.push(Eff::Set(0x4E4, 1));
                    o.push(req(0x80003, 0, 0));
                    o.push(Eff::Set(0x1A08, 0));
                }
            }
            _ => {}
        }
        break;
    }
    o.push(Eff::CallHeld(0x00B6_26B0));
    o
}

/// What `0x00B6F5F0` does with a created object (`0x00A82090` result).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnPlan {
    /// `0x00AC8AD0(slot, +0x4F0, obj, p6, p7, p8)` is called (`p6 != 0xFFF`).
    pub attach: bool,
    /// `obj+0x518 = 0x00AC89D0()` and `0x00A7C960(0x00A7C7F0())`.
    pub link: bool,
}

/// Original: 0x00B6F5F0 (Em0030 spawn attached object): after
/// `0x0040B190`, `0x00A82090(p3, p4, &{p5, slot})` creates the object; the
/// caller does the creation and passes whether it succeeded.
pub fn spawn_plan(created: bool, p6: i16) -> Option<SpawnPlan> {
    created.then_some(SpawnPlan { attach: p6 as u16 != 0xFFF, link: true })
}

/// What `0x00B70070` does after `0x00B6F5F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponPlan {
    /// `0x00A7C960(0x00A7C7F0())` after `0x00A7C950` (`+0x4F0 != 0`).
    pub relink: bool,
    /// `obj+0x518 = 0x00AC89D0()` and `0x00B76AB0(param 0x36, param 0x37)`.
    pub setup: bool,
    /// Offset of the slot store (`+0xE54 + slot*4`); the object or 0.
    pub slot_off: u32,
    pub store_obj: bool,
}

/// Original: 0x00B70070 (Em0030 create slot object): `cast_ok` is the
/// `DAT_01BE9D70` cast of `0x00A7C8A0`.
pub fn weapon_plan(created: bool, cast_ok: bool, f4f0: u32, slot: u32) -> Option<WeaponPlan> {
    if !created {
        return None;
    }
    let slot_off = 0xE54 + slot * 4;
    if cast_ok {
        Some(WeaponPlan { relink: f4f0 != 0, setup: true, slot_off, store_obj: true })
    } else {
        Some(WeaponPlan { slot_off, ..Default::default() })
    }
}

/// The wall probe `0x00B6F890` sends (`0x0090FB00`).
#[derive(Clone, Debug, PartialEq)]
pub struct WallProbe {
    pub start: [f32; 4],
    /// `(0, 0, 2)` turned by the Gekko's matrix (`D3DXVec3TransformNormal`).
    pub dir_local: [f32; 3],
    pub kind: u32,
    pub mask: u32,
    pub flags: u32,
    pub radius: f32,
    pub name: &'static str,
    /// The probe buffer at `this+0x1838`.
    pub buf_off: u32,
}

/// Original: 0x00B6F890 (Em0030 wall check): the previous result
/// (`0x00907640(this+0x1838)`, released with `0x0112BCF0`) is returned by the
/// caller; this builds the next probe from the position `+0x50`.
pub fn wall_probe(pos: [f32; 4], r9f8b40: u32) -> WallProbe {
    WallProbe {
        start: [pos[0], pos[1] + 2.0, pos[2], pos[3]],
        dir_local: [0.0, 0.0, 2.0],
        kind: 0x1E,
        mask: 0x3FF_001B,
        flags: r9f8b40 << 16 | 7,
        radius: 0.1,
        name: "Em0030WallCheck",
        buf_off: 0x1838,
    }
}

/// A hit entry seen by `0x00B6FDE0` (one `0x54`-int record at `+0x67C`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitEntry {
    pub kind: i32,
    pub prio: i32,
}

/// Gate inputs of `0x00B6FDE0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HitGate {
    pub a8c240: i32,
    pub f4c0: u32,
    pub a8ef10: i32,
    pub event9: bool,
    pub f18fc: i32,
    pub a8f040: i32,
    /// `dot(0x00A92640(), holder − this)` and `dot(0x00A925A0(), holder − this)`.
    pub dot_fwd: f32,
    pub dot_side: f32,
    pub b6c7b0: i32,
    pub f4e4: i32,
}

/// What `0x00B6FDE0` decides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitPick {
    /// Index of the picked entry.
    pub index: Option<usize>,
    /// New `+0xE68` (the side bits `0x780000` replaced) when written.
    pub e68: Option<u32>,
    /// The body called for the return value: `0x00B64880` (`+0x4E4 != 0`)
    /// or `0x00B6BE30`; `None` returns 0.
    pub call: Option<u32>,
}

/// Original: 0x00B6FDE0 (Em0030 pick incoming hit): `+0x684 = 0` and
/// `0x00AC2080(0/1/2)` refresh the list first (caller).
pub fn pick_hit(entries: &[HitEntry], g: &HitGate, e68: u32) -> HitPick {
    let mut r = HitPick::default();
    if !(g.a8c240 == 0 && g.f4c0 & 1 != 0 && g.a8ef10 == 0 && !g.event9 && g.f18fc != 6) {
        return r;
    }
    let mut best = -1;
    for (i, e) in entries.iter().enumerate() {
        if e.kind == 0x147 {
            continue;
        }
        if e.prio > best {
            best = e.prio;
            r.index = Some(i);
        }
    }
    if r.index.is_none() || g.a8f040 != 0 {
        return r;
    }
    let mut v = e68 & 0xFF87_FFFF;
    if g.dot_fwd > 0.5 {
        v |= 0x100000;
    } else if g.dot_fwd < -0.5 {
        v |= 0x80000;
    } else if g.dot_side <= 0.0 {
        v |= 0x200000;
    } else {
        v |= 0x400000;
    }
    r.e68 = Some(v);
    if g.b6c7b0 == 0 {
        r.call = Some(if g.f4e4 != 0 { 0x00B6_4880 } else { 0x00B6_BE30 });
    }
    r
}

/// Inputs of the foot IK `0x00B70150` (feet already swapped when `+0xDC8 < 0`).
#[derive(Clone, Copy, Debug, Default)]
pub struct FeetIn {
    /// Bytes `+0xE10` / `+0xE11`: the foot is in the air.
    pub e10: u8,
    pub e11: u8,
    /// Foot bone heights (`+0x54` of bones `0xE10` / `0xE11`).
    pub foot_y: [f32; 2],
    pub dc8_neg: bool,
    pub ev11: bool,
    pub ev12: bool,
    pub ev14: bool,
    pub e68: u32,
    /// `DAT_01BEA060`.
    pub global_bea060: u32,
}

/// What `0x00B70150` decides each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeetOut {
    /// The foot holds the body in place (body moved by its delta from the
    /// saved `+0xE20` / `+0xE30`, then `0x0080DBAE`); unlocked feet save
    /// their bone position there.
    pub lock: [bool; 2],
    pub e10: u8,
    pub e11: u8,
    /// Footstep on that foot (bones `0x62` / `0x42`): sound `0x004039A0(0x1F,
    /// ..)`, `0x00E03080(+0x4F0, 0)` and the `em0030_gekko` ground ray.
    pub step: [bool; 2],
}

/// Original: 0x00B70150 (Em0030 foot lock / footsteps).
pub fn feet(f: &FeetIn) -> FeetOut {
    let mut lock = [f.e10 == 0, f.e11 == 0];
    if lock[0] && lock[1] {
        if f.foot_y[1] < f.foot_y[0] {
            lock[0] = false;
        } else {
            lock[1] = false;
        }
    }
    if f.ev11 {
        lock = if f.dc8_neg { [false, true] } else { [true, false] };
    }
    if f.ev12 {
        lock = if f.dc8_neg { [true, false] } else { [false, true] };
    }
    if f.ev14 || f.e68 & 0x8000_0000 != 0 || f.global_bea060 & 0x200_0000 != 0 {
        lock = [false, false];
    }
    let mut o = FeetOut { lock, e10: f.e10, e11: f.e11, step: [false; 2] };
    let contact = |b: &mut u8, y: f32, s: &mut bool| {
        if *b == 0 {
            if y < 0.01 {
                *b = 1;
            }
        } else if *b == 1 && y > 0.089999996 {
            *s = true;
            *b = 0;
        }
    };
    let (mut s0, mut s1) = (false, false);
    contact(&mut o.e10, f.foot_y[0], &mut s0);
    contact(&mut o.e11, f.foot_y[1], &mut s1);
    o.step = [s0, s1];
    o
}

/// Calls of the per-frame tick `0x00B70DD0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TickOut {
    /// `0x008F3CB0(this)` (`+0x18F4 == 0`) or `0x008F5990(this)`, when
    /// `+0x7B0` and its `vt+8()` hold.
    pub nav_call: Option<u32>,
    pub bf4: f32,
    pub bf8: i32,
    /// `0x00C45FD0(+0x4F0, +0xBF4)` runs (with the old `+0xBF4`).
    pub c45fd0: bool,
}

/// Original: 0x00B70DD0 (Em0030 tick): `0x0080DBAE`, `0x00AC4190` and
/// [`feet`] run first (caller).
pub fn tick(nav: bool, f18f4: i32, bf4: f32, bf8: i32) -> TickOut {
    let mut o = TickOut { bf4, bf8, ..Default::default() };
    if nav {
        o.nav_call = Some(if f18f4 == 0 { 0x008F_3CB0 } else { 0x008F_5990 });
    }
    if bf8 == 0 {
        o.bf4 += 1.0;
        if o.bf4 > 3.0 {
            o.bf8 = 1;
            o.bf4 = 0.0;
        }
    } else {
        o.c45fd0 = true;
        o.bf4 += 1.0;
        if o.bf4 > 10000.0 {
            o.bf4 = 0.0;
        }
    }
    o
}

/// Curve position writes `+0x50/+0x54/+0x58` from the sample at the old
/// `+0x924`.
fn curve_pos(o: &mut Out, c: &ExecIn) {
    o.push(Eff::SetF(0x50, c.curve_sample[0]));
    o.push(Eff::SetF(0x54, c.curve_sample[1]));
    o.push(Eff::SetF(0x58, c.curve_sample[2]));
}

const TURN_A: f32 = 0.1;
const TURN_B: f32 = 0.00017453292;

/// The motion ids / flags of one jump body.
struct JumpSet {
    m0: i32,
    b0: f32,
    m3: i32,
    f3: u32,
    m6: i32,
}

/// The shared jump step machine of `0x00B70EA0` / `0x00B712A0`; the end
/// phase (7) is the caller's.
fn jump_body(c: &ExecIn, o: &mut Out, js: &JumpSet) -> bool {
    let t = c.t_924;
    let dt = c.f910 * 0.04;
    match c.step {
        0 => {
            o.push(play(js.m0, js.b0, MOT));
            o.step = 1;
        }
        1 => {
            o.push(Eff::Update);
            if c.ev(10) {
                o.push(Eff::CallN(
                    0x00B7_0880,
                    vec![0x1900, 0x40, 0x1960, 30.0f32.to_bits() as i32, 3.0f32.to_bits() as i32],
                ));
                o.step = 2;
                o.push(Eff::SetF(0x924, 0.0));
            }
            o.push(Eff::CallAt(0x00A8_E880, 0x1960));
            o.push(Eff::Turn { a: TURN_A, b: TURN_B, c: 0.034906585 });
        }
        2 => {
            o.push(Eff::Update);
            o.push(Eff::SetF(0x924, t + dt));
            curve_pos(o, c);
            o.push(Eff::CallAt(0x00A8_E880, 0x1960));
            o.push(Eff::Turn { a: TURN_A, b: TURN_B, c: 0.06981317 });
            if c.done {
                o.step = 3;
            }
        }
        3 => {
            o.push(Eff::VtI(0x1D4, 1));
            o.push(play(js.m3, B_1_12, js.f3));
            o.step = 4;
        }
        4 => {
            o.push(Eff::Update);
            let nt = t + dt;
            o.push(Eff::SetF(0x924, nt));
            if nt >= 1.0 {
                o.step = 5;
            }
            curve_pos(o, c);
            o.push(Eff::CallAt(0x00A8_E880, 0x1960));
            o.push(Eff::Turn { a: TURN_A, b: TURN_B, c: 0.06981317 });
        }
        5 => {
            o.push(Eff::Update);
            let nt = t + dt;
            o.push(Eff::SetF(0x924, nt));
            if nt >= 2.0 {
                o.step = 6;
                o.push(Eff::SetF(0x924, 2.0));
            }
            curve_pos(o, c);
        }
        6 => {
            o.push(Eff::VtI(0x1D4, 0));
            o.push(play(js.m6, B_1_12, MOT));
            o.step = 7;
        }
        7 => {
            o.push(Eff::Update);
            return c.done;
        }
        _ => {}
    }
    false
}

/// Original: 0x00B70EA0 (Em0030 jump along the `+0x1900` curve, then the
/// request in `+0xDF8/+0xE00/+0xDFC`).
pub fn jump(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    o.push(Eff::Or(0xE68, 0x2000_0000));
    let js = JumpSet { m0: 0xE, b0: B_1_12, m3: 0xF, f3: 0, m6: 0x10 };
    if jump_body(c, &mut o, &js) {
        o.push(req(c.df8 as u32, c.e00 as u32, c.dfc as u32));
    }
    o
}

/// Original: 0x00B712A0 (Em0030 jump, the variant that ends free or with
/// `+0xDF8`; `+0x19EC == 2` picks motions `0x8C..0x8E`).
pub fn jump_alt(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    if c.ctl_ok {
        o.push(Eff::RetObjAnd { func: 0x00A9_2F90, off: 0x280, val: 0xFFFF_FFFB });
    }
    o.push(Eff::Or(0xE68, 0x2000_0000));
    let v2 = c.e19ec == 2;
    let js = if v2 {
        JumpSet { m0: 0x8C, b0: 0.0, m3: 0x8D, f3: MOT, m6: 0x8E }
    } else {
        JumpSet { m0: 0xE, b0: 0.0, m3: 0xF, f3: 0, m6: 0x10 }
    };
    if jump_body(c, &mut o, &js) {
        o.push(Eff::And(0xE68, 0xF7FF_FFFF));
        if v2 {
            o.push(Eff::Or(0xE68, 0x0800_0000));
        }
        if c.df8 == -1 {
            o.push(Eff::EndState);
        } else {
            o.push(req(c.df8 as u32, 0, 0));
        }
        if c.e764 != 0 {
            o.push(Eff::CallI(0x008E_5AC0, 2));
        }
    }
    o
}

/// Original: 0x00B71740 (Em0030 search / look around, the `0x86..0x89`
/// motions): phase 3 sweeps the head (`0x00A82870`) while `+0x93C` counts
/// down, and every phase may face a link seen by event 0.
pub fn look_around(c: &ExecIn) -> Out {
    let mut o = Out::new(c.step);
    let mut e68 = c.e68 | 0x2000_0000;
    o.push(Eff::Or(0xE68, 0x2000_0000));
    o.push(Eff::OrB(0xDB4, 2));
    let fl = c.e50 | MOT;
    match c.step {
        0 => {
            o.push(play(0x86, B_1_12, fl));
            o.step = 1;
            o.push(Eff::SetF(0x920, 90.0));
            o.push(Eff::Call(0x00A8_D280));
        }
        1 => {
            o.push(Eff::Update);
            if c.done {
                o.step = 2;
                o.push(Eff::SetF(0x93C, 90.0));
                if c.aa0 > 1.0471976 {
                    o.step = 6;
                }
            }
        }
        2 => {
            o.push(play(0x87, 0.05, c.e50));
            o.push(Eff::Set(0x940, 0));
            o.push(Eff::CallNHeld { func: 0x0040_39A0, args: vec![0xB, 0, 0], slot: 1, off: None });
            o.push(Eff::CallN(0x00E0_0B40, vec![0x20030, 0x87]));
            o.push(Eff::Call(0x00A8_C930));
            o.step = 3;
        }
        3 => {
            o.push(Eff::Update);
            const D: f32 = 0.017453292;
            if c.f93c >= 0.0 {
                let v = c.f93c;
                o.push(Eff::CallN(0x00A8_2870, fbits(&[D * v, -v * D, 0.3, 0.0017453292, 0.17453292])));
                o.push(Eff::SetF(0x93C, v - 20.0));
            } else {
                e68 |= 0x2000_0000;
                o.push(Eff::Or(0xE68, 0x2000_0000));
                o.push(Eff::CallN(0x00A8_2870, fbits(&[1.5707964, -1.5707964, 0.3, 0.0017453292, 0.17453292])));
            }
            if c.done {
                let n = c.f940 + 1;
                o.push(Eff::Set(0x940, n as u32));
                if e68 & 0x4000 == 0 && n > 2 {
                    o.step = 4;
                }
            }
            if c.f1810 == 0 {
                o.step = 4;
            }
        }
        4 => {
            o.push(play(0x88, B_1_12, fl));
            o.step = 5;
        }
        5 => {
            o.push(Eff::Update);
            if c.done {
                o.push(Eff::Set(0x18F0, (c.f19fc * 60.0) as i32 as u32));
                o.push(Eff::EndState);
            }
        }
        6 => {
            o.push(play(0x89, 0.05, fl));
            o.step = 5;
        }
        _ => {}
    }
    if e68 & 0x1000_4000 == 0 && c.link_a84 && c.ev(0) {
        o.push(Eff::CallPtrPlus { func: 0x00A8_E880, ptr: 0xA84, add: 0x40 });
        o.push(Eff::Turn { a: 0.1, b: 0.0017453292, c: 0.08726646 });
        if c.aa0 >= 1.7453293 {
            o.push(Eff::Or(0xE68, 0x1000_0000));
            o.push(Eff::SetF(0x928, 60.0));
        }
    }
    o
}

fn fbits(v: &[f32]) -> Vec<i32> {
    v.iter().map(|f| f.to_bits() as i32).collect()
}

/// Inputs of the post-update `0x00B741F0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PostIn {
    pub e68: u32,
    pub e6c: u32,
    pub link_4e4: Option<i32>,
    /// `0x00AC4770() == 0` (then `0x00B73B40` runs).
    pub ac4770_zero: bool,
    pub ev13: bool,
    /// `0x00AC45B0()` and the held object exist: aim at its `+0x40`.
    pub aim_held: bool,
}

/// What `0x00B741F0` writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostOut {
    pub e68: u32,
    pub e6c: u32,
    pub f18f4: i32,
    pub run_b73b40: bool,
    /// `+0x824 = 3` (short) and `+0x828 = 0x78` (bit `0x40000`).
    pub stun_824: bool,
    /// The aim point is the held object's `+0x40` (else the origin).
    pub aim_held: bool,
    /// The two `0x00A84780(&pos, a, b, 0, 0, 1.0)` flags.
    pub a: bool,
    pub b: bool,
    /// `+0xBAC` of the `+0xE54` / `+0xE58` objects.
    pub vis_bac: bool,
}

/// Original: 0x00B741F0 (Em0030 post-update): `0x00A92FB0`, `+0x910 =
/// 0x00E049B0()`, `0x00ACED80`, `vt+0x1D4(0)`, `+0x18F8 = 0x00AC82F0()`,
/// `0x00B73E60`, the four `0x00A84720` and `0x0080DBAE`, then the four
/// `0x00A84780` (`a,b`; `a,b`; `0,1`; `1,0`) are the caller's.
pub fn post_update(p: &PostIn) -> PostOut {
    let mut e68 = p.e68 & 0xDFFB_FFFF;
    let mut e6c = p.e6c;
    if p.link_4e4.is_some_and(|v| v != 0) {
        e6c |= 0x4000;
    }
    e68 |= 0xC000_0000;
    let stun = e68 & 0x40000 != 0;
    let off = p.ev13 || e68 & 0x2400_0000 != 0;
    let vis = !off || e68 & 0x80_0000 != 0;
    PostOut {
        e68,
        e6c,
        f18f4: 0,
        run_b73b40: p.ac4770_zero,
        stun_824: stun,
        aim_held: p.aim_held,
        a: !off,
        b: !off,
        vis_bac: vis,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(o: &Out, e: &Eff) -> bool {
        o.effs.contains(e)
    }

    #[test]
    fn death_motion_and_fade() {
        let c = ExecIn { dc0: 5, e6a: 1, done: true, a50: 0, ..Default::default() };
        let o = death(&c);
        assert!(has(&o, &play(0xCA, B_1_6, MOT)));
        assert_eq!(o.step, 3);
        let o = death(&ExecIn { step: 3, ac8f80: 0.005, ..Default::default() });
        assert!(has(&o, &Eff::CallF(0x00AC_8FD0, 0.0)) && has(&o, &Eff::Call(0x009F_DDE0)));
        let o = death(&ExecIn { step: 2, f920: 10.0, f910: 1.0, e58ed0_ok: true, ..Default::default() });
        assert_eq!(o.effs.last(), Some(&Eff::SetF(0x920, 9.0)));
    }

    #[test]
    fn rush_block_and_wire() {
        let o = rush_block(&ExecIn::default());
        assert_eq!(o.effs.last(), Some(&Eff::EndState));
        let o = rush_block(&ExecIn { step: 2, held: true, ..Default::default() });
        assert_eq!(o.step, 3);
        assert!(has(&o, &Eff::Call(0x004B_4C60)));
        let c = ExecIn { step: 1, held: true, done: true, e6c: 0x200000, events: 1 << 0x1F, ..Default::default() };
        let w = wire_grab(&c, None);
        assert_eq!(w.out.step, 3);
        let c = ExecIn { step: 4, held: true, done: true, f4e4: 1, ..Default::default() };
        assert!(has(&wire_grab(&c, None).out, &req(0x80000, 0, 0)));
    }

    #[test]
    fn cut_downs() {
        let c = ExecIn { step: 3, events: 1 << 0x1F, ..Default::default() };
        let o = cut_down_a(&c);
        assert!(has(&o, &Eff::CallStrI(0x00AC_95A0, "_EFD03", 1)));
        assert!(has(&o, &Eff::VtIAt(0x358, 0x194, 0x1740)));
        // EFD03 set 0x80000, so EFD02 skips its vt call
        assert!(!has(&o, &Eff::VtIAt(0x358, 0x195, 0x1740)));
        assert_eq!(o.effs.last(), Some(&Eff::CallHeld(0x00B6_26B0)));
        let o = cut_down_b(&ExecIn { step: 9, ..Default::default() });
        assert_eq!(o.effs, vec![Eff::Or(0xE68, 0x2000_0200), Eff::Set(0x4E4, 1), Eff::CallHeld(0x00B6_26B0)]);
        let o = cut_down_c(&ExecIn { step: 5, done: true, ..Default::default() });
        assert!(has(&o, &req(0x80003, 0, 0)));
    }

    #[test]
    fn hits_feet_tick() {
        let e = [HitEntry { kind: 0x147, prio: 9 }, HitEntry { kind: 1, prio: 2 }];
        let g = HitGate { f4c0: 1, dot_fwd: 0.6, ..Default::default() };
        let r = pick_hit(&e, &g, 0x780000);
        assert_eq!((r.index, r.e68, r.call), (Some(1), Some(0x100000), Some(0x00B6_BE30)));
        let f = feet(&FeetIn { e11: 1, foot_y: [0.0, 0.1], ..Default::default() });
        assert_eq!((f.lock, f.e10, f.e11, f.step), ([true, false], 1, 0, [false, true]));
        let t = tick(false, 0, 3.0, 0);
        assert_eq!((t.bf4, t.bf8), (0.0, 1));
    }

    #[test]
    fn jumps_and_post() {
        let c = ExecIn { step: 5, t_924: 1.95, f910: 2.0, ..Default::default() };
        let o = jump(&c);
        assert_eq!(o.step, 6);
        assert!(has(&o, &Eff::SetF(0x924, 2.0)));
        let c = ExecIn { step: 7, done: true, df8: -1, e19ec: 2, ..Default::default() };
        let o = jump_alt(&c);
        assert!(has(&o, &Eff::EndState) && has(&o, &Eff::Or(0xE68, 0x0800_0000)));
        let o = look_around(&ExecIn { step: 1, done: true, aa0: 2.0, ..Default::default() });
        assert_eq!(o.step, 6);
        let p = post_update(&PostIn { e68: 0x0400_0000, ..Default::default() });
        assert!(!p.a && !p.vis_bac && p.e68 & 0xC000_0000 == 0xC000_0000);
    }
}
