//! The engine camera record ("Hw" camera + projection + frustum) that
//! `cCameraGame` embeds (`Engine: Camera states`). Offsets in the item docs are
//! relative to the embedded sub-object: the view part sits at `cCameraGame +
//! 0xB0` (eye `+0x1B0` = view part `+0x100`), the projection part at `+0x00`
//! (matrix `+0x10`, fov `+0x94`, near / far `+0x98` / `+0x9C`), the frustum part
//! at `+0x2D0` (side planes `+0x2E0..`, near / far `+0x344` / `+0x348`).
//!
//! *Inferred* constants (their globals are zero in the file image): the
//! threshold of the "up is almost along the view" swap in the plane set-up is
//! `0.99` (a double); the orthographic planes' flip factor is `-1.0`.

use crate::camera_core::*;
use bevy::prelude::Vec3;

/// Original: 0x00DE4EC0 / `0x00DE5D10`..: the view part of a camera.
#[derive(Debug, Clone, PartialEq)]
pub struct HwCamera {
    /// `+0x00` view matrix, `+0x40` its transposed rotation, `+0x80` inverse.
    pub view: Mat,
    pub view_rot_t: Mat,
    pub view_inv: Mat,
    /// `+0x100` / `+0x110` / `+0x120` (4 floats each; w kept).
    pub eye: [f32; 4],
    pub target: [f32; 4],
    pub up: [f32; 4],
    /// `+0x130` pitch, `+0x134` yaw, `+0x138` roll.
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    /// `+0x140` kind, `+0x144` distance |target - eye|.
    pub kind: u32,
    pub distance: f32,
}

fn v3(a: [f32; 4]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

impl HwCamera {
    /// Original: 0x00DE4EC0: defaults: eye 0, target (0, 0, 1) (w kept), up (0, 1, 0),
    /// roll / angles 0, kind 2, distance 1. The matrices are left as they were.
    pub fn defaults(&mut self) {
        self.eye[..3].fill(0.0);
        self.target[0] = 0.0;
        self.target[1] = 0.0;
        self.target[2] = 1.0;
        self.up[0] = 0.0;
        self.up[1] = 1.0;
        self.up[2] = 0.0;
        self.pitch = 0.0;
        self.yaw = 0.0;
        self.roll = 0.0;
        self.kind = 2;
        self.distance = 1.0;
    }

    /// Original: 0x00DE5380: pitch = atan2(dy, horizontal length) of `target - eye`,
    /// yaw = atan2(-dx, -dz), roll from the up vector turned by `Ry(-yaw)` then
    /// `Rx(-pitch)`: atan2(-x, y) of the result (the argument order of this last
    /// atan2 is *inferred* from the stack layout; zero for an upright camera).
    pub fn update_angles(&mut self) {
        let d = v3(self.target) - v3(self.eye);
        self.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
        self.yaw = (-d.x).atan2(-d.z);
        let u = transform_normal(v3(self.up), &rot_y(-self.yaw));
        let u = transform_normal(u, &rot_x(-self.pitch));
        self.roll = (-u.x).atan2(u.y);
    }

    /// Original: 0x00DE54E0: `+0x144` = |target - eye|.
    pub fn update_distance(&mut self) {
        self.distance = (v3(self.target) - v3(self.eye)).length();
    }

    /// Original: 0x00DE5F20: set the eye, angles and distance.
    pub fn set_eye(&mut self, eye: [f32; 4]) {
        self.eye = eye;
        self.update_angles();
        self.update_distance();
    }

    /// Original: 0x00DE5FC0: set the target, angles and distance.
    pub fn set_target(&mut self, target: [f32; 4]) {
        self.target = target;
        self.update_angles();
        self.update_distance();
    }

    /// Original: 0x00DE6060: set the up vector and the angles.
    pub fn set_up(&mut self, up: [f32; 4]) {
        self.up = up;
        self.update_angles();
    }

    /// Original: 0x00DE5D10: set eye / target / up, then the angles and the distance.
    pub fn set_all(&mut self, eye: [f32; 4], target: [f32; 4], up: [f32; 4]) {
        self.eye = eye;
        self.target = target;
        self.up = up;
        self.update_angles();
        self.update_distance();
    }

    /// Original: 0x00DE6410: the view matrix from eye / target / up (`0x00DE01A0`, the
    /// right-handed look-at) and its transposed rotation `+0x40` (translation
    /// zeroed first).
    pub fn rebuild_view(&mut self) {
        self.view = mgrr_stage::shadow::look_at_rh(v3(self.eye), v3(self.target), v3(self.up)).to_cols_array();
        let mut r = self.view;
        r[12] = 0.0;
        r[13] = 0.0;
        r[14] = 0.0;
        self.view_rot_t = transpose(&r);
    }

    /// Original: 0x00DE5170: the inverse view `+0x80`.
    pub fn update_inverse(&mut self) {
        self.view_inv = inverse(&self.view);
    }

    /// Original: 0x00DE5180: set the view matrix and its inverse.
    pub fn set_view(&mut self, m: &Mat) {
        self.view = *m;
        self.view_inv = inverse(&self.view);
    }
}

impl Default for HwCamera {
    fn default() -> Self {
        HwCamera {
            view: IDENTITY,
            view_rot_t: IDENTITY,
            view_inv: IDENTITY,
            eye: [0.0; 4],
            target: [0.0; 4],
            up: [0.0, 1.0, 0.0, 0.0],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            kind: 2,
            distance: 1.0,
        }
    }
}

/// Original: 0x00DDCCC0: the perspective matrix (D3DX right-handed form, depth 0..1) from
/// fov, aspect, near, far and an optional offset pair. The offsets land in
/// elements 8 / 9 times -2 (the exe passes 0, 0 here).
pub fn perspective(fov: f32, aspect: f32, near: f32, far: f32, off_x: f32, off_y: f32) -> Mat {
    let h = fov * 0.5;
    let cot = h.cos() / h.sin();
    let q = far / (near - far);
    let mut m = [0.0; 16];
    m[0] = cot / aspect;
    m[5] = cot;
    m[10] = q;
    m[8] = off_x * -2.0;
    m[9] = off_y * -2.0;
    m[11] = -1.0;
    m[14] = q * near;
    m
}

/// The projection part (`cCameraGame +0x00`).
#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    pub proj: Mat,
    pub proj_inv: Mat,
    /// `+0x90` aspect, `+0x94` fov, `+0x98` near, `+0x9C` far, `+0xA0` use `+0x90`.
    pub aspect: f32,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub custom_aspect: bool,
}

impl Projection {
    /// Original: 0x00DA8390's projection defaults: fov 50 degrees (0.87266463), aspect
    /// 16:9, near 0.1, far 10000, no custom aspect.
    pub fn defaults() -> Self {
        let mut p = Projection {
            proj: IDENTITY,
            proj_inv: IDENTITY,
            aspect: 16.0 / 9.0,
            fov: 0.872_664_63,
            near: 0.1,
            far: 10000.0,
            custom_aspect: false,
        };
        p.rebuild(16.0 / 9.0);
        p
    }

    /// Original: 0x00DE5AA0: the projection from fov, aspect (the backbuffer's, or 16:9
    /// when it is not available: `screen_aspect`; `+0x90` when `+0xA0` is set),
    /// near and far, and its inverse.
    pub fn rebuild(&mut self, screen_aspect: f32) {
        let a = if self.custom_aspect { self.aspect } else { screen_aspect };
        self.proj = perspective(self.fov, a, self.near, self.far, 0.0, 0.0);
        self.proj_inv = inverse(&self.proj);
    }

    /// Original: 0x00DE5B30: set the projection matrix and its inverse.
    pub fn set_matrix(&mut self, m: &Mat) {
        self.proj = *m;
        self.proj_inv = inverse(&self.proj);
    }
}

/// The frustum part (`cCameraGame +0x2D0`), 32 floats.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frustum {
    /// `+0x00` the view-direction plane (normal, d).
    pub dir: [f32; 4],
    /// `+0x10..+0x4F` four side planes (outward normals, d).
    pub sides: [[f32; 4]; 4],
    /// `+0x50` the eye.
    pub eye: [f32; 4],
    /// `+0x60` aspect, `+0x64` / `+0x68` horizontal factors, `+0x6C` / `+0x70`
    /// cos / sin of the half fov.
    pub aspect: f32,
    pub h_cos: f32,
    pub h_sin: f32,
    pub cos_half: f32,
    pub sin_half: f32,
    /// `+0x74` / `+0x78` near / far along the view direction.
    pub near: f32,
    pub far: f32,
}

fn unit_or_up(v: Vec3) -> Vec3 {
    if v.length_squared() > 0.0 {
        v.normalize()
    } else {
        Vec3::Y
    }
}

fn plane(n: Vec3, eye: Vec3) -> [f32; 4] {
    [n.x, n.y, n.z, -n.dot(eye)]
}

impl Frustum {
    /// Original: 0x00DE5560: aspect = w / h (a negative int is read as unsigned, + 2^32),
    /// the half-fov cos / sin, the side-plane factors, near / far; the side
    /// planes cleared.
    pub fn setup(&mut self, fov: f32, near: f32, far: f32, w: i32, h: i32) {
        let uw = if w < 0 { w as f32 + 4_294_967_296.0 } else { w as f32 };
        let uh = if h < 0 { h as f32 + 4_294_967_296.0 } else { h as f32 };
        self.aspect = uw / uh;
        self.set_fov(fov);
        self.near = near;
        self.far = far;
        self.sides = [[0.0; 4]; 4];
    }

    /// Original: 0x00DE59F0: the side-plane factors from a new fov (aspect kept):
    /// `+0x6C` = cos(fov/2), `+0x70` = sin(fov/2), `+0x64` / `+0x68` = cos and
    /// sin * aspect over sqrt(cos^2 + (sin * aspect)^2).
    pub fn set_fov(&mut self, fov: f32) {
        let h = fov * 0.5;
        let (s, c) = h.sin_cos();
        self.cos_half = c;
        self.sin_half = s;
        let n = ((s * self.aspect).powi(2) + c * c).sqrt();
        self.h_cos = c / n;
        self.h_sin = s * self.aspect / n;
    }

    /// The view axes (direction, lateral, vertical). The perspective set-up
    /// crosses `up x dir` for the lateral axis, the orthographic one `dir x up`
    /// (the opposite sign); the vertical axis is the same in both.
    fn basis(eye: Vec3, target: Vec3, up: Vec3, ortho: bool) -> (Vec3, Vec3, Vec3) {
        let d = target - eye;
        let n = if d.length_squared() > 0.0 { d.normalize() } else { Vec3::Y };
        // The exe swaps the up's y and z when |up . n| > 0.99 (*threshold inferred*).
        let a = if up.dot(n).abs() > 0.99 { Vec3::new(up.x, up.z, up.y) } else { up };
        let lat = if ortho { n.cross(a) } else { a.cross(n) };
        let vert = unit_or_up(if ortho { lat.cross(n) } else { n.cross(lat) });
        (n, unit_or_up(lat), vert)
    }

    /// Original: 0x00DE6460: the planes of a perspective view: the view-direction plane
    /// at the eye and four side planes from the factors (`+0x64..+0x70`); the
    /// eye stored. `lateral` = the sideways axis, `vert` = the vertical one.
    pub fn set_planes(&mut self, eye: [f32; 4], target: [f32; 4], up: [f32; 4]) {
        let e = v3(eye);
        let (n, lat, vert) = Self::basis(e, v3(target), v3(up), false);
        self.dir = plane(n, e);
        let (a, b) = (self.h_cos, -self.h_sin);
        self.sides[0] = plane(n * b + lat * a, e);
        self.sides[1] = plane(n * b - lat * a, e);
        let (a, b) = (self.cos_half, -self.sin_half);
        self.sides[2] = plane(n * b + vert * a, e);
        self.sides[3] = plane(n * b - vert * a, e);
        self.eye = eye;
    }

    /// Original: 0x00DE6B20: the orthographic planes: side planes offset by the extents:
    /// along the lateral axis the band runs from `p5` (low, negative) to `p6`,
    /// along the vertical axis from `p7` to `p8`; near / far = `n`, `f`. The
    /// second pair of normals is the first negated (*factor -1.0 inferred*).
    #[allow(clippy::too_many_arguments)]
    pub fn set_planes_ortho(&mut self, eye: [f32; 4], target: [f32; 4], up: [f32; 4], p5: f32, p6: f32, p7: f32, p8: f32, n: f32, f: f32) {
        let e = v3(eye);
        let (dir, lat, vert) = Self::basis(e, v3(target), v3(up), true);
        self.dir = plane(dir, e);
        let flip = -1.0;
        self.sides[0] = [lat.x, lat.y, lat.z, -lat.dot(e) - p6];
        self.sides[1] = [vert.x, vert.y, vert.z, -vert.dot(e) - p8];
        let (l2, v2) = (lat * flip, vert * flip);
        self.sides[2] = [l2.x, l2.y, l2.z, p5 - l2.dot(e)];
        self.sides[3] = [v2.x, v2.y, v2.z, p7 - v2.dot(e)];
        self.near = n;
        self.far = f;
        self.eye = eye;
    }

    fn depth(&self, p: Vec3) -> f32 {
        self.dir[0] * p.x + self.dir[1] * p.y + self.dir[2] * p.z + self.dir[3]
    }

    /// Original: 0x00DE5650: sphere test: within the near / far band (grown by `r`) and
    /// not beyond any side plane by more than `r`.
    pub fn sphere(&self, p: Vec3, r: f32) -> bool {
        let d = self.depth(p);
        if d < self.near - r || d > self.far + r {
            return false;
        }
        self.sphere_sides(p, r)
    }

    /// Original: 0x00DE5710: the same without the far plane.
    pub fn sphere_no_far(&self, p: Vec3, r: f32) -> bool {
        if self.depth(p) < self.near - r {
            return false;
        }
        self.sphere_sides(p, r)
    }

    fn sphere_sides(&self, p: Vec3, r: f32) -> bool {
        self.sides.iter().all(|s| s[0] * p.x + s[1] * p.y + s[2] * p.z + s[3] <= r)
    }

    fn box_reach(n: Vec3, e: Vec3) -> f32 {
        n.x.abs() * e.x + n.y.abs() * e.y + n.z.abs() * e.z
    }

    fn box_sides(&self, c: Vec3, e: Vec3) -> bool {
        self.sides.iter().all(|s| {
            let n = Vec3::new(s[0], s[1], s[2]);
            n.dot(c) + s[3] <= Self::box_reach(n, e)
        })
    }

    /// Original: 0x00DE57B0: box test (centre + half extents) with near and far.
    pub fn aabb(&self, c: Vec3, e: Vec3) -> bool {
        let r = Self::box_reach(Vec3::new(self.dir[0], self.dir[1], self.dir[2]), e);
        let d = self.depth(c);
        if d < self.near - r || d > self.far + r {
            return false;
        }
        self.box_sides(c, e)
    }

    /// Original: 0x00DE58E0: the same without the far plane.
    pub fn aabb_no_far(&self, c: Vec3, e: Vec3) -> bool {
        let r = Self::box_reach(Vec3::new(self.dir[0], self.dir[1], self.dir[2]), e);
        if self.depth(c) < self.near - r {
            return false;
        }
        self.box_sides(c, e)
    }
}

/// Original: 0x00DA3940: the products `+0x200` = view part `* ` projection and `+0x240`
/// = the inverse view part x inverse projection (as the exe orders them).
pub fn view_products(view: &Mat, proj: &Mat, proj_inv: &Mat, view_inv: &Mat) -> (Mat, Mat) {
    (mul(view, proj), mul(proj_inv, view_inv))
}

/// The pixel rectangle the project / unproject helpers use: x, y, w, h.
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Original: 0x00DE2070 (through `0x00DE4DC0`): a screen point (x, y, depth) back to
/// world space with the camera's projection and the view matrix. The view
/// depth is `P[14] / (depth + P[10])`; x / y are un-scaled by `P[0]` / `P[5]`.
/// (`0x00DE4DC0` uses the screen size as the viewport.)
/// Original: 0x00D9FAB0 (the camera work `+0xB0` wrapper of `0x00DE4DC0`).
pub fn unproject(sp: Vec3, vp: Viewport, proj: &Mat, view: &Mat) -> Vec3 {
    let zv = proj[14] / (sp.z + proj[10]);
    let xv = zv * ((sp.x - vp.x) * 2.0 / vp.w - 1.0) / proj[0] - view[12];
    let yv = -zv * ((sp.y - vp.y) * 2.0 / vp.h - 1.0) / proj[5] - view[13];
    let zw = -zv - view[14];
    Vec3::new(
        xv * view[0] + yv * view[1] + zw * view[2],
        xv * view[4] + yv * view[5] + zw * view[6],
        xv * view[8] + yv * view[9] + zw * view[10],
    )
}

/// Original: 0x00DDF0F0, as `0x00DE5B60` uses it (read in batch 15: the 1e-6 test on
/// `-z`, the 0.5 of `DAT_01646BC0`, the centre fallback with depth 0): the world point through view and projection to the viewport; a point
/// at the camera plane (|w| < 1e-6) lands in the viewport centre with depth 0.
fn project_raw(p: Vec3, vp: Viewport, proj: &Mat, view: &Mat) -> Vec3 {
    let v = transform_normal(p, view) + translation(view);
    let w = -v.z;
    if w.abs() < 1e-6 {
        return Vec3::new(vp.x + vp.w * 0.5, vp.y + vp.h * 0.5, 0.0);
    }
    let c = transform_normal(v, proj) + translation(proj);
    let inv = 1.0 / w;
    Vec3::new(vp.x + (c.x * inv + 1.0) * vp.w * 0.5, vp.y + vp.h * 0.5 * (1.0 - c.y * inv), c.z * inv)
}

/// Original: 0x00DE5B60: project a world point to the screen with depth: x, y, depth
/// (0..1) and a fourth value, the view-space z times `scale` (-1 in the
/// Original: 0x00D9FA80 wrapper). Depth outside 0..1 gives (0, 0, 0, -0.1).
pub fn project_with_depth(p: Vec3, vp: Viewport, proj: &Mat, view: &Mat, scale: f32) -> [f32; 4] {
    let s = project_raw(p, vp, proj, view);
    if s.z < 0.0 || s.z > 1.0 {
        return [0.0, 0.0, 0.0, -0.1];
    }
    let z = transform_normal(p, view).z + view[14];
    [s.x, s.y, s.z, z * scale]
}

/// Original: 0x00DA8390: the `cCameraGame` camera defaults: the projection defaults,
/// the eye at (0, 0, -2) looking at the origin with up y, the view and the
/// frustum factors (a 16 x 9 viewport).
pub fn camera_defaults() -> (HwCamera, Projection, Frustum) {
    let mut hw = HwCamera::default();
    hw.defaults();
    let proj = Projection::defaults();
    hw.set_all([0.0, 0.0, -2.0, 0.0], [0.0; 4], [0.0, 1.0, 0.0, 0.0]);
    hw.rebuild_view();
    hw.update_inverse();
    let mut fr = Frustum::default();
    fr.setup(proj.fov, proj.near, proj.far, 16, 9);
    (hw, proj, fr)
}

/// The per-frame matrices (`0x00DA8480`): the previous view-projection and view
/// are kept, then view, projection, inverse view and the products rebuilt; the
/// frustum is refreshed when it is enabled (`+0x350`) and `DAT_01BEA084` bit 31
/// is clear.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameMatrices {
    pub view_proj: Mat,
    pub inv_products: Mat,
    pub prev_view_proj: Mat,
    pub prev_view: Mat,
}

impl FrameMatrices {
    pub fn new() -> Self {
        FrameMatrices { view_proj: IDENTITY, inv_products: IDENTITY, prev_view_proj: IDENTITY, prev_view: IDENTITY }
    }

    /// Original: 0x00DA8480.
    pub fn update(&mut self, hw: &mut HwCamera, proj: &mut Projection, fr: &mut Frustum, frustum_on: bool, flag_bit31: bool, screen_aspect: f32) {
        self.prev_view_proj = self.view_proj;
        self.prev_view = hw.view;
        hw.rebuild_view();
        proj.rebuild(screen_aspect);
        hw.update_inverse();
        let (a, b) = view_products(&hw.view, &proj.proj, &proj.proj_inv, &hw.view_inv);
        self.view_proj = a;
        self.inv_products = b;
        if frustum_on && !flag_bit31 {
            fr.set_fov(proj.fov);
            fr.near = proj.near;
            fr.far = proj.far;
            fr.set_planes(hw.eye, hw.target, hw.up);
        }
    }
}

impl Default for FrameMatrices {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn angles_and_distance() {
        let mut c = HwCamera::default();
        c.set_all([0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 10.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
        assert!(close(c.pitch, 0.0) && close(c.roll, 0.0));
        assert!(close(c.yaw.abs(), std::f32::consts::PI));
        assert!(close(c.distance, 10.0));
        c.set_target([0.0, 10.0, 10.0, 0.0]);
        assert!(close(c.pitch, std::f32::consts::FRAC_PI_4));
        assert!(close(c.distance, 200f32.sqrt()));
        c.set_eye([0.0, 0.0, 10.0, 0.0]);
        assert!(close(c.pitch, std::f32::consts::FRAC_PI_2));
        let mut d = HwCamera::default();
        d.defaults();
        assert_eq!((d.kind, d.distance, d.up[1], d.eye[0]), (2, 1.0, 1.0, 0.0));
    }

    #[test]
    fn perspective_matches_d3dx_rh() {
        let m = perspective(1.0, 2.0, 1.0, 11.0, 0.0, 0.0);
        let cot = (0.5f32).cos() / (0.5f32).sin();
        assert!(close(m[0], cot / 2.0) && close(m[5], cot));
        assert!(close(m[10], 11.0 / -10.0) && close(m[14], -1.1) && m[11] == -1.0 && m[15] == 0.0);
        let p = Projection::defaults();
        assert!(close(p.proj[5], (0.436_332_3f32).cos() / (0.436_332_3f32).sin()));
        // the inverse really inverts
        let i = mul(&p.proj, &p.proj_inv);
        assert!(close(i[0], 1.0) && close(i[10], 1.0) && close(i[15], 1.0));
    }

    fn frustum() -> Frustum {
        let mut f = Frustum::default();
        f.setup(std::f32::consts::FRAC_PI_2, 0.5, 100.0, 16, 9);
        f.set_planes([0.0; 4], [0.0, 0.0, 10.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
        f
    }

    #[test]
    fn frustum_sphere_and_box() {
        let f = frustum();
        assert!(close(f.aspect, 16.0 / 9.0));
        assert!(f.sphere(Vec3::new(0.0, 0.0, 10.0), 0.1));
        assert!(!f.sphere(Vec3::new(0.0, 0.0, -10.0), 0.1), "behind");
        assert!(!f.sphere(Vec3::new(0.0, 0.0, 500.0), 0.1), "past far");
        assert!(f.sphere_no_far(Vec3::new(0.0, 0.0, 500.0), 0.1), "far plane ignored");
        assert!(!f.sphere(Vec3::new(50.0, 0.0, 10.0), 0.1), "far to the side");
        assert!(f.aabb(Vec3::new(0.0, 0.0, 10.0), Vec3::new(1.0, 1.0, 1.0)));
        assert!(!f.aabb(Vec3::new(0.0, 0.0, 500.0), Vec3::new(1.0, 1.0, 1.0)));
        assert!(f.aabb_no_far(Vec3::new(0.0, 0.0, 500.0), Vec3::new(1.0, 1.0, 1.0)));
        assert!(!f.aabb(Vec3::new(0.0, 80.0, 10.0), Vec3::new(1.0, 1.0, 1.0)));
    }

    #[test]
    fn project_unproject_roundtrip() {
        let (mut hw, mut proj, _fr) = camera_defaults();
        hw.set_all([0.0, 0.0, -5.0, 0.0], [0.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
        hw.rebuild_view();
        proj.rebuild(16.0 / 9.0);
        let vp = Viewport { x: 0.0, y: 0.0, w: 1280.0, h: 720.0 };
        let r = project_with_depth(Vec3::new(0.0, 0.0, 0.0), vp, &proj.proj, &hw.view, 1.0);
        assert!(r[2] > 0.0 && r[2] < 1.0, "{r:?}");
        assert!(close(r[0], 640.0) && close(r[1], 360.0), "{r:?}");
        let behind = project_with_depth(Vec3::new(0.0, 0.0, -50.0), vp, &proj.proj, &hw.view, 1.0);
        assert_eq!(behind, [0.0, 0.0, 0.0, -0.1]);
    }

    #[test]
    fn frame_matrices_keep_previous() {
        let (mut hw, mut proj, mut fr) = camera_defaults();
        let mut fm = FrameMatrices::new();
        fm.update(&mut hw, &mut proj, &mut fr, true, false, 16.0 / 9.0);
        let first = fm.view_proj;
        hw.set_eye([1.0, 0.0, -2.0, 0.0]);
        fm.update(&mut hw, &mut proj, &mut fr, true, true, 16.0 / 9.0);
        assert_eq!(fm.prev_view_proj, first);
        assert_ne!(fm.view_proj, first);
        // frustum not refreshed with bit 31 set: the eye stays the old one
        assert_eq!(fr.eye[0], 0.0);
    }

    #[test]
    fn ortho_planes_band() {
        let mut f = Frustum::default();
        f.set_planes_ortho([0.0; 4], [0.0, 0.0, 10.0, 0.0], [0.0, 1.0, 0.0, 0.0], -5.0, 5.0, -5.0, 5.0, 0.1, 50.0);
        assert_eq!((f.near, f.far), (0.1, 50.0));
        // the band along each axis runs from p5 / p7 (low) to p6 / p8 (high)
        assert!(f.sphere(Vec3::new(0.0, 0.0, 10.0), 0.1));
        assert!(f.sphere(Vec3::new(4.0, -4.0, 10.0), 0.1));
        assert!(!f.sphere(Vec3::new(8.0, 0.0, 10.0), 0.1));
        assert!(!f.sphere(Vec3::new(0.0, -8.0, 10.0), 0.1));
    }
}
