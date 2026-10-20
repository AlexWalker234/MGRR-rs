//! Engine math helpers (`Engine: Math and containers`): Euler/quaternion
//! conversions, clamped inverse trig and small vector utilities, as pure
//! functions. Angles are radians; matrices are the D3D9 row-vector layout of
//! `camera_core`. Constants checked in the exe: 2.0 (`01662568`), -2.0
//! (`016c4f58`), pi (`016c4f40`), 0.5 (`01646bc0`), all doubles.

use crate::camera_core::{mul, rot_x, rot_y, rot_z, Mat, IDENTITY};
use crate::follow_cam::wrap;
use bevy::prelude::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};
#[cfg(test)]
use std::f32::consts::FRAC_PI_4;

/// Original: 0x00DDB590 (Euler to quaternion): half angles; returns (x, y, z, w).
pub fn euler_to_quat(e: Vec3) -> [f32; 4] {
    let (sx, cx) = (e.x * 0.5).sin_cos();
    let (sy, cy) = (e.y * 0.5).sin_cos();
    let (sz, cz) = (e.z * 0.5).sin_cos();
    [
        cz * sx * cy - sz * cx * sy,
        cz * cx * sy + sz * sx * cy,
        sz * cx * cy - cz * sy * sx,
        sz * sy * sx + cz * cx * cy,
    ]
}

/// Original: 0x00DDBAA0 (clamped asin): -pi/2 at or below -1, pi/2 at or above 1.
pub fn asin_clamped(v: f32) -> f32 {
    if v <= -1.0 {
        -FRAC_PI_2
    } else if v >= 1.0 {
        FRAC_PI_2
    } else {
        v.asin()
    }
}

/// Original: 0x00DDBB50 (clamped acos): pi at or below -1, 0 at or above 1.
pub fn acos_clamped(v: f32) -> f32 {
    if v <= -1.0 {
        PI
    } else if v >= 1.0 {
        0.0
    } else {
        v.acos()
    }
}

/// Original: 0x00DDBDB0 (wrap each of three angles).
pub fn wrap3(a: Vec3) -> Vec3 {
    Vec3::new(wrap(a.x), wrap(a.y), wrap(a.z))
}

/// Original: 0x00DDEEC0 (wrapped angle-triple sum).
pub fn add_angles(a: Vec3, b: Vec3) -> Vec3 {
    wrap3(a + b)
}

/// Original: 0x00DDEF20 and 0x00DDEF80 (wrapped angle-triple difference).
pub fn sub_angles(a: Vec3, b: Vec3) -> Vec3 {
    wrap3(a - b)
}

/// Original: 0x00DDC1D0 (Euler matrix, thunk 0x00DDC540). Each non-zero angle
/// is applied as `m = R * m` in the order of the mode: 0 XYZ, 1 XZY, 2 YXZ,
/// 3 YZX, 4 ZXY, anything else ZYX.
pub fn euler_matrix(a: Vec3, order: u32) -> Mat {
    let seq: [u8; 3] = match order {
        0 => [0, 1, 2],
        1 => [0, 2, 1],
        2 => [1, 0, 2],
        3 => [1, 2, 0],
        4 => [2, 0, 1],
        _ => [2, 1, 0],
    };
    let mut m = IDENTITY;
    for axis in seq {
        let (ang, r): (f32, fn(f32) -> Mat) = match axis {
            0 => (a.x, rot_x),
            1 => (a.y, rot_y),
            _ => (a.z, rot_z),
        };
        if ang != 0.0 {
            m = mul(&r(ang), &m);
        }
    }
    m
}

/// Original: 0x00DDD140 (scale matrix): identity with the diagonal set.
pub fn scale_matrix(s: Vec3) -> Mat {
    let mut m = IDENTITY;
    m[0] = s.x;
    m[5] = s.y;
    m[10] = s.z;
    m
}

/// Original: 0x00DDD1E0 (quaternion x, y, z, w to Euler angles for a mode 1..5;
/// any other mode is the default branch). Modes 1, 2 and 5 scale the asin
/// term by `DAT_016C4F58` = −2.0 (a double; batch 14 fix, was +2).
pub fn quat_to_euler(q: [f32; 4], order: u32) -> Vec3 {
    let [x, y, z, w] = q;
    let at = |s: f32, c: f32| (2.0 * s).atan2(c);
    match order {
        1 => Vec3::new(
            at(x * w + z * y, 1.0 - 2.0 * (z * z + x * x)),
            at(y * w + z * x, 1.0 - 2.0 * (y * y + z * z)),
            asin_clamped(-2.0 * (y * x - w * z)),
        ),
        2 => Vec3::new(
            asin_clamped(-2.0 * (z * y - w * x)),
            at(x * z + y * w, 1.0 - 2.0 * (x * x + y * y)),
            at(z * w + y * x, 1.0 - 2.0 * (z * z + x * x)),
        ),
        3 => Vec3::new(
            at(z * y - x * w, 1.0 - 2.0 * (z * z + x * x)),
            at(z * x - y * w, 1.0 - 2.0 * (y * y + z * z)),
            asin_clamped(2.0 * (y * x + w * z)),
        ),
        4 => Vec3::new(
            asin_clamped(2.0 * (w * x + z * y)),
            at(x * z - y * w, 1.0 - 2.0 * (x * x + y * y)),
            at(y * x - z * w, 1.0 - 2.0 * (z * z + x * x)),
        ),
        5 => Vec3::new(
            at(x * w + y * z, 1.0 - 2.0 * (y * y + x * x)),
            asin_clamped(-2.0 * (z * x - w * y)),
            at(z * w + y * x, 1.0 - 2.0 * (z * z + y * y)),
        ),
        _ => Vec3::new(
            at(y * z - x * w, 1.0 - 2.0 * (y * y + x * x)),
            asin_clamped(2.0 * (z * x + w * y)),
            at(y * x - z * w, 1.0 - 2.0 * (z * z + y * y)),
        ),
    }
}

/// Original: 0x00DDD760 (as `quat_to_euler`, plus the output w set to 1.0).
pub fn quat_to_euler4(q: [f32; 4], order: u32) -> [f32; 4] {
    let e = quat_to_euler(q, order);
    [e.x, e.y, e.z, 1.0]
}

/// Original: 0x00DDE430 (reflect): `a - 2 (a.b) b`.
pub fn reflect(a: Vec3, b: Vec3) -> Vec3 {
    a - b * (2.0 * a.dot(b))
}

/// Original: 0x00DDF460 (normalise; a zero-length input is copied unchanged).
pub fn normalize_or_copy(v: Vec3) -> Vec3 {
    if v.length_squared() == 0.0 {
        v
    } else {
        v / v.length()
    }
}

/// Original: 0x00DE34C0 (equivalent Euler triple): `(x+pi, pi-y, z+pi)`, wrapped.
pub fn equivalent_euler(e: Vec3) -> Vec3 {
    Vec3::new(wrap(e.x + PI), wrap(PI - e.y), wrap(e.z + PI))
}

/// Original: 0x00DE28E0 (re-orthonormalise a matrix through its Euler angles).
/// The row lengths are sx = |row 0|, sy = |row 1|, sz = |row 2|; the angles are
/// x = atan2(m6 / sz, m10 / sz), y = asin(-m2 / sz) clamped, z = atan2(m1 / sy,
/// m0 / sx), rebuilt as Z, Y, X (`euler_matrix` order 5) with the translation
/// kept and m15 = 1. The exe divides m6 by sz (not sy); kept.
pub fn rebuild_matrix_euler(m: &Mat) -> Mat {
    let len = |i: usize| (m[i] * m[i] + m[i + 1] * m[i + 1] + m[i + 2] * m[i + 2]).sqrt();
    let (sx, sy, sz) = (len(0), len(4), len(8));
    let ax = (m[6] / sz).atan2(m[10] / sz);
    let ay = asin_clamped(-m[2] / sz);
    let az = (m[1] / sy).atan2(m[0] / sx);
    let mut o = euler_matrix(Vec3::new(ax, ay, az), 5);
    o[12] = m[12];
    o[13] = m[13];
    o[14] = m[14];
    o[15] = 1.0;
    o
}

/// The normalise step of 0x00DE2BC0: a zero or NaN vector asserts (string
/// 0x0163D0AC) and falls back to (0, 1, 0).
fn unit_or_up(v: Vec3) -> Vec3 {
    let l2 = v.length_squared();
    if l2 > 0.0 && !v.is_nan() {
        v / l2.sqrt()
    } else {
        Vec3::Y
    }
}

/// Original: 0x00DE2BC0 (turn matrix from `a` toward `b`). The angle is acos of
/// the unit dot product (pi below -0.99999988), times `rate`, capped at `max`;
/// identity when the dot is at least 0.99999988 or the angle is under 0.0009.
/// The axis is a x b, or `reference` x b when the raw angle is past 3.1315927
/// (near antiparallel); a zero axis gives identity. The matrix is the D3DX
/// quaternion rotation about the (normalised) axis, applied as `v * M`.
pub fn turn_toward_matrix(a: Vec3, b: Vec3, reference: Vec3, rate: f32, max: f32) -> Mat {
    let na = unit_or_up(a);
    let nb = unit_or_up(b);
    let d = na.dot(nb);
    if !((d as f64) < 0.999_999_880_790_710_4) {
        return IDENTITY;
    }
    let raw = if (d as f64) < -0.999_999_880_790_710_4 { PI } else { (d as f64).acos() as f32 };
    let mut ang = raw * rate;
    if max < ang {
        ang = max;
    }
    if (ang as f64) < 0.000_899_999_984_540_045_3 {
        return IDENTITY;
    }
    let axis = if raw <= 3.131_592_75 { na.cross(nb) } else { unit_or_up(reference).cross(nb) };
    if axis.x.abs() + axis.y.abs() + axis.z.abs() == 0.0 {
        return IDENTITY;
    }
    bevy::prelude::Mat4::from_quat(bevy::prelude::Quat::from_axis_angle(axis.normalize(), ang)).to_cols_array()
}

/// Original: 0x00B90310 (turn the root matrix toward a point). `root` is the
/// bone-0 matrix (`0x00A12210(0) + 0x10`); `d` = target - its position. None
/// (no change) when |d|^2 <= 0 or |up x d|^2 <= 0.001. Otherwise the turn from
/// `up` toward unit d (reference up x d, `0x00DE2BC0`) is post-multiplied into
/// the root, the position restored and the result re-orthonormalised
/// (`0x00DE28E0`). With its flag set the exe scales `rate` and `max` by the
/// object's `vtable +0x24` value; the caller passes them already scaled.
pub fn turn_root_toward(root: &Mat, target: Vec3, up: Vec3, rate: f32, max: f32) -> Option<Mat> {
    let pos = Vec3::new(root[12], root[13], root[14]);
    let d = target - pos;
    if !(d.length_squared() > 0.0) {
        return None;
    }
    let dn = unit_or_up(d);
    let u = unit_or_up(up);
    let c = u.cross(dn);
    if !(c.length_squared() > 0.001) {
        return None;
    }
    let mut m = mul(root, &turn_toward_matrix(u, dn, c, rate, max));
    m[12] = pos.x;
    m[13] = pos.y;
    m[14] = pos.z;
    Some(rebuild_matrix_euler(&m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn quat_identity_and_half_turn() {
        assert_eq!(euler_to_quat(Vec3::ZERO), [0.0, 0.0, 0.0, 1.0]);
        let q = euler_to_quat(Vec3::new(PI, 0.0, 0.0));
        assert!(near(q[0], 1.0) && near(q[3], 0.0));
    }

    #[test]
    fn clamps() {
        assert_eq!(asin_clamped(-3.0), -FRAC_PI_2);
        assert_eq!(asin_clamped(2.0), FRAC_PI_2);
        assert_eq!(acos_clamped(-1.0), PI);
        assert_eq!(acos_clamped(1.5), 0.0);
        assert!(near(acos_clamped(0.0), FRAC_PI_2));
    }

    #[test]
    fn euler_matrix_order() {
        // Order 0 builds m = Rx*Ry (Z skipped), so a row vector turns about Y first: (0,0,1) -> (1,0,0), which X leaves alone.
        let m = euler_matrix(Vec3::new(FRAC_PI_2, FRAC_PI_2, 0.0), 0);
        let v = crate::camera_core::transform_normal(Vec3::Z, &m);
        assert!((v - Vec3::X).length() < 1e-5, "{v:?}");
        assert_eq!(euler_matrix(Vec3::ZERO, 3), IDENTITY);
    }

    #[test]
    fn quat_round_trip_default() {
        // Default branch is the inverse of the Z,Y,X build for small angles.
        let e = Vec3::new(0.0, 0.5, 0.0);
        let q = euler_to_quat(e);
        let r = quat_to_euler(q, 9);
        assert!(near(r.y, 0.5) && near(r.x, 0.0) && near(r.z, 0.0), "{r:?}");
        assert_eq!(quat_to_euler4(q, 9)[3], 1.0);
    }

    #[test]
    fn vectors() {
        assert_eq!(reflect(Vec3::new(1.0, -1.0, 0.0), Vec3::Y), Vec3::new(1.0, 1.0, 0.0));
        assert_eq!(normalize_or_copy(Vec3::ZERO), Vec3::ZERO);
        assert!(near(normalize_or_copy(Vec3::new(0.0, 3.0, 4.0)).length(), 1.0));
        let e = equivalent_euler(Vec3::new(0.0, 0.0, 0.0));
        assert!(near(e.y, PI) && near(e.x, PI));
        assert_eq!(scale_matrix(Vec3::new(2.0, 3.0, 4.0))[10], 4.0);
        let s = sub_angles(Vec3::new(3.0, 0.0, 0.0), Vec3::new(-3.0, 0.0, 0.0));
        assert!(near(s.x, 6.0 - 2.0 * PI));
    }
    #[test]
    fn rebuild_keeps_rotation_drops_scale() {
        let mut m = euler_matrix(Vec3::new(0.3, -0.4, 1.1), 5);
        for i in 0..3 {
            // Uniform: the exe mixes row lengths (m6 / sz, m1 / sy), so only a
            // uniform scale rebuilds exactly.
            m[i] *= 2.0;
            m[4 + i] *= 2.0;
            m[8 + i] *= 2.0;
        }
        m[12] = 5.0;
        m[15] = 7.0;
        let r = rebuild_matrix_euler(&m);
        let want = euler_matrix(Vec3::new(0.3, -0.4, 1.1), 5);
        for i in 0..12 {
            assert!((r[i] - want[i]).abs() < 1e-4, "{i}: {} {}", r[i], want[i]);
        }
        assert_eq!((r[12], r[15]), (5.0, 1.0));
    }

    #[test]
    fn turn_toward_rate_and_cap() {
        let v = |m: &Mat| crate::camera_core::transform_normal(Vec3::X, m);
        // Half of 90 degrees toward +Z.
        let r = v(&turn_toward_matrix(Vec3::X, Vec3::Z, Vec3::Y, 0.5, 10.0));
        assert!((r - Vec3::new(FRAC_PI_4.cos(), 0.0, FRAC_PI_4.sin())).length() < 1e-5, "{r:?}");
        // Capped at 0.1 rad.
        let r = v(&turn_toward_matrix(Vec3::X, Vec3::Z, Vec3::Y, 1.0, 0.1));
        assert!((r.z.atan2(r.x) - 0.1).abs() < 1e-5);
        assert_eq!(turn_toward_matrix(Vec3::X, Vec3::X * 2.0, Vec3::Y, 1.0, 1.0), IDENTITY);
        assert_eq!(turn_toward_matrix(Vec3::X, Vec3::Z, Vec3::Y, 0.0005, 1.0), IDENTITY);
        // Antiparallel turns about reference x b.
        let r = v(&turn_toward_matrix(Vec3::X, -Vec3::X, Vec3::Z, 0.5, 10.0));
        assert!(r.z.abs() > 0.99 && r.y.abs() < 1e-5, "{r:?}");
    }

    #[test]
    fn turn_root_keeps_position() {
        let mut root = IDENTITY;
        root[12] = 1.0;
        root[13] = 2.0;
        root[14] = 3.0;
        // Target straight along up: up x d is zero, no turn.
        assert!(turn_root_toward(&root, Vec3::new(1.0, 5.0, 3.0), Vec3::Y, 0.5, 1.0).is_none());
        assert!(turn_root_toward(&root, Vec3::new(1.0, 2.0, 3.0), Vec3::Y, 0.5, 1.0).is_none());
        let m = turn_root_toward(&root, Vec3::new(5.0, 2.0, 3.0), Vec3::Y, 1.0, 10.0).unwrap();
        assert_eq!((m[12], m[13], m[14]), (1.0, 2.0, 3.0));
        // Full turn maps up onto the target direction (+X).
        let r = crate::camera_core::transform_normal(Vec3::Y, &m);
        assert!((r - Vec3::X).length() < 1e-4, "{r:?}");
    }
}
