//! RAY's tower camera (`docs/re/ray_followups.md` §6e): `cCameraGame` mode 4.
//!
//! `cCameraGame +0x8B4` picks a camera mode (`0x00DD2250` → `0x00DD1C90`:
//! 1 `0x00DCDD10`, 2 `0x00DC1990`, 3 `0x00DC7D60`, 4 the input `0x00DB9880(1)`
//! then `0x00DC1AB0`). `btl_ray02_3_start` (`0x00D59E90`) asks for mode 4
//! (`0x00DC1300(4)`) when it places Raiden on the leaning tower; Raiden's
//! `0xF9` (`0x00549250`) snaps the camera behind him at its motion's end
//! (`0x00DC1270(0, 0)`) and sets the mode's eased angles `+0x81C..+0x824`
//! (`DAT_01BEA9EC..F4`) to (10°, 20°, 80°) as his run (`0x3A`) starts.
//!
//! Mode 4 works in Raiden's tower frame `F` = his yaw (`+0x94`) × his up
//! frame (`+0xB0`, `0x00B893E0`): the angles are pitch / yaw in that frame,
//! the eye sits 1.5 m from the target, the target 1 m along the frame's up
//! and 0.8 m to the side, and the view rolls with Raiden's place across
//! `NEWTOWER`'s bone 1. The goals come from Raiden's `0x00B7FE80` (by
//! height: 120..155 m look at `ba0018`, below 90 m at RAY).
//!
//! Not read / *inferred*: `DAT_01DC5584` (added to the yaw goal) has no
//! writer the xrefs find and is 0 on disk (taken as 0); the Euler `z`
//! (`+0x368`) is 0; Raiden's `+0x90` (rotation x) is not kept by the port (0);
//! action `0x39` (a jump) does not happen on the port's tower; the end of
//! mode 4 (the writer that sets `+0x8B4` back, `0x00DC0CE0`, was not traced:
//! the mode ends with the tower stage); the eased blend of `+0x880..+0x88C`
//! (set to a zero duration by `0x00DC1300`, so the view is set directly).

use crate::follow_cam::{eye_offset, wrap, FollowCam, PIVOT_HEIGHT, RUN_PITCH};
use bevy::prelude::*;

const DEG: f32 = std::f32::consts::PI / 180.0;

/// `cCameraGame +0x8B4` of the tower.
pub const MODE_TOWER: u32 = 4;
/// `0x00B7FE80` / `0x00549250`: pitch, yaw and field of view (`0x0163D0EC`,
/// `0x0163CF64`, `0x0163E11C`).
pub const RUN_START: Vec3 = Vec3::new(10.0 * DEG, 20.0 * DEG, 80.0 * DEG);
/// `0x00B7FE80`: at or below 110 m (`0x01648658`) the yaw goal is 5°.
pub const LOW_HEIGHT: f32 = 110.0;
pub const LOW_YAW: f32 = 5.0 * DEG;
/// `0x00B7FE80`: from 120 m to 155 m (`0x0163CB98`, `0x016A1448`) the goal
/// aims at `ba0018`'s bone 0 + (−10, 0, 10) in Raiden's frame
/// (`0x0163DBF8`, `0x0163B618`).
pub const TILT_BAND: (f32, f32) = (120.0, 155.0);
pub const TILT_OFFSET: Vec3 = Vec3::new(-10.0, 0.0, 10.0);
/// `0x00B7FE80`: at or below 90 m (`0x0163D2E0`) the goal aims at the RAY
/// body `0x2020B`'s bone 6 + (0, 0, 5) (`0x0163B760`), then (0, −8, 0) in
/// Raiden's frame (`0x0163D244`; none during action `0x39`).
pub const RAY_HEIGHT: f32 = 90.0;
pub const RAY_BONE: i16 = 6;
pub const RAY_LOCAL: Vec3 = Vec3::new(0.0, 0.0, 5.0);
pub const RAY_OFFSET: Vec3 = Vec3::new(0.0, -8.0, 0.0);
/// `0x00DC1AB0`'s rates, `pow(rate, frame time)` (`DAT_01BE942C`): the
/// goals (`0x01640C88`), the turn (`0x0163E060`), the target
/// (`0x01640848`), the eye (`0x0163E438`) (f32 values widened to f64).
pub const GOAL_RATE: f32 = 0.06;
pub const TURN_RATE: f32 = 0.2;
pub const TARGET_RATE: f32 = 0.96;
pub const EYE_RATE: f32 = 0.94;
/// A turn below this (`0x01646D90`) is no turn.
pub const TURN_EPS: f32 = 1e-5;
/// Eye distance `+0x4F4` (`0x0163B60C`): the eye is (0, 0, −1.5)
/// (`0x0163DFAC`) turned by the angles and the frame.
pub const DIST: f32 = 1.5;
/// The target: Raiden + the frame's up + this × the side (`0x01640704`).
pub const SIDE: f32 = -0.8;
/// The roll: (x in `NEWTOWER` bone 1's frame) · 5° · 0.8 − 15°, clamped to
/// −30°..3° (`0x0163CF60`, `0x0163BAD8`, `0x0163DED8`, `0x0163DC9C`, `0x0163D8FC`).
pub const ROLL_SCALE: f32 = 5.0 * DEG * 0.8;
pub const ROLL_BIAS: f32 = 15.0 * DEG;
pub const ROLL_MIN: f32 = -30.0 * DEG;
pub const ROLL_MAX: f32 = 3.0 * DEG;
/// `0x00DC0FF0` (the snap behind, from `0x00DC1270(0, 0)`): distance 3 m.
pub const SNAP_DIST: f32 = 3.0;

/// What mode 4 reads each frame (filled by the tower flow, `boss/tower.rs`,
/// and the tower objects, `boss/newtower.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subject {
    /// Raiden: position (`+0x40`), yaw (`+0x94`), up vector (`+0xB0`),
    /// rotation x (`+0x90`), vertical velocity (`+0x894`), action `0x39`.
    pub pos: Vec3,
    pub yaw: f32,
    pub up: Vec3,
    pub rot_x: f32,
    pub vel_y: f32,
    pub jump: bool,
    /// `ba0018`'s bone 0 and `NEWTOWER`'s bone 1 (world), the RAY's bone 6.
    pub tilt_bone0: Option<Mat4>,
    pub tower_bone1: Option<Mat4>,
    pub ray_bone6: Option<Mat4>,
}

impl Default for Subject {
    fn default() -> Self {
        Subject { pos: Vec3::ZERO, yaw: 0.0, up: Vec3::Y, rot_x: 0.0, vel_y: 0.0, jump: false, tilt_bone0: None, tower_bone1: None, ray_bone6: None }
    }
}

impl Subject {
    /// Raiden's frame `F` (`Euler(0, yaw, 0)` order 5 × `+0xB0`, rows), as
    /// a rotation: `F` maps (0, 1, 0) to his up.
    pub fn frame(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.up.try_normalize().unwrap_or(Vec3::Y)) * Quat::from_rotation_y(self.yaw)
    }

    /// `F` with his position (`0x00B7FE80` sets row 3 = `+0x40`).
    pub fn frame_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.frame(), self.pos)
    }
}

/// The tower flow's camera requests (`boss::tower::TowerFlow::cam`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Feed {
    /// The mode asked for (`0x00DC1300`); 0 = the normal camera.
    pub mode: u32,
    /// Counts `0xF9`'s snap + start values (`0x00549250` step 1's end).
    pub run_starts: u32,
    pub subject: Subject,
}

/// `0x00DDE510` read as pitch / yaw from the origin to `p`, the pitch
/// negated as `0x00B7FE80` does: (atan2(y, √(x² + z²)), atan2(x, z)).
pub fn aim(p: Vec3) -> (f32, f32) {
    (p.y.atan2(p.x.hypot(p.z)), p.x.atan2(p.z))
}

/// Original: 0x00B7FE80 (Raiden: the tower camera's pitch / yaw / fov goals).
pub fn goals(s: &Subject) -> Vec3 {
    let (mut pitch, mut yaw) = (RUN_START.x, RUN_START.y);
    let fov = RUN_START.z;
    if s.pos.y <= LOW_HEIGHT {
        yaw = LOW_YAW;
    }
    let f = s.frame();
    let inv = s.frame_matrix().inverse();
    if (TILT_BAND.0..=TILT_BAND.1).contains(&s.pos.y) {
        if let Some(b) = s.tilt_bone0 {
            let q = b.w_axis.truncate() + f * TILT_OFFSET;
            (pitch, yaw) = aim(inv.transform_point3(q));
        }
    }
    if s.pos.y <= RAY_HEIGHT {
        // The `+0x3EE4` flag is set when the fov goal is 65° (`0x0163E0CC`):
        // never here, the goal is 80° (read as is).
        if let Some(b) = s.ray_bone6 {
            let off = if s.jump { Vec3::ZERO } else { RAY_OFFSET };
            let q = b.transform_point3(RAY_LOCAL) + f * off;
            (pitch, yaw) = aim(inv.transform_point3(q));
        }
    }
    if s.jump {
        if s.vel_y > 0.0 {
            pitch -= 10.0 * DEG;
        }
        if s.vel_y <= 0.0 {
            pitch += 20.0 * DEG;
        }
    }
    Vec3::new(pitch, yaw, fov)
}

/// The view's roll from Raiden's place in `NEWTOWER` bone 1's frame.
pub fn roll(s: &Subject) -> f32 {
    let Some(b) = s.tower_bone1 else { return 0.0 };
    let x = b.inverse().transform_point3(s.pos).x;
    (x * ROLL_SCALE - ROLL_BIAS).clamp(ROLL_MIN, ROLL_MAX)
}

/// Mode 4's own state: the eased goals `+0x81C..+0x824`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TowerCam {
    pub goal: Vec3,
    /// The camera is in mode 4.
    pub active: bool,
    pub run_seen: u32,
    /// The rolled up vector of the last view (`+0x4E0`).
    pub up: Vec3,
}

/// Original: 0x00DC1300 (`cCameraGame`: ask for a mode). `+0x8B4` = mode; a
/// 10-frame timed override (`+0x8C0` 10 / `+0x8C4` 5, kind 0; a warning
/// instead while kind 1 runs); the angle sums `+0x790` / `+0x794` cleared;
/// the view blend `+0x880..+0x88C` = (0, 0, 1.4, 0).
pub fn request(f: &mut FollowCam, t: &mut TowerCam) {
    t.active = true;
    f.vel_pitch = 0.0;
    f.vel_yaw = 0.0;
}

/// `0x00549250` step 1's end: `0x00DC1270(0, 0)` (kind 0, time 0: the snap
/// behind, `0x00DC0FF0`: pitch 7°, yaw = Raiden's, 3 m, pivot 1.4 m above
/// him; the turn work cleared, *inferred* to include `+0x790` / `+0x794`) and
/// the goals (10°, 20°, 80°).
pub fn run_start(f: &mut FollowCam, t: &mut TowerCam, s: &Subject) {
    f.ax = RUN_PITCH;
    f.pitch = -f.ax;
    f.yaw = s.yaw;
    f.vel_pitch = 0.0;
    f.vel_yaw = 0.0;
    f.auto_pitch = 0.0;
    f.auto_yaw = 0.0;
    f.dist = SNAP_DIST;
    f.target = s.pos + Vec3::Y * PIVOT_HEIGHT;
    f.cam_eye = f.target + eye_offset(f.ax, f.yaw, SNAP_DIST);
    t.goal = RUN_START;
}

/// Original: 0x00DC1AB0 (`cCameraGame` mode 4, after the input `0x00DB9880`
/// filled `in_*` / `reset_*`). `dt` is the frame time in frames. Returns
/// (eye, target, up, fov).
pub fn tick(f: &mut FollowCam, t: &mut TowerCam, s: &Subject, dt: f32) -> (Vec3, Vec3, Vec3, f32) {
    let g = goals(s);
    let k = GOAL_RATE.powf(dt);
    t.goal += (g - t.goal) * k;
    let pitch_goal = wrap(t.goal.x + s.rot_x);
    // + `DAT_01DC5584` (0, no writer found).
    let yaw_goal = wrap(t.goal.y);
    let fov = t.goal.z;
    let roll = roll(s);
    let turn = |d: f32| if d.abs() <= TURN_EPS { 0.0 } else { TURN_RATE.powf(dt) * d };
    f.auto_pitch = turn(wrap(pitch_goal - f.vel_pitch));
    f.auto_yaw = turn(wrap(yaw_goal - f.vel_yaw));
    f.vel_pitch += f.in_pitch + f.reset_pitch + f.auto_pitch;
    f.ax = wrap(f.vel_pitch);
    f.vel_yaw += f.in_yaw + f.reset_yaw + f.auto_yaw;
    f.yaw = wrap(f.vel_yaw);
    f.pitch = -f.ax;
    // The target: Raiden + up − 0.8 × (up × forward) (+ 0 × forward).
    let frame = s.frame();
    let up = frame * Vec3::Y;
    let fwd = frame * Vec3::Z;
    let side = up.cross(fwd).try_normalize().unwrap_or(Vec3::Y);
    let goal_target = s.pos + up + side * SIDE;
    f.target += (goal_target - f.target) * TARGET_RATE.powf(dt);
    f.dist = DIST;
    // The eye: (0, 0, −1.5) by Euler(pitch, yaw, 0) order 5, then by the frame.
    let goal_eye = f.target + frame * eye_offset(f.ax, f.yaw, DIST);
    f.cam_eye += (goal_eye - f.cam_eye) * EYE_RATE.powf(dt);
    // The up: the frame's up turned about the view axis by the roll
    // (`0x00DDCFE0`; D3DX quaternion matrix, the same turn as glam from_axis_angle).
    let axis = (f.target - f.cam_eye).try_normalize().unwrap_or(fwd);
    let up = Quat::from_axis_angle(axis, roll) * up;
    t.up = up;
    // `0x00DB8CB0`: the view set directly (the blend's duration is 0).
    f.fov = fov;
    f.eye = f.cam_eye;
    f.target_point = f.target;
    (f.cam_eye, f.target, up, fov)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject(y: f32) -> Subject {
        Subject { pos: Vec3::new(0.0, y, 0.0), ..Subject::default() }
    }

    #[test]
    fn goals_by_height() {
        assert_eq!(goals(&subject(150.0)), RUN_START);
        let low = goals(&subject(100.0));
        assert!((low.y - LOW_YAW).abs() < 1e-6 && low.x == RUN_START.x && low.z == RUN_START.z);
        // 120..155: aim at the tilt part (+ (−10, 0, 10) in Raiden's frame).
        let mut s = subject(130.0);
        s.tilt_bone0 = Some(Mat4::from_translation(Vec3::new(10.0, 130.0, 0.0)));
        let g = goals(&s);
        assert!(g.x.abs() < 1e-5, "level point: pitch 0, got {}", g.x);
        assert!(g.y.abs() < 1e-5, "straight ahead (+z): yaw 0, got {}", g.y);
        // Below 90 m: RAY's bone 6 + (0, 0, 5) then 8 m down.
        let mut s = subject(80.0);
        s.ray_bone6 = Some(Mat4::from_translation(Vec3::new(0.0, 88.0, 3.0)));
        let g = goals(&s);
        assert!((g.x - 0.0).abs() < 1e-5 && g.y.abs() < 1e-5, "{g:?}");
        assert!((g.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn jump_pitch() {
        let mut s = subject(150.0);
        s.jump = true;
        s.vel_y = 1.0;
        assert!((goals(&s).x - 0.0).abs() < 1e-6);
        s.vel_y = -1.0;
        assert!((goals(&s).x - 30.0 * DEG).abs() < 1e-6);
    }

    #[test]
    fn roll_clamped() {
        let mut s = subject(150.0);
        assert_eq!(roll(&s), 0.0);
        s.tower_bone1 = Some(Mat4::IDENTITY);
        assert!((roll(&s) + ROLL_BIAS).abs() < 1e-6);
        s.pos.x = 100.0;
        assert!((roll(&s) - ROLL_MAX).abs() < 1e-6);
        s.pos.x = -100.0;
        assert!((roll(&s) - ROLL_MIN).abs() < 1e-6);
    }

    #[test]
    fn view_settles_in_the_frame() {
        let mut f = FollowCam::new(crate::follow_cam::CamFactors::default(), Vec3::ZERO, 0.0);
        let mut t = TowerCam::default();
        let s = Subject { pos: Vec3::new(5.0, 150.0, 2.0), yaw: 0.3, up: Vec3::new(0.3, 0.9, -0.2).normalize(), ..Subject::default() };
        request(&mut f, &mut t);
        run_start(&mut f, &mut t, &s);
        assert_eq!(t.goal, RUN_START);
        assert!((f.cam_eye - f.target).length() - SNAP_DIST < 1e-4);
        for _ in 0..600 {
            tick(&mut f, &mut t, &s, 1.0);
        }
        // The angles reach the goals; the eye sits 1.5 m from the target.
        assert!((f.ax - RUN_START.x).abs() < 1e-3 && (f.yaw - RUN_START.y).abs() < 1e-3, "{} {}", f.ax, f.yaw);
        assert!(((f.cam_eye - f.target).length() - DIST).abs() < 1e-3);
        let up = s.frame() * Vec3::Y;
        let side = up.cross(s.frame() * Vec3::Z).normalize();
        assert!((f.target - (s.pos + up + side * SIDE)).length() < 1e-3);
        // No tower bone: no roll, the up is the frame's.
        assert!((t.up - up).length() < 1e-5);
        assert!((f.fov - RUN_START.z).abs() < 1e-6);
    }

    #[test]
    fn aim_signs() {
        let (p, y) = aim(Vec3::new(0.0, 1.0, 1.0));
        assert!((p - 45.0 * DEG).abs() < 1e-6 && y.abs() < 1e-6);
        let (_, y) = aim(Vec3::new(1.0, 0.0, 0.0));
        assert!((y - 90.0 * DEG).abs() < 1e-6);
    }
}
