//! Engine helpers and small object functions of 0x00445xxx..0x0051Cxxx
//! (`docs/re/r00_level.md`, "Small functions: free functions" / "Engine
//! helpers and small object functions").
//!
//! Plain records (hit / attack descriptions, ray-cast requests, link
//! records) are typed structs whose exe copy constructors are `Clone`; the
//! object helpers work on small typed views of the object's fields, and the
//! engine calls they make go through [`ObjHost`] / [`Ba0120Host`].
#![allow(dead_code)]

use bevy::prelude::Vec4;

use crate::obj_base_a9f::AttachRec50;

/// The fixed logic step every object update passes to its vtable `+0x320`
/// (`0.016666668`).
pub const STEP_DT: f32 = 1.0 / 60.0;

// ---------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------

/// The 0x148-byte attack / bullet description: the 0xF8-byte block that
/// `0x0043E160` / `0x004AB4B0` copy, then a tail of words, two object
/// handles (`+0x120` attacker, `+0x124` owner) and the bullet parameters.
///
/// Original: 0x00448F50 (copy, `0x0043E160` for the block), 0x004ADF40
/// (copy, `0x004AB4B0` for the block), 0x004AB4B0 (block copy): every field
/// is copied, so the port derives `Clone`.
#[derive(Clone, Debug, PartialEq)]
pub struct AttackDesc148 {
    /// `+0x000..+0x0F8`: the attack block (defaults: `0x004105D0`).
    pub block: [u32; 0x3E],
    /// `+0x100..+0x11C`.
    pub w100: [u32; 8],
    /// `+0x120`: attacker handle (`None` = the reset handle).
    pub attacker: Option<u32>,
    /// `+0x124`: owner handle.
    pub owner: Option<u32>,
    /// `+0x128`.
    pub w128: u32,
    /// `+0x12C`: −1 by default.
    pub w12c: i32,
    /// `+0x130..+0x138`: 0 by default.
    pub v130: [f32; 3],
    /// `+0x13C`.
    pub w13c: u32,
    /// `+0x140`: 0.01 by default.
    pub f140: f32,
    /// `+0x144`: 0xB by default.
    pub w144: u32,
}

impl AttackDesc148 {
    /// Original: 0x00445DB0 (bullet description defaults (2))
    ///
    /// `block` is the result of the base defaults (`0x004105D0`), both
    /// handles reset (`0x00A7C930` / `0x00A7C950`), `+0x140` = 0.01,
    /// `+0x12C` = −1, `+0x144` = 0xB, `+0x130..+0x138` = 0.
    pub fn with_defaults(block: [u32; 0x3E]) -> Self {
        Self {
            block,
            // DEVIATION: the exe leaves +0x100..+0x11C, +0x128 and +0x13C as they were;
            // the port zeroes them.
            w100: [0; 8],
            attacker: None,
            owner: None,
            w128: 0,
            w12c: -1,
            v130: [0.0; 3],
            w13c: 0,
            f140: 0.01,
            w144: 0xB,
        }
    }
}

/// A 0x18-byte record holding a counted reference and five words.
///
/// Original: 0x00468850 (copy: the reference through `0x00910AB0`, then
/// the five words), 0x004688B0 (placement copy of the six words into an
/// existing slot; nothing when the slot is null): `Clone`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rec18 {
    /// `+0x0`: the counted reference (a Havok object id in the port).
    pub reference: u32,
    /// `+0x4..+0x14`.
    pub words: [u32; 5],
}

/// Original: 0x004688B0 (placement copy into `slot` when it exists)
pub fn place_rec18(slot: Option<&mut Rec18>, src: &Rec18) {
    if let Some(s) = slot {
        *s = src.clone();
    }
}

// The attach list's 0x50-byte record is `obj_base_a9f::AttachRec50`; its
// exe copy 0x004B7AC0 (words +0..+0x14 and +0x20..+0x40, the handles through
// 0x00A7C960) is that struct's `Copy`.

/// Engine calls of the attach link release.
pub trait AttachReleaseHost {
    /// The attached object's handle resolves (`0x00A81330`).
    fn object_present(&mut self) -> bool;
    /// Clear the "linked" flag (`+0xA2` bit value 4) on the attached
    /// object's bone (`0x00A12210(bone)`), or on its model (`0x00A7C800`)
    /// for `None`; nothing when that does not exist.
    fn clear_linked_flag(&mut self, bone: Option<i32>);
}

/// Original: 0x004B53D0 (attach link release)
///
/// Only when the attached object exists: the linked flag of its bone `+0x10`
/// (or of the model when −1) is cleared, the key becomes −1, both handles
/// `+4` / `+8` are reset (not kept in [`AttachRec50`]) and `+0x14` = −1
/// (not kept either).
pub fn attach_release(r: &mut AttachRec50, h: &mut dyn AttachReleaseHost) {
    if h.object_present() {
        h.clear_linked_flag(if r.own_bone_10 == -1 { None } else { Some(r.own_bone_10) });
        r.key = u32::MAX;
    }
}

/// Original: 0x004BDF70 (link list remove by id), 0x004BDE80 (array erase
/// of one 0x50-byte element: `Vec::remove`)
///
/// The first record whose key is `id` is released and erased; true when
/// one was found.
pub fn attach_remove_by_id(list: Option<&mut Vec<AttachRec50>>, id: u32, h: &mut dyn AttachReleaseHost) -> bool {
    let Some(l) = list else { return false };
    let Some(i) = l.iter().position(|r| r.key == id) else { return false };
    attach_release(&mut l[i], h);
    l.remove(i);
    true
}

/// A ray-cast request (`0x00468970`): two ids, start / end vectors and
/// seven parameters (words 2 / 3 are left alone).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RayRequest {
    pub id_a: u32,
    pub id_b: u32,
    pub start: Vec4,
    pub end: Vec4,
    pub params: [u32; 7],
}

impl RayRequest {
    /// Original: 0x00468970 (ray-cast request init)
    pub fn new(id_a: u32, id_b: u32, start: Vec4, end: Vec4, params: [u32; 7]) -> Self {
        Self { id_a, id_b, start, end, params }
    }
}

/// A ray as origin + direction (dwords 0..3 / 4..7).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RayStep {
    pub origin: Vec4,
    pub dir: Vec4,
}

impl RayStep {
    /// Original: 0x0048AAF0 (ray step)
    ///
    /// `origin += dir × dir.w` (the factor is word 7, read once before the
    /// adds), then the four direction floats change sign (`XOR 0x80000000`).
    pub fn step(&mut self) {
        let t = self.dir.w;
        self.origin += self.dir * t;
        self.dir = -self.dir;
    }
}

// ---------------------------------------------------------------------------
// Object helpers
// ---------------------------------------------------------------------------

/// Original: 0x00464930 (`+0xDB0` is 2 or −1)
pub fn link_state_idle(w_db0: i32) -> bool {
    w_db0 == 2 || w_db0 == -1
}

/// Engine calls of the small object helpers.
pub trait ObjHost {
    /// `0x00B7D8B0`: the Pl0000-family base update.
    fn base_update(&mut self);
    /// vtable `+0x320(dt)`: the object's step.
    fn step(&mut self, dt: f32);
    /// vtable `+0x220(scale)`: gravity scale.
    fn set_gravity_scale(&mut self, scale: f32);
    /// `0x00A8CAF0(action, 0, 0, 0)`: request an action.
    fn request(&mut self, action: u32);
    /// `0x00B7E5D0`.
    fn b7e5d0(&mut self);
    /// `0x00A12290(bone)`: a bone's world position (`+0x40`), `None` when
    /// the bone does not exist.
    fn bone_position(&mut self, bone: u32) -> Option<Vec4>;
}

/// Original: 0x00467850, 0x00467870, 0x00467B20, 0x004A1A50, 0x004A1A70,
/// 0x004A1A90 (object update: base update, then the step with 1/60)
pub fn update_base_fixed(h: &mut dyn ObjHost) {
    h.base_update();
    h.step(STEP_DT);
}

/// Original: 0x0051BB40 (object update: the step with 1/60)
pub fn update_fixed(h: &mut dyn ObjHost) {
    h.step(STEP_DT);
}

/// Original: 0x0051BC70 (step > 11 hook: `0x00B7E5D0` once `+0x61C` > 11)
pub fn step_gt11_hook(step_61c: i32, h: &mut dyn ObjHost) {
    if step_61c > 11 {
        h.b7e5d0();
    }
}

/// The restart words of `0x0049D0D0` / `0x0049D100` / `0x0049D150`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RestartWords {
    /// `+0xB94`.
    pub wb94: u32,
    /// `+0x26D4`.
    pub w26d4: u32,
    /// `+0x26D8`.
    pub w26d8: u32,
}

/// Original: 0x0049D0D0, 0x0049D150 (object: restart with gravity 1)
///
/// `+0x26D4` = 0, gravity scale 1 (vtable `+0x220`), `+0x26D8` = 1.
pub fn restart_gravity_1(w: &mut RestartWords, h: &mut dyn ObjHost) {
    w.w26d4 = 0;
    h.set_gravity_scale(1.0);
    w.w26d8 = 1;
}

/// Original: 0x0049D100 (object: flags `+0xB94` = 1, `+0x26D4` = 0, `+0x26D8` = 1)
pub fn restart_flags(w: &mut RestartWords) {
    w.wb94 = 1;
    w.w26d4 = 0;
    w.w26d8 = 1;
}

/// Original: 0x004EC3A0 (base vt+0x314: `+0x884` = 0, ground contact off)
pub fn ground_contact_off(w884: &mut u32) {
    *w884 = 0;
}

/// Original: 0x004EC3B0 (base vt+0x318: `+0x884` = 1)
pub fn ground_contact_on(w884: &mut u32) {
    *w884 = 1;
}

/// Original: 0x004FC8E0 (bone position or root)
///
/// The bone's world position, or the object's own position (`+0x40`).
pub fn bone_or_root(root: Vec4, bone: u32, h: &mut dyn ObjHost) -> Vec4 {
    h.bone_position(bone).unwrap_or(root)
}

/// The fields `0x004FEDE0` touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TeleportObj {
    /// `+0x4A0`: the object's mode.
    pub mode_4a0: u32,
    /// `+0x1048`.
    pub w1048: u32,
    /// `+0x50`: velocity.
    pub velocity: Vec4,
    /// `+0x90`: angular velocity.
    pub angular: Vec4,
}

/// Original: 0x004FEDE0 (object: teleport request)
///
/// Only in mode 1: `+0x1048` = `arg`, velocity and angular velocity zero,
/// then the action request.
pub fn teleport_request(o: &mut TeleportObj, action: u32, arg: u32, h: &mut dyn ObjHost) {
    if o.mode_4a0 == 1 {
        o.w1048 = arg;
        o.velocity = Vec4::ZERO;
        o.angular = Vec4::ZERO;
        h.request(action);
    }
}

/// Original: 0x0051C090 (set two vec4 at `+0x120` / `+0x130`)
pub fn set_two_vec4(dst: &mut [Vec4; 2], a: Vec4, b: Vec4) {
    *dst = [a, b];
}

// ---------------------------------------------------------------------------
// Ba0120 (*inferred* owner, beside its stop)
// ---------------------------------------------------------------------------

/// The global flag words `0x0049CF50` clears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlobalFlags {
    /// `DAT_01BEA070`.
    pub g070: u32,
    /// `DAT_01BEA094`.
    pub g094: u32,
}

/// Original: 0x0049CF50 (`Ba0120`: clear its global flags)
///
/// `+0xD74` (u16) = 0, `DAT_01BEA070` bits 0x100000 / 0x80000 and
/// `DAT_01BEA094` bit 0x1000 cleared, `+0xD76` (byte) = 0.
pub fn ba0120_clear_flags(w_d74: &mut u16, b_d76: &mut u8, g: &mut GlobalFlags) {
    *w_d74 = 0;
    g.g070 &= !0x0010_0000;
    g.g070 &= !0x0008_0000;
    g.g094 &= !0x1000;
    *b_d76 = 0;
}

/// The `Ba0120` fields `0x0049CFA0` touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ba0120Stop {
    /// `+0xD74` (low byte): the motor ran.
    pub motor_d74: u8,
    /// `+0xD76`.
    pub b_d76: u8,
    /// `+0xD79`.
    pub b_d79: u8,
    /// `+0xF20`: the rider handle (non-zero = set).
    pub rider_f20: u32,
    /// `+0xF44`: the camera target handle.
    pub cam_f44: u32,
    /// `+0xF48`.
    pub w_f48: u32,
    /// `+0xF4C..+0xF54`.
    pub w_f4c: [u32; 3],
    /// `+0xF74`.
    pub w_f74: u32,
    /// `+0x7B0` is set (the voice object).
    pub has_voice_7b0: bool,
    /// `+0x324` (i16): the mesh count.
    pub mesh_count_324: i16,
}

/// Engine calls of `0x0049CFA0`.
pub trait Ba0120Host {
    /// The rider (`0x00A7C8A0` of `+0xF20`): its vtable `+0x1C`, then its
    /// `+0x364` bit 0x100000 cleared.
    fn rider_detach(&mut self);
    /// `0x008F03A0(0x8000000, 1)`.
    fn voice_flag(&mut self);
    /// The voice object's vtable `+0x108(1)`.
    fn voice_off(&mut self);
    /// Mesh table (`+0x320`) entry 2's `+0x118` bit 0 cleared (hide mesh 2).
    fn hide_mesh_2(&mut self);
    /// `0x009F8AE0(+0xF44)`: release the camera target.
    fn release_camera_target(&mut self, handle: u32);
    /// `0x00EAA6E0(frames, 0)`: stop the effects.
    fn stop_effects(&mut self, frames: f32);
    /// `0x00A12210(3)` → `+0x98` = 0 when the bone exists.
    fn clear_bone3_98(&mut self);
    /// `0x00E5E0C0(name, this, -1, 0)`.
    fn play_se(&mut self, name: &str);
    /// `0x00DA9610`.
    fn da9610(&mut self);
}

/// Original: 0x0049CFA0 (`Ba0120`: stop)
pub fn ba0120_stop(s: &mut Ba0120Stop, h: &mut dyn Ba0120Host) {
    s.b_d79 = 0;
    if s.rider_f20 != 0 {
        h.rider_detach();
        s.w_f74 = 0;
    }
    if s.has_voice_7b0 {
        h.voice_flag();
    }
    if s.has_voice_7b0 {
        h.voice_flag();
        h.voice_off();
    }
    s.w_f48 = 0;
    if s.mesh_count_324 > 2 {
        h.hide_mesh_2();
    }
    h.release_camera_target(s.cam_f44);
    s.w_f4c = [0; 3];
    h.stop_effects(10.0);
    h.clear_bone3_98();
    if s.motor_d74 != 0 {
        h.play_se("ba0120_se_mov_motor_stop");
    }
    s.b_d76 = 0;
    h.da9610();
}

// ---------------------------------------------------------------------------
// BehaviorEmBase defaults
// ---------------------------------------------------------------------------

/// Original: 0x004ED830 (BehaviorEmBase vt+0x244: true unless motion flag
/// 0x21 (`0x00A8C760(0x21)`) is set)
pub fn em_base_244(motion_flag_21: bool) -> bool {
    !motion_flag_21
}

/// Original: 0x004ED890 (BehaviorEmBase vt+0x18C)
///
/// When vtable `+0x194` accepts: `+0xD84` = 1 and true.
pub fn em_base_18c(accepts_194: bool, w_d84: &mut u32) -> bool {
    if accepts_194 {
        *w_d84 = 1;
        true
    } else {
        false
    }
}

/// Original: 0x004ED900 (BehaviorEmBase vt+0x34C default)
///
/// The "SetWait not implemented" log (`0x00DD5650(DAT_0163FDC8, ..)`) with
/// the low 16 bits of the object id `+0x4B0`; returns the id it prints.
pub fn em_base_set_wait_log(id_4b0: u32) -> u32 {
    id_4b0 & 0xFFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    struct H(Vec<String>, Option<Vec4>);
    impl ObjHost for H {
        fn base_update(&mut self) {
            self.0.push("base".into());
        }
        fn step(&mut self, dt: f32) {
            self.0.push(format!("step {dt}"));
        }
        fn set_gravity_scale(&mut self, s: f32) {
            self.0.push(format!("grav {s}"));
        }
        fn request(&mut self, a: u32) {
            self.0.push(format!("req {a:#x}"));
        }
        fn b7e5d0(&mut self) {
            self.0.push("b7e5d0".into());
        }
        fn bone_position(&mut self, _b: u32) -> Option<Vec4> {
            self.1
        }
    }

    #[test]
    fn defaults_and_records() {
        let d = AttackDesc148::with_defaults([5; 0x3E]);
        assert_eq!((d.f140, d.w12c, d.w144, d.attacker), (0.01, -1, 0xB, None));
        let mut slot = Rec18::default();
        place_rec18(Some(&mut slot), &Rec18 { reference: 3, words: [1, 2, 3, 4, 5] });
        assert_eq!(slot.words[4], 5);
        place_rec18(None, &slot);
    }

    struct R(bool, Vec<Option<i32>>);
    impl AttachReleaseHost for R {
        fn object_present(&mut self) -> bool {
            self.0
        }
        fn clear_linked_flag(&mut self, b: Option<i32>) {
            self.1.push(b);
        }
    }

    #[test]
    fn attach_list_remove() {
        let rec = |key, bone| AttachRec50 { key, own_bone_10: bone, ..Default::default() };
        let mut l = vec![rec(1, -1), rec(2, 3), rec(3, -1)];
        let mut h = R(true, vec![]);
        assert!(attach_remove_by_id(Some(&mut l), 2, &mut h));
        assert!(!attach_remove_by_id(Some(&mut l), 9, &mut h));
        assert!(attach_remove_by_id(Some(&mut l), 1, &mut h));
        assert_eq!((l.len(), l[0].key, h.1.clone()), (1, 3, vec![Some(3), None]));
        let mut r = rec(4, 2);
        attach_release(&mut r, &mut R(false, vec![]));
        assert_eq!(r.key, 4);
    }

    #[test]
    fn ray_step_flips() {
        let mut r = RayStep { origin: Vec4::new(1.0, 1.0, 1.0, 1.0), dir: Vec4::new(1.0, 0.0, -2.0, 2.0) };
        r.step();
        assert_eq!(r.origin, Vec4::new(3.0, 1.0, -3.0, 5.0));
        assert_eq!(r.dir, Vec4::new(-1.0, 0.0, 2.0, -2.0));
    }

    #[test]
    fn helpers() {
        assert!(link_state_idle(2) && link_state_idle(-1) && !link_state_idle(0));
        let mut h = H(vec![], None);
        update_base_fixed(&mut h);
        step_gt11_hook(11, &mut h);
        step_gt11_hook(12, &mut h);
        let mut w = RestartWords { wb94: 0, w26d4: 7, w26d8: 0 };
        restart_gravity_1(&mut w, &mut h);
        assert_eq!(h.0, ["base", "step 0.016666668", "b7e5d0", "grav 1"]);
        assert_eq!(w, RestartWords { wb94: 0, w26d4: 0, w26d8: 1 });
        restart_flags(&mut w);
        assert_eq!(w.wb94, 1);
        let root = Vec4::new(1.0, 2.0, 3.0, 1.0);
        assert_eq!(bone_or_root(root, 4, &mut h), root);
        h.1 = Some(Vec4::ONE);
        assert_eq!(bone_or_root(root, 4, &mut h), Vec4::ONE);
        let mut t = TeleportObj { mode_4a0: 0, velocity: Vec4::ONE, ..Default::default() };
        teleport_request(&mut t, 2, 9, &mut h);
        assert_eq!(t.velocity, Vec4::ONE);
        t.mode_4a0 = 1;
        teleport_request(&mut t, 2, 9, &mut h);
        assert_eq!((t.w1048, t.velocity), (9, Vec4::ZERO));
        assert_eq!(h.0.last().unwrap(), "req 0x2");
    }

    #[test]
    fn ba0120_flags() {
        let (mut a, mut b) = (5u16, 1u8);
        let mut g = GlobalFlags { g070: 0x0018_0001, g094: 0x1001 };
        ba0120_clear_flags(&mut a, &mut b, &mut g);
        assert_eq!((a, b, g.g070, g.g094), (0, 0, 1, 1));
        assert!(em_base_244(false) && !em_base_244(true));
        let mut d84 = 0;
        assert!(em_base_18c(true, &mut d84) && d84 == 1);
        assert_eq!(em_base_set_wait_log(0x2_0091), 0x91);
    }
}
