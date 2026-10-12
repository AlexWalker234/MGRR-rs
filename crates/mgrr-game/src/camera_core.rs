//! Camera math of the engine (`Engine: Camera states`): the vector helpers, the
//! look-at, Euler placement and the 0x4C-byte view record that every camera
//! state copies around (`docs/re/camera_raiden.md`, `docs/re/functions.md`).
//!
//! Matrices are D3D9 row-major arrays (`[f32; 16]`, row-vector convention, the
//! translation in elements 12..15), exactly the exe's memory layout, so the
//! offsets quoted in the notes index them directly. *Inferred*: the default up
//! `DAT_01BEA920` is zero in the file image (it is set at run time); (0, 1, 0)
//! is assumed.

use bevy::prelude::Vec3;

/// A D3D9 4x4 matrix, row-major, row vectors (`v * M`).
pub type Mat = [f32; 16];

pub const IDENTITY: Mat = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
/// The engine's default up vector (`DAT_01BEA920`, *inferred* (0, 1, 0)).
pub const DEFAULT_UP: Vec3 = Vec3::Y;

/// `D3DXMatrixMultiply(out, a, b)` = `a * b`.
pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            o[r * 4 + c] = (0..4).map(|k| a[r * 4 + k] * b[k * 4 + c]).sum();
        }
    }
    o
}

/// `D3DXVec3TransformNormal`: the vector times the upper 3x3 (no translation).
pub fn transform_normal(v: Vec3, m: &Mat) -> Vec3 {
    Vec3::new(
        v.x * m[0] + v.y * m[4] + v.z * m[8],
        v.x * m[1] + v.y * m[5] + v.z * m[9],
        v.x * m[2] + v.y * m[6] + v.z * m[10],
    )
}

/// The translation row (elements 12..15).
pub fn translation(m: &Mat) -> Vec3 {
    Vec3::new(m[12], m[13], m[14])
}

/// `D3DXMatrixInverse` (general 4x4; identity for a singular matrix, *inferred*).
pub fn inverse(m: &Mat) -> Mat {
    let g = bevy::prelude::Mat4::from_cols_array(m);
    if g.determinant().abs() < 1e-30 {
        return IDENTITY;
    }
    g.inverse().to_cols_array()
}

/// `D3DXMatrixTranspose`.
pub fn transpose(m: &Mat) -> Mat {
    let mut o = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            o[r * 4 + c] = m[c * 4 + r];
        }
    }
    o
}

/// `D3DXMatrixRotationX`.
pub fn rot_x(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[5] = c;
    m[6] = s;
    m[9] = -s;
    m[10] = c;
    m
}

/// `D3DXMatrixRotationY`.
pub fn rot_y(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[0] = c;
    m[2] = -s;
    m[8] = s;
    m[10] = c;
    m
}

/// `D3DXMatrixRotationZ`.
pub fn rot_z(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[0] = c;
    m[1] = s;
    m[4] = -s;
    m[5] = c;
    m
}

/// Original: 0x00DDC1D0 order 5 (the camera's): `Rx * Ry * Rz`, each factor skipped when
/// its angle is exactly zero. `a` = (pitch x, yaw y, roll z).
pub fn euler5(a: Vec3) -> Mat {
    let mut m = IDENTITY;
    if a.z != 0.0 {
        m = mul(&rot_z(a.z), &m);
    }
    if a.y != 0.0 {
        m = mul(&rot_y(a.y), &m);
    }
    if a.x != 0.0 {
        m = mul(&rot_x(a.x), &m);
    }
    m
}

/// Original: 0x00DB5C70: normalise with a 0.001 floor. Below it the result is the
/// default up's x / z with the input's y, normalised; (0, 1, 0) if that is
/// zero. The fourth component is divided by the length too (returned as `w`).
pub fn normalize_floor(v: Vec3, w: f32) -> (Vec3, f32) {
    let l = v.length();
    if l > 0.001 {
        return (v / l, w / l);
    }
    let f = Vec3::new(DEFAULT_UP.x, v.y, DEFAULT_UP.z);
    (normalize_or_up(f), 0.0)
}

fn normalize_or_up(v: Vec3) -> Vec3 {
    if v.length_squared() > 0.0 {
        v.normalize()
    } else {
        Vec3::Y
    }
}

/// Original: 0x00DB5FE0: `a x b` normalised; when they are parallel (|a.b| >= 0.999) or
/// the product is shorter than 0.001, `a` is replaced by (0, 1, 0) (by the
/// negated default up when |b.y| >= 0.999) and crossed instead.
pub fn cross_norm_a(a: Vec3, b: Vec3) -> Vec3 {
    if a.dot(b).abs() < 0.999 {
        let c = a.cross(b);
        if c.length() > 0.001 {
            return c / c.length();
        }
    }
    let alt = if b.y.abs() >= 0.999 { -DEFAULT_UP } else { Vec3::Y };
    normalize_or_up(alt.cross(b))
}

/// Original: 0x00DB61D0: the second form of the same cross. Its fallback crosses `a`
/// with (1, 0, 0) when |a.y| >= 0.999 and with the zero vector otherwise (so
/// the result there is (0, 1, 0)).
pub fn cross_norm_b(a: Vec3, b: Vec3) -> Vec3 {
    if a.dot(b).abs() < 0.999 {
        let c = a.cross(b);
        if c.length() > 0.001 {
            return c / c.length();
        }
    }
    let alt = if a.y.abs() >= 0.999 { Vec3::X } else { Vec3::ZERO };
    normalize_or_up(a.cross(alt))
}

/// Original: 0x00DB6410: the look-at matrix, rows right / up / forward / eye
/// (forward = the floored-normalised `target - eye`). About 22 callers.
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat {
    let (fwd, _) = normalize_floor(target - eye, 0.0);
    let right = cross_norm_a(up, fwd);
    let upv = cross_norm_b(fwd, right);
    [
        right.x, right.y, right.z, 0., upv.x, upv.y, upv.z, 0., fwd.x, fwd.y, fwd.z, 0., eye.x, eye.y, eye.z, 1.,
    ]
}

/// Original: 0x00DA6EF0: a point rotated by Euler angles (order 5) in a frame, plus the
/// frame's translation: `p * (Euler * frame)3x3 + frame.t`.
pub fn point_in_frame(p: Vec3, angles: Vec3, frame: &Mat) -> Vec3 {
    let m = mul(&euler5(angles), frame);
    transform_normal(p, &m) + translation(&m)
}

/// Original: 0x00DA0730: the camera axis, (1, 0, 0) turned by the angles (`cCameraGame`
/// `+0x1E0`, order 5) and the frame (`+0x390`), plus the vector `+0x3C0`,
/// times `scale`.
pub fn camera_axis(angles: Vec3, frame: &Mat, plus: Vec3, scale: f32) -> Vec3 {
    let v = transform_normal(transform_normal(Vec3::X, &euler5(angles)), frame);
    (v + plus) * scale
}

/// Original: 0x00DA0640: the rotation-only view of a camera: the right-handed look-at
/// (`0x00DE01A0`) from eye / target / up with the translation zeroed, inverted.
pub fn rotation_only_view(eye: Vec3, target: Vec3, up: Vec3) -> Mat {
    let mut m = mgrr_stage::shadow::look_at_rh(eye, target, up).to_cols_array();
    m[12] = 0.0;
    m[13] = 0.0;
    m[14] = 0.0;
    inverse(&m)
}

/// The view record (0x4C bytes): the camera states keep one and copy it around.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViewRecord {
    /// `+0x00`
    pub eye: [f32; 4],
    /// `+0x10`
    pub target: [f32; 4],
    /// `+0x20..+0x2C`: copied whole by `0x00DA01F0`, never written by
    /// Original: 0x00DA8900 (*meaning not traced*).
    pub reserved: [f32; 4],
    /// `+0x30`
    pub up: [f32; 4],
    /// `+0x40`
    pub roll: f32,
    /// `+0x44`
    pub distance: f32,
    /// `+0x48`
    pub fov: f32,
}

impl ViewRecord {
    /// Original: 0x00DA01F0: copy the whole record (19 words; ~34 callers).
    pub fn copy_from(&mut self, src: &ViewRecord) {
        *self = *src;
    }

    /// Original: 0x00DA8900: the camera's view record out: eye `+0x1B0`, target
    /// `+0x1C0`, up `+0x1D0`, roll `+0x1E8`, fov `+0x94`; the distance is
    /// |eye - target|. The reserved words stay as they were.
    pub fn set_from_camera(&mut self, eye: [f32; 4], target: [f32; 4], up: [f32; 4], roll: f32, fov: f32) {
        self.eye = eye;
        self.target = target;
        self.up = up;
        self.roll = roll;
        self.fov = fov;
        let d = Vec3::new(eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]);
        self.distance = d.length();
    }
}

/// Original: 0x00DA9820: the view angles of a view record: (pitch, yaw + pi wrapped,
/// roll). Pitch = atan2(dy, horizontal length) of `target - eye`, yaw = atan2(-dx,
/// -dz) (stored as `wrap(yaw + pi)`), roll from the up vector turned by
/// `Ry(-yaw)` then `Rx(-pitch)`. *Inferred*: the roll's atan2 argument order and
/// which of the outputs holds which angle follow the sister routine
/// Original: 0x00DE5380 (the x87 stack layout of this one was not resolved).
pub fn view_angles(r: &ViewRecord) -> Vec3 {
    let d = Vec3::new(r.target[0] - r.eye[0], r.target[1] - r.eye[1], r.target[2] - r.eye[2]);
    let pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    let yaw = (-d.x).atan2(-d.z);
    let u = transform_normal(Vec3::new(r.up[0], r.up[1], r.up[2]), &rot_y(-yaw));
    let u = transform_normal(u, &rot_x(-pitch));
    Vec3::new(pitch, crate::follow_cam::wrap(yaw + std::f32::consts::PI), (-u.x).atan2(u.y))
}

/// The wall-steer frame (`0x00DB8F60` output, 16 floats): two points, the normal
/// and the up axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallFrame {
    /// `+0x00` / `+0x10`: the two input points shifted.
    pub a: [f32; 4],
    pub b: [f32; 4],
    /// `+0x20`: the wall normal as given; `+0x30`: (0, 1, 0).
    pub normal: [f32; 4],
    pub up: [f32; 4],
}

/// Original: 0x00DB8F60: the wall-steer frame: the horizontal direction `dir` from `a`
/// to `b` (y dropped, floored-normalised), `right` = up x dir (the first cross
/// form), and both points are moved by `-n.z * dir - n.x * right + (0, n.y, 0)`
/// (the y term as the exe's expression reads: `n.y` plus `right.y * -n.x`).
/// The normal and (0, 1, 0) are stored beside them.
pub fn wall_steer_frame(a: [f32; 4], b: [f32; 4], normal: [f32; 4]) -> WallFrame {
    let (dir, _) = normalize_floor(Vec3::new(b[0] - a[0], 0.0, b[2] - a[2]), b[3] - a[3]);
    let right = cross_norm_a(Vec3::Y, dir);
    let shift = dir * -normal[2] + right * -normal[0] + Vec3::new(0.0, normal[1], 0.0);
    let mv = |p: [f32; 4]| [p[0] - shift.x, p[1] - shift.y, p[2] - shift.z, p[3]];
    WallFrame { a: mv(a), b: mv(b), normal, up: [0.0, 1.0, 0.0, 0.0] }
}

/// Original: 0x00DA45A0 / 0x00DA46A0: the point a camera look-target / eye anchor
/// resolves to. `frame` = the anchor's bone / object matrix: `offset` turned by
/// it plus its translation (the caller picks the object, falling back to the
/// player's frame as the exe does); with no frame at all the offset is the
/// world point itself.
pub fn anchor_point(offset: Vec3, frame: Option<&Mat>) -> Vec3 {
    match frame {
        Some(f) => transform_normal(offset, f) + translation(f),
        None => offset,
    }
}

/// Original: 0x00DA47A0 / 0x00DB85A0: a camera fixed to a given eye / target: mode
/// `+0x94`, type `+0x90` = 0, both object handles cleared, eye `+0x10`, target
/// `+0x20`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FixedAnchors {
    pub mode: u32,
    pub kind: u32,
    pub eye_handle: Option<u32>,
    pub target_handle: Option<u32>,
    pub eye: [f32; 4],
    pub target: [f32; 4],
}

impl FixedAnchors {
    /// `0x00DA47A0(mode, target, eye)`.
    pub fn set_fixed(&mut self, mode: u32, target: [f32; 4], eye: [f32; 4]) {
        self.mode = mode;
        self.kind = 0;
        self.eye_handle = None;
        self.target_handle = None;
        self.eye = eye;
        self.target = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn normalize_floor_cases() {
        let (v, w) = normalize_floor(Vec3::new(0.0, 0.0, 2.0), 4.0);
        assert!(close(v, Vec3::Z) && (w - 2.0).abs() < 1e-6);
        let (v, _) = normalize_floor(Vec3::new(0.0005, -0.0004, 0.0), 1.0);
        assert!(close(v, -Vec3::Y));
        let (v, _) = normalize_floor(Vec3::ZERO, 1.0);
        assert!(close(v, Vec3::Y));
    }

    #[test]
    fn cross_forms_fall_back() {
        assert!(close(cross_norm_a(Vec3::Y, Vec3::Z), Vec3::X));
        assert!(close(cross_norm_a(Vec3::Z, Vec3::Z), Vec3::Y.cross(Vec3::Z)));
        assert!(close(cross_norm_a(Vec3::Y, Vec3::Y), Vec3::Y));
        assert!(close(cross_norm_b(Vec3::Z, Vec3::X), Vec3::Y));
        assert!(close(cross_norm_b(Vec3::Y, Vec3::Y), Vec3::Y.cross(Vec3::X).normalize()));
        assert!(close(cross_norm_b(Vec3::X, Vec3::X), Vec3::Y));
    }

    #[test]
    fn look_at_rows() {
        let m = look_at(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 13.0), Vec3::Y);
        assert!(close(Vec3::new(m[0], m[1], m[2]), Vec3::X));
        assert!(close(Vec3::new(m[4], m[5], m[6]), Vec3::Y));
        assert!(close(Vec3::new(m[8], m[9], m[10]), Vec3::Z));
        assert_eq!((m[12], m[13], m[14], m[15]), (1.0, 2.0, 3.0, 1.0));
    }

    #[test]
    fn euler5_applies_x_first() {
        // (0, 0, -3) pitched about X by 0.3 then yawed about Y by 0.7 (row vectors).
        let a = Vec3::new(0.3, 0.7, 0.0);
        let v = transform_normal(Vec3::new(0.0, 0.0, -3.0), &euler5(a));
        let after_x = Vec3::new(0.0, 3.0 * 0.3f32.sin(), -3.0 * 0.3f32.cos());
        let want = Vec3::new(
            after_x.x * 0.7f32.cos() + after_x.z * 0.7f32.sin(),
            after_x.y,
            -after_x.x * 0.7f32.sin() + after_x.z * 0.7f32.cos(),
        );
        assert!(close(v, want), "{v:?} vs {want:?}");
    }

    #[test]
    fn frame_point_and_axis() {
        let mut f = IDENTITY;
        f[12] = 5.0;
        f[13] = 1.0;
        let p = point_in_frame(Vec3::new(0.0, 0.0, -2.0), Vec3::ZERO, &f);
        assert!(close(p, Vec3::new(5.0, 1.0, -2.0)));
        let a = camera_axis(Vec3::ZERO, &IDENTITY, Vec3::new(0.0, 1.0, 0.0), 2.0);
        assert!(close(a, Vec3::new(2.0, 2.0, 0.0)));
    }

    #[test]
    fn view_record() {
        let mut r = ViewRecord::default();
        r.set_from_camera([0., 0., 0., 0.], [3., 4., 0., 0.], [0., 1., 0., 0.], 0.5, 0.87);
        assert_eq!(r.distance, 5.0);
        let mut c = ViewRecord::default();
        c.copy_from(&r);
        assert_eq!(c, r);
    }

    #[test]
    fn rotation_only_view_has_no_translation() {
        let m = rotation_only_view(Vec3::new(10.0, 3.0, 2.0), Vec3::new(10.0, 3.0, 12.0), Vec3::Y);
        assert_eq!((m[12], m[13], m[14]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn angles_of_a_record() {
        let mut r = ViewRecord::default();
        r.set_from_camera([0., 0., 0., 0.], [0., 5., 5., 0.], [0., 1., 0., 0.], 0.0, 0.0);
        let a = view_angles(&r);
        assert!((a.x - std::f32::consts::FRAC_PI_4).abs() < 1e-5);
        // looking along +z: yaw = pi, stored + pi wrapped = 0 (+-2 pi)
        assert!(a.y.abs() < 1e-4 || (a.y.abs() - std::f32::consts::TAU).abs() < 1e-4);
        assert!(a.z.abs() < 1e-5);
    }

    #[test]
    fn wall_frame() {
        // wall running along x at z = 0, normal +z: the points move by +n.z * dir (shift = -n.z * dir, subtracted)
        let f = wall_steer_frame([0., 0., 0., 0.], [10., 0., 0., 0.], [0., 0., 1., 0.]);
        assert!((f.a[0] - 1.0).abs() < 1e-5 && (f.b[0] - 11.0).abs() < 1e-5 && f.a[1] == 0.0 && f.a[2] == 0.0);
        assert_eq!(f.up, [0., 1., 0., 0.]);
    }

    #[test]
    fn anchors() {
        assert_eq!(anchor_point(Vec3::new(1.0, 2.0, 3.0), None), Vec3::new(1.0, 2.0, 3.0));
        let mut f = rot_y(std::f32::consts::FRAC_PI_2);
        f[13] = 1.0;
        assert!(close(anchor_point(Vec3::Z, Some(&f)), Vec3::new(1.0, 1.0, 0.0)));
        let mut a = FixedAnchors { eye_handle: Some(3), target_handle: Some(4), ..Default::default() };
        a.set_fixed(2, [1., 2., 3., 0.], [4., 5., 6., 0.]);
        assert_eq!((a.mode, a.eye_handle, a.target_handle, a.eye[0], a.target[0]), (2, None, None, 4.0, 1.0));
    }
}
