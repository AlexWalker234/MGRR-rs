//! The engine's bone look-at controller (`0x00A82790` init, `0x00A82840` /
//! `0x00A82870` pitch / yaw limits, `0x00A84720` release, `0x00A84780`
//! update), as RAY's head and spine use it (`docs/bosses.md` "Head
//! look-at").
//!
//! A controller (0xD0 bytes) turns one bone toward a world point by a
//! pitch (about x, `+0x40`) and a yaw (about y, `+0x44`):
//! * the wanted angles (`0x00A96A40`, flag 2; `0x00A96830`, flag 0x20,
//!   the same with the axis through bone −1): the point in the bone's frame
//!   (the bone's last world matrix, `+0x10` with `+0x40`), yaw =
//!   atan2(x, z), pitch = −atan2(y, √(x² + z²)) (`0x00DDE510`), relative to
//!   the bone's axis `+0xB0` (0, 0, 1);
//! * each angle (flags 4 / 8) eases toward it (or toward 0 when its "on"
//!   argument is not 1; held when its "hold" argument is set) by
//!   `0x00A828E0`: within the step `[12]` (`+0x30` / `+0x34`) of it, it is
//!   taken; else it moves by min(|Δ| · rate^1 (`+0x20` / `+0x24`, the time
//!   argument is 1), `[10]` (`+0x28` / `+0x2C`)) but at least that step;
//! * clamped to `+0x10` / `+0x18` (pitch max / min) and `+0x14` / `+0x1C`
//!   (yaw);
//! * the matrix `+0x60` = Rx(pitch) · Ry(yaw) (row vectors) hangs on the
//!   bone (`+0xA4`), and `0x00A15310` multiplies it into the bone's world
//!   matrix in the bone's own frame (bone flag `0x40` clear), translation
//!   kept, so the children follow.
//!
//! The angles are measured in the bones' matrices of the last model
//! update, which already carry the controllers' rotations (the update
//! `0x00B01870` runs before the model's matrices are rebuilt).

use bevy::math::{Mat4, Quat, Vec3};

/// `[ESI + n]` of one controller.
#[derive(Debug, Clone, Copy)]
pub struct LookAt {
    pub bone: i16,
    /// Flag 0x20 (`0x00A96830` with bone −1): the reference axis is the
    /// model's +z (`model +0x10`) seen from the bone, not the bone's own.
    pub model_axis: bool,
    /// Flags 4 / 8: the pitch / yaw are driven.
    pub pitch_on: bool,
    pub yaw_on: bool,
    /// `+0x10` / `+0x18` and `+0x14` / `+0x1C`.
    pub pitch_max: f32,
    pub pitch_min: f32,
    pub yaw_max: f32,
    pub yaw_min: f32,
    /// `+0x20` / `+0x24` rates, `+0x28` / `+0x2C` step caps, `+0x30` /
    /// `+0x34` steps.
    pub rate: [f32; 2],
    pub cap: [f32; 2],
    pub step: [f32; 2],
    /// `+0x40` / `+0x44`.
    pub pitch: f32,
    pub yaw: f32,
}

/// `0x00DDBA30`: into (−π, π].
pub(crate) fn wrap(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// `0x00A828E0` (with `0x00DDE210`): `cur` toward `target`.
pub(crate) fn ease(cur: f32, target: f32, rate: f32, step: f32, cap: f32) -> f32 {
    let d = wrap(target - cur);
    if d < step && -step < d {
        return target;
    }
    let v = wrap(cur + (d * rate).clamp(-cap, cap));
    let moved = wrap(v - cur);
    if moved < step && -step < moved {
        return if moved <= 0.0 { cur - step } else { cur + step };
    }
    v
}

impl LookAt {
    /// `0x00A82790` + `0x00A82840(max, min, rate, cap, step)` +
    /// `0x00A82870(..)`.
    pub fn new(bone: i16, pitch: Option<[f32; 5]>, yaw: Option<[f32; 5]>) -> LookAt {
        let p = pitch.unwrap_or([0.0; 5]);
        let y = yaw.unwrap_or([0.0; 5]);
        LookAt {
            bone,
            model_axis: false,
            pitch_on: pitch.is_some(),
            yaw_on: yaw.is_some(),
            pitch_max: p[0],
            pitch_min: p[1],
            yaw_max: y[0],
            yaw_min: y[1],
            rate: [p[2], y[2]],
            cap: [p[3], y[3]],
            step: [p[4], y[4]],
            pitch: 0.0,
            yaw: 0.0,
        }
    }

    /// `0x00A82840` / `0x00A82870` again (RAY's laser 2 widens them).
    pub fn set_limits(&mut self, pitch: [f32; 5], yaw: [f32; 5]) {
        self.pitch_max = pitch[0];
        self.pitch_min = pitch[1];
        self.rate[0] = pitch[2];
        self.cap[0] = pitch[3];
        self.step[0] = pitch[4];
        self.yaw_max = yaw[0];
        self.yaw_min = yaw[1];
        self.rate[1] = yaw[2];
        self.cap[1] = yaw[3];
        self.step[1] = yaw[4];
    }

    /// `0x00A84780(target, pitch on, yaw on, pitch held, yaw held, 1)`:
    /// `bone` = the bone's last world matrix (model space), `target` in
    /// model space.
    pub fn update(&mut self, bone: &Mat4, target: Vec3, on: [bool; 2], held: [bool; 2]) {
        let inv = bone.inverse();
        let t = inv.transform_point3(target);
        let axis = if self.model_axis { inv.transform_vector3(Vec3::Z) } else { Vec3::Z };
        let angles = |v: Vec3| (v.y.atan2((v.x * v.x + v.z * v.z).sqrt()), v.x.atan2(v.z));
        let (tp, ty) = angles(t);
        let (ap, ay) = angles(axis);
        let want_pitch = -wrap(tp - ap);
        let want_yaw = wrap(ty - ay);
        if self.pitch_on && !held[0] {
            let to = if on[0] { want_pitch } else { 0.0 };
            self.pitch = ease(self.pitch, to, self.rate[0], self.step[0], self.cap[0]);
        }
        if self.yaw_on && !held[1] {
            let to = if on[1] { want_yaw } else { 0.0 };
            self.yaw = ease(self.yaw, to, self.rate[1], self.step[1], self.cap[1]);
        }
        if self.pitch > self.pitch_max {
            self.pitch = self.pitch_max;
        }
        if self.pitch < self.pitch_min {
            self.pitch = self.pitch_min;
        }
        if self.yaw > self.yaw_max && self.yaw_max <= std::f32::consts::PI {
            self.yaw = self.yaw_max;
        }
        if self.yaw < self.yaw_min && self.yaw_max > -std::f32::consts::PI {
            self.yaw = self.yaw_min;
        }
    }

    /// The rotation `0x00A15310` puts on the bone, in its own frame.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_half_a_degree_and_clamps() {
        let d = 0.008_726_646;
        let mut c = LookAt::new(6, Some([0.1745, -0.1745, 0.1, 0.000_174_53, d]), Some([0.1745, -0.1745, 0.1, 0.000_174_53, d]));
        // A point down-left of the bone's +z.
        c.update(&Mat4::IDENTITY, Vec3::new(5.0, -5.0, 10.0), [true; 2], [false; 2]);
        assert!((c.pitch - d).abs() < 1e-6 && (c.yaw - d).abs() < 1e-6);
        for _ in 0..100 {
            c.update(&Mat4::IDENTITY, Vec3::new(5.0, -5.0, 10.0), [true; 2], [false; 2]);
        }
        assert!((c.pitch - 0.1745).abs() < 1e-6 && (c.yaw - 0.1745).abs() < 1e-6);
        // Looking down turns +z downward.
        let f = c.rotation() * Vec3::Z;
        assert!(f.y < 0.0 && f.x > 0.0);
    }
}
