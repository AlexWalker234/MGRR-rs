//! The Zan list's per-target marker update (0x00C5B080): whether a target is
//! close enough for a marker, and the screen-space marker entry it appends.
//!
//! The bone-frame math (batch 13, from the `L:` listing: the stack is
//! realigned by `AND ESP, -16`, so offsets were tracked by hand from the
//! aligned frame) is [`frame_pos`]; the gates on the copied record, the owner
//! and the bone lookup (0x00A81330, 0x00A7C8A0, 0x00A12210) stay behind
//! [`MarkerUpdateHost::bone_matrix`].

use bevy::prelude::*;

use super::zan_list::{ZanTarget, ZanWord};
use crate::camera_core::{mul, rot_x, rot_y, rot_z, transform_normal, Mat, IDENTITY};
use crate::engine_math::{asin_clamped, euler_matrix};
use super::zan_marker::{marker_pos, MarkerHost};

/// The log line when the camera direction cannot be normalised
/// (`DAT_0163D0AC`, contents not read).
pub const ZERO_DIR_LOG: &str = "DAT_0163D0AC";

/// The 0x30-byte marker entry appended through 0x00C4B740 (initialised by
/// 0x00C28E20). Field order follows the stack block copied in; the byte
/// offsets inside the entry are unconfirmed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerEntry {
    /// The owner handle (copied with 0x00A7C960).
    pub owner: Option<Entity>,
    /// The target's bone (`+0x08`).
    pub bone: u32,
    /// The target id (`+0x8C`).
    pub id: u32,
    /// The marker position from [`marker_pos`].
    pub pos: Vec4,
    /// The target's `+0x38` word.
    pub state: u32,
    /// The on-screen length of the marker's size span.
    pub screen_len: f32,
    /// The cut-reach result (0x00C450D0).
    pub in_reach: bool,
    /// The target's `+0x4C` word.
    pub w4c: u32,
}

/// The engine side of the update.
pub trait MarkerUpdateHost {
    /// The target bone's world matrix (0x40 bytes from bone `+0x10`), or
    /// `None` when a gate on the copied record (its `+0x8C` id is −1, or the
    /// word read as `local_a0` is 0), the owner (0x00A81330 / 0x00A7C8A0) or
    /// the bone (0x00A12210) fails.
    fn bone_matrix(&mut self, t: &ZanTarget) -> Option<Mat>;
    /// 0x00A7C800: the player exists.
    fn player_present(&self) -> bool;
    /// The player's position (`obj+0x40`).
    fn player_pos(&self) -> Vec3;
    /// The object from `DAT_01BEA100` vt+0x28(0), when it resolves.
    fn ref_pos(&self) -> Option<Vec3>;
    /// `this+0xE8`: the default marker distance.
    fn default_reach(&self) -> f32;
    /// 0x00C450D0 on the target record (see `cut_reach::within_cut_reach`).
    fn in_cut_reach(&mut self, t: &ZanTarget) -> bool;
    /// 0x00B8C350 with the given distance.
    fn blade_request(&mut self, dist: f32);
    /// The list's word setters (0x00C529C0, 0x00C52850).
    fn set_word(&mut self, id: u32, w: ZanWord, v: u32);
    /// 0x00DA0880: the camera's position (`+0x00`), target (`+0x10`) and up
    /// (`+0x30`).
    fn camera(&self) -> (Vec3, Vec3, Vec3);
    /// 0x00DA0730(.., 1.0): the camera axis (4 lanes).
    fn camera_axis(&self) -> Vec4;
    /// 0x00D9FA80: project to the screen.
    fn project(&self, p: Vec4) -> Vec4;
    fn log(&mut self, s: &str);
    /// 0x00C4B740: append when the list has room (count < capacity).
    fn append(&mut self, e: MarkerEntry);
}

/// The Euler angles the update reads off a matrix (exe quirks kept: x and
/// the asin of y both divide by the third row's length, z divides each
/// operand by its own row's length).
fn euler_of(m: &Mat) -> Vec3 {
    let r0 = Vec3::new(m[0], m[1], m[2]).length();
    let r1 = Vec3::new(m[4], m[5], m[6]).length();
    let r2 = Vec3::new(m[8], m[9], m[10]).length();
    let y = asin_clamped(-(m[2] / r2));
    let x = (m[6] / r2).atan2(m[10] / r2);
    let z = (m[1] / r1).atan2(m[0] / r0);
    Vec3::new(x, y, z)
}

/// The frame of a target: its world position and the angles of the bone
/// turned by the target's rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetFrame {
    /// The bone's translation plus the target offset along the bone's
    /// scale-free axes.
    pub pos: Vec4,
    /// The Euler angles of `Rx · Ry · Rz · bone` (copied beside the position
    /// into the stack block at `+0x1C0`; no reader traced).
    pub angles: Vec3,
}

/// The bone-frame part of the update: the bone's Euler angles (see
/// [`euler_of`]) rebuilt with 0x00DDC1D0 order 5 give its scale-free axes
/// (`D3DXVec3TransformNormal` of Z, X, Y); the position is the translation
/// row plus `offset.z · Z + offset.x · X + offset.y · Y`, summed in the
/// exe's order. Then an identity turned by `D3DXMatrixRotationZ` /
/// `Y` / `X` of the target's rotation (`+0x28` / `+0x24` / `+0x20`, each
/// skipped when 0; `out = R · out`) multiplies the bone (`R · bone`) and its
/// angles are read the same way (three more axis passes follow, whose
/// results the rest of the update does not read).
///
/// inferred: the axes' w lanes (stack never written by the 3-float
/// transforms) are taken as 0, so `pos.w` is the bone's `m33`.
///
/// Original: 0x00C5B080 (frame part)
pub fn frame_pos(bone: &Mat, t: &ZanTarget) -> TargetFrame {
    let e = euler_of(bone);
    let r = euler_matrix(e, 5);
    let zf = transform_normal(Vec3::Z, &r);
    let xf = transform_normal(Vec3::X, &r);
    let yf = transform_normal(Vec3::Y, &r);
    let o = t.offset;
    let lane = |i: usize, z: f32, x: f32, y: f32| ((z * o.z + bone[12 + i]) + x * o.x) + y * o.y;
    let pos = Vec4::new(lane(0, zf.x, xf.x, yf.x), lane(1, zf.y, xf.y, yf.y), lane(2, zf.z, xf.z, yf.z), lane(3, 0.0, 0.0, 0.0));
    let mut rot = IDENTITY;
    let rr = t.rotation;
    if rr.z != 0.0 {
        rot = mul(&rot_z(rr.z), &rot);
    }
    if rr.y != 0.0 {
        rot = mul(&rot_y(rr.y), &rot);
    }
    if rr.x != 0.0 {
        rot = mul(&rot_x(rr.x), &rot);
    }
    let turned = mul(&rot, bone);
    TargetFrame { pos, angles: euler_of(&turned) }
}

/// The distance limit: the target's own (`+0x44` as a float) when positive,
/// else the list's default.
fn reach_of(t: &ZanTarget, default: f32) -> f32 {
    let own = f32::from_bits(t.words[1]);
    if own > 0.0 { own } else { default }
}

/// The perpendicular the marker size is measured along: `up × dir` of the
/// camera (dir normalised; a degenerate dir logs and uses +Y); the camera
/// axis when position and target coincide.
fn side_axis(host: &mut dyn MarkerUpdateHost) -> Vec4 {
    let (pos, target, up) = host.camera();
    let mut side = host.camera_axis();
    let mut d = target - pos;
    if d != Vec3::ZERO {
        let len2 = d.length_squared();
        if len2 > 0.0 {
            d /= len2.sqrt();
        } else {
            host.log(ZERO_DIR_LOG);
            d = Vec3::Y;
        }
        let c = up.cross(d);
        side = c.extend(side.w);
    }
    side
}

/// Update target `id` (a copy of its record, 0x00C518C0): when its world
/// position resolves and the player exists, measure the distance to the
/// `DAT_01BEA100` object if it resolves, else to the player. When `forced`
/// or within [`reach_of`]: record the cut-reach result (word `+0x50`; a hit
/// with the reference object also requests the blade at 1.2 × the
/// distance), set word `+0x48` to 5.0, find the marker position
/// ([`marker_pos`], starting from the world position), measure the screen
/// length of `size · 0.01` either side along [`side_axis`] and append the
/// marker entry.
///
/// Unconfirmed: with the reference object the decompile subtracts its own
/// y from itself, so only x / z count; that is kept here.
///
/// Original: 0x00C5B080
pub fn update_marker(t: &ZanTarget, id: u32, forced: bool, host: &mut dyn MarkerUpdateHost, mh: &mut dyn MarkerHost) {
    let Some(bone) = host.bone_matrix(t) else { return };
    let world = frame_pos(&bone, t).pos;
    if !host.player_present() {
        return;
    }
    let r = host.ref_pos();
    let limit = reach_of(t, host.default_reach());
    let p = world.truncate();
    let dist = match r {
        Some(o) => Vec3::new(p.x - o.x, 0.0, p.z - o.z).length(),
        None => (p - host.player_pos()).length(),
    };
    if !forced && dist > limit {
        return;
    }
    let in_reach = host.in_cut_reach(t);
    if in_reach && r.is_some() {
        host.blade_request(dist * 1.2);
    }
    host.set_word(t.id, ZanWord::W50, in_reach as u32);
    host.set_word(id, ZanWord::W48, 5.0f32.to_bits());
    let mut pos = world;
    marker_pos(&mut pos, t.kind, mh);
    let span = side_axis(host) * (t.size * 0.01);
    let a = host.project(pos + span);
    let b = host.project(pos - span);
    let screen_len = (a - b).truncate().length();
    host.append(MarkerEntry {
        owner: t.owner,
        bone: t.bone,
        id: t.id,
        pos,
        state: t.state,
        screen_len,
        in_reach,
        w4c: t.w4c,
    });
}

#[cfg(test)]
mod tests {
    use super::super::zan_marker::PlaneFrames;
    use super::*;

    #[test]
    fn frame_pos_offsets_along_scale_free_axes() {
        // A bone turned 90° about Y, scaled 2, at (1, 2, 3).
        let mut bone = mul(&crate::camera_core::rot_y(std::f32::consts::FRAC_PI_2), &IDENTITY);
        for v in bone.iter_mut().take(12) {
            *v *= 2.0;
        }
        bone[12..16].copy_from_slice(&[1.0, 2.0, 3.0, 1.0]);
        let t = ZanTarget { offset: Vec3::new(0.0, 0.5, 1.0), rotation: Vec3::new(0.0, 0.0, 0.3), ..target() };
        let f = frame_pos(&bone, &t);
        // Offset (0, .5, 1) in bone space: z → world +x (unscaled), y up.
        assert!((f.pos - Vec4::new(2.0, 2.5, 3.0, 1.0)).length() < 1e-5, "{:?}", f.pos);
        assert!((f.angles.y - (std::f32::consts::FRAC_PI_2 - 0.3)).abs() < 1e-3, "{:?}", f.angles);
    }

    #[derive(Default)]
    struct H {
        world: Option<Vec4>,
        ref_pos: Option<Vec3>,
        reach_hit: bool,
        blade: Vec<f32>,
        words: Vec<(u32, ZanWord, u32)>,
        entries: Vec<MarkerEntry>,
        cam: (Vec3, Vec3, Vec3),
        logs: usize,
    }
    impl MarkerUpdateHost for H {
        fn bone_matrix(&mut self, _: &ZanTarget) -> Option<Mat> {
            self.world.map(|w| {
                let mut m = IDENTITY;
                m[12..16].copy_from_slice(&w.to_array());
                m
            })
        }
        fn player_present(&self) -> bool {
            true
        }
        fn player_pos(&self) -> Vec3 {
            Vec3::ZERO
        }
        fn ref_pos(&self) -> Option<Vec3> {
            self.ref_pos
        }
        fn default_reach(&self) -> f32 {
            10.0
        }
        fn in_cut_reach(&mut self, _: &ZanTarget) -> bool {
            self.reach_hit
        }
        fn blade_request(&mut self, d: f32) {
            self.blade.push(d);
        }
        fn set_word(&mut self, id: u32, w: ZanWord, v: u32) {
            self.words.push((id, w, v));
        }
        fn camera(&self) -> (Vec3, Vec3, Vec3) {
            self.cam
        }
        fn camera_axis(&self) -> Vec4 {
            Vec4::new(1.0, 0.0, 0.0, 0.0)
        }
        fn project(&self, p: Vec4) -> Vec4 {
            p * 2.0
        }
        fn log(&mut self, _: &str) {
            self.logs += 1;
        }
        fn append(&mut self, e: MarkerEntry) {
            self.entries.push(e);
        }
    }

    /// Marker host where nothing resolves, so `marker_pos` keeps `out`.
    struct M;
    impl MarkerHost for M {
        fn markers_off(&self) -> bool {
            true
        }
        fn owner_id(&mut self) -> Option<u32> {
            None
        }
        fn group_c_or_d(&self) -> bool {
            false
        }
        fn group_c(&self) -> bool {
            false
        }
        fn group_d(&self) -> bool {
            false
        }
        fn id_known(&self, _: u32) -> bool {
            false
        }
        fn plane_frames(&mut self) -> Option<PlaneFrames> {
            None
        }
        fn view_ray(&mut self) -> Option<Vec4> {
            None
        }
        fn view_ray_push(&mut self, _: f32) -> Option<Vec4> {
            None
        }
        fn raiden_pos(&mut self) -> Option<Vec4> {
            None
        }
    }

    fn target() -> ZanTarget {
        ZanTarget {
            owner: None,
            kind: 0,
            bone: 3,
            offset: Vec3::ZERO,
            rotation: Vec3::ZERO,
            size: 100.0,
            state: 7,
            timer: 0.0,
            words: [0; 5],
            w4c: 9,
            w60: [0; 4],
            id: 42,
        }
    }

    #[test]
    fn out_of_reach_skips_unless_forced() {
        let mut h = H { world: Some(Vec4::new(20.0, 0.0, 0.0, 1.0)), cam: (Vec3::ZERO, Vec3::Z, Vec3::Y), ..Default::default() };
        update_marker(&target(), 5, false, &mut h, &mut M);
        assert!(h.entries.is_empty() && h.words.is_empty());
        update_marker(&target(), 5, true, &mut h, &mut M);
        assert_eq!(h.entries.len(), 1);
        assert_eq!(h.words, vec![(42, ZanWord::W50, 0), (5, ZanWord::W48, 5.0f32.to_bits())]);
    }

    #[test]
    fn own_reach_and_ref_object() {
        let mut t = target();
        t.words[1] = 30.0f32.to_bits();
        // Reference object 25 away on x (y ignored): within the own reach.
        let mut h = H {
            world: Some(Vec4::new(25.0, 100.0, 0.0, 1.0)),
            ref_pos: Some(Vec3::ZERO),
            reach_hit: true,
            cam: (Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0), Vec3::Y),
            ..Default::default()
        };
        update_marker(&t, 5, false, &mut h, &mut M);
        assert_eq!(h.blade, vec![25.0 * 1.2]);
        let e = h.entries[0];
        // side = Y × Z = X, span = 1.0 each way, projected ×2 → length 4.
        assert_eq!(e.screen_len, 4.0);
        assert_eq!((e.id, e.bone, e.state, e.w4c, e.in_reach), (42, 3, 7, 9, true));
        assert_eq!(e.pos, Vec4::new(25.0, 100.0, 0.0, 1.0));
    }

    #[test]
    fn unresolved_frame_does_nothing() {
        let mut h = H::default();
        update_marker(&target(), 5, true, &mut h, &mut M);
        assert!(h.entries.is_empty());
    }
}
