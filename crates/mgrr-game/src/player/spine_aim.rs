//! The Blade Mode spine lean: three aim controllers on Raiden
//! (`+0x2EE0` / `+0x2FC0` / `+0x30A0`, 0xE0 bytes each, constructor
//! `0x00A831E0`) lean bones 1, 2, 3 toward the aim (`docs/re/camera_raiden.md`
//! section 1). The `Zangeki` execute `0x00BD2570` feeds them every frame, the
//! enter `0x00BF1210` sets them up, the exit `0x00BD2F70` releases them.

use bevy::math::Quat;
use mgrr_anim::{Pose, Skeleton};

/// The bones the controllers turn (`0x00BF1210`: `0x00A82610(model, id, -1)`
/// for ids 1, 2, 3).
pub const BONES: [i16; 3] = [1, 2, 3];
/// `0x00A832D0` limits from `DAT_0163D0EC` / `DAT_0163D0F8` (pitch only: the
/// yaw limits are 0): ±10 degrees.
pub const PITCH_LIMIT: f32 = 0.174_532_92;
/// Constructor `0x00A831E0` (`DAT_0163B728`): `+0xD0`, the easing rate a frame.
pub const RATE: f32 = 0.1;
/// Constructor `0x00A831E0` (`DAT_0163D3A4`): `+0xD4`, 30 degrees, the most one
/// step moves the angle.
pub const STEP_CAP: f32 = 0.523_598_8;
/// `0x00BD2570`: the aim point is this far along the aim direction
/// (`DAT_01646BE0`).
pub const REACH: f32 = 2.6;

/// `0x00DDBA30`: an angle wrapped into (-pi, pi].
fn wrap(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// `0x00DDE210(cur, target, k, cap)`: the angle moves by the wrapped
/// difference times `k`, held within `cap`.
fn ease(cur: f32, target: f32, k: f32, cap: f32) -> f32 {
    wrap(cur + (wrap(target - cur) * k).clamp(-cap, cap))
}

/// The three controllers' eased pitch (`+0x30`, one each, driven alike).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpineAim {
    pub pitch: [f32; 3],
}

/// Original: 0x00A83330 (aim controller update), 0x00A831E0 (constructor),
/// 0x00A832D0 (limits), 0x00A82640 / 0x00A83990 (release).
impl SpineAim {
    /// `0x00A83330(point, 1)` on each controller, the point
    /// `bone position + d * 2.6` with `d` Raiden's facing tilted by
    /// `aim_pitch / 2` (`0x00BD2570`). The bone position drops out: the
    /// point lies along `d` from every bone, so the angle seen from the
    /// model's frame is the half aim pitch (positive = down, as RAY's
    /// look-at). Clamped to the limits, then eased by `rate * dt`.
    /// `dt` is the frame factor `0x00E049B0` returns (*inferred*: the
    /// player's slow-mode rate).
    pub fn update(&mut self, aim_pitch: f32, dt: f32) {
        let want = (aim_pitch * 0.5).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        for p in &mut self.pitch {
            *p = ease(*p, want, RATE * dt, STEP_CAP);
        }
    }

    /// What `0x00A83330` hangs on the bone: each angle halved (the
    /// `param_3 = 1` branch, `DAT_0163B5E4` = 0.5) as a rotation about x.
    /// DEVIATION (*inferred*): applied in the bone's own frame, as RAY's
    /// look-at (`0x00A15310`); the exe builds it in the model's frame.
    pub fn rotation(&self, i: usize) -> Quat {
        Quat::from_rotation_x(self.pitch[i] * 0.5)
    }

    /// Puts the lean on the pose's bones.
    pub fn apply(&self, skeleton: &Skeleton, pose: &mut Pose) {
        for (i, id) in BONES.iter().enumerate() {
            if let Some(b) = skeleton.index_of(*id).and_then(|k| pose.bones.get_mut(k)) {
                b.rotation *= self.rotation(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leans_toward_half_the_aim_and_clamps() {
        let mut s = SpineAim::default();
        s.update(0.2, 1.0);
        assert!((s.pitch[0] - 0.01).abs() < 1e-6);
        for _ in 0..200 {
            s.update(0.8, 1.0);
        }
        assert!((s.pitch[2] - PITCH_LIMIT).abs() < 1e-4);
        assert!((s.rotation(0).to_euler(bevy::math::EulerRot::XYZ).0 - PITCH_LIMIT * 0.5).abs() < 1e-4);
    }
}
