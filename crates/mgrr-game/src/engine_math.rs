//! Engine math helpers (`Engine: Math and containers`): Euler/quaternion
//! conversions, clamped inverse trig and small vector utilities, as pure
//! functions. Angles are radians; matrices are the D3D9 row-vector layout of
//! `camera_core`. Constants checked in the exe: 2.0 (`01662568`), -2.0
//! (`016c4f58`), pi (`016c4f40`), 0.5 (`01646bc0`), all doubles.

use crate::camera_core::{mul, rot_x, rot_y, rot_z, Mat, IDENTITY};
use crate::follow_cam::wrap;
use bevy::prelude::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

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
/// any other mode is the default branch).
pub fn quat_to_euler(q: [f32; 4], order: u32) -> Vec3 {
    let [x, y, z, w] = q;
    let at = |s: f32, c: f32| (2.0 * s).atan2(c);
    match order {
        1 => Vec3::new(
            at(x * w + z * y, 1.0 - 2.0 * (z * z + x * x)),
            at(y * w + z * x, 1.0 - 2.0 * (y * y + z * z)),
            asin_clamped(2.0 * (y * x - w * z)),
        ),
        2 => Vec3::new(
            asin_clamped(2.0 * (z * y - w * x)),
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
            asin_clamped(2.0 * (z * x - w * y)),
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
}
