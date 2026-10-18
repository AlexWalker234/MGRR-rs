//! `cEm0010Magazine` (the soldier's dropped rifle magazine) and the weapon objects that share
//! its code range (`Em0010WeaponShield`, `Em0010RPGBullet`): startup, follow-the-gun, idle and
//! fall actions, held flag, plus the behaviour destructor `0x00AB7C10` and the pose-follow
//! update `0x00ACA6B0`. Engine calls come back as [`Eff`] values; offsets are object byte
//! offsets. The motion names are exe data addresses (`0x0163B5F4` idle, `0x0163B604` fall).
//! The contents of those two motion-name strings were not read.

use super::eff::{Eff, Out};
use crate::camera_core::{euler5, transform_normal, Mat};
use bevy::prelude::Vec3;

/// Idle motion name (exe data address).
pub const MOT_IDLE: i32 = 0x0163_B5F4;
/// Falling motion name (exe data address).
pub const MOT_FALL: i32 = 0x0163_B604;
const PLAY_A9E290: u32 = 0x00A9_E290;
const ONE: i32 = 0x3F80_0000;
const FLAG_8000000: u32 = 0x0800_0000;

/// Voice set-up flags of `0x00B2B6A0`, in call order (`0x008F1600`).
pub const VOICE_FLAGS_B2B6A0: [i32; 6] = [0x100, 0x80, 8, 1, 2, 0x20];

/// Original: 0x00B2B6A0 (cEm0010Magazine vt+0x40 startup)
///
/// `base_ok` is the base startup `0x00ACA490`; `voice_alive` is "`+0x7B0` set and its vt+8
/// answers non-zero". Returns `None` (startup failed, result 0) or the effects.
pub fn startup_b2b6a0(base_ok: bool, voice_alive: bool) -> Option<Vec<Eff>> {
    if !base_ok {
        return None;
    }
    let mut v = vec![
        Eff::CallN(PLAY_A9E290, vec![MOT_IDLE, 0, 0, ONE, 0, 0, ONE]),
        Eff::CallN(0x00A9_2FB0, vec![2]),
        Eff::CallN(0x00E0_8640, vec![2]),
        Eff::PSet(0xA64, 0),
        Eff::PSet(0x618, 0),
    ];
    if voice_alive {
        for f in VOICE_FLAGS_B2B6A0 {
            v.push(Eff::CallN(0x008F_1600, vec![f]));
        }
    }
    Some(v)
}

/// Original: 0x00B2B770 (cEm0010Magazine vt+0x44, thunk of 0x00ACA650)
///
/// Teardown: each of the 16 slots at `+0xA0C` that is set is released (`0x0091F210`, free
/// `0x00DD4920`) and cleared; a live `+0x7B0` object gets vt+4(1) and is cleared; then
/// `0x00A8C820` and `0x00A9D130`. `slots` are the 16 words, `has_voice` is `+0x7B0 != 0`.
pub fn teardown_b2b770(slots: &mut [u32; 16], has_voice: bool) -> Vec<Eff> {
    let mut v = Vec::new();
    for s in slots.iter_mut() {
        if *s != 0 {
            v.push(Eff::CallN(0x0091_F210, vec![*s as i32]));
            v.push(Eff::CallN(0x00DD_4920, vec![*s as i32]));
            *s = 0;
        }
    }
    if has_voice {
        v.push(Eff::ObjVtI { ptr: 0x7B0, vt: 4, arg: 1 });
        v.push(Eff::PSet(0x7B0, 0));
    }
    v.push(Eff::Call(0x00A8_C820));
    v.push(Eff::Call(0x00A9_D130));
    v
}

/// Original: 0x00B2B780 (cEm0010Magazine vt+0x50): base post-update `0x00AC54E0` then
/// `0x00A93170`.
pub fn post_update_b2b780() -> Vec<Eff> {
    vec![Eff::Call(0x00AC_54E0), Eff::Call(0x00A9_3170)]
}

/// Byte offsets of the transform lanes copied from the gun's bone frame by `0x00B2B790`,
/// after the 0x40-byte matrix at `+0x10` (`+0x80..+0x8C` is not copied).
pub const FOLLOW_LANES_B2B790: [u32; 16] =
    [0x50, 0x54, 0x58, 0x5C, 0x90, 0x94, 0x98, 0x9C, 0x60, 0x64, 0x68, 0x6C, 0x70, 0x74, 0x78, 0x7C];

/// An object's transform block: words indexed by byte offset / 4 (offsets `0x00..0xA0`),
/// the bone index short at `+0xA0` and the flag short at `+0xA2`.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub w: [u32; 0x28],
    pub bone: i16,
    pub flags: u16,
}

impl Default for Frame {
    fn default() -> Frame {
        Frame { w: [0; 0x28], bone: 0, flags: 0 }
    }
}

fn copy_matrix(dst: &mut Frame, src: &Frame) {
    dst.w[4..20].copy_from_slice(&src.w[4..20]);
}

fn copy_lanes(dst: &mut Frame, src: &Frame, lanes: &[u32]) {
    for &o in lanes {
        dst.w[(o / 4) as usize] = src.w[(o / 4) as usize];
    }
}

/// Result of [`follow_b2b790`]: the stored `+0xA04` handle/`+0xA08` object and whether the
/// frame was copied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub a04: u32,
    pub a08: u32,
    pub copied: bool,
}

/// Original: 0x00B2B790 (cEm0010Magazine vt+0x54: follow the gun)
///
/// After the base update `0x00AC5540`, `+0xA08` is cleared; `handle` is `0x00A81330`
/// (stored at `+0xA04`) and `gun_obj` the `0x00A7C8A0` result (stored at `+0xA08` only when
/// the handle is non-zero). With a gun object and its bone-3 frame (`0x00A12210(3)`) the
/// matrix and the transform lanes are copied into `me`.
pub fn follow_b2b790(me: &mut Frame, handle: u32, gun_obj: u32, bone3: Option<&Frame>) -> Follow {
    let a08 = if handle != 0 { gun_obj } else { 0 };
    let mut copied = false;
    if a08 != 0 {
        if let Some(b) = bone3 {
            copy_matrix(me, b);
            copy_lanes(me, b, &FOLLOW_LANES_B2B790);
            copied = true;
        }
    }
    Follow { a04: handle, a08, copied }
}

/// Original: 0x00B2DD90 (Em0010WeaponShield vt+0x50): base `0x00AA1CE0`; when not held
/// (`+0x8D4 == 0`) and the voice object is alive, `0x008F3CB0(this)`.
pub fn shield_update_b2dd90(held_8d4: u32, voice_alive: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AA_1CE0)];
    if held_8d4 == 0 && voice_alive {
        v.push(Eff::Call(0x008F_3CB0));
    }
    v
}

/// Inputs of the dropped-shield removal test of `0x00B2DDD0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldGround {
    pub w87c: u32,
    pub b470: u8,
    pub b472: u8,
    pub b471: u8,
}

/// Original: 0x00B2DDD0 (Em0010WeaponShield vt+0x54): base `0x00AA51D0`; when `+0x8D4 != 0`
/// and the voice is alive, `0x008F7700(this)`, then, if `+0x87C != 0`, `+0x470 != 0`,
/// `+0x472` bit 7 and `+0x471 != 0`, the removal call `0x009FDDE0`.
pub fn shield_post_b2ddd0(held_8d4: u32, voice_alive: bool, g: ShieldGround) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00AA_51D0)];
    if held_8d4 != 0 && voice_alive {
        v.push(Eff::Call(0x008F_7700));
        if g.w87c != 0 && g.b470 != 0 && g.b472 & 0x80 != 0 && g.b471 != 0 {
            v.push(Eff::Call(0x009F_DDE0));
        }
    }
    v
}

/// Original: 0x00B2DE70 (weapon: drop): vt+0xD8(0), falling motion
/// (`flags 0x8000000`), `+0x618 = 0`, `+0x8C4 = 1`.
pub fn drop_b2de70() -> Vec<Eff> {
    vec![
        Eff::VtI(0xD8, 0),
        Eff::CallN(PLAY_A9E290, vec![MOT_FALL, 0, 0, ONE, FLAG_8000000 as i32, 0, ONE]),
        Eff::PSet(0x618, 0),
        Eff::PSet(0x8C4, 1),
    ]
}

/// Original: 0x00A925A0 (object front point)
///
/// The local forward `(0, 0, 1)` rotated by the euler angles at `+0x90` (`0x00DDC1D0`
/// order 5), then by the 4x4 at `+0xB0` (both as direction transforms), plus the position
/// at `+0xE0`.
pub fn front_point_a925a0(angles: Vec3, mat_b0: &Mat, pos: Vec3) -> Vec3 {
    let d = transform_normal(Vec3::Z, &euler5(angles));
    transform_normal(d, mat_b0) + pos
}

/// Voice placement of [`pick_up_b2ded0`]: voice (`+0x7B0`) vt+0xC8(point, bone-0 block,
/// 0). The block is `0x00A12210(0) + 0x40`.
#[derive(Clone, Debug, PartialEq)]
pub struct VoicePlace {
    pub point: Vec3,
    pub bone0_off: u32,
    pub arg: i32,
}

/// Result of [`pick_up_b2ded0`].
#[derive(Clone, Debug, PartialEq)]
pub struct PickUp {
    pub effs: Vec<Eff>,
    /// set when the voice is alive (`+0x7B0` non-null and its vt+8 non-zero)
    pub voice: Option<VoicePlace>,
}

/// Original: 0x00B2DED0 (weapon: pick up): vt+0xD8(1); with a live voice, voice vt+0xC8
/// gets the object's front point (`0x00A925A0`), bone 0's `+0x40` block and 0.
pub fn pick_up_b2ded0(voice_alive: bool, angles: Vec3, mat_b0: &Mat, pos: Vec3) -> PickUp {
    let voice = voice_alive.then(|| VoicePlace {
        point: front_point_a925a0(angles, mat_b0, pos),
        bone0_off: 0x40,
        arg: 0,
    });
    PickUp { effs: vec![Eff::VtI(0xD8, 1)], voice }
}

/// Original: 0x00B2DF80 (Em0010WeaponShield vt+0xD8: held flag; result always 0)
///
/// With a live voice: `+0x8D4 = held`, voice vt+0xDC(held), then `0x008F3C70` when held,
/// else `0x008F3C80`.
pub fn set_held_b2df80(held: i32, voice_alive: bool) -> Vec<Eff> {
    if !voice_alive {
        return vec![];
    }
    vec![
        Eff::Set(0x8D4, held as u32),
        Eff::ObjVtI { ptr: 0x7B0, vt: 0xDC, arg: held },
        Eff::Call(if held != 0 { 0x008F_3C70 } else { 0x008F_3C80 }),
    ]
}

/// Original: 0x00B2DFE0 (Em0010RPGBullet vt+0x40 startup): base `0x00A91E90`; idle motion
/// with end frame -1.0, `0x00A92FB0(2)`, `0x00E08640(2)`, `+0x618 = 0`.
pub fn rpg_startup_b2dfe0(base_ok: bool) -> Option<Vec<Eff>> {
    if !base_ok {
        return None;
    }
    Some(vec![
        Eff::Play { func: PLAY_A9E290, id: MOT_IDLE, blend: 0.0, flags: 0, end: -1.0 },
        Eff::CallN(0x00A9_2FB0, vec![2]),
        Eff::CallN(0x00E0_8640, vec![2]),
        Eff::PSet(0x618, 0),
    ])
}

/// Original: 0x00B2E050 (object action 0: idle)
///
/// On the first frame (`+0x61C == 0`) plays the idle motion (end frame -1.0), bumps the
/// step and, when `+0x878 != 0`, releases the camera target (`0x009F8AE0(0x009F8B40())`).
pub fn idle_b2e050(step: i32, has_cam_target: bool) -> Out {
    if step != 0 {
        return Out::new(step);
    }
    let mut o = Out::new(1);
    o.push(Eff::Play { func: PLAY_A9E290, id: MOT_IDLE, blend: 0.0, flags: 0, end: -1.0 });
    if has_cam_target {
        o.push(Eff::Call(0x009F_8B40));
        o.push(Eff::Call(0x009F_8AE0));
    }
    o
}

/// Original: 0x00B2E0B0 (object action: fall)
///
/// Step 0 plays the fall motion (`0x8000000`, end -1.0) and releases the camera target (as
/// in [`idle_b2e050`], `+0x878`), step becomes 1; any step other than 0/1 returns at once.
/// Then motion flag 10 (`0x00A8C760(10)`) calls vt+0x1C, and the motion end (`0x00A94CE0(0)`)
/// calls `0x00A8CAF0(0,0,0,0)` (back to action 0).
pub fn fall_b2e0b0(step: i32, has_cam_target: bool, motion_flag10: bool, motion_end: bool) -> Out {
    let mut o = Out::new(step);
    if step == 0 {
        o.push(Eff::Play { func: PLAY_A9E290, id: MOT_FALL, blend: 0.0, flags: FLAG_8000000, end: -1.0 });
        if has_cam_target {
            o.push(Eff::Call(0x009F_8B40));
            o.push(Eff::Call(0x009F_8AE0));
        }
        o.step = 1;
    } else if step != 1 {
        return o;
    }
    if motion_flag10 {
        o.push(Eff::Vt(0x1C));
    }
    if motion_end {
        o.push(Eff::CallN(0x00A8_CAF0, vec![0, 0, 0, 0]));
    }
    o
}

/// Original: 0x00B2E160 and 0x00B2E190 (Em0010: end on a group event; identical bodies)
///
/// When the group event test `0x00A82E80` holds and `+0x18F0` is non-zero, the state ends.
pub fn end_on_group_event_b2e160(group_event: bool, w18f0: u32) -> Vec<Eff> {
    if group_event && w18f0 != 0 {
        vec![Eff::EndState]
    } else {
        vec![]
    }
}

/// Original: 0x00AB7C10 (cEm0010Magazine destructor: Behavior base teardown)
///
/// `w67c` is the handle at `+0x67C`, `w688` the flag at `+0x688`. After `0x00A87DC0`: a set
/// handle clears `+0x684`, frees through `0x00DD48D0(handle, 0)` when `+0x688` is set (and
/// clears it), then clears `+0x67C` and `+0x680`. Then `0x009F88E0`; the object is freed
/// (`0x00DD4920`) when bit 0 of the delete flag is set.
pub fn destroy_ab7c10(w67c: u32, w688: u32, delete_flag: u8) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00A8_7DC0)];
    if w67c != 0 {
        v.push(Eff::Set(0x684, 0));
        if w688 != 0 {
            v.push(Eff::CallN(0x00DD_48D0, vec![w67c as i32, 0]));
            v.push(Eff::Set(0x688, 0));
        }
        v.push(Eff::Set(0x67C, 0));
        v.push(Eff::Set(0x680, 0));
    }
    v.push(Eff::Call(0x009F_88E0));
    if delete_flag & 1 != 0 {
        v.push(Eff::Call(0x00DD_4920));
    }
    v
}

/// Lanes copied for each child bone when `+0xA54` is set (`0x00ACA6B0`), in copy order.
pub const CHILD_LANES_ACA6B0: [u32; 20] = [
    0x60, 0x64, 0x68, 0x6C, 0x90, 0x94, 0x98, 0x9C, 0x70, 0x74, 0x78, 0x7C, 0x50, 0x54, 0x58,
    0x5C, 0x80, 0x84, 0x88, 0x8C,
];

/// Original: 0x00ACA6B0 (pose follow: BehaviorPartsModel / cRayLeftHand / cEm0010Magazine)
///
/// `a4c` is `+0xA4C` (bit 0 follow with children, bit 1 skip children), `copy_locals` is
/// `+0xA54`. `parent` is the object at `+0xA08`; `bone` the `0x00A12210(+0xA50)` frame (used
/// instead of `parent` when `+0xA50 != -1`). The matrix and flag bit 2 are copied, and with
/// bit 0 set and bit 1 clear every child (its bone index resolved through `bones`) gets bit
/// 2 and its bone matrix; with `copy_locals` also bit 1 and the [`CHILD_LANES_ACA6B0`] lanes.
/// DEVIATION: the exe copies from an unchecked pointer; a child whose bone does not resolve
/// is skipped here. The voice and slot tail calls are in [`pose_tail_aca6b0`].
pub fn pose_follow_aca6b0(
    me: &mut Frame,
    parent: Option<&Frame>,
    a4c: u8,
    a50: i32,
    bone: Option<&Frame>,
    copy_locals: bool,
    children: &mut [Frame],
    bones: &dyn Fn(i16) -> Option<Frame>,
) {
    let Some(parent) = parent else { return };
    let src = if a50 != -1 { bone.unwrap_or(parent) } else { parent };
    me.flags |= 4;
    copy_matrix(me, src);
    if a4c & 1 != 0 && a4c & 2 == 0 {
        for c in children.iter_mut() {
            let Some(b) = bones(c.bone) else { continue };
            c.flags |= 4;
            copy_matrix(c, &b);
            if copy_locals {
                c.flags |= 2;
                copy_lanes(c, &b, &CHILD_LANES_ACA6B0);
            }
        }
    }
}

/// Tail calls of `0x00ACA6B0` after the pose copy.
#[derive(Clone, Debug, PartialEq)]
pub struct PoseTail {
    /// `0x008F40F0(this)` when `+0x7B0` is set
    pub voice_a: bool,
    /// `0x0091EA00(this)` when `+0x7B4` is set
    pub voice_b: bool,
    /// number of set words among the 16 at `+0xA0C` (one `0x0091EA00(this)` each)
    pub slot_calls: u32,
}

/// Original: 0x00ACA6B0 (tail of the pose follow, see [`PoseTail`])
pub fn pose_tail_aca6b0(w7b0: u32, w7b4: u32, slots: &[u32; 16]) -> PoseTail {
    PoseTail {
        voice_a: w7b0 != 0,
        voice_b: w7b4 != 0,
        slot_calls: slots.iter().filter(|&&s| s != 0).count() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_up_places_voice_at_front_point() {
        use crate::camera_core::IDENTITY;
        let p = pick_up_b2ded0(true, Vec3::ZERO, &IDENTITY, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(p.effs, vec![Eff::VtI(0xD8, 1)]);
        let v = p.voice.unwrap();
        assert!((v.point - Vec3::new(1.0, 2.0, 4.0)).length() < 1e-6);
        assert_eq!((v.bone0_off, v.arg), (0x40, 0));
        assert!(pick_up_b2ded0(false, Vec3::ZERO, &IDENTITY, Vec3::ZERO).voice.is_none());
        // a quarter turn of yaw sends forward to +x
        let q = front_point_a925a0(Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0), &IDENTITY, Vec3::ZERO);
        assert!((q.x.abs() - 1.0).abs() < 1e-5 && q.z.abs() < 1e-5);
    }

    fn frame(seed: u32) -> Frame {
        let mut f = Frame::default();
        for (i, w) in f.w.iter_mut().enumerate() {
            *w = seed + i as u32;
        }
        f
    }

    #[test]
    fn startup_fails_with_base() {
        assert!(startup_b2b6a0(false, true).is_none());
        let v = startup_b2b6a0(true, true).unwrap();
        assert_eq!(v.len(), 5 + 6);
        assert_eq!(startup_b2b6a0(true, false).unwrap().len(), 5);
    }

    #[test]
    fn teardown_clears_slots() {
        let mut s = [0u32; 16];
        s[3] = 7;
        let v = teardown_b2b770(&mut s, true);
        assert_eq!(s[3], 0);
        assert_eq!(v.len(), 2 + 2 + 2);
    }

    #[test]
    fn follow_copies_but_keeps_80_lane() {
        let mut me = frame(0x1000);
        let before = me.clone();
        let b = frame(0x9000);
        let r = follow_b2b790(&mut me, 5, 9, Some(&b));
        assert!(r.copied && r.a08 == 9 && r.a04 == 5);
        assert_eq!(me.w[4], b.w[4]);
        assert_eq!(me.w[0x7C / 4], b.w[0x7C / 4]);
        assert_eq!(me.w[0x80 / 4], before.w[0x80 / 4]);
        assert_eq!(me.w[0x20 / 4], b.w[0x20 / 4]);
        assert_eq!(me.w[0x04 / 4], before.w[0x04 / 4]);
        let mut me2 = before.clone();
        let r = follow_b2b790(&mut me2, 0, 9, Some(&b));
        assert!(!r.copied && r.a08 == 0 && me2 == before);
    }

    #[test]
    fn shield_paths() {
        assert_eq!(shield_update_b2dd90(0, true).len(), 2);
        assert_eq!(shield_update_b2dd90(1, true).len(), 1);
        let g = ShieldGround { w87c: 1, b470: 1, b472: 0x80, b471: 1 };
        assert_eq!(shield_post_b2ddd0(1, true, g).len(), 3);
        assert_eq!(shield_post_b2ddd0(1, true, ShieldGround::default()).len(), 2);
        assert_eq!(shield_post_b2ddd0(0, true, g).len(), 1);
    }

    #[test]
    fn held_flag() {
        assert!(set_held_b2df80(1, false).is_empty());
        let on = set_held_b2df80(1, true);
        assert_eq!(on[2], Eff::Call(0x008F_3C70));
        assert_eq!(set_held_b2df80(0, true)[2], Eff::Call(0x008F_3C80));
    }

    #[test]
    fn idle_and_fall_steps() {
        assert_eq!(idle_b2e050(1, true), Out::new(1));
        assert_eq!(idle_b2e050(0, true).effs.len(), 3);
        assert_eq!(idle_b2e050(0, false).effs.len(), 1);
        let o = fall_b2e0b0(0, false, true, true);
        assert_eq!(o.step, 1);
        assert_eq!(o.effs.len(), 3);
        assert_eq!(fall_b2e0b0(2, false, true, true), Out::new(2));
        assert_eq!(fall_b2e0b0(1, false, false, true).effs.len(), 1);
    }

    #[test]
    fn group_event_end() {
        assert_eq!(end_on_group_event_b2e160(true, 1), vec![Eff::EndState]);
        assert!(end_on_group_event_b2e160(true, 0).is_empty());
        assert!(end_on_group_event_b2e160(false, 1).is_empty());
    }

    #[test]
    fn destructor_paths() {
        assert_eq!(destroy_ab7c10(0, 1, 0).len(), 2);
        assert_eq!(destroy_ab7c10(3, 1, 1).len(), 1 + 1 + 2 + 2 + 1 + 1);
        assert_eq!(destroy_ab7c10(3, 0, 0).len(), 1 + 3 + 1);
    }

    #[test]
    fn pose_follow_copies() {
        let parent = frame(0x100);
        let mut me = Frame::default();
        let mut kids = [Frame { bone: 2, ..Frame::default() }];
        let bonef = |i: i16| if i == 2 { Some(frame(0x500)) } else { None };
        pose_follow_aca6b0(&mut me, Some(&parent), 1, -1, None, true, &mut kids, &bonef);
        assert_eq!(me.w[4], parent.w[4]);
        assert_eq!(me.flags, 4);
        assert_eq!(kids[0].flags, 6);
        assert_eq!(kids[0].w[0x88 / 4], 0x500 + 0x22);
        let mut kids = [Frame { bone: 2, ..Frame::default() }];
        pose_follow_aca6b0(&mut me, Some(&parent), 3, -1, None, true, &mut kids, &bonef);
        assert_eq!(kids[0].flags, 0);
        assert_eq!(pose_tail_aca6b0(1, 0, &[1; 16]).slot_calls, 16);
    }
}
