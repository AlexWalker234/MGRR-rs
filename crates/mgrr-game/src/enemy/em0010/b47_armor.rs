//! Em0010 armor-break states: the held-weapon break (`0x00B47D30`) and the
//! five-step armor shed (`0x00B48420`). Both drop the soldier's armor pieces
//! (`+0xDDC` bits) on motion triggers and copy their pose from the held object.

use super::b34_request::{
    ARMOR_CHEST, ARMOR_L_ARM, ARMOR_L_LEG, ARMOR_R_ARM, ARMOR_R_LEG, CLASS_20150, CLASS_20152,
    CLASS_20170, FX_TABLE,
};
use super::eff::*;

const AC94E0: u32 = 0x00AC_94E0;
const AC9420: u32 = 0x00AC_9420;
const AC8DD0: u32 = 0x00AC_8DD0;
const A95EE0: u32 = 0x00A9_5EE0;
const E8_0AE0: u32 = 0x008E_0AE0;
const B354B0: u32 = 0x00B3_54B0;
/// `+0x618` request id that picks the alternate motions.
const REQ_B0006: u32 = 0x000B_0006;

/// Result of `0x00A8C760(n)` for each trigger id `n` (bit `n` set = true).
fn trig(mask: u64, n: u32) -> bool {
    mask >> n & 1 != 0
}

fn armor_class(c: u32) -> bool {
    c == CLASS_20150 || c == CLASS_20152 || c == CLASS_20170
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Chest,
    RLeg,
    LLeg,
    RArm,
    LArm,
}

/// Running copies of the flag words the shed reads back after writing.
struct Flags {
    ddc: u32,
    dd4: u32,
}

/// One armor piece dropped, if its `+0xDDC` bit is still clear. The same block
/// appears inline (unchanged) in both functions.
fn shed(o: &mut Out, f: &mut Flags, class: u32, p: Piece) {
    let c70 = class == CLASS_20170;
    let u = (class == CLASS_20152) as usize;
    if p == Piece::Chest {
        if f.ddc & ARMOR_CHEST != 0 {
            return;
        }
        if c70 {
            o.push(Eff::VtII(0x358, 0x156, 0));
            o.push(Eff::CallStr(AC94E0, "chest_vest"));
        }
        o.push(Eff::CallStr(AC9420, "_EFD"));
        o.push(Eff::Call(0x00B3_4E20));
        o.push(Eff::CallI(0x00AC_8D40, 1));
        o.push(Eff::Or(0xDDC, ARMOR_CHEST));
        f.ddc |= ARMOR_CHEST;
        return;
    }
    let (bit, names70, names, id70, idx, efd, limb): (u32, &[&'static str], &[&'static str], i32, usize, &'static str, &'static str) =
        match p {
            Piece::RLeg => (
                ARMOR_R_LEG,
                &["R_upper_leg_shield", "R_lower_leg_shield"],
                &["R_hip_armor", "R_leg_armor"],
                0x157,
                u + 4,
                "_EFD003",
                "_R_leg_",
            ),
            Piece::LLeg => (
                ARMOR_L_LEG,
                &["L_upper_leg_shield", "L_lower_leg_shield"],
                &["L_hip_armor", "L_leg_armor"],
                0x158,
                u + 6,
                "_EFD004",
                "_L_leg_",
            ),
            Piece::RArm => (
                ARMOR_R_ARM,
                &["L_forearm_armor1", "R_shoulder_pad"],
                &["R_shoulder_armor"],
                0x154,
                u,
                "_EFD01",
                "_R_arm_",
            ),
            Piece::LArm => (
                ARMOR_L_ARM,
                &["L_forearm_armor", "L_shoulder_pad"],
                &["L_shoulder_armor"],
                0x155,
                u + 2,
                "_EFD02",
                "_L_arm_",
            ),
            Piece::Chest => unreachable!(),
        };
    if f.ddc & bit != 0 {
        return;
    }
    for n in if c70 { names70 } else { names } {
        o.push(Eff::CallStr(AC94E0, n));
    }
    let id = if c70 { id70 } else { FX_TABLE[idx] };
    o.push(Eff::VtII(0x358, id, 0));
    o.push(Eff::CallStr(AC9420, efd));
    o.push(Eff::CallStrI(AC8DD0, limb, 1));
    o.push(Eff::Or(0xDDC, bit));
    f.ddc |= bit;
}

/// The "armor gone" effect: vt+0x358(0x15B, this+0xE90) once, latched by `+0xDD4` bit 0x1000.
fn shed_done(o: &mut Out, f: &mut Flags) {
    if f.dd4 & 0x1000 == 0 {
        o.push(Eff::VtIAt(0x358, 0x15B, 0xE90));
    }
    o.push(Eff::Or(0xDD4, 0x1000));
    f.dd4 |= 0x1000;
}

fn shed_all(o: &mut Out, f: &mut Flags, class: u32) {
    for p in [Piece::Chest, Piece::RLeg, Piece::LLeg, Piece::RArm, Piece::LArm] {
        shed(o, f, class, p);
    }
    shed_done(o, f);
}

/// The pose copy both functions end with: `0x00A8CE90` on the held object gives
/// `trans` (4 floats) and `rot` (whose `[1]` is used). The soldier's yaw `+0x94`
/// becomes `wrap(held yaw + rot[1])` (`0x00DDBA30`), `+0x50..0x58` become the
/// held object's translation row (`+0x40`) plus `trans.xyz` rotated by its matrix
/// (`D3DXVec3TransformNormal` with the rows at `+0x10/+0x20/+0x30`), and `+0x5C`
/// takes `trans[3]` unchanged.
/// Original: inline block of 0x00B47D30 / 0x00B48420 (held pose copy)
pub fn held_pose(trans: [f32; 4], rot_y: f32, held_yaw: f32, held_m: [[f32; 4]; 4]) -> (f32, [f32; 4]) {
    let yaw = crate::boss::lookat::wrap(held_yaw + rot_y);
    let mut pos = [0.0; 4];
    for j in 0..3 {
        pos[j] = held_m[3][j] + trans[0] * held_m[0][j] + trans[1] * held_m[1][j] + trans[2] * held_m[2][j];
    }
    pos[3] = trans[3];
    (yaw, pos)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B47D30In {
    pub step: i32,
    /// `+0x4B0`
    pub class: u32,
    /// `+0x618`
    pub w618: u32,
    /// held object found (`0x00A81330` + `0x00A7C8A0` + RTTI cast non-null)
    pub held: bool,
    /// `+0x764 != 0`
    pub w764: bool,
    /// `0x00B88550() != 0` (only read when `held`)
    pub b88550: bool,
    /// `+0xA50 != 0`
    pub wa50: bool,
    pub ddc: u32,
    pub dd4: u32,
    /// `0x00A8C760(n)` results, bit `n`
    pub trig: u64,
    /// `0x00A94CE0(0) != 0`
    pub finished: bool,
}

fn b47d30_motion(class: u32, w618: u32, ids: [i32; 6]) -> i32 {
    let c50 = class == CLASS_20150 || class == CLASS_20152;
    let c70 = class == CLASS_20170;
    let mut id = ids[0];
    if c50 {
        id = ids[1];
    }
    if c70 {
        id = ids[2];
    }
    if w618 == REQ_B0006 {
        id = ids[3];
        if c50 {
            id = ids[4];
        }
        if c70 {
            id = ids[5];
        }
    }
    id
}

/// Original: 0x00B47D30 (Em0010 held-weapon armor break step)
pub fn step_b47d30(i: &B47D30In) -> Out {
    let mut o = Out::new(i.step);
    let mut f = Flags { ddc: i.ddc, dd4: i.dd4 | 2 };
    o.push(Eff::VtI(0x1D4, 1));
    o.push(Eff::Set(0x168C, 1));
    o.push(Eff::Or(0xDD4, 2));
    if (i.step as u32) < 4 {
        if i.step == 0 {
            let id = b47d30_motion(i.class, i.w618, [0x335, 0x34A, 0x34E, 0x345, 0x353, 0x357]);
            o.push(play(id, 0.0, MOT));
            if i.w764 {
                o.push(Eff::ObjCallI { ptr: 0x764, func: E8_0AE0, arg: 0 });
            }
            o.step += 1;
            if i.held {
                o.push(Eff::CallIHeld(A95EE0, 0));
            }
            o.push(Eff::Set(0x4E4, 1));
            o.push(Eff::Set(0xD88, 1));
            if i.held && i.b88550 {
                o.push(Eff::Call(0x00AC_48E0));
            } else {
                o.push(Eff::CallN(B354B0, vec![3, 1]));
            }
            o.push(Eff::CallGlobalFields { ecx: 0x01C7_8CB0, func: 0x00C1_A1C0, fields: vec![0x4F0, 0xB9C] });
            o.push(Eff::And(0x364, 0xFFEF_FFFF));
            o.push(Eff::Set(0x870, 0));
            if i.ddc & 0x8000 != 0 {
                o.push(Eff::Call(0x00B3_A8D0));
            }
            o.push(Eff::Set(0xC04, 1));
            o.push(Eff::Set(0x4E4, 1));
            o.push(Eff::Set(0x870, 0));
        }
        if i.step <= 1 {
            o.push(Eff::Update);
            if trig(i.trig, 0x19) {
                o.push(Eff::VtIAt(0x358, 0x104, 0x1220));
            }
            if trig(i.trig, 0x1F) && armor_class(i.class) {
                shed_all(&mut o, &mut f, i.class);
            }
        } else {
            if i.step == 2 {
                let id = b47d30_motion(i.class, i.w618, [0x337, 0x34C, 0x350, 0x347, 0x355, 0x359]);
                o.push(Eff::Play { func: PLAY, id, blend: B_1_6, flags: MOT, end: 0.0 });
                o.step += 1;
            }
            o.push(Eff::Update);
            if trig(i.trig, 0x19) && i.wa50 {
                o.push(Eff::VtIAt(0x358, 0x104, 0x1220));
            }
        }
        if i.finished {
            o.push(Eff::Request(0xB0004));
            o.push(Eff::Or(0xDD8, 0x0080_0000));
            o.push(Eff::Vt(0x314));
            o.push(Eff::Set(0x4E4, 1));
            o.push(Eff::Set(0x870, 0));
        }
    }
    if !i.held || trig(i.trig, 0x1C) {
        if i.w764 {
            o.push(Eff::ObjCallI { ptr: 0x764, func: E8_0AE0, arg: 1 });
        }
    } else {
        o.push(Eff::CallIHeld(A95EE0, 0));
        o.push(Eff::HeldPose);
    }
    o.push(Eff::Vt(0x314));
    if trig(i.trig, 0xC) {
        o.push(Eff::Vt(0x318));
    }
    o
}

#[derive(Clone, Copy, Debug, Default)]
pub struct B48420In {
    pub step: i32,
    /// `+0x4B0`
    pub class: u32,
    /// held object found (`0x00A81330` + `0x00A7C8A0` + RTTI cast non-null)
    pub held: bool,
    /// `0x00A8CAC0()` on the held object, as read in the step body
    pub held_cac0: i32,
    /// `0x00A8CAB0()` on the held object
    pub held_cab0: i32,
    /// `0x00A8CAC0()` on the held object, as read in the pose tail
    pub held_cac0_end: i32,
    /// `0x00A92F90() != 0`
    pub a92f90: bool,
    /// the two `0x00E26E90()` results on that object
    pub e26e90: [bool; 2],
    pub ddc: u32,
    pub dd4: u32,
    pub dd8: u32,
    /// `+0x940`, `+0x944`
    pub w940: u32,
    pub w944: u32,
    /// `0x00A8C760(n)` results, bit `n`
    pub trig: u64,
    /// `0x00A94CE0(0) != 0`
    pub finished: bool,
    /// `0x00AC82F0() != 0`
    pub ac82f0: bool,
    /// `0x00A81330()` on `this+0x91C` non-null (tail re-check)
    pub a81330: bool,
}

/// Original: 0x00B48420 (Em0010 armor shed state, steps 0..4)
pub fn step_b48420(i: &B48420In) -> Out {
    const A92F90: u32 = 0x00A9_2F90;
    let mut o = Out::new(i.step);
    let mut f = Flags { ddc: i.ddc, dd4: i.dd4 | 2 };
    let (mut w940, mut w944) = (i.w940, i.w944);
    o.push(Eff::Vt(0x318));
    o.push(Eff::VtI(0x1D4, 1));
    o.push(Eff::Or(0xDD4, 2));
    let held_kick = |o: &mut Out, want: fn(i32) -> bool| {
        if !trig(i.trig, 10) && i.held && want(i.held_cac0) && i.held_cab0 == 0xFF {
            o.push(Eff::CallIHeld(A95EE0, 0));
        }
    };
    match i.step {
        0 | 1 => {
            if i.step == 0 {
                if i.a92f90 {
                    if i.class == CLASS_20170 {
                        if i.e26e90[0] {
                            o.push(Eff::RetObjOr { func: A92F90, off: 0x280, val: 1 });
                        }
                        if i.e26e90[1] {
                            o.push(Eff::RetObjAnd { func: A92F90, off: 0x280, val: !4 });
                        }
                    } else {
                        if i.e26e90[0] {
                            o.push(Eff::RetObjAnd { func: A92F90, off: 0x280, val: !1 });
                        }
                        if i.e26e90[1] {
                            o.push(Eff::RetObjOr { func: A92F90, off: 0x280, val: 4 });
                        }
                    }
                }
                o.push(play(0x33D, 0.0, MOT));
                o.step += 1;
                if i.held {
                    o.push(Eff::CallIHeld(A95EE0, 0));
                }
                o.push(Eff::And(0x364, 0xFFEF_FFFF));
                o.push(Eff::Set(0x940, 0));
                o.push(Eff::Set(0x944, 0));
                w940 = 0;
                w944 = 0;
                o.push(Eff::RetVt { func: 0x00C1_B9A0, vt: 0x64 });
                o.push(Eff::Or(0xDD8, 0x4000));
            }
            held_kick(&mut o, |v| v < 2);
            o.push(Eff::Update);
            if i.finished {
                o.step += 1;
            }
        }
        2 | 3 => {
            if i.step == 2 {
                o.push(play(0x33F, 0.0, MOT));
                o.step += 1;
            }
            held_kick(&mut o, |v| v == 3);
            o.push(Eff::Update);
            if i.finished {
                o.push(Eff::ObjCall { ptr: 0x764, func: 0x008E_6D00 });
                o.push(Eff::ObjCallF { ptr: 0x764, func: 0x008E_49E0, arg: 1.9 });
                o.push(Eff::ObjCallF { ptr: 0x764, func: 0x008E_4780, arg: 0.5 });
                o.push(Eff::Vt(0x314));
                o.push(Eff::Call(0x00B2_B450));
                o.push(Eff::Or(0x364, 0x0010_0000));
                if i.dd8 & 0x1000 == 0 {
                    o.push(Eff::Set(0x870, 0));
                    o.push(Eff::Set(0x4E4, 1));
                    o.push(Eff::Request(0xB0002));
                    o.push(Eff::CallN(B354B0, vec![0, 1]));
                } else {
                    o.step += 1;
                    o.push(Eff::Call(0x00B2_F010));
                }
            }
        }
        4 => o.push(Eff::Update),
        _ => {}
    }
    if armor_class(i.class) {
        if trig(i.trig, 0x37) {
            shed(&mut o, &mut f, i.class, Piece::RLeg);
            shed_done(&mut o, &mut f);
            shed(&mut o, &mut f, i.class, Piece::LLeg);
            shed_done(&mut o, &mut f);
        }
        if trig(i.trig, 0x36) {
            shed(&mut o, &mut f, i.class, Piece::RArm);
            shed_done(&mut o, &mut f);
            o.push(Eff::CallN(0x00B3_5070, vec![0x49, 1, 1]));
        }
        if trig(i.trig, 0x35) || trig(i.trig, 0x1F) {
            shed_all(&mut o, &mut f, i.class);
        }
    }
    if !trig(i.trig, 0x1C) {
        if i.ac82f0 {
            o.push(Eff::Set(0x944, 1));
            return o;
        }
        if w944 == 0 && i.held && i.held_cac0_end < 2 {
            o.push(Eff::HeldPose);
        }
    } else {
        if w940 == 0 {
            o.push(Eff::ObjCallF { ptr: 0x764, func: 0x008E_49E0, arg: 1.9 });
            o.push(Eff::ObjCallF { ptr: 0x764, func: 0x008E_4780, arg: 0.5 });
            if i.a81330 {
                o.push(Eff::Call(0x009F_8B10));
                o.push(Eff::CallOnField(0x00A7_C950, 0x91C));
            }
            o.push(Eff::Set(0x654, 0xFFFF_FFFF));
            o.push(Eff::Vt(0x314));
        }
        o.push(Eff::Set(0x940, 1));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(ns: &[u32]) -> u64 {
        ns.iter().fold(0, |m, &n| m | 1 << n)
    }

    #[test]
    fn b47d30_step0_alt_motion_and_falls_into_step1() {
        let i = B47D30In { step: 0, class: CLASS_20152, w618: REQ_B0006, ..Default::default() };
        let o = step_b47d30(&i);
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&play(0x353, 0.0, MOT)));
        assert!(o.effs.contains(&Eff::CallN(B354B0, vec![3, 1])));
        assert!(o.effs.contains(&Eff::Update));
        let i70 = B47D30In { class: CLASS_20170, ..i };
        assert!(step_b47d30(&i70).effs.contains(&play(0x357, 0.0, MOT)));
        let plain = B47D30In { w618: 0, ..i70 };
        assert!(step_b47d30(&plain).effs.contains(&play(0x34E, 0.0, MOT)));
    }

    #[test]
    fn b47d30_step2_plays_and_runs_step3() {
        let i = B47D30In { step: 2, class: 0, trig: bits(&[0x19]), wa50: true, ..Default::default() };
        let o = step_b47d30(&i);
        assert_eq!(o.step, 3);
        assert_eq!(o.effs[3], Eff::Play { func: PLAY, id: 0x337, blend: B_1_6, flags: MOT, end: 0.0 });
        assert!(o.effs.contains(&Eff::VtIAt(0x358, 0x104, 0x1220)));
    }

    #[test]
    fn b47d30_full_shed_order_and_skip() {
        // chest already gone: R_leg first, table id 0x150 for class 0x20152
        let i = B47D30In {
            step: 1,
            class: CLASS_20152,
            ddc: ARMOR_CHEST,
            trig: bits(&[0x1F]),
            ..Default::default()
        };
        let o = step_b47d30(&i);
        let first = o.effs.iter().position(|e| *e == Eff::CallStr(AC94E0, "R_hip_armor")).unwrap();
        assert!(!o.effs.contains(&Eff::CallStr(AC9420, "_EFD")));
        assert_eq!(o.effs[first + 2], Eff::VtII(0x358, 0x150, 0));
        let or: Vec<_> = o.effs.iter().filter_map(|e| if let Eff::Or(0xDDC, b) = e { Some(*b) } else { None }).collect();
        assert_eq!(or, vec![ARMOR_R_LEG, ARMOR_L_LEG, ARMOR_R_ARM, ARMOR_L_ARM]);
        assert!(o.effs.contains(&Eff::VtIAt(0x358, 0x15B, 0xE90)));
    }

    #[test]
    fn b48420_rleg_then_full_shed_does_not_repeat() {
        let i = B48420In { step: 4, class: CLASS_20170, trig: bits(&[0x37, 0x35, 0x1C]), w940: 1, ..Default::default() };
        let o = step_b48420(&i);
        let n = o.effs.iter().filter(|e| matches!(e, Eff::VtII(0x358, 0x157, 0))).count();
        assert_eq!(n, 1);
        // 0x15B fires once, then the 0x1000 latch holds
        assert_eq!(o.effs.iter().filter(|e| matches!(e, Eff::VtIAt(0x358, 0x15B, _))).count(), 1);
        assert!(o.effs.contains(&Eff::VtII(0x358, 0x156, 0)));
        assert_eq!(*o.effs.last().unwrap(), Eff::Set(0x940, 1));
    }

    #[test]
    fn b48420_step3_end_paths() {
        let base = B48420In { step: 3, finished: true, trig: bits(&[0x1C]), w940: 1, ..Default::default() };
        let o = step_b48420(&base);
        assert_eq!(o.step, 3);
        assert!(o.effs.contains(&Eff::Request(0xB0002)));
        let o = step_b48420(&B48420In { dd8: 0x1000, ..base });
        assert_eq!(o.step, 4);
        assert!(o.effs.contains(&Eff::Call(0x00B2_F010)));
    }

    #[test]
    fn b48420_step0_and_pose_tail() {
        let i = B48420In { step: 0, held: true, a92f90: true, e26e90: [true, true], finished: true, ..Default::default() };
        let o = step_b48420(&i);
        assert_eq!(o.step, 2);
        assert!(o.effs.contains(&Eff::RetObjAnd { func: 0x00A9_2F90, off: 0x280, val: !1 }));
        assert_eq!(*o.effs.last().unwrap(), Eff::HeldPose);
        let o = step_b48420(&B48420In { ac82f0: true, ..i });
        assert_eq!(*o.effs.last().unwrap(), Eff::Set(0x944, 1));
    }

    #[test]
    fn pose_math() {
        let m = [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [10.0, 0.0, 5.0, 1.0]];
        let (yaw, p) = held_pose([1.0, 2.0, 3.0, 7.0], 3.0, 3.0, m);
        assert!((yaw - (6.0 - std::f32::consts::TAU)).abs() < 1e-5);
        assert_eq!(p, [13.0, 2.0, 4.0, 7.0]);
    }
}
