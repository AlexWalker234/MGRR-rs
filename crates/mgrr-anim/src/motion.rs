//! MOT motions bound to a skeleton, sampling and playback with cross-fades.

use crate::pose::{euler_to_quat, BoneTransform, Pose};
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};
use mgrr_formats::mot::{track, Curve, Mot, ROOT_MOTION_BONE};

/// The locator bone `0x0F00` a paired motion places its partner by.
pub const LOCATOR_BONE: i16 = 0x0F00;

/// MGR:R logic and motion frame rate.
pub const FRAMES_PER_SECOND: f32 = 60.0;

/// Bits of [`Motion::channel_bits`].
pub mod channel_bits {
    /// Some record on the bone (`0x00E23900`).
    pub const ANY: u8 = 1;
    /// A translation record on component 0 (`0x00E23960(.., 0)`).
    pub const TRANSLATE: u8 = 2;
    /// A rotation record on component 3 (`0x00E23960(.., 3)`).
    pub const ROTATE: u8 = 4;
    /// A scale record on component 7 (`0x00E23960(.., 7)`).
    pub const SCALE: u8 = 8;
}

#[derive(Debug, Clone)]
struct Channel {
    /// Local bone index, `None` = root motion.
    bone: Option<usize>,
    track: u8,
    curve: Curve,
}

/// A motion with its records resolved against one skeleton.
#[derive(Debug, Clone)]
pub struct Motion {
    pub name: String,
    pub frame_count: u16,
    pub flags: u16,
    channels: Vec<Channel>,
    /// The channels of locator bone `0x0F00` (`0x00A8CE90`, read by the
    /// paired events to place the partner), kept whether or not the
    /// skeleton has the bone.
    locator: Vec<Channel>,
    /// Records whose bone id is not in the skeleton (ignored).
    pub unresolved: usize,
    /// Records on tracks other than translation / rotation / scale
    /// (tracks 14 and 15 exist; meaning unknown, ignored).
    pub ignored_tracks: usize,
}

/// Per-bone scratch values while sampling: the Euler rotation at the
/// integer frames on either side of the sample time (`r0`, `r1`).
#[derive(Clone, Copy)]
struct Channels {
    t: Vec3,
    r0: Vec3,
    r1: Vec3,
    s: Vec3,
}

/// Fractions below this take the first frame's rotation, above
/// `1 - ROTATION_SNAP` the second's (`0x00E278A0`: 0.001 / `DAT_0163E0C0` 0.999).
const ROTATION_SNAP: f32 = 0.001;
const ROTATION_SNAP_HI: f32 = 0.999;

/// How a rotation is sampled at `frame`: the integer frame(s) to evaluate and
/// the slerp fraction between them (`0x00E278A0` / `0x00E28240`). The game
/// does not interpolate the Euler tracks: it evaluates them at the frames
/// either side, turns each triple into a quaternion (X, then Y, then Z,
/// `0x00DDB6B0` order 5) and slerps by the fraction (`0x00DE21A0`).
fn rotation_frames(frame: f32) -> (f32, f32, f32) {
    let f = frame.max(0.0);
    let i = f.floor();
    let frac = f - i;
    if frac < ROTATION_SNAP {
        (i, i, 0.0)
    } else if frac > ROTATION_SNAP_HI {
        (i + 1.0, i + 1.0, 0.0)
    } else {
        (i, i + 1.0, frac)
    }
}

/// `0x00DE21A0`'s gimbal band: a pitch within 0.5° (`DAT_0163D0FC`) of
/// ±90° is moved to the band's edge for the blend.
const GIMBAL_BAND: f32 = 0.008_726_646;
/// The edges (doubles `0x016C4FE0` / `0x016C4FC8`): 90° ± 0.5°.
const GIMBAL_OUT: f32 = 1.579_523;
const GIMBAL_IN: f32 = 1.562_069_6;

/// Wraps an angle to (−π, π] (`0x00DDBA30`).
fn wrap(a: f32) -> f32 {
    let mut a = a;
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    a
}

/// The pitch offset `0x00DE21A0` adds to both triples: 0 outside the band;
/// else to 90° + 0.5° above +90°, −90° − 0.5° below −90°, and inside to
/// ±(90° − 0.5°) by the pitch's sign (*inferred*: the inner branch's
/// comparison operand was read as zero).
fn gimbal_offset(y: f32) -> f32 {
    let h = std::f32::consts::FRAC_PI_2;
    if (y.abs() - h).abs() >= GIMBAL_BAND {
        return 0.0;
    }
    if y > h {
        GIMBAL_OUT - y
    } else if y < -h {
        -GIMBAL_OUT - y
    } else if y > 0.0 {
        GIMBAL_IN - y
    } else {
        -GIMBAL_IN - y
    }
}

/// `q` as the X / Y / Z triple (`Rz·Ry·Rx`, `0x00DE13C0` order 5) of the
/// two equivalent ones — (x, y, z) and (x + π, π − y, z + π) — nearest
/// `near`.
pub fn quat_to_euler_near(q: Quat, near: Vec3) -> Vec3 {
    let (z, y, x) = q.to_euler(glam::EulerRot::ZYX);
    let p = Vec3::new(x, y, z);
    let pi = std::f32::consts::PI;
    let alt = Vec3::new(wrap(x + pi), wrap(pi - y), wrap(z + pi));
    let d = |e: Vec3| {
        let v = Vec3::new(wrap(e.x - near.x), wrap(e.y - near.y), wrap(e.z - near.z));
        v.length_squared()
    };
    if d(alt) < d(p) {
        alt
    } else {
        p
    }
}

/// Shortest-path slerp of two Euler triples as quaternions (`0x00DE21A0`).
/// With the pitch of the nearer end (`b` past t = 0.5, else `a`) within
/// 0.5° of ±90°, both pitches are moved out of the band by the same offset,
/// the slerp's result is turned back into the triple nearest the *other*
/// end and the offset taken off its pitch. Read from the listing in batch 15
/// (`0x00DE13C0`'s reference is `a` past t = 0.5, `b` up to it; the inner
/// band branch compares the pitch with 0). The exe also picks `a` or its
/// equivalent triple (`0x00DE34C0`, past 0.5; `b` or its equivalent up to
/// it) by the smaller wrapped difference (`0x00DDEF80`) before the order-5
/// quaternions; both triples are the same rotation and the slerp takes the
/// short arc, so only the zero-difference exit is kept: when either
/// difference is exactly zero the nearer end is returned unshifted.
/// Original: 0x00DE21A0
fn slerp_euler(a: Vec3, b: Vec3, t: f32) -> Quat {
    if t <= 0.0 {
        return euler_to_quat(a);
    }
    if t >= 1.0 {
        return euler_to_quat(b);
    }
    let (a, b) = (Vec3::new(wrap(a.x), wrap(a.y), wrap(a.z)), Vec3::new(wrap(b.x), wrap(b.y), wrap(b.z)));
    let off = gimbal_offset(if t > 0.5 { b.y } else { a.y });
    let shift = |e: Vec3| Vec3::new(e.x, wrap(e.y + off), e.z);
    let (sa, sb) = (shift(a), shift(b));
    let wd = |p: Vec3, q: Vec3| Vec3::new(wrap(p.x - q.x), wrap(p.y - q.y), wrap(p.z - q.z)).length_squared();
    let pi = std::f32::consts::PI;
    let alt = |e: Vec3| Vec3::new(wrap(e.x + pi), wrap(pi - e.y), wrap(e.z + pi));
    let (d1, d2) = if t > 0.5 { (wd(sa, sb), wd(alt(sa), sb)) } else { (wd(sa, sb), wd(sa, alt(sb))) };
    if d1 == 0.0 || d2 == 0.0 {
        return euler_to_quat(if t > 0.5 { b } else { a });
    }
    let qa = euler_to_quat(sa);
    let mut qb = euler_to_quat(sb);
    if qa.dot(qb) < 0.0 {
        qb = -qb;
    }
    let q = qa.slerp(qb, t).normalize();
    if off == 0.0 {
        return q;
    }
    let mut e = quat_to_euler_near(q, if t > 0.5 { sa } else { sb });
    e.y = wrap(e.y - off);
    euler_to_quat(e)
}

impl Motion {
    pub fn bind(mot: &Mot, skeleton: &Skeleton) -> Motion {
        let mut channels = Vec::new();
        let mut locator = Vec::new();
        let (mut unresolved, mut ignored_tracks) = (0, 0);
        for r in &mot.records {
            if !matches!(r.track, 0..=5 | 7..=9) {
                ignored_tracks += 1;
                continue;
            }
            if r.bone == LOCATOR_BONE {
                locator.push(Channel { bone: None, track: r.track, curve: r.curve.clone() });
            }
            let bone = if r.bone == ROOT_MOTION_BONE {
                None
            } else {
                match skeleton.index_of(r.bone) {
                    Some(i) => Some(i),
                    None => {
                        unresolved += 1;
                        continue;
                    }
                }
            };
            channels.push(Channel { bone, track: r.track, curve: r.curve.clone() });
        }
        Motion { name: mot.name.clone(), frame_count: mot.frame_count, flags: mot.flags, channels, locator, unresolved, ignored_tracks }
    }

    /// Length of one loop in frames. The last frame of a looping motion
    /// repeats the first, so a loop is `frame_count - 1` frames long.
    pub fn loop_frames(&self) -> f32 {
        (self.frame_count.max(2) - 1) as f32
    }

    /// Samples the motion at `frame` (fractional, 60 per second) into `out`.
    /// Bones the motion does not animate keep their bind transform; a bone
    /// whose rotation is animated on only some axes gets 0 on the others.
    pub fn sample(&self, skeleton: &Skeleton, frame: f32, out: &mut Pose) {
        let blank = Channels { t: Vec3::ZERO, r0: Vec3::ZERO, r1: Vec3::ZERO, s: Vec3::ONE };
        let mut ch: Vec<Channels> = skeleton.bones.iter().map(|b| Channels { t: b.bind_local, ..blank }).collect();
        let mut root = blank;
        let (f0, f1, frac) = rotation_frames(frame);
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        for c in &self.channels {
            let dst = match c.bone {
                Some(i) => &mut ch[i],
                None => &mut root,
            };
            match c.track {
                track::TRANSLATE_X..=track::TRANSLATE_Z => dst.t[c.track as usize] = finite(c.curve.sample(frame)),
                track::ROTATE_X..=track::ROTATE_Z => {
                    let k = (c.track - track::ROTATE_X) as usize;
                    dst.r0[k] = finite(c.curve.sample(f0));
                    dst.r1[k] = finite(c.curve.sample(f1));
                }
                track::SCALE_X..=track::SCALE_Z => dst.s[(c.track - track::SCALE_X) as usize] = finite(c.curve.sample(frame)),
                _ => {}
            }
        }
        let to_bt = |c: &Channels| BoneTransform { translation: c.t, rotation: slerp_euler(c.r0, c.r1, frac), scale: c.s };
        out.bones.clear();
        out.bones.extend(ch.iter().map(to_bt));
        out.root_motion = to_bt(&root);
    }

    /// Which channels the motion carries on each of the skeleton's `bones`
    /// (`channel_bits::*`): any record for the bone, a translation record
    /// on component 0, a rotation record on component 3, a scale record on
    /// component 7: the tests a blend child's bone sample is gated by
    /// (`0x00E23900` / `0x00E23960`, used by `0x00E3C4C0`).
    /// Original: 0x00E23900, 0x00E23960
    pub fn channel_bits(&self, bones: usize) -> Vec<u8> {
        let mut out = vec![0u8; bones];
        for c in &self.channels {
            let Some(b) = c.bone.filter(|&b| b < bones) else { continue };
            out[b] |= channel_bits::ANY
                | match c.track {
                    track::TRANSLATE_X => channel_bits::TRANSLATE,
                    track::ROTATE_X => channel_bits::ROTATE,
                    track::SCALE_X => channel_bits::SCALE,
                    _ => 0,
                };
        }
        out
    }

    /// Whether the motion has a channel on local bone `bone`.
    pub fn animates(&self, bone: usize) -> bool {
        self.channels.iter().any(|c| c.bone == Some(bone))
    }

    /// A layer motion: it leaves the skeleton's first bone (the hips /
    /// body root) alone and animates only part of the body (e.g. Raiden's
    /// sheathe `pl0010_0203`: the right arm, fingers and blade bone).
    pub fn is_partial(&self) -> bool {
        !self.channels.is_empty() && !self.animates(0)
    }

    /// Samples the motion at `frame` over `out`: only the bones the motion
    /// animates are replaced (a layer over a base pose). `out` must hold a
    /// pose of the same skeleton.
    pub fn sample_over(&self, skeleton: &Skeleton, frame: f32, out: &mut Pose) {
        if out.bones.len() != skeleton.len() {
            self.sample(skeleton, frame, out);
            return;
        }
        let mut layer = Pose::default();
        self.sample(skeleton, frame, &mut layer);
        let mut used = vec![false; skeleton.len()];
        for c in &self.channels {
            if let Some(i) = c.bone {
                used[i] = true;
            }
        }
        for (i, u) in used.iter().enumerate() {
            if *u {
                out.bones[i] = layer.bones[i];
            }
        }
    }

    /// Root motion only (MOT bone −1) at `frame`: translation and the euler
    /// rotation (radians, X/Y/Z) as stored, without sampling the skeleton.
    pub fn sample_root(&self, frame: f32) -> (Vec3, Vec3) {
        let (mut t, mut r) = (Vec3::ZERO, Vec3::ZERO);
        for c in self.channels.iter().filter(|c| c.bone.is_none()) {
            let v = c.curve.sample(frame);
            let v = if v.is_finite() { v } else { 0.0 };
            match c.track {
                track::TRANSLATE_X..=track::TRANSLATE_Z => t[c.track as usize] = v,
                track::ROTATE_X..=track::ROTATE_Z => r[(c.track - track::ROTATE_X) as usize] = v,
                _ => {}
            }
        }
        (t, r)
    }

    /// Locator bone `0x0F00` at `frame` (`0x00A8CE90`): its translation and
    /// euler rotation as stored, `None` when the motion has no such bone
    /// (the exe then gives zeros).
    pub fn sample_locator(&self, frame: f32) -> Option<(Vec3, Vec3)> {
        if self.locator.is_empty() {
            return None;
        }
        let (mut t, mut r) = (Vec3::ZERO, Vec3::ZERO);
        for c in &self.locator {
            let v = c.curve.sample(frame);
            let v = if v.is_finite() { v } else { 0.0 };
            match c.track {
                track::TRANSLATE_X..=track::TRANSLATE_Z => t[c.track as usize] = v,
                track::ROTATE_X..=track::ROTATE_Z => r[(c.track - track::ROTATE_X) as usize] = v,
                _ => {}
            }
        }
        Some((t, r))
    }

    /// Whether the motion has root-motion channels.
    pub fn has_root_motion(&self) -> bool {
        self.channels.iter().any(|c| c.bone.is_none())
    }
}

/// One motion being played.
#[derive(Debug, Clone, Copy)]
struct Playing {
    motion: usize,
    /// Current frame (60 per second).
    frame: f32,
    looping: bool,
}

impl Playing {
    fn advance(&mut self, motions: &[Motion], frames: f32) {
        let m = &motions[self.motion];
        self.frame += frames;
        if self.looping {
            self.frame %= m.loop_frames();
        } else {
            self.frame = self.frame.min(m.loop_frames());
        }
    }
}

/// Plays motions with a linear cross-fade when switching.
#[derive(Debug, Clone)]
pub struct AnimPlayer {
    pub motions: Vec<Motion>,
    current: Option<Playing>,
    /// Motion being faded out, with (elapsed, duration) in frames.
    fading: Option<(Playing, f32, f32)>,
    scratch: Pose,
}

impl AnimPlayer {
    pub fn new(motions: Vec<Motion>) -> Self {
        AnimPlayer { motions, current: None, fading: None, scratch: Pose::default() }
    }

    /// Starts `motion` (index into `motions`), cross-fading from whatever
    /// plays now over `fade_frames` frames (0 = cut).
    pub fn play(&mut self, motion: usize, looping: bool, fade_frames: f32) {
        let next = Playing { motion, frame: 0.0, looping };
        self.fading = match (self.current, fade_frames > 0.0) {
            (Some(cur), true) => Some((cur, 0.0, fade_frames)),
            _ => None,
        };
        self.current = Some(next);
    }

    pub fn current_motion(&self) -> Option<usize> {
        self.current.map(|p| p.motion)
    }

    pub fn current_frame(&self) -> f32 {
        self.current.map_or(0.0, |p| p.frame)
    }

    /// Advances time by `seconds`.
    pub fn update(&mut self, seconds: f32) {
        let frames = seconds * FRAMES_PER_SECOND;
        if let Some(c) = &mut self.current {
            c.advance(&self.motions, frames);
        }
        if let Some((p, elapsed, dur)) = &mut self.fading {
            p.advance(&self.motions, frames);
            *elapsed += frames;
            if *elapsed >= *dur {
                self.fading = None;
            }
        }
    }

    /// Samples the blended pose (bind pose when nothing plays).
    pub fn pose(&mut self, skeleton: &Skeleton, out: &mut Pose) {
        let Some(cur) = self.current else {
            *out = skeleton.bind_pose();
            return;
        };
        self.motions[cur.motion].sample(skeleton, cur.frame, out);
        if let Some((prev, elapsed, dur)) = self.fading {
            let mut from = std::mem::take(&mut self.scratch);
            self.motions[prev.motion].sample(skeleton, prev.frame, &mut from);
            let to = out.clone();
            out.blend_from(&from, &to, elapsed / dur);
            self.scratch = from;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_and_crossfade() {
        // One-bone skeleton; channels are built directly (no id lookup).
        let mut s = Skeleton::default();
        s.bones.push(crate::SkeletonBone { id: 0, parent: None, bind_local: Vec3::Y, bind_world: Vec3::Y });
        let still = Channel { bone: Some(0), track: track::ROTATE_Y, curve: Curve::Frames(vec![0.0; 11]) };
        let m0 = Motion { name: "a".into(), frame_count: 11, flags: 0, channels: vec![still], locator: vec![], unresolved: 0, ignored_tracks: 0 };
        let m1 = Motion { name: "b".into(), channels: vec![Channel { bone: Some(0), track: track::ROTATE_Y, curve: Curve::Constant(1.0) }], ..m0.clone() };
        let mut p = AnimPlayer::new(vec![m0, m1]);
        p.play(0, true, 0.0);
        p.update(5.0 / 60.0);
        let mut pose = Pose::default();
        p.pose(&s, &mut pose);
        assert!(pose.bones[0].rotation.abs_diff_eq(glam::Quat::IDENTITY, 1e-6));
        assert_eq!(pose.bones[0].translation, Vec3::Y);
        p.play(1, true, 10.0);
        p.update(5.0 / 60.0);
        p.pose(&s, &mut pose);
        let half = euler_to_quat(Vec3::new(0.0, 0.5, 0.0));
        assert!(pose.bones[0].rotation.abs_diff_eq(half, 1e-4), "{:?}", pose.bones[0].rotation);
        p.update(1.0);
        p.pose(&s, &mut pose);
        assert!(pose.bones[0].rotation.abs_diff_eq(euler_to_quat(Vec3::Y), 1e-5));
        // Loop wraps at frame_count - 1.
        assert!(p.current_frame() < 10.0);
    }

    #[test]
    fn rotation_is_slerped_between_integer_frames() {
        let mut s = Skeleton::default();
        s.bones.push(crate::SkeletonBone { id: 0, parent: None, bind_local: Vec3::ZERO, bind_world: Vec3::ZERO });
        // X goes 0 -> pi/2 while Z goes 0 -> pi/2 between frames 0 and 1.
        let h = std::f32::consts::FRAC_PI_2;
        let x = Channel { bone: Some(0), track: track::ROTATE_X, curve: Curve::Frames(vec![0.0, h]) };
        let z = Channel { bone: Some(0), track: track::ROTATE_Z, curve: Curve::Frames(vec![0.0, h]) };
        let m = Motion { name: "r".into(), frame_count: 2, flags: 0, channels: vec![x, z], locator: vec![], unresolved: 0, ignored_tracks: 0 };
        let mut pose = Pose::default();
        let end = euler_to_quat(Vec3::new(h, 0.0, h));
        m.sample(&s, 0.5, &mut pose);
        let want = Quat::IDENTITY.slerp(end, 0.5);
        assert!(pose.bones[0].rotation.abs_diff_eq(want, 1e-5), "{:?}", pose.bones[0].rotation);
        // Per-angle interpolation would give a different rotation here.
        assert!(!pose.bones[0].rotation.abs_diff_eq(euler_to_quat(Vec3::new(h / 2.0, 0.0, h / 2.0)), 1e-3));
        // Snaps: below 0.001 the first frame, above 0.999 the second.
        m.sample(&s, 0.0005, &mut pose);
        assert_eq!(pose.bones[0].rotation, Quat::IDENTITY);
        m.sample(&s, 0.9995, &mut pose);
        assert!(pose.bones[0].rotation.abs_diff_eq(end, 1e-6));
    }

    #[test]
    fn gimbal_band() {
        let h = std::f32::consts::FRAC_PI_2;
        assert_eq!(gimbal_offset(1.0), 0.0);
        assert!((gimbal_offset(h + 0.001) - (GIMBAL_OUT - h - 0.001)).abs() < 1e-6);
        assert!((gimbal_offset(h - 0.001) - (GIMBAL_IN - h + 0.001)).abs() < 1e-6);
        // Round trip of the triple conversion.
        let e = Vec3::new(0.3, -0.7, 1.1);
        assert!(quat_to_euler_near(euler_to_quat(e), e).abs_diff_eq(e, 1e-5));
        // Two ends near +90° pitch: the blend stays a rotation between them
        // (no flip through the gimbal).
        let a = Vec3::new(0.2, h - 0.002, 0.1);
        let b = Vec3::new(0.25, h - 0.001, 0.12);
        let q = slerp_euler(a, b, 0.5);
        assert!(q.angle_between(euler_to_quat(a)) < 0.1, "{q:?}");
    }

    #[test]
    fn slerp_equal_ends_returns_the_end() {
        let a = Vec3::new(0.4, 1.5704, -0.2);
        assert_eq!(slerp_euler(a, a, 0.3), euler_to_quat(a));
        assert_eq!(slerp_euler(a, a, 0.7), euler_to_quat(a));
    }

    #[test]
    fn rotation_slerp_takes_the_short_way() {
        // 170 degrees to -170 degrees about Y is a 20 degree turn through 180.
        let a = Vec3::new(0.0, 170f32.to_radians(), 0.0);
        let b = Vec3::new(0.0, -170f32.to_radians(), 0.0);
        let q = slerp_euler(a, b, 0.5);
        assert!(q.abs_diff_eq(euler_to_quat(Vec3::new(0.0, std::f32::consts::PI, 0.0)), 1e-4) || q.abs_diff_eq(-euler_to_quat(Vec3::new(0.0, std::f32::consts::PI, 0.0)), 1e-4));
    }
}
