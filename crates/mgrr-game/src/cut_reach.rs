//! Two x87 helpers of the game-work managers (`0x00C20180..0x00C4D770`):
//! the cut-plane reach test (`0x00C450D0`) and the ray point towards a
//! bone (`0x00C2DFF0`).

use bevy::prelude::*;

use crate::camera_core::{transform_normal, Mat};
use crate::engine_math::{asin_clamped, euler_matrix};

/// The Euler angles (ZYX) of the camera matrix, each term divided by the
/// length of its row.
fn camera_angles(m: &Mat) -> Vec3 {
    let row0 = Vec3::new(m[0], m[1], m[2]).length();
    let row2 = Vec3::new(m[8], m[9], m[10]).length();
    Vec3::new(
        (m[6] / row2).atan2(m[10] / row2),
        asin_clamped(-m[2] / row2),
        (m[1] / row0).atan2(m[0] / row0),
    )
}

/// Whether `point` (`param+0x60`) lies within `reach · 0.01` of the cut
/// plane through `plane_point` (`0x01D61910`), measured along the up axis of
/// the camera matrix `cam` (`0x01D618E0`) rebuilt from its Euler angles
/// (`0x00DDC1D0`, ZYX). `reach` is the value read from `param+0x30`.
///
/// Original: 0x00C450D0
pub fn within_cut_reach(reach: f32, point: Vec3, cam: &Mat, plane_point: Vec3) -> bool {
    let limit = reach * 0.01;
    let axis = transform_normal(Vec3::Y, &euler_matrix(camera_angles(cam), 5));
    (axis.dot(plane_point) - axis.dot(point)).abs() < limit
}

/// The height above Raiden's position the ray starts at.
pub const RAY_LIFT: f32 = 1.35;

/// Cast from 1.35 above Raiden (along his rotated up axis) to the bone
/// (`0x00A12210(param_2+8)`, its `+0x40`) and, on a hit, return the hit
/// point pushed `push` along the start→bone direction. The ray goes through
/// `cast(start, end)` (filter `0x009F8B40` / `0x00410130` / `0x00445D40`,
/// cast `0x0090B130`). A zero-length direction stays zero.
///
/// Original: 0x00C2DFF0
pub fn ray_to_bone(raiden_rot: &Mat, raiden_pos: Vec3, bone: Vec3, push: f32, cast: &mut dyn FnMut(Vec3, Vec3) -> Option<Vec3>) -> Option<Vec3> {
    // DEVIATION: the exe works on 4-lane vectors; the w lane of the result
    // is not modelled.
    let up = transform_normal(Vec3::Y, raiden_rot);
    let start = raiden_pos + up * RAY_LIFT;
    let hit = cast(start, bone)?;
    let d = bone - start;
    let dir = if d == Vec3::ZERO {
        d
    } else if d.length_squared() > 0.0 {
        d.normalize()
    } else {
        // The exe logs 0x0163D0AC here.
        Vec3::Y
    };
    Some(hit + dir * push)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_core::IDENTITY;

    #[test]
    fn reach_identity_camera() {
        // Identity camera: up axis is +Y, so only the height difference counts.
        let p = Vec3::new(5.0, 1.0, 3.0);
        assert!(within_cut_reach(100.0, p, &IDENTITY, Vec3::new(0.0, 1.5, 0.0)));
        assert!(!within_cut_reach(100.0, p, &IDENTITY, Vec3::new(0.0, 2.5, 0.0)));
        assert!(!within_cut_reach(0.0, p, &IDENTITY, p));
    }

    #[test]
    fn ray_pushes_along_direction() {
        let bone = Vec3::new(0.0, 1.35, 10.0);
        let mut seen = None;
        let r = ray_to_bone(&IDENTITY, Vec3::ZERO, bone, 2.0, &mut |s, e| {
            seen = Some((s, e));
            Some(Vec3::new(0.0, 1.35, 4.0))
        });
        assert_eq!(seen, Some((Vec3::new(0.0, 1.35, 0.0), bone)));
        assert_eq!(r, Some(Vec3::new(0.0, 1.35, 6.0)));
        assert_eq!(ray_to_bone(&IDENTITY, Vec3::ZERO, bone, 2.0, &mut |_, _| None), None);
        // Bone at the start point: no push.
        let s = Vec3::new(0.0, 1.35, 0.0);
        assert_eq!(ray_to_bone(&IDENTITY, Vec3::ZERO, s, 2.0, &mut |_, _| Some(s)), Some(s));
    }
}
