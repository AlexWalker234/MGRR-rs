//! MOT motions bound to a skeleton, sampling and playback with cross-fades.

use crate::pose::{euler_to_quat, BoneTransform, Pose};
use crate::skeleton::Skeleton;
use glam::Vec3;
use mgrr_formats::mot::{track, Curve, Mot, ROOT_MOTION_BONE};

/// MGR:R logic and motion frame rate.
pub const FRAMES_PER_SECOND: f32 = 60.0;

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
    /// Records whose bone id is not in the skeleton (ignored).
    pub unresolved: usize,
    /// Records on tracks other than translation / rotation / scale
    /// (tracks 14 and 15 exist; meaning unknown, ignored).
    pub ignored_tracks: usize,
}

/// Per-bone scratch values while sampling.
#[derive(Clone, Copy)]
struct Channels {
    t: Vec3,
    r: Vec3,
    s: Vec3,
}

impl Motion {
    pub fn bind(mot: &Mot, skeleton: &Skeleton) -> Motion {
        let mut channels = Vec::new();
        let (mut unresolved, mut ignored_tracks) = (0, 0);
        for r in &mot.records {
            if !matches!(r.track, 0..=5 | 7..=9) {
                ignored_tracks += 1;
                continue;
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
        Motion { name: mot.name.clone(), frame_count: mot.frame_count, flags: mot.flags, channels, unresolved, ignored_tracks }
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
        let mut ch: Vec<Channels> =
            skeleton.bones.iter().map(|b| Channels { t: b.bind_local, r: Vec3::ZERO, s: Vec3::ONE }).collect();
        let mut root = Channels { t: Vec3::ZERO, r: Vec3::ZERO, s: Vec3::ONE };
        for c in &self.channels {
            let v = c.curve.sample(frame);
            let v = if v.is_finite() { v } else { 0.0 };
            let dst = match c.bone {
                Some(i) => &mut ch[i],
                None => &mut root,
            };
            match c.track {
                track::TRANSLATE_X..=track::TRANSLATE_Z => dst.t[c.track as usize] = v,
                track::ROTATE_X..=track::ROTATE_Z => dst.r[(c.track - track::ROTATE_X) as usize] = v,
                track::SCALE_X..=track::SCALE_Z => dst.s[(c.track - track::SCALE_X) as usize] = v,
                _ => {}
            }
        }
        let to_bt = |c: &Channels| BoneTransform { translation: c.t, rotation: euler_to_quat(c.r), scale: c.s };
        out.bones.clear();
        out.bones.extend(ch.iter().map(to_bt));
        out.root_motion = to_bt(&root);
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
        let m0 = Motion { name: "a".into(), frame_count: 11, flags: 0, channels: vec![still], unresolved: 0, ignored_tracks: 0 };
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
}
