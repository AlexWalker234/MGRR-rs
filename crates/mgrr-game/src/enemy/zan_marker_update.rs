//! The Zan list's per-target marker update (0x00C5B080): whether a target is
//! close enough for a marker, and the screen-space marker entry it appends.
//!
//! Partial: the bone-frame math that turns the target's offset into a world
//! position (Euler extraction through 0x00DDBAA0 / `fpatan`, Z/Y/X rotation
//! by the target's angles, three 0x00DDC1D0 + `D3DXVec3TransformNormal`
//! passes) is not decoded well enough from the stack-confused decompile; it
//! stays behind [`MarkerUpdateHost::frame_pos`], as do the gates on the
//! copied record (two words outside [`ZanTarget`]) and the owner / bone
//! lookups (0x00A81330, 0x00A7C8A0, 0x00A12210).
//!
//! Batch 13 trace of the frame math (x87 listing, the stack is realigned so
//! both the decompile and `x87sym.py` lose the D3DX matrix slots): the bone
//! matrix (0x40 bytes from bone `+0x10`) gives Euler angles x =
//! atan2(m12/|r2|, m22/|r2|), y = 0x00DDBAA0(−m02/|r2|), z = atan2(m01/|r1|,
//! m00/|r0|); three 0x00DDC1D0(.., 5) + TransformNormal passes; an identity
//! matrix turned by the target's Z / Y / X angles (D3DXMatrixRotationZ/Y/X,
//! each only when non-zero) and multiplied; a second Euler extraction and
//! three more passes; the position mixes the target offset with the result.
//! The operand order of the multiplies and which axis each pass yields are
//! not settled, so the host keeps [`MarkerUpdateHost::frame_pos`].

use bevy::prelude::*;

use super::zan_list::{ZanTarget, ZanWord};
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
    /// The target's world position (xyz + w lane), or `None` when a gate on
    /// the copied record, the owner or the bone frame fails.
    fn frame_pos(&mut self, t: &ZanTarget) -> Option<Vec4>;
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
    let Some(world) = host.frame_pos(t) else { return };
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
        fn frame_pos(&mut self, _: &ZanTarget) -> Option<Vec4> {
            self.world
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
