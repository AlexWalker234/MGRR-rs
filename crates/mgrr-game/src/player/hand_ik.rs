//! Raiden's left-hand IK (`Animation::HandIk` at `+0x3BF0`, constructor
//! `0x00E2CD70`, vtable `0x016CD2D0`): a two-bone solve that puts the left
//! hand on the sword's grip helper of the right hand (the two-handed Blade
//! Mode grip). Raiden's init `0x00C02660` registers it on the model
//! (`0x00E35AB0` → `0x00E33EB0`) with the parts `0xB` / `0xC` / `0xD` (left
//! upper arm, forearm, hand: `+0x3CE0..+0x3CE8`), sets its target bone to
//! `0x730` (`0x00E25400(0x00A12210(0x730))`: a child of the right hand, bone
//! 9) and fades it out at once (`0x00E25500(0)`). A second one at `+0x3CF0`
//! (parts 7 / 8 / 9, the right arm) gets no target bone (`EDI`), and the
//! solve needs one (`+0x80`), so it never runs.
//!
//! See `docs/blademode.md` ("Hand IK") for the users that fade it.

use bevy::math::{Mat4, Quat, Vec3};
use mgrr_anim::{Pose, Skeleton};

/// The parts the solve turns (upper arm, forearm, hand).
pub const BONES: [i16; 3] = [0xB, 0xC, 0xD];
/// The target bone (`0x00C02660`: `0x00A12210(0x730)`).
pub const TARGET: i16 = 0x730;
/// The elbow guide: the mid joint moved by this share of the hand's offset
/// to the target (`0x00E32520`, `_DAT_01646BC0` = 0.5 as a double).
pub const GUIDE: f32 = 0.5;
/// `ZangekiHold` (`0x00BE2410` / `0x00BE2560`): the fade-in delay (`+0x84`,
/// motion frames) after `ZangekiCut` / `Tate` / `Yoko` (states 0x31 / 0x45 /
/// 0x46), else 0.
pub const HOLD_DELAY: f32 = 5.0;
/// `ZangekiHold`'s fade-in length: `+0x8C` = 20 frames × `DAT_0163BB98`
/// (1/60).
pub const HOLD_FADE: f32 = 20.0 / 60.0;
/// The slash enters' fade-out (`0x00BD3AF0`: `DAT_0163CF70` = 1/30).
pub const SLASH_FADE: f32 = 1.0 / 30.0;
/// `ZangekiOnParts`' end (`0x00BFFF20` at `0x00C01418`): fade-out over 1.
pub const ON_PARTS_END_FADE: f32 = 1.0;
/// `0x00DE1080`'s "already aligned" bound (`DAT_016C4FB8`, a double).
const ARC_SAME: f32 = 0.999_99;

/// The weight fader at `+0xD0..+0xDC` (state, weight, elapsed, length).
/// States: 2 fading in, 3 in, 5 fading out, 6 out; 0 the constructor's
/// (weight 1); 1 / 4 are the negative-length requests (the update only
/// logs them).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fader {
    pub state: u8,
    pub weight: f32,
    pub elapsed: f32,
    pub length: f32,
}

impl Default for Fader {
    /// After Raiden's init: the constructor's (0, 1) faded out at once.
    fn default() -> Self {
        let mut f = Fader { state: 0, weight: 1.0, elapsed: 0.0, length: 0.0 };
        f.fade_out(0.0);
        f
    }
}

/// Original: 0x00E25450 (fade in), 0x00E25500 / 0x00E230E0 (fade out),
/// 0x00E2CDC0 (update), 0x00E22F60 / 0x00E22FD0 (steps).
impl Fader {
    /// `0x00E25450(len)`: 0 or less in at once (3, weight 1); else fade in
    /// over `len` (2), unless a fade-in already running ends sooner.
    pub fn fade_in(&mut self, len: f32) {
        if len < 0.0 {
            self.state = 1;
            return;
        }
        match self.state {
            0 => self.weight = 0.0,
            2 if self.length - self.elapsed <= len => return,
            _ => {}
        }
        if len <= 0.0 {
            self.state = 3;
            self.weight = 1.0;
        } else {
            self.state = 2;
            self.elapsed = 0.0;
            self.length = len;
        }
    }

    /// `0x00E230E0(len)` (through `0x00E25500`): 0 out at once (6, weight
    /// 0); else fade out over `len` (5), unless a fade-out already running
    /// ends sooner; nothing when already out.
    pub fn fade_out(&mut self, len: f32) {
        if len < 0.0 {
            self.state = 4;
            return;
        }
        match self.state {
            0 => self.weight = 1.0,
            5 if self.length - self.elapsed <= len => return,
            6 => return,
            _ => {}
        }
        if len > 0.0 {
            self.state = 5;
            self.elapsed = 0.0;
            self.length = len;
        } else {
            self.state = 6;
            self.weight = 0.0;
        }
    }

    /// `0x00E2CDC0(dt)`: a running fade moves the weight toward its end by
    /// `dt` over the time left.
    pub fn update(&mut self, dt: f32) {
        match self.state {
            2 => {
                self.weight = (self.weight + dt * (1.0 - self.weight) / (self.length - self.elapsed)).min(1.0);
                self.elapsed += dt;
                if self.length <= self.elapsed {
                    self.state = 3;
                    self.weight = 1.0;
                }
            }
            5 => {
                self.weight = (self.weight - dt * self.weight / (self.length - self.elapsed)).max(0.0);
                self.elapsed += dt;
                if self.length <= self.elapsed {
                    self.state = 6;
                    self.weight = 0.0;
                }
            }
            _ => {}
        }
    }
}

/// `0x00DE1080` (via `0x00DE13B0`): the shortest rotation taking `a` to `b`
/// (unit vectors). Above 0.99999 none; opposite: half a turn about a
/// perpendicular, `(0, z, −y)` of `a`, or `(−z, 0, x)` when that is under
/// 1e-5 long (*inferred*: the decompile's components are garbled).
pub fn arc(a: Vec3, b: Vec3) -> Quat {
    let d = a.dot(b);
    if d > ARC_SAME {
        return Quat::IDENTITY;
    }
    if d >= -ARC_SAME {
        let c = a.cross(b);
        let axis = if c.length_squared() <= 0.0 { Vec3::Y } else { c.normalize() };
        let s = ((1.0 - d) * 0.5).sqrt();
        return Quat::from_xyzw(axis.x * s, axis.y * s, axis.z * s, ((1.0 + d) * 0.5).sqrt());
    }
    let mut p = Vec3::new(0.0, a.z, -a.y);
    if p.length() < 1e-5 {
        p = Vec3::new(-a.z, 0.0, a.x);
    }
    let p = p.normalize_or(Vec3::Y);
    Quat::from_xyzw(p.x, p.y, p.z, 0.0)
}

/// The exe's normalise: a zero vector becomes (0, 1, 0) (`0x00DD5650`
/// warning, then the fallback).
fn unit(v: Vec3) -> Vec3 {
    if v.length_squared() > 0.0 {
        v.normalize()
    } else {
        Vec3::Y
    }
}

/// Model-space rotation of a bone matrix (scale dropped).
fn rot(m: &Mat4) -> Quat {
    let (_, r, _) = m.to_scale_rotation_translation();
    r
}

/// `0x00E32520` (vtable slot 5, the post-motion solve) on this frame's pose,
/// with the fader's weight. The exe works on the bones' world matrices and
/// rebuilds their local angles after (`0x00E30580`); here the same
/// rotations are found in model space and written back as local rotations.
///
/// With U / M / H the upper arm / forearm / hand positions and T the
/// target's matrix:
/// 1. the hand's rotation to the target's, `q_h = H⁻¹·T` (rotation only);
/// 2. the elbow guide `Q = M + 0.5·(T − H)`; `t = |T − U|`, `q = |Q − U|`,
///    the bend axis `n = |t × q|`; the shoulder angle from the bind lengths
///    `L1` / `L2` (`+0x54` / `+0x58`, measured at the init) and `D = |T − U|`,
///    `acos((D² + L1² − L2²) / (2·L1·D))` clamped; the upper arm turns by
///    the arc from its direction to `q`, then about `n` by that angle less
///    `acos(t·q)`;
/// 3. the forearm (from where that full turn puts the elbow, with its old
///    rotation) turns by the arc onto `T − elbow`;
/// 4. each turn is slerped from none by the weight (`D3DXQuaternionSlerp`),
///    the upper arm and forearm turned in model space about their joints,
///    the hand given `H·slerp(1, q_h, w)`.
///
/// `acos` takes clamped arguments here (the exe's would give NaN past ±1
/// through rounding; port guard).
///
/// Original: 0x00E32520 (HandIk solve), 0x00E25520 (init: lengths and
/// offsets), 0x00E25720 (restore the angles: the port rebuilds the pose
/// each frame).
pub fn solve(skeleton: &Skeleton, pose: &mut Pose, weight: f32) {
    if weight == 0.0 {
        return;
    }
    let idx = |id: i16| skeleton.index_of(id);
    let (Some(iu), Some(im), Some(ih), Some(it)) = (idx(BONES[0]), idx(BONES[1]), idx(BONES[2]), idx(TARGET)) else {
        return;
    };
    if pose.bones.len() < skeleton.len() {
        return;
    }
    let mut world = Vec::new();
    skeleton.world_matrices(pose, &mut world);
    let (wu, wm, wh, wt) = (world[iu], world[im], world[ih], world[it]);
    let (u, m, h, t) = (wu.w_axis.truncate(), wm.w_axis.truncate(), wh.w_axis.truncate(), wt.w_axis.truncate());
    let (ru, rm, rh, rt) = (rot(&wu), rot(&wm), rot(&wh), rot(&wt));
    // `+0x60` / `+0x70`: the forearm's and hand's offsets from their parents
    // (`0x00A06E70`); `+0x54` / `+0x58` the bone lengths.
    let mid_off = pose.bones[im].translation;
    let hand_off = pose.bones[ih].translation;
    let l1 = skeleton.bones[im].bind_local.length();
    let l2 = skeleton.bones[ih].bind_local.length();

    let a = unit(m - u);
    let q_hand = rh.inverse() * rt;
    let guide = m + (t - h) * GUIDE;
    let t_dir = unit(t - u);
    let q_dir = unit(guide - u);
    let n = unit(t_dir.cross(q_dir));
    let d = (t - u).length();
    let cos_a = ((d * d + l1 * l1 - l2 * l2) / ((l1 + l1) * d)).clamp(-1.0, 1.0);
    let ang = cos_a.acos() - q_dir.dot(t_dir).clamp(-1.0, 1.0).acos();
    // `D3DXQuaternionMultiply(arc, axis)`: the arc first.
    let q_upper = Quat::from_axis_angle(n, ang) * arc(a, q_dir);
    // The elbow after the full turn; the forearm's direction with its old
    // rotation (`0x00E32D89..0x00E32E0B`).
    let elbow = u + q_upper * ru * mid_off;
    let f_dir = unit(rm * hand_off);
    let q_fore = arc(f_dir, unit(t - elbow));

    let lerp = |q: Quat| Quat::IDENTITY.slerp(q, weight);
    let new_u = (lerp(q_upper) * ru).normalize();
    let new_m = (lerp(q_fore) * rm).normalize();
    let new_h = (rh * lerp(q_hand)).normalize();
    // Back to local rotations under the (unchanged) parent of the upper arm.
    let parent_u = skeleton.bones[iu].parent.map_or(Quat::IDENTITY, |p| rot(&world[p]));
    pose.bones[iu].rotation = (parent_u.inverse() * new_u).normalize();
    pose.bones[im].rotation = (new_u.inverse() * new_m).normalize();
    pose.bones[ih].rotation = (new_m.inverse() * new_h).normalize();
}

/// Raiden's hand IK: the fader and, for `ZangekiHold`, its once-per-entry
/// fade-in countdown (`+0x84`) and flag (`+0x88`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HandIk {
    pub fader: Fader,
}

impl HandIk {
    /// `0x00E2CDC0` then `0x00E32520`: the fade's step (`dt` in seconds:
    /// the callers' lengths are frames × 1/60; *inferred* the player's
    /// rate × 1/60 a frame), then the solve on the pose.
    pub fn apply(&mut self, skeleton: &Skeleton, pose: &mut Pose, dt: f32) {
        self.fader.update(dt);
        solve(skeleton, pose, self.fader.weight);
    }
}

/// `ZangekiHold`'s countdown (`+0x84`, frames) and flag (`+0x88`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HoldFade {
    pub countdown: f32,
    pub done: bool,
}

/// Original: 0x00BE2410 (ZangekiHold enter: `+0x84` / `+0x88` / `+0x8C`),
/// 0x00BE2560 (execute: `0x00BE2626..0x00BE2688`).
impl HoldFade {
    /// The enter: 5 frames after a slash state, else 0.
    pub fn enter(from_slash: bool) -> Self {
        HoldFade { countdown: if from_slash { HOLD_DELAY } else { 0.0 }, done: false }
    }

    /// The execute: the countdown less the motion's frame step; once it is
    /// below 0 (and not yet done) the IK fades in over 20 frames.
    pub fn tick(&mut self, step: f32, fader: &mut Fader) {
        self.countdown -= step;
        if !self.done && self.countdown < 0.0 {
            fader.fade_in(HOLD_FADE);
            self.done = true;
            self.countdown = 0.0;
        }
    }
}

/// The HandIk work's saved chain angles: `+0x14..+0x1C` the three chain
/// bones, `+0x20..+0x4C` their saved local angles (xyzw each), `+0x80` the
/// target bone, `+0xE0` "angles saved". Bones are indices into `angles`
/// (each bone's `+0x90..+0x9C`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HandIkSave {
    pub bones: [Option<usize>; 3],
    pub saved: [[f32; 4]; 3],
    pub target_80: u32,
    pub has_saved_e0: bool,
}

impl HandIkSave {
    /// Original: 0x00E25400 (set the target bone `+0x80`).
    pub fn set_target(&mut self, bone: u32) {
        self.target_80 = bone;
    }

    /// Original: 0x00E25720 (restore the angles): with saved angles, each
    /// present chain bone gets its saved angles back, then the flag clears.
    pub fn restore(&mut self, angles: &mut [[f32; 4]]) {
        if !self.has_saved_e0 {
            return;
        }
        for (b, s) in self.bones.iter().zip(self.saved.iter()) {
            if let Some(a) = b.and_then(|b| angles.get_mut(b)) {
                *a = *s;
            }
        }
        self.has_saved_e0 = false;
    }

    /// Original: 0x00E257C0 (an empty HandIk slot).
    pub fn nop(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_anim::SkeletonBone;

    #[test]
    fn fader_states() {
        let mut f = Fader::default();
        assert_eq!((f.state, f.weight), (6, 0.0));
        f.fade_in(0.0);
        assert_eq!((f.state, f.weight), (3, 1.0));
        f.fade_out(0.5);
        f.update(0.25);
        assert!((f.weight - 0.5).abs() < 1e-6);
        f.update(0.25);
        assert_eq!((f.state, f.weight), (6, 0.0));
        f.fade_in(1.0);
        f.update(0.5);
        assert!((f.weight - 0.5).abs() < 1e-6);
        // A longer request does not replace a shorter running fade-in.
        f.fade_in(2.0);
        assert_eq!(f.length, 1.0);
        let mut h = HoldFade::enter(true);
        let mut g = Fader::default();
        for _ in 0..5 {
            h.tick(1.0, &mut g);
        }
        assert_eq!(g.state, 6);
        h.tick(1.0, &mut g);
        assert_eq!(g.state, 2);
    }

    fn arm() -> (Skeleton, Pose) {
        let b = |id, parent, x: f32| SkeletonBone { id, parent, bind_local: Vec3::new(x, 0.0, 0.0), bind_world: Vec3::ZERO };
        let mut bones = vec![b(0xA, None, 0.0), b(0xB, Some(0), 0.2), b(0xC, Some(1), 0.26), b(0xD, Some(2), 0.29)];
        bones.push(SkeletonBone { id: 0x730, parent: None, bind_local: Vec3::new(0.3, -0.3, 0.2), bind_world: Vec3::ZERO });
        let s = Skeleton::from_bones(bones);
        let mut p = s.bind_pose();
        p.bones[4].rotation = Quat::from_rotation_z(0.7);
        (s, p)
    }

    #[test]
    fn reaches_the_target_at_full_weight() {
        let (s, mut p) = arm();
        solve(&s, &mut p, 1.0);
        let mut w = Vec::new();
        s.world_matrices(&p, &mut w);
        let hand = w[3].w_axis.truncate();
        assert!((hand - Vec3::new(0.3, -0.3, 0.2)).length() < 1e-3, "{hand:?}");
        assert!(rot(&w[3]).angle_between(Quat::from_rotation_z(0.7)) < 1e-3);
        // Weight 0 leaves the pose alone.
        let (s, mut p) = arm();
        let before = p.clone();
        solve(&s, &mut p, 0.0);
        assert_eq!(p.bones, before.bones);
    }

    #[test]
    fn hand_ik_restore_once() {
        let mut h = HandIkSave { bones: [Some(1), None, Some(0)], saved: [[1.0; 4], [2.0; 4], [3.0; 4]], target_80: 0, has_saved_e0: true };
        let mut a = [[0.0; 4]; 2];
        h.restore(&mut a);
        assert_eq!(a, [[3.0; 4], [1.0; 4]]);
        assert!(!h.has_saved_e0);
        a = [[0.0; 4]; 2];
        h.restore(&mut a);
        assert_eq!(a, [[0.0; 4]; 2]);
        h.set_target(7);
        assert_eq!(h.target_80, 7);
    }
}
