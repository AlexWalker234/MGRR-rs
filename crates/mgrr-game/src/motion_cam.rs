//! Motion camera tracks: a motion's own camera, played into the camera's
//! direct-view slot (`docs/re/camera_raiden.md` §2, "Motion camera tracks").
//!
//! * **Data** (`0x00E30A10`): a motion whose header flags (`+0x08`) have bit
//!   1 carries cameras. Camera `i` is the pseudo-bone `0x7000 + 2i`
//!   (the files hold cameras 0..4, some animated, e.g. `90F8`'s camera 1;
//!   the layer's index byte `+0x98` is only ever set to 0, `0x00E36F60` /
//!   `0x00E42CB0`, so camera 0 is the one played): tracks
//!   0..2 the eye, 3..5 a rotation (only for the up vector, see below),
//!   14 the roll (default 0), 15 the fov (default −1 = keep the camera's
//!   own, `+0x94`); and `0x7001 + 2i`: tracks 0..2 the target. The values
//!   are in the model's space (the install: 67 `pl0010` motions, e.g. the
//!   part QTE's `90F8` / `90F3` / `90F4` / `90FC` / `90FD`, the jump
//!   Zandatsu's `8580` / `8581` / `8582`; 1587 motions in all). Without the
//!   eye's track 0 the sample fails (the engine's warning `0x00DD5650`).
//!   The roll is read by `0x00E29AB0`: wrapped (`0x00DDBA30`), and between
//!   whole frames the wrapped difference is interpolated. A mirrored layer
//!   (its frame record's bit 0) negates the eye's and the target's x
//!   (`0x00E239D0`, `DAT_016C4358` = −1.0).
//! * **Layers** (`0x00E38930` → `0x00E342F0` / `0x00E34620` / `0x00E34A80`):
//!   every playing layer whose motion has cameras and whose weight (`+0x44`)
//!   is not 0 is sampled and folded into a running weighted average;
//!   [`blend_layers`]. The port samples its current track only (weight 1).
//! * **Control** (`cModel +0x338`, run by the model update `0x00E3F050` →
//!   `0x00E3A2C0` after the motion step, when the model's motion flag
//!   `+0x94` bit 0 is set and the model is not paused): `+0x33C` bit 0 on,
//!   bit 1 held (skip), bit 2 → `0x009317C0` → `0x00DA4FE0` (the slot's
//!   own-pose byte); `+0x340` the mode: 1 keeps the bits until a sample
//!   fails, 0 clears them after every update (one frame). `+0x338` is the
//!   model's owner (`0x00E3F940`). [`MotionCam`].
//! * **Who switches it on**: `0x00E22F10(0)` (bit 0 → `+0x33C` = 1) on the
//!   player's model (`0x00A92F90`), after the engine's "no camera" check
//!   `0x00E26E90` (a debug print). Mode 0 everywhere in Raiden's code, so
//!   the states call it **every frame** they want the camera: the part QTE
//!   `0x00BFFF20` phases 1 (jump `0x52E` / `0x52F`), 4 (land `0x52C`),
//!   8 (land back `0x52D`) and 9 (kick `0x530`); the jump Zandatsu
//!   `0x00BEF4C0` phases 1 (`8580`) and 3 (`8582`) (the port's 0 and 2);
//!   the short Zandatsu `0x00BF0530` (every frame); event `0x24`
//!   `0x00BFDBD0` (with its target and the state's `+0x30` ≠ 0; not wired:
//!   `+0x30` is not identified in the port). The event loader `0x00E7EBE0`
//!   (`Flag` bit 5 of a Move command) sets mode 1 and `0x00DB3E80(0, 0)`
//!   for event objects: the port's cut-scenes play their camera from the
//!   event data instead (`crate::cutscene`). Other objects' states
//!   (`0x00404B90`.. `0x00C83F10`, ~150 sites) are not R-00 Raiden / RAY.
//! * **Output** (`0x009330F0` → `0x00DA4F60`): eye, target, up, roll, fov
//!   (< 0: the camera's `+0x94`), the owner and bone −1 into the slot. The
//!   camera's direct mode (`0x00DCD850`) takes eye / target / up / fov
//!   (`0x00DB8CB0`; the roll is not read there) and moves them into the
//!   world by the owner's root matrix (`0x00DBDFF0`: `0x00A12210(-1)`;
//!   eye and target rotated + translated, up rotated). [`CamSample::to_world`].
//!   The port's view has no up vector (the camera looks along +Y up), so
//!   the rotation tracks are not read.

use crate::camera_blend::View;
use bevy::math::{Mat4, Vec3};
use mgrr_formats::mot::{Curve, Mot};

/// Header flag bit of a motion with cameras (`0x00E30A10`).
pub const MOT_FLAG_CAMERA: u16 = 2;
/// Camera 0's eye pseudo-bone; its target is the next id.
pub const CAM_BONE: i16 = 0x7000;
/// The roll and fov tracks of the eye pseudo-bone.
pub const TRACK_ROLL: u8 = 14;
pub const TRACK_FOV: u8 = 15;

/// One camera's curves out of a motion.
#[derive(Debug, Clone, PartialEq)]
pub struct CamTrack {
    pub eye: [Option<Curve>; 3],
    pub target: [Option<Curve>; 3],
    pub roll: Option<Curve>,
    pub fov: Option<Curve>,
}

/// A sampled camera in the model's space (`0x00E30A10`'s output without
/// the up vector).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamSample {
    pub eye: Vec3,
    pub target: Vec3,
    pub roll: f32,
    /// < 0: keep the camera's own.
    pub fov: f32,
}

/// `0x00DDBA30`: an angle into (−π, π].
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let r = (a + PI).rem_euclid(TAU) - PI;
    if r <= -PI { r + TAU } else { r }
}

impl CamTrack {
    /// Original: 0x00E30A10 (the record lookup): camera `index` of `mot`, or
    /// `None` without the camera flag or the eye's track 0.
    pub fn from_mot(mot: &Mot, index: u8) -> Option<CamTrack> {
        if mot.flags & MOT_FLAG_CAMERA == 0 {
            return None;
        }
        let eye_bone = CAM_BONE + 2 * index as i16;
        let get = |bone: i16, track: u8| mot.records.iter().find(|r| r.bone == bone && r.track == track).map(|r| r.curve.clone());
        let eye = [get(eye_bone, 0), get(eye_bone, 1), get(eye_bone, 2)];
        eye[0].as_ref()?;
        Some(CamTrack {
            eye,
            target: [get(eye_bone + 1, 0), get(eye_bone + 1, 1), get(eye_bone + 1, 2)],
            roll: get(eye_bone, TRACK_ROLL),
            fov: get(eye_bone, TRACK_FOV),
        })
    }

    /// Original: 0x00E30A10, 0x00E239D0, 0x00E29AB0: the camera at `frame`;
    /// `mirror` negates the x of the eye and the target.
    pub fn sample(&self, frame: f32, mirror: bool) -> CamSample {
        let v = |c: &[Option<Curve>; 3]| {
            let s = |i: usize| c[i].as_ref().map_or(0.0, |c| c.sample(frame));
            let mut p = Vec3::new(s(0), s(1), s(2));
            if mirror {
                p.x = -p.x;
            }
            p
        };
        let roll = self.roll.as_ref().map_or(0.0, |c| {
            let f0 = frame.floor();
            if f0 == frame {
                wrap(c.sample(frame))
            } else {
                let a = c.sample(f0);
                let b = c.sample(f0 + 1.0);
                wrap(wrap(b - a) * (frame - f0) + a)
            }
        });
        let fov = self.fov.as_ref().map_or(-1.0, |c| c.sample(frame));
        CamSample { eye: v(&self.eye), target: v(&self.target), roll, fov }
    }
}

/// Original: 0x00E342F0: the layers' cameras folded by weight (a running
/// average: each sample with weight `w` moves the result `w / Σw` of the
/// way). Layers with weight 0 are skipped; none left → `None`.
pub fn blend_layers(layers: &[(f32, CamSample)]) -> Option<CamSample> {
    let mut out: Option<CamSample> = None;
    let mut sum = 0.0;
    for &(w, s) in layers.iter().filter(|(w, _)| *w != 0.0) {
        sum += w;
        let k = w / sum;
        out = Some(match out {
            None => CamSample { eye: s.eye * k, target: s.target * k, roll: s.roll * k, fov: -1.0 + (s.fov + 1.0) * k },
            Some(o) => CamSample {
                eye: o.eye.lerp(s.eye, k),
                target: o.target.lerp(s.target, k),
                roll: o.roll * (1.0 - k) + s.roll * k,
                fov: o.fov * (1.0 - k) + s.fov * k,
            },
        });
    }
    out.filter(|_| sum > 0.0)
}

impl CamSample {
    /// Original: 0x00DBDFF0 (the owner's root matrix), 0x009330F0 (fov < 0):
    /// the view in the world; `cur_fov` is the camera's own (`+0x94`).
    pub fn to_world(&self, root: Mat4, cur_fov: f32) -> View {
        let fov = if self.fov < 0.0 { cur_fov } else { self.fov };
        (root.transform_point3(self.eye), root.transform_point3(self.target), fov)
    }
}

/// The model's camera-track control (`cModel +0x338..+0x340`).
/// Original: 0x00E3A2C0, 0x00E22F10
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionCam {
    /// `+0x33C` (bit 0 on, bit 1 held, bit 2 own pose).
    pub bits: u32,
    /// `+0x340`: 1 keeps the bits until a sample fails, 0 one frame.
    pub mode: u32,
}

impl MotionCam {
    /// Original: 0x00E22F10(0): on for the next model update.
    pub fn enable(&mut self) {
        self.bits = 1;
    }

    /// Original: 0x00E3A2C0: the model update's camera step; `sample` is
    /// the layers' camera (`None` when it failed). Returns the camera to
    /// write into the direct-view slot this frame.
    pub fn update(&mut self, sample: impl FnOnce() -> Option<CamSample>) -> Option<CamSample> {
        let mut out = None;
        if self.bits & 1 != 0 && self.bits & 2 == 0 {
            out = sample();
            if out.is_none() && self.mode == 1 {
                self.bits = 0;
            }
        }
        if self.mode == 0 {
            self.bits = 0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(e: Vec3) -> CamSample {
        CamSample { eye: e, target: Vec3::ZERO, roll: 0.0, fov: 1.0 }
    }

    #[test]
    fn one_frame_mode_and_hold() {
        let mut m = MotionCam::default();
        assert_eq!(m.update(|| Some(cam(Vec3::X))), None);
        m.enable();
        assert_eq!(m.update(|| Some(cam(Vec3::X))), Some(cam(Vec3::X)));
        // Mode 0: off again after the update.
        assert_eq!(m.update(|| Some(cam(Vec3::X))), None);
        m.mode = 1;
        m.enable();
        assert!(m.update(|| Some(cam(Vec3::X))).is_some());
        assert!(m.update(|| Some(cam(Vec3::X))).is_some());
        assert_eq!(m.update(|| None), None);
        assert_eq!(m.bits, 0);
    }

    #[test]
    fn layer_average_and_world() {
        let b = blend_layers(&[(1.0, cam(Vec3::X)), (0.0, cam(Vec3::Y)), (1.0, cam(Vec3::Z))]).unwrap();
        assert!((b.eye - Vec3::new(0.5, 0.0, 0.5)).length() < 1e-6);
        assert_eq!(blend_layers(&[(0.0, cam(Vec3::X))]), None);
        let s = CamSample { eye: Vec3::new(0.0, 1.0, -2.0), target: Vec3::Y, roll: 0.0, fov: -1.0 };
        let root = Mat4::from_rotation_translation(bevy::math::Quat::from_rotation_y(std::f32::consts::PI), Vec3::new(10.0, 0.0, 0.0));
        let (e, t, f) = s.to_world(root, 0.7);
        assert!((e - Vec3::new(10.0, 1.0, 2.0)).length() < 1e-5);
        assert!((t - Vec3::new(10.0, 1.0, 0.0)).length() < 1e-5);
        assert_eq!(f, 0.7);
    }

    #[test]
    #[ignore = "needs the game install"]
    fn raiden_part_qte_jump_has_a_camera() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let bytes = vfs.read("pl/pl0010.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let mot = Mot::parse(dat.get("pl0010_90f8.mot").unwrap()).unwrap();
        let t = CamTrack::from_mot(&mot, 0).expect("camera");
        let s = t.sample(0.0, false);
        // `90F8` frame 0: eye (-0.828, 0.579, -2.331), target (-0.512, ?, -0.019), 50 degrees.
        assert!((s.eye - Vec3::new(-0.828, 0.579, -2.331)).length() < 2e-3, "{s:?}");
        assert!((s.fov - 50f32.to_radians()).abs() < 1e-3);
        // `90F8` also holds an animated camera 1 (`0x7002` / `0x7003`), never played.
        assert!(CamTrack::from_mot(&mot, 1).is_some());
        let walk = Mot::parse(dat.get("pl0010_0000.mot").unwrap()).unwrap();
        assert!(CamTrack::from_mot(&walk, 0).is_none());
    }
}
