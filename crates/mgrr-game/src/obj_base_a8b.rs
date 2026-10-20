//! `Behavior` (`cObj`) members in 0x00A8B0F0..0x00A8FB10 (`Blade engine:
//! Object base`): the attach record and request, the motion-blend and hit
//! info defaults, the default (empty / zero) vtable slots, the physics
//! proxy / body / collision-work wrappers, the saved physics state, the
//! effect controllers, navigation wrappers, cut requests, the look-at yaw
//! helpers, the ground move, the class-info lookup and the time-group queue.
//!
//! Only the fields these members touch are modelled, named by exe offset.
//! Unported engine calls come in as closures or the [`BehaviorVt`] trait.
#![allow(dead_code)]

use crate::camera_core::{mul, rot_x, rot_y, rot_z, transform_normal, translation, Mat, IDENTITY};
use bevy::prelude::Vec3;

// ---------------------------------------------------------------------------
// Default vtable slots (empty bodies / constant results)
// ---------------------------------------------------------------------------

/// The `Behavior` / `BehaviorAppBase` slots with an empty body or a constant
/// zero result.
pub mod defaults {
    /// Original: 0x00A8B840 (`Behavior` +0x58, empty).
    pub fn vt_58() {}
    /// Original: 0x00A8B850 (`Behavior` +0x5C, empty).
    pub fn vt_5c() {}
    /// Original: 0x00A8BF30 (`Behavior` +0xA4, empty).
    pub fn vt_a4() {}
    /// Original: 0x00A8FB00 (`Behavior` +0xA4 of a derived class, empty).
    pub fn vt_a4_b() {}
    /// Original: 0x00A8BF40 (`Behavior` +0xA8: 0).
    pub fn vt_a8() -> u32 {
        0
    }
    /// Original: 0x00A8BF50 (`Behavior` +0xAC: 0).
    pub fn vt_ac() -> u32 {
        0
    }
    /// Original: 0x00A8BF60 (`Behavior` +0xB0: 0).
    pub fn vt_b0() -> u32 {
        0
    }
    /// Original: 0x00A8C060 (`Behavior` +0xD8: 0).
    pub fn vt_d8() -> u32 {
        0
    }
    /// Original: 0x00A8C100 (`Behavior` +0xBC: 0).
    pub fn vt_bc(_a: u32) -> u32 {
        0
    }
    /// Original: 0x00A8C1F0 (+0xEC), 0x00A8C200 (+0xDC), 0x00A8C210 (+0xE0),
    /// 0x00A8C220 (+0xE4), 0x00A8C230 (+0xE8), 0x00A8C260 (+0x10C),
    /// 0x00A8CDA0 (+0x12C), 0x00A8CE80 (+0x134), 0x00A8F760 (+0xEC),
    /// 0x00A8F9A0 (+0x14C): 0.
    pub fn zero() -> u32 {
        0
    }
    /// Original: 0x00A8E730 (`Behavior` +0x2F0: byte 0).
    pub fn vt_2f0() -> u8 {
        0
    }
    /// Original: 0x00A8C250 (+0x108), 0x00A8C270 (+0x2D8), 0x00A8C280
    /// (+0x2DC), 0x00A8CE60 (+0x19C), 0x00A8CE70 (+0x1A4), 0x00A8CF20
    /// (+0x248), 0x00A8DA30 (+0xF4), 0x00A8F770 (+0x1B4): empty.
    pub fn empty() {}
}

// ---------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------

/// The 0x44-byte attach record built by `0x00A8B0F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttachReq {
    /// Word 0: kind.
    pub kind: u32,
    /// Words 1 / 2: the two handles (assigned from `0x00A7C7F0` through
    /// `0x00A7C940`).
    pub handles: [u32; 2],
    /// Words 3..5: the remaining arguments (word 4 is the target bone, -1 =
    /// the target itself).
    pub w3: u32,
    pub bone: i32,
    pub w5: i32,
    /// Words 8..0xF zeroed, word 0x10 zeroed.
    pub w8_f: [u32; 8],
    pub w10: u32,
}

impl AttachReq {
    /// Original: 0x00A8B0F0 (attach record). With `lock` the lock target
    /// (`0x00A7C800`, then `0x00A12210(bone)` for a bone) gets bit 2 of its
    /// +0xA2 flags (`flag_target(bone)` returns false when not found).
    /// The handle arguments of `0x00A7C7F0` are not visible in the decompile:
    /// `handle(i)` supplies handle i.
    pub fn new(
        kind: u32,
        lock: bool,
        w3: u32,
        bone: i32,
        w5: i32,
        mut handle: impl FnMut(usize) -> u32,
        flag_target: impl FnOnce(i32) -> bool,
    ) -> Self {
        let r = AttachReq { kind, handles: [handle(0), handle(1)], w3, bone, w5, w8_f: [0; 8], w10: 0 };
        if lock {
            flag_target(bone);
        }
        r
    }
}

/// The motion-blend work set up by `0x00A8B210` (offsets in the names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendWork {
    /// The three handles at the front (`0x00A7C930` x2, `0x00A7C950`).
    /// inferred: an empty handle is 0.
    pub handles: [u32; 3],
    pub id_08: i32,
    pub w0c: u32,
    pub w10: u32,
    pub rate_14: f32,
    pub w20: [u32; 3],
    pub w30: u32,
    pub w34: u32,
    pub angle_38: f32,
    pub w3c: u32,
    pub f40: f32,
    pub f44: f32,
    pub w48: u32,
    pub w4c: [u32; 3],
    pub id_58: i32,
    pub w5c: u32,
}

impl Default for BlendWork {
    /// Original: 0x00A8B210 (motion blend work defaults).
    fn default() -> Self {
        BlendWork {
            handles: [0; 3],
            id_08: -1,
            w0c: 0,
            w10: 0,
            rate_14: 0.5,
            w20: [0; 3],
            w30: 0,
            w34: 0,
            angle_38: std::f32::consts::PI,
            w3c: 0,
            f40: 0.8,
            f44: 0.4,
            w48: 1,
            w4c: [0; 3],
            id_58: -1,
            w5c: 0,
        }
    }
}

/// The hit info set up by `0x00A8F0E0` (offsets in the names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitInfo {
    /// Handles at +0 (`0x00A7C930`) and +0xC (`0x00A7C950`); inferred 0.
    pub handles: [u32; 2],
    pub id_04: i32,
    pub id_08: i32,
    pub w10: [u32; 3],
    pub scale_1c: f32,
    pub w20: [u32; 3],
    pub scale_2c: f32,
    pub f30: f32,
    pub w34: u32,
    pub w38: u32,
    pub timer_3c: f32,
    pub w40: u32,
    pub timer_44: f32,
    pub w48: u32,
    pub w4c: u32,
    pub w50: u32,
    pub w54: u32,
    pub w60: [u32; 3],
    pub scale_6c: f32,
    pub w70: [u32; 3],
    pub scale_7c: f32,
    pub id_80: i32,
    pub w84: u32,
    pub w88: u32,
    pub id_8c: i32,
}

impl Default for HitInfo {
    /// Original: 0x00A8F0E0 (hit info defaults).
    fn default() -> Self {
        HitInfo {
            handles: [0; 2],
            id_04: -1,
            id_08: -1,
            w10: [0; 3],
            scale_1c: 1.0,
            w20: [0; 3],
            scale_2c: 1.0,
            f30: 100.0,
            w34: 0,
            w38: 0,
            timer_3c: -1.0,
            w40: 1,
            timer_44: -1.0,
            w48: 0,
            w4c: 1,
            w50: 0,
            w54: 0,
            w60: [0; 3],
            scale_6c: 1.0,
            w70: [0; 3],
            scale_7c: 1.0,
            id_80: -1,
            w84: 0,
            w88: 0,
            id_8c: -1,
        }
    }
}

/// The cut-model class id written by `0x00A8CD20` and `0x00A8FAB0`.
pub const CUT_MODEL_CLASS: u32 = 0x4_2000;

/// Original: 0x00A8CD20 (`Behavior` +0x1B8): word 0 of each of the first
/// `n` 12-byte entries = 0x42000.
pub fn fill_cut_model_ids(entries: &mut [[u32; 3]], n: i32) {
    for e in entries.iter_mut().take(n.max(0) as usize) {
        e[0] = CUT_MODEL_CLASS;
    }
}

/// Original: 0x00A8FAB0 (`Behavior` +0x314): the record's +0x18 = 0x42000.
pub fn set_record_cut_class(w18: &mut u32) {
    *w18 = CUT_MODEL_CLASS;
}

/// Original: 0x00A8CD60: the material kind (`0x00A10040`) is 1 or 2.
pub fn is_material_1_or_2(kind: i32) -> bool {
    (kind as u32).wrapping_sub(1) < 2
}

/// Original: 0x00A8F420 (class info by object id): the range table
/// (`DAT_018A4F30`, 2 entries of `[lo, hi, info..]`), else the id table
/// (`DAT_018A1D70`, 0x317 entries keyed by word 0), else the class table
/// (`DAT_018A4EE0`, 4 entries keyed by `id & 0xF0000`), else the default
/// (`DAT_018A4F20`). Returns which table hit and the index.
pub fn class_info(id: u32, ranges: &[(i32, i32)], ids: &[u32], classes: &[u32]) -> ClassInfo {
    for (i, (lo, hi)) in ranges.iter().take(2).enumerate() {
        if *lo <= id as i32 && id as i32 <= *hi {
            return ClassInfo::Range(i);
        }
    }
    if let Some(i) = ids.iter().take(0x317).position(|&k| k == id) {
        return ClassInfo::Id(i);
    }
    if let Some(i) = classes.iter().take(4).position(|&k| k == id & 0xF_0000) {
        return ClassInfo::Class(i);
    }
    ClassInfo::Default
}

/// Which table [`class_info`] answered from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassInfo {
    /// The info after the `[lo, hi]` pair of range entry i (`+8`).
    Range(usize),
    Id(usize),
    Class(usize),
    Default,
}

/// The 128-entry time-group change queue of `0x00A8F590`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimeGroupQueue {
    /// +0xDC count (interlocked).
    pub count_dc: u32,
    /// +0xE0 entries: (object, group).
    pub entries: Vec<(u32, i32)>,
}

impl TimeGroupQueue {
    pub const CAP: u32 = 0x80;

    /// Original: 0x00A8F590 (queue a time-group change). 0 for no object;
    /// nothing when the object is already in the group (`+0x604`); full
    /// logs (`DAT_01664E84`) and answers 0. The counter keeps counting when
    /// full, as the exe's interlocked increment does.
    pub fn push(&mut self, obj: Option<(u32, i32)>, group: i32, log: impl FnOnce()) -> bool {
        let Some((obj, current)) = obj else { return false };
        if group != current {
            self.count_dc += 1;
            let slot = self.count_dc - 1;
            if slot >= Self::CAP {
                log();
                return false;
            }
            let slot = slot as usize;
            if self.entries.len() <= slot {
                self.entries.resize(slot + 1, (0, 0));
            }
            self.entries[slot] = (obj, group);
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Behavior fields and members
// ---------------------------------------------------------------------------

/// The collision work at +0x764 (the words read here).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CollWork {
    pub w104: u32,
    pub w10c: u32,
    pub w114: u32,
}

/// The navigation work at +0x7D8.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavWork {
    /// +0x810 route present.
    pub route_810: u32,
    /// +0x83C arrived.
    pub arrived_83c: u8,
    /// +0x840 / +0x864.
    pub w840: u32,
    pub speed_864: f32,
}

/// The `Behavior` fields used by this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BehA8 {
    /// +0x40 position (w) and +0x50 position used by the frame helpers.
    pub pos_40: [f32; 4],
    pub pos_50: [f32; 4],
    /// +0xB0 parent frame, +0xE0 its cleared vector, +0xF0 inverse.
    pub frame_b0: Mat,
    pub vec_e0: [f32; 3],
    pub inv_f0: Mat,
    /// +0x310, +0x370 cut boxes present, +0x330 bone-table word.
    pub w310: u32,
    pub cut_boxes_370: u32,
    pub w330: i32,
    /// +0x490 has parts.
    pub parts_490: u32,
    /// +0x570 saved flag and the saved physics words +0x574..+0x580.
    pub saved_570: u32,
    pub saved_574: u32,
    pub saved_578: u32,
    pub saved_57c: u32,
    pub saved_580: u32,
    /// +0x584 / +0x588 model work.
    pub work_584: u32,
    pub work_588: u32,
    /// +0x658 / +0x65C.
    pub w658: u32,
    pub w65c: u32,
    /// +0x694 / +0x6A4 vectors and +0x6B0 their flag.
    pub vec_694: [f32; 3],
    pub vec_6a4: [f32; 3],
    pub flag_6b0: u8,
    /// +0x6E0 target bone (-1 none).
    pub bone_6e0: i32,
    /// +0x730 / +0x734 counters.
    pub count_730: i32,
    pub count_734: i32,
    /// +0x760 time-group 5 value.
    pub tg5_760: u32,
    /// +0x764 collision work, +0x7B0 proxy, +0x7B4 body.
    pub coll_764: Option<CollWork>,
    pub proxy_7b0: bool,
    pub body_7b4: bool,
    /// +0x76C / +0x770 attached weapons (their +0xBD4 hidden word).
    pub weapons: [Option<u32>; 2],
    /// +0x784 motion rate.
    pub rate_784: f32,
    /// +0x788 hit-part list and +0x78C count.
    pub hit_parts_788: Vec<u32>,
    /// +0x790 `FlagsTrack` words.
    pub motion_flags_790: [u32; 2],
    /// +0x7CC sound work, +0x7D0 sound object.
    pub sound_7cc: u32,
    pub sound_7d0: u32,
    /// +0x7D8 nav work, +0x7DC re-plan countdown, +0x7E0 enabled.
    pub nav_7d8: Option<NavWork>,
    pub replan_7dc: i32,
    pub nav_on_7e0: u32,
    /// +0x7F0 nav goal, +0x800 nav speed.
    pub goal_7f0: [f32; 4],
    pub speed_800: f32,
    /// +0x848.
    pub w848: u8,
    /// +0x884 DRInfo work present (its hit points), +0xA68.
    pub drinfo_884: Option<f32>,
    pub w_a68: u8,
    /// +0x890 velocity.
    pub vel_890: [f32; 4],
    /// +0x8E0 look-at point, +0x8F4 its yaw.
    pub look_8e0: [f32; 4],
    pub look_yaw_8f4: f32,
}

/// The object's own vtable slots used by the saved-state restore.
pub trait BehaviorVt {
    fn vt_ec(&mut self) -> bool;
    fn vt_c8(&mut self, v: u32);
    fn vt_d4(&mut self, v: u32);
    fn vt_d0(&mut self, v: u32);
    fn vt_d8(&mut self, v: u32);
}

/// The proxy (+0x7B0) / body (+0x7B4) / collision work (+0x764) calls.
pub trait Physics {
    /// `0x008E6C60(on)` on the collision work.
    fn coll_enable(&mut self, on: u32);
    /// Proxy vfunc +0xDC(on).
    fn proxy_enable(&mut self, on: u32);
    /// `0x0091ACF0(on)` on the body.
    fn body_enable(&mut self, on: u32);
}

/// Inverse-frame transform of a point: `0x00A8E880`-family helpers turn it
/// by the upper 3x3 of +0xF0 and add its translation row (+0x120).
fn to_local(p: [f32; 4], inv: &Mat) -> Vec3 {
    transform_normal(Vec3::new(p[0], p[1], p[2]), inv) + translation(inv)
}

/// The engine's look-at angle: `atan2(dx, dz)` of `to - from` in the local
/// frame.
fn local_dxdz(from: [f32; 4], to: [f32; 4], inv: &Mat) -> (f32, f32) {
    let a = to_local(to, inv);
    let b = to_local(from, inv);
    (a.x - b.x, a.z - b.z)
}

/// The 1 mm threshold of the guarded yaw helpers (`DAT_0163DAFC`).
pub const YAW_EPS: f32 = 0.001;

fn guarded_yaw(dx: f32, dz: f32) -> f32 {
    if dx.abs() < YAW_EPS && dz.abs() < YAW_EPS {
        0.0
    } else {
        dx.atan2(dz)
    }
}

/// `0x00DDC1D0` order 4: Z, then X, then Y (each pre-multiplied), skipping
/// zero angles.
pub fn euler4(a: Vec3) -> Mat {
    let mut m = IDENTITY;
    if a.z != 0.0 {
        m = mul(&rot_z(a.z), &m);
    }
    if a.x != 0.0 {
        m = mul(&rot_x(a.x), &m);
    }
    if a.y != 0.0 {
        m = mul(&rot_y(a.y), &m);
    }
    m
}

impl BehA8 {
    /// Original: 0x00A8B6E0 (release the model work through
    /// `DAT_01BE9BF4` vfunc +0x10).
    pub fn release_model_work(&mut self, release: impl FnOnce(u32, u32)) {
        if self.work_584 != 0 {
            release(self.work_584, self.work_588);
        }
        self.work_588 = 0;
        self.work_584 = 0;
    }

    /// Original: 0x00A8B740 (attach the model's parts, `0x009FEB00`).
    pub fn attach_parts(&self, attach: impl FnOnce()) {
        if self.parts_490 != 0 {
            attach();
        }
    }

    /// Original: 0x00A8B760 (`Behavior` +0x240): each attached weapon is
    /// shown (`0x009F8460`) when `0x009FD040(arg)` answers, else its +0xBD4
    /// is set and it is hidden (`0x009F8470`).
    pub fn show_weapons(
        &self,
        visible: &mut dyn FnMut() -> bool,
        mut set_bd4: impl FnMut(u32),
        mut show: impl FnMut(u32, bool),
    ) {
        for w in self.weapons.iter().flatten() {
            if visible() {
                show(*w, true);
            } else {
                set_bd4(*w);
                show(*w, false);
            }
        }
    }

    /// Original: 0x00A8B7F0 (common update tail): vfunc +0x218; +0x730
    /// counts down while +0x734 < 1; the sound object is updated
    /// (`0x00D82990`) when both sound words are set.
    pub fn update_tail(&mut self, vt_218: impl FnOnce(), sound: impl FnOnce(u32)) {
        vt_218();
        if self.count_734 < 1 && 0 < self.count_730 {
            self.count_730 -= 1;
        }
        if self.sound_7cc != 0 && self.sound_7d0 != 0 {
            sound(self.sound_7d0);
        }
    }

    /// Original: 0x00A8BF70 (`Behavior` +0xC4): the transform goes to the
    /// proxy (`0x008F0F00`) and the body (`0x00917600`).
    pub fn set_transform(&self, proxy: impl FnOnce(), body: impl FnOnce()) {
        if self.proxy_7b0 {
            proxy();
        }
        if self.body_7b4 {
            body();
        }
    }

    /// Original: 0x00A8BFA0 (`Behavior` +0xC8 physics on / off).
    pub fn enable_physics(&self, on: u32, p: &mut dyn Physics) {
        if self.coll_764.is_some() {
            p.coll_enable(on);
        }
        if self.proxy_7b0 {
            p.proxy_enable(on);
        }
        if self.body_7b4 {
            p.body_enable(on);
        }
    }

    /// Original: 0x00A8FB10 (`BehaviorWeapon` +0xC8): as `0x00A8BFA0`, then
    /// the proxy's vfunc +0xDC again with the flag as 1 / 0.
    pub fn enable_physics_weapon(&self, on: u32, p: &mut dyn Physics) {
        self.enable_physics(on, p);
        if self.proxy_7b0 {
            p.proxy_enable((on != 0) as u32);
        }
    }

    /// Original: 0x00A8BFF0 (+0xCC) and 0x00A8F810 (+0x300): proxy vfunc
    /// +0xE4(a, b, 0) (set velocity).
    pub fn proxy_velocity(&self, f: impl FnOnce()) {
        if self.proxy_7b0 {
            f();
        }
    }

    /// Original: 0x00A8C420, 0x00A8F7E0 (+0x304): proxy vfunc +0xE0(a, b, 0,
    /// 0) (move); also 0x00A8C480 (`0x008F3C70`), 0x00A8C4B0 (`0x008F2B00`),
    /// 0x00A8C500 (`0x008F30E0`): one proxy call when there is a proxy.
    pub fn proxy_call(&self, f: impl FnOnce()) {
        if self.proxy_7b0 {
            f();
        }
    }

    /// Original: 0x00A8C020 (+0xD0, `0x008E0AE0`) and 0x00A8C040 (+0xD4,
    /// `0x008E0AF0`): one collision-work call when there is one.
    pub fn coll_call(&self, f: impl FnOnce()) {
        if self.coll_764.is_some() {
            f();
        }
    }

    /// Original: 0x00A8D9D0 (collision work grounded, `0x008E29F0`).
    pub fn grounded(&self, test: impl FnOnce() -> bool) -> bool {
        self.coll_764.is_some() && test()
    }

    /// Original: 0x00A8C090 (`Behavior` +0xB4): the position +0x50 by a
    /// matrix (rotation then translation).
    pub fn transform_pos(&mut self, m: &Mat) {
        let v = transform_normal(Vec3::new(self.pos_50[0], self.pos_50[1], self.pos_50[2]), m) + translation(m);
        self.pos_50[0] = v.x;
        self.pos_50[1] = v.y;
        self.pos_50[2] = v.z;
    }

    /// Original: 0x00A8C0C0 (`Behavior` +0xB8): parent frame × m, +0xE0
    /// cleared, the inverse kept at +0xF0 (`inverse` is `D3DXMatrixInverse`).
    pub fn mul_frame(&mut self, m: &Mat, inverse: impl FnOnce(&Mat) -> Mat) {
        self.frame_b0 = mul(&self.frame_b0, m);
        self.vec_e0 = [0.0; 3];
        self.inv_f0 = inverse(&self.frame_b0);
    }

    /// Original: 0x00A8C110 (`Behavior` +0xFC, also 0x00A8E790): save the
    /// physics state: +0x570 = 1; +0x574 / +0x578 the collision work's
    /// +0x114 / +0x10C (1 without one); +0x57C its +0x104 == 0 (1 without);
    /// +0x580 = 1.
    pub fn save_state(&mut self) {
        self.saved_570 = 1;
        match self.coll_764 {
            Some(c) => {
                self.saved_574 = c.w114;
                self.saved_57c = (c.w104 == 0) as u32;
                self.saved_578 = c.w10c;
            }
            None => {
                self.saved_574 = 1;
                self.saved_57c = 1;
                self.saved_578 = 1;
            }
        }
        self.saved_580 = 1;
    }

    /// Original: 0x00A8C180 (`Behavior` +0x100, also 0x00A8E7A0): when
    /// vfunc +0xEC answers, re-apply the saved words through +0xC8, +0xD4,
    /// +0xD0, +0xD8; +0x570 = 0.
    pub fn restore_state(&mut self, vt: &mut dyn BehaviorVt) {
        if vt.vt_ec() {
            vt.vt_c8(self.saved_574);
            vt.vt_d4(self.saved_57c);
            vt.vt_d0(self.saved_578);
            vt.vt_d8(self.saved_580);
        }
        self.saved_570 = 0;
    }

    /// Original: 0x00A8C240 (saved-state flag +0x570).
    pub fn saved(&self) -> u32 {
        self.saved_570
    }

    /// Original: 0x00A8E7B0 (`BehaviorAppBase` +0xDC): the collision
    /// work's +0x114 (0 without one).
    pub fn coll_114(&self) -> u32 {
        self.coll_764.map_or(0, |c| c.w114)
    }

    /// Original: 0x00A8E7D0 (`BehaviorAppBase` +0xE0): its +0x10C.
    pub fn coll_10c(&self) -> u32 {
        self.coll_764.map_or(0, |c| c.w10c)
    }

    /// Original: 0x00A8E7F0 (`BehaviorAppBase` +0xE4): its +0x104 == 0
    /// (false without one).
    pub fn coll_104_clear(&self) -> bool {
        self.coll_764.map_or(false, |c| c.w104 == 0)
    }

    /// Original: 0x00A8F710 (`Behavior` +0xDC): the proxy flags (vfunc
    /// +0xEC) or'ed with the body's (`0x00916970`).
    pub fn physics_flags(&self, proxy: impl FnOnce() -> u32, body: impl FnOnce() -> u32) -> u32 {
        let p = if self.proxy_7b0 { proxy() } else { 0 };
        if self.body_7b4 {
            body() | p
        } else {
            p
        }
    }

    /// Original: 0x00A8C2E0 (create the sound work +0x7CC: a 4-byte
    /// allocation from `DAT_01B7BD48`, `0x00D82640`), then `0x00D82F40`.
    pub fn create_sound_work(&mut self, alloc: impl FnOnce() -> Option<u32>, after: impl FnOnce()) {
        self.sound_7cc = alloc().unwrap_or(0);
        after();
    }

    /// Original: 0x00A8C720 (append a (u16, u16) pair to the hit-part list
    /// +0x788; no bound check in the exe).
    pub fn push_hit_part(&mut self, a: u16, b: u16) {
        self.hit_parts_788.push(u32::from(a) | (u32::from(b) << 16));
    }

    /// Original: 0x00A8C760 (motion flag test: bit n of the two
    /// `FlagsTrack` words +0x790; false for n >= 64).
    pub fn motion_flag(&self, n: u32) -> bool {
        let w = (n >> 5) as usize;
        if w > 1 {
            return false;
        }
        self.motion_flags_790[w] & (1 << (n & 31)) != 0
    }

    /// Original: 0x00A8CF00 (`Behavior` +0x164): +0x658 set and +0x65C clear.
    pub fn w658_only(&self) -> bool {
        self.w658 != 0 && self.w65c == 0
    }

    /// Original: 0x00A8D230 (target position: +0x40, or the position +0x40
    /// of the object at bone +0x6E0 when that resolves via `0x00A12210`).
    pub fn target_pos(&self, at_bone: impl FnOnce(i32) -> Option<[f32; 4]>) -> [f32; 4] {
        if self.bone_6e0 != -1 {
            if let Some(p) = at_bone(self.bone_6e0) {
                return p;
            }
        }
        self.pos_40
    }

    /// Original: 0x00A8D280 (+0x760 = `0x00A4AED0(5)`: the manager counter `+0xD8`
    /// before an interlocked add of 5; past 0xFFFFFFFE it restarts at 0x10).
    pub fn read_tg5(&mut self, value: impl FnOnce(u32) -> u32) {
        self.tg5_760 = value(5);
    }

    // --- navigation ---

    /// Original: 0x00A8D330 (move request): goal +0x7F0, then `0x00C6C950`.
    pub fn nav_request(&mut self, goal: [f32; 4], req: impl FnOnce() -> u32) -> u32 {
        self.goal_7f0 = goal;
        if self.nav_7d8.is_some() {
            req()
        } else {
            0
        }
    }

    /// Original: 0x00A8D380 (arrived flag +0x83C).
    pub fn nav_arrived(&self) -> bool {
        self.nav_7d8.map_or(false, |n| n.arrived_83c != 0)
    }

    /// Original: 0x00A8D3D0 (point reachable, `0x00C68A70`).
    pub fn nav_reachable(&self, f: impl FnOnce() -> bool) -> bool {
        self.nav_7d8.is_some() && f()
    }

    /// Original: 0x00A8D400 (next point, `0x00C6B9B0(out, 0)`, when a route
    /// exists).
    pub fn nav_next(&self, f: impl FnOnce() -> u32) -> u32 {
        match self.nav_7d8 {
            Some(n) if n.route_810 != 0 => f(),
            _ => 0,
        }
    }

    /// Original: 0x00A8D560 (nav work +0x840 = v).
    pub fn nav_set_840(&mut self, v: u32) {
        if let Some(n) = &mut self.nav_7d8 {
            n.w840 = v;
        }
    }

    /// Original: 0x00A8D580 (nav speed +0x800 and the work's +0x864).
    pub fn nav_speed(&mut self, v: f32) {
        self.speed_800 = v;
        if let Some(n) = &mut self.nav_7d8 {
            n.speed_864 = v;
        }
    }

    /// Original: 0x00A8D640 (nav step `0x00C68B80`; every 10 calls a
    /// re-plan from the position, `0x00C70CA0(+0x40)`).
    pub fn nav_step(&mut self, step: impl FnOnce() -> bool, replan: impl FnOnce([f32; 4])) -> bool {
        if self.nav_7d8.is_none() || self.nav_on_7e0 == 0 {
            return false;
        }
        let r = step();
        self.replan_7dc -= 1;
        if self.replan_7dc < 1 {
            self.replan_7dc = 10;
            replan(self.pos_40);
        }
        r
    }

    /// Original: 0x00A8E4D0 (the two vectors +0x694 / +0x6A4, flag +0x6B0).
    pub fn set_vec_pair(&mut self, a: [f32; 3], b: [f32; 3]) {
        self.vec_694 = a;
        self.vec_6a4 = b;
        self.flag_6b0 = 1;
    }

    /// Original: 0x00A8E700 (`Behavior` +0x2E4): +0x848 = 1.
    pub fn set_848(&mut self) {
        self.w848 = 1;
    }

    /// Original: 0x00A8E710 (`Behavior` +0x110): +0x310 = v.
    pub fn set_310(&mut self, v: u32) {
        self.w310 = v;
    }

    /// Original: 0x00A8E720 (+0x784 motion rate = v).
    pub fn set_rate(&mut self, v: f32) {
        self.rate_784 = v;
    }

    /// Original: 0x00A8FAC0 (`Behavior` +0x2F4): +0xA68 = 1.
    pub fn set_a68(&mut self) {
        self.w_a68 = 1;
    }

    /// Original: 0x00A8FAD0 (`Behavior` +0x2F0): +0xA68 when the DRInfo
    /// work's hit points (`0x00928DE0`) are spent (<= `PTR_0163B564` = 0.0);
    /// else 0.
    pub fn dr_spent(&self) -> u8 {
        match self.drinfo_884 {
            Some(hp) if hp <= 0.0 => self.w_a68,
            _ => 0,
        }
    }

    // --- look-at ---

    /// Original: 0x00A8E880 (look-at point): stores the point at +0x8E0
    /// and its yaw from the object (+0x50) in the parent frame at +0x8F4
    /// (no near test).
    pub fn look_at(&mut self, p: [f32; 4]) {
        let (dx, dz) = local_dxdz(self.pos_50, p, &self.inv_f0);
        self.look_yaw_8f4 = dx.atan2(dz);
        self.look_8e0 = p;
    }

    /// Original: 0x00A8E960 (look-at yaw +0x8F4 = v).
    pub fn set_look_yaw(&mut self, v: f32) {
        self.look_yaw_8f4 = v;
    }

    /// Original: 0x00A8E9B0 (the look-at work at +0x8F0; offset only).
    pub const LOOK_WORK: u32 = 0x8F0;

    /// Original: 0x00A8E9C0 (yaw toward the stored look-at point; 0 within
    /// 1 mm on both axes).
    pub fn yaw_to_look(&self) -> f32 {
        let (dx, dz) = local_dxdz(self.pos_50, self.look_8e0, &self.inv_f0);
        guarded_yaw(dx, dz)
    }

    /// Original: 0x00A8ED10 (yaw of `a - b` in the parent frame; 0 within 1
    /// mm).
    pub fn yaw_between(&self, a: [f32; 4], b: [f32; 4]) -> f32 {
        let (dx, dz) = local_dxdz(b, a, &self.inv_f0);
        guarded_yaw(dx, dz)
    }

    /// Original: 0x00A8EB50 (angles toward a point): `[f1(dx), atan2(dx,
    /// dz), f2(dz)]` with dx / dz in the parent frame. `f1` / `f2` are the
    /// CRT x87 intrinsics `0x00FDC8B0` / `0x00FDC4E0` (not identified).
    pub fn angles_to(&self, p: [f32; 4], f1: impl FnOnce(f32) -> f32, f2: impl FnOnce(f32) -> f32) -> [f32; 3] {
        let (dx, dz) = local_dxdz(self.pos_50, p, &self.inv_f0);
        let a = f1(dx);
        [a, dx.atan2(dz), f2(dz)]
    }

    /// Original: 0x00A8DE10 (move by a local offset): the point (0, 0, dist)
    /// turned by the order-4 Euler (pitch, yaw, 0) and the parent frame
    /// +0xB0, plus the frame's translation, goes to vfunc +0x70.
    pub fn offset_point(&self, dist: f32, yaw: f32, pitch: f32) -> Vec3 {
        let m = mul(&mul(&euler4(Vec3::new(pitch, yaw, 0.0)), &IDENTITY), &self.frame_b0);
        transform_normal(Vec3::new(0.0, 0.0, dist), &m) + translation(&m)
    }

    /// Original: 0x00A8EF30 (`BehaviorAppBase` +0x320 ground move): the
    /// velocity +0x890 × dt × 60; rising (y > 0) → false; else the collision
    /// work steps it (`0x008E2740`, else `0x008EB310(v, dt)`), then
    /// `0x008E2760`.
    pub fn ground_move(
        &self,
        dt: f32,
        on_ground: impl FnOnce() -> bool,
        step: impl FnOnce([f32; 4], f32) -> bool,
        after: impl FnOnce(),
    ) -> bool {
        let k = dt * 60.0;
        let v = self.vel_890.map(|c| c * k);
        if 0.0 < v[1] {
            return false;
        }
        if !on_ground() && !step(v, dt) {
            return false;
        }
        after();
        true
    }
}

// ---------------------------------------------------------------------------
// Attach requests, effects, cut requests
// ---------------------------------------------------------------------------

/// Original: 0x00A8C5F0 (attach request, ~70 callers): with an attach list
/// holder (+0x7C4) a record (`0x00A8B0F0`, bone -1) goes to the list object's
/// vfunc +8 when the list exists.
pub fn attach_request(holder: Option<Option<&mut Vec<AttachReq>>>, rec: impl FnOnce(i32) -> AttachReq) {
    if let Some(list) = holder {
        let r = rec(-1);
        if let Some(l) = list {
            l.push(r);
        }
    }
}

/// Original: 0x00A8C640 (attach request at a bone): the bone index from
/// `0x00A07310(id)`, -1 when +0x330 is -0xE0.
pub fn attach_request_bone(
    holder: Option<Option<&mut Vec<AttachReq>>>,
    w330: i32,
    bone_of: impl FnOnce() -> i32,
    rec: impl FnOnce(i32) -> AttachReq,
) {
    if let Some(list) = holder {
        let bone = if w330 == -0xE0 { -1 } else { bone_of() };
        let r = rec(bone);
        if let Some(l) = list {
            l.push(r);
        }
    }
}

/// The effect-start record fields read by `0x00A8C8B0` / `0x00A8C930`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectReq {
    /// +0x110 effect id, +0x140 kind, +0x144 attach id (-1 = none).
    pub id_110: u32,
    pub kind_140: u32,
    pub attach_144: i32,
    /// +0x120 position, +0x130 rotation.
    pub pos_120: [f32; 4],
    pub rot_130: [f32; 4],
}

/// The attach notification (7 words) sent to +0x7A0 vfunc +8. Word 1
/// (attached start) or word 2 (start at a point) holds the target.
/// inferred: the word the exe leaves unset is 0.
pub fn effect_notification(r: &EffectReq, target: u32, at_point: bool) -> [u32; 7] {
    let mut n = [r.kind_140, 0, 0, r.id_110, r.attach_144 as u32, 0, 0];
    n[if at_point { 2 } else { 1 }] = target;
    n
}

/// Original: 0x00A8C8B0 (start an effect attached to the object) and
/// 0x00A8C930 (at a point, `at_point`): the notification when the record has
/// an attach id and there is a notifier (+0x7A0), then the start
/// (`0x00E00FB0(0x00E00260(target), id, rec)` / `0x00E010C0(target, id,
/// pos, rot, rec)`).
pub fn start_effect(
    notifier_7a0: bool,
    r: &EffectReq,
    target: u32,
    at_point: bool,
    notify: impl FnOnce([u32; 7]),
    start: impl FnOnce(),
) {
    if r.attach_144 != -1 && notifier_7a0 {
        notify(effect_notification(r, target, at_point));
    }
    start();
}

/// Original: 0x00A8C9B0 / 0x00A8CA50 (stop effects by id: `0x00EAA5B0` on
/// the controller array +0x79C when there is one).
pub fn stop_effects(controllers_79c: bool, stop: impl FnOnce()) {
    if controllers_79c {
        stop();
    }
}

/// Original: 0x00A8C890 (controller slot n address: +0x79C + n × 0xB0).
pub fn controller_slot(base_79c: u32, n: i32) -> u32 {
    (n as u32).wrapping_mul(0xB0).wrapping_add(base_79c)
}

/// Original: 0x00A8C7B0 (`cEspControler` destructor). Bit 1 of the flags:
/// array form (the count is the word before the array; elements destroyed
/// last to first); bit 0: free the memory. Each element runs `0x00EAA9B0`.
pub fn esp_controller_dtor(flags: u8, count: i32, mut dtor: impl FnMut(i32), free: impl FnOnce(bool)) {
    if flags & 2 == 0 {
        dtor(0);
        if flags & 1 != 0 {
            free(false);
        }
        return;
    }
    let mut i = count;
    loop {
        i -= 1;
        if i < 0 {
            break;
        }
        dtor(i);
    }
    if flags & 1 != 0 {
        free(true);
    }
}

/// The effect controllers at +0x798 / +0x79C / +0x7A0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectControllers {
    pub single_798: u32,
    /// +0x79C array and its count word (at -0x10).
    pub array_79c: u32,
    pub array_count: i32,
    pub notifier_7a0: u32,
}

impl EffectControllers {
    /// Original: 0x00A8C820 (free the effect controllers): the single one and
    /// the notifier by their deleting destructor (1); the array by its
    /// destructor (3), or plainly freed (`0x00DD4940`) when its count is 0.
    pub fn free(&mut self, mut delete: impl FnMut(u32, u32), mut free_raw: impl FnMut(u32)) {
        if self.single_798 != 0 {
            delete(self.single_798, 1);
            self.single_798 = 0;
        }
        if self.array_79c != 0 {
            if self.array_count == 0 {
                free_raw(self.array_79c.wrapping_sub(0x10));
            } else {
                delete(self.array_79c, 3);
            }
            self.array_79c = 0;
        }
        if self.notifier_7a0 != 0 {
            delete(self.notifier_7a0, 1);
            self.notifier_7a0 = 0;
        }
    }
}

/// Arguments of the cut request `0x00D8C550`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutArgs {
    pub radius: f32,
    pub angle: f32,
    pub mode: u32,
    pub w4: u32,
    pub by_player: u32,
}

/// Original: 0x00A8E5D0 (cut request from an attack record): the plane at
/// +0xA0 with the record's +0xE0 / +0xE4 (floats) and +0xEC / +0xF0 words;
/// `by_player` when the attacker (+0x14) is the player (`0x00C13920`
/// vfunc +0x28(0)).
pub fn cut_from_attack(attacker_14: u32, player: impl FnOnce() -> u32, e0: f32, e4: f32, ec: u32, f0: u32) -> CutArgs {
    let by_player = (attacker_14 != 0 && player() == attacker_14) as u32;
    CutArgs { radius: e0, angle: e4, mode: ec, w4: f0, by_player }
}

/// Original: 0x00A8E640 (full cut request): radius 2π, angle 300 (clamped
/// to 2π by `0x00D8B880`), mode 1, 0xF0, by the player, last arg 1.
pub const FULL_CUT: CutArgs = CutArgs { radius: 6.283_185_5, angle: 300.0, mode: 1, w4: 0xF0, by_player: 1 };

/// Original: 0x00A8E680 (cut request fallback): when the object has no cut
/// boxes (+0x370) or they miss the cutter (`0x00A1B0B0`), the cutter centre
/// (+0xD0) moves to the bone's position and its angle (+0xE4) opens to 2π.
pub fn cut_fallback(
    has_boxes_370: bool,
    boxes_hit: impl FnOnce() -> bool,
    bone_pos: impl FnOnce() -> Option<[f32; 3]>,
    centre_d0: &mut [f32; 3],
    angle_e4: &mut f32,
) {
    if has_boxes_370 && boxes_hit() {
        return;
    }
    if let Some(p) = bone_pos() {
        *centre_d0 = p;
    }
    *angle_e4 = 6.283_185_5;
}

/// Original: 0x00A8E2B0 (the player's +0x39E0 flag) and 0x00A8E520 (the
/// player's +0x341C timer > 0): `player` is `0x00C13920()` vfunc +0x28(0)
/// then `0x00A7C8A0`.
pub fn player_39e0(player: Option<u32>) -> bool {
    player.map_or(false, |v| v != 0)
}

/// Original: 0x00A8E520 (see [`player_39e0`]).
pub fn player_341c_running(timer: Option<f32>) -> bool {
    timer.map_or(false, |t| 0.0 < t)
}

/// Original: 0x00A8D980 (`Behavior` +0x21C: forward a hit). With a hit
/// (`a != 0`) the object's own vfunc +0x214(a, b, c), then the rider's.
/// The rider and its middle argument come from registers Ghidra does not
/// resolve; the caller passes them.
pub fn forward_hit(a: u32, own: impl FnOnce(), rider: Option<impl FnOnce()>) {
    if a != 0 {
        own();
        if let Some(r) = rider {
            r();
        }
    }
}

// ---------------------------------------------------------------------------
// One-call forwarders
// ---------------------------------------------------------------------------

/// Original: 0x00A8C370 (effect-attr call): the list +0x7A4 vfunc +8 fills
/// the value, `0x00D77200` makes the record, its +0x374 = the value, and it
/// is registered with `0x00D773C0()` vfunc +8.
pub fn effect_attr_call(arg: u32, list_vt8: impl FnOnce(&mut u32), make: impl FnOnce() -> u32, mut set_374: impl FnMut(u32, u32), register: impl FnOnce(u32)) {
    let mut v = arg;
    list_vt8(&mut v);
    let rec = make();
    set_374(rec, v);
    register(rec);
}

/// Original: 0x00A8CDB0 (`Behavior` +0x130: a 0x110-byte effect-attr request
/// from `DAT_01B7BD48`, built by `0x00D73030`; 0 when out of memory) and
/// 0x00A8C2E0's allocation: `alloc(size)` then `build`.
pub fn new_effect_attr(alloc: impl FnOnce(u32) -> bool, build: impl FnOnce() -> u32) -> u32 {
    if alloc(0x110) {
        build()
    } else {
        0
    }
}

/// Original: 0x00A8C6B0 (`0x008D7D70`), 0x00A8D2A0 (`0x00A4AF30(5)`, the
/// time-group 5 refresh), 0x00A8F030 (`0x00A7C950`, clear a handle),
/// 0x00A8F620 (`0x00C31470(1, arg)`), 0x00A8E830 / 0x00A8F7C0 (vfunc
/// +0x118), 0x00A8F9B0 (vfunc +0x16C(arg2, arg3)): a single forwarded call.
pub fn forward(f: impl FnOnce()) {
    f();
}

/// The work at +0x808 used by `0x00A8D6C0` .. `0x00A8D790`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work808 {
    /// +0xC fixed point, +0x18 fixed flag.
    pub point_0c: [f32; 3],
    pub fixed_18: u32,
}

/// Original: 0x00A8D6C0 (`0x00CA02E0(arg)` then `0x00C9DA60`) and
/// 0x00A8D710 (`0x00CA3140(arg, 1)`): one call when the work exists.
pub fn work808_call(w: Option<&Work808>, f: impl FnOnce()) {
    if w.is_some() {
        f();
    }
}

/// Original: 0x00A8D790 (the work's point: +0xC when fixed, else
/// `0x00CA03B0`); false without the work.
pub fn work808_point(w: Option<&Work808>, live: impl FnOnce() -> [f32; 3], out: &mut [f32; 3]) -> bool {
    let Some(w) = w else { return false };
    *out = if w.fixed_18 != 0 { w.point_0c } else { live() };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_and_hit_defaults() {
        let b = BlendWork::default();
        assert_eq!((b.rate_14, b.id_08, b.id_58, b.w48), (0.5, -1, -1, 1));
        assert_eq!((b.f40, b.f44), (0.8, 0.4));
        let h = HitInfo::default();
        assert_eq!((h.f30, h.timer_3c, h.timer_44, h.id_8c, h.w40, h.w4c), (100.0, -1.0, -1.0, -1, 1, 1));
    }

    #[test]
    fn save_restore() {
        struct V(Vec<(u8, u32)>, bool);
        impl BehaviorVt for V {
            fn vt_ec(&mut self) -> bool {
                self.1
            }
            fn vt_c8(&mut self, v: u32) {
                self.0.push((0xC8, v));
            }
            fn vt_d4(&mut self, v: u32) {
                self.0.push((0xD4, v));
            }
            fn vt_d0(&mut self, v: u32) {
                self.0.push((0xD0, v));
            }
            fn vt_d8(&mut self, v: u32) {
                self.0.push((0xD8, v));
            }
        }
        let mut b = BehA8 { coll_764: Some(CollWork { w104: 0, w10c: 7, w114: 9 }), ..Default::default() };
        b.save_state();
        assert_eq!((b.saved_570, b.saved_574, b.saved_578, b.saved_57c, b.saved_580), (1, 9, 7, 1, 1));
        let mut v = V(vec![], true);
        b.restore_state(&mut v);
        assert_eq!(v.0, [(0xC8, 9), (0xD4, 1), (0xD0, 7), (0xD8, 1)]);
        assert_eq!(b.saved(), 0);
        let mut b = BehA8::default();
        b.save_state();
        assert_eq!((b.saved_574, b.saved_578, b.saved_57c), (1, 1, 1));
        assert!(!b.coll_104_clear());
    }

    #[test]
    fn motion_flags_and_hit_parts() {
        let mut b = BehA8 { motion_flags_790: [1 << 3, 1 << 1], ..Default::default() };
        assert!(b.motion_flag(3));
        assert!(b.motion_flag(33));
        assert!(!b.motion_flag(4));
        assert!(!b.motion_flag(64));
        b.push_hit_part(2, 5);
        assert_eq!(b.hit_parts_788, [0x0005_0002]);
    }

    #[test]
    fn tail_counts_down() {
        let mut b = BehA8 { count_730: 2, count_734: 0, sound_7cc: 1, sound_7d0: 5, ..Default::default() };
        let mut snd = 0;
        b.update_tail(|| {}, |s| snd = s);
        assert_eq!((b.count_730, snd), (1, 5));
        b.count_734 = 1;
        b.update_tail(|| {}, |_| {});
        assert_eq!(b.count_730, 1);
    }

    #[test]
    fn nav_step_replans_every_ten() {
        let mut b = BehA8 { nav_7d8: Some(NavWork::default()), nav_on_7e0: 1, replan_7dc: 1, ..Default::default() };
        let mut n = 0;
        assert!(b.nav_step(|| true, |_| n += 1));
        assert_eq!((n, b.replan_7dc), (1, 10));
        for _ in 0..9 {
            b.nav_step(|| false, |_| n += 1);
        }
        assert_eq!(n, 1);
        b.nav_step(|| false, |_| n += 1);
        assert_eq!(n, 2);
        b.nav_on_7e0 = 0;
        assert!(!b.nav_step(|| true, |_| panic!()));
    }

    #[test]
    fn look_at_yaw() {
        let mut b = BehA8 { inv_f0: IDENTITY, ..Default::default() };
        b.look_at([1.0, 0.0, 1.0, 0.0]);
        assert!((b.look_yaw_8f4 - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        assert!((b.yaw_to_look() - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        b.look_8e0 = [0.0005, 0.0, -0.0005, 0.0];
        assert_eq!(b.yaw_to_look(), 0.0);
        assert!((b.yaw_between([0.0, 0.0, -1.0, 0.0], [0.0; 4]) - std::f32::consts::PI).abs() < 1e-6);
    }

    #[test]
    fn offset_point_forward() {
        let mut b = BehA8 { frame_b0: IDENTITY, ..Default::default() };
        b.frame_b0[12] = 10.0;
        let p = b.offset_point(2.0, 0.0, 0.0);
        assert!((p - Vec3::new(10.0, 0.0, 2.0)).length() < 1e-6);
        let p = b.offset_point(2.0, std::f32::consts::FRAC_PI_2, 0.0);
        assert!((p - Vec3::new(12.0, 0.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn ground_move_rules() {
        let b = BehA8 { vel_890: [0.0, 1.0, 0.0, 0.0], ..Default::default() };
        assert!(!b.ground_move(1.0, || true, |_, _| true, || panic!()));
        let b = BehA8 { vel_890: [1.0, -1.0, 0.0, 0.0], ..Default::default() };
        let mut seen = [0.0; 4];
        assert!(b.ground_move(0.5, || false, |v, _| { seen = v; true }, || {}));
        assert_eq!(seen, [30.0, -30.0, 0.0, 0.0]);
        assert!(!b.ground_move(0.5, || false, |_, _| false, || panic!()));
    }

    #[test]
    fn dr_spent_and_class_info() {
        let mut b = BehA8 { drinfo_884: Some(0.0), w_a68: 1, ..Default::default() };
        assert_eq!(b.dr_spent(), 1);
        b.drinfo_884 = Some(1.0);
        assert_eq!(b.dr_spent(), 0);
        b.drinfo_884 = Some(f32::NAN);
        assert_eq!(b.dr_spent(), 0);
        let r = [(0x41000, 0x41008), (0x50000, 0x50010)];
        assert_eq!(class_info(0x41004, &r, &[], &[]), ClassInfo::Range(0));
        assert_eq!(class_info(0x20010, &r, &[1, 0x20010], &[]), ClassInfo::Id(1));
        assert_eq!(class_info(0x20011, &r, &[1], &[0x10000, 0x20000]), ClassInfo::Class(1));
        assert_eq!(class_info(0x90000, &r, &[], &[]), ClassInfo::Default);
    }

    #[test]
    fn time_group_queue() {
        let mut q = TimeGroupQueue::default();
        assert!(!q.push(None, 1, || panic!()));
        assert!(q.push(Some((7, 1)), 1, || panic!()));
        assert_eq!(q.count_dc, 0);
        assert!(q.push(Some((7, 0)), 1, || panic!()));
        assert_eq!(q.entries, [(7, 1)]);
        q.count_dc = 0x80;
        let mut full = false;
        assert!(!q.push(Some((8, 0)), 2, || full = true));
        assert!(full);
    }

    #[test]
    fn effects() {
        let r = EffectReq { id_110: 3, kind_140: 4, attach_144: 9, ..Default::default() };
        assert_eq!(effect_notification(&r, 77, false), [4, 77, 0, 3, 9, 0, 0]);
        assert_eq!(effect_notification(&r, 77, true), [4, 0, 77, 3, 9, 0, 0]);
        assert_eq!(controller_slot(0x1000, 2), 0x1160);
        let mut order = vec![];
        esp_controller_dtor(3, 3, |i| order.push(i), |arr| assert!(arr));
        assert_eq!(order, [2, 1, 0]);
        let mut c = EffectControllers { single_798: 1, array_79c: 0x100, array_count: 0, notifier_7a0: 2 };
        let mut raw = 0;
        c.free(|_, _| {}, |p| raw = p);
        assert_eq!((raw, c), (0xF0, EffectControllers::default()));
    }

    #[test]
    fn cut_requests() {
        let a = cut_from_attack(5, || 5, 1.0, 2.0, 3, 4);
        assert_eq!(a.by_player, 1);
        assert_eq!(cut_from_attack(0, || 0, 1.0, 2.0, 3, 4).by_player, 0);
        let mut c = [0.0; 3];
        let mut ang = 1.0;
        cut_fallback(true, || false, || Some([1.0, 2.0, 3.0]), &mut c, &mut ang);
        assert_eq!((c, ang), ([1.0, 2.0, 3.0], 6.283_185_5));
        let mut ang = 1.0;
        cut_fallback(true, || true, || panic!(), &mut c, &mut ang);
        assert_eq!(ang, 1.0);
        let mut e = [[0u32; 3]; 3];
        fill_cut_model_ids(&mut e, 2);
        assert_eq!((e[0][0], e[1][0], e[2][0]), (0x42000, 0x42000, 0));
        assert!(is_material_1_or_2(2) && !is_material_1_or_2(0) && !is_material_1_or_2(3));
    }
}
