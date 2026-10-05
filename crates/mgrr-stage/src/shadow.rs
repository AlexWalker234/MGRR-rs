//! The shadow manager's cascade fit (`0x00A45A50` directional path,
//! `0x00A3C710`; `docs/re/shadows.md`).
//!
//! * the shadow camera sits `-m_shadowCamOffset` metres from the game camera
//!   towards the shadow light (`m_ShadowDirIdx`) and looks at the camera
//!   (`0x00DE01A0`, a right-handed look-at, up = +Y);
//! * the camera frustum is cut at the `<Shadow>` split points: cascade `k`
//!   covers `[c_k, c_k+1]` with `c = (near, split0, split1, split2, F)`,
//!   `F = split1` in play (two cascades are drawn) and `split3` during
//!   in-engine events (four);
//! * each cascade's light-space box holds the 8 points that lerp the camera
//!   origin towards the four far corners (at `F`) by `c/F`, its sides only
//!   grow while the camera's near plane holds (reset when it moves by more
//!   than 0.05), and becomes an off-centre orthographic projection
//!   (`0x00DDCBB0`, D3DX RH, z 0..1 over `[0, max depth]`);
//! * the receivers / casters write and compare `|z_light| / far` with `far`
//!   = the largest depth over the cascades (`+0x8C`).
//!
//! DEVIATION: the texel snapping of the box (`0x00A3C710` with light
//! manager flag 0x100 clear) is not ported: the box sides are the grown
//! sizes centred on the fitted box.

use crate::gad::ShadowParam;
use glam::{Mat4, Vec3, Vec4Swizzles};

/// The game camera as the fit reads it (`+0x130` world matrix, `+0x98`
/// near, the projection's `1/P00`, `1/P11`).
#[derive(Debug, Clone, Copy)]
pub struct ShadowCamera {
    pub world_from_view: Mat4,
    pub near: f32,
    /// tan(fov_x / 2), tan(fov_y / 2).
    pub tan_half: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade {
    /// Light view of the cascade (= the shadow view without snapping).
    pub view: Mat4,
    /// D3D-style orthographic projection (z 0 near .. 1 far, RH).
    pub proj: Mat4,
    pub range: [f32; 2],
}

#[derive(Debug, Clone, Default)]
pub struct ShadowFrame {
    pub light_eye: Vec3,
    /// `g_ShadowView` (the light look-at view).
    pub view: Mat4,
    pub cascades: Vec<Cascade>,
    /// `+0x8C`: `g_ShadowFarInv` = 1 / far.
    pub far: f32,
}

/// Persistent state of the fit (`+0x98` tracked near, `+0xF8..` grown
/// sizes).
#[derive(Debug, Clone, Default)]
pub struct ShadowFit {
    near: f32,
    sizes: [[f32; 2]; 4],
}

/// `0x00DDCBB0`: D3DXMatrixOrthoOffCenterRH (column-major glam matrix).
pub fn ortho_off_center_rh(l: f32, r: f32, b: f32, t: f32, zn: f32, zf: f32) -> Mat4 {
    Mat4::from_cols_array(&[
        2.0 / (r - l),
        0.0,
        0.0,
        0.0,
        0.0,
        2.0 / (t - b),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0 / (zn - zf),
        0.0,
        (l + r) / (l - r),
        (t + b) / (b - t),
        zn / (zn - zf),
        1.0,
    ])
}

/// `0x00DE01A0`: right-handed look-at with the exe's degenerate fallbacks.
pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let mut z = eye - target;
    if z.length_squared() <= 1e-12 {
        z = Vec3::Y;
    }
    let z = z.normalize();
    let mut x = up.cross(z);
    if x.length_squared() <= 1e-12 {
        x = Vec3::Y;
    }
    let x = x.normalize();
    let y = z.cross(x).normalize_or(Vec3::Y);
    Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), glam::Vec4::W).transpose() * Mat4::from_translation(-eye)
}

impl ShadowFit {
    /// One frame of the fit. `to_light` = world direction towards the shadow
    /// light; `event` = in-engine event lighting (four cascades).
    pub fn fit(&mut self, cam: &ShadowCamera, to_light: Vec3, p: &ShadowParam, event: bool) -> ShadowFrame {
        // Tracked near (`+0x98`): follows the camera's near with 0.05 slack;
        // a drop resets the grown sizes.
        if cam.near > self.near {
            self.near = cam.near + 0.05;
        } else if cam.near + 0.05 < self.near {
            self.near = cam.near;
            self.sizes = [[0.0; 2]; 4];
        }
        let eye = cam.world_from_view.w_axis.xyz();
        let light_eye = eye - to_light * p.cam_offset;
        let view = look_at_rh(light_eye, eye, Vec3::Y);
        let far_end = if event { p.split[3] } else { p.split[1] };
        let cuts = [cam.near, p.split[0], p.split[1], p.split[2], far_end];
        let count = if event { 4 } else { 2 };
        let to_light_space = view * cam.world_from_view;
        let origin = to_light_space.transform_point3(Vec3::ZERO);
        let mut corners = [Vec3::ZERO; 4];
        let mut i = 0;
        for sy in [-1.0f32, 1.0] {
            for sx in [-1.0f32, 1.0] {
                let c = Vec3::new(sx * cam.tan_half[0] * far_end, sy * cam.tan_half[1] * far_end, -far_end);
                corners[i] = to_light_space.transform_point3(c);
                i += 1;
            }
        }
        let mut frame = ShadowFrame { light_eye, view, cascades: Vec::new(), far: 0.0 };
        for k in 0..count {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let mut depth = f32::MIN;
            for d in [cuts[k], cuts[k + 1]] {
                let t = if far_end != 0.0 { d / far_end } else { 0.0 };
                for c in corners {
                    let q = origin * (1.0 - t) + c * t;
                    lo = lo.min(q);
                    hi = hi.max(q);
                    depth = depth.max(q.z.abs());
                }
            }
            let size = &mut self.sizes[k];
            size[0] = size[0].max(hi.x - lo.x);
            size[1] = size[1].max(hi.y - lo.y);
            let c = (lo + hi) * 0.5;
            let (hx, hy) = (size[0] * 0.5, size[1] * 0.5);
            let proj = ortho_off_center_rh(c.x - hx, c.x + hx, c.y - hy, c.y + hy, 0.0, depth);
            frame.far = frame.far.max(depth);
            frame.cascades.push(Cascade { view, proj, range: [cuts[k], cuts[k + 1]] });
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ortho_maps_box_to_clip() {
        let m = ortho_off_center_rh(-2.0, 4.0, -1.0, 3.0, 0.0, 10.0);
        let p = m * glam::Vec4::new(4.0, 3.0, -10.0, 1.0);
        assert!((p.x - 1.0).abs() < 1e-5 && (p.y - 1.0).abs() < 1e-5 && (p.z - 1.0).abs() < 1e-5);
        let q = m * glam::Vec4::new(-2.0, -1.0, 0.0, 1.0);
        assert!((q.x + 1.0).abs() < 1e-5 && (q.y + 1.0).abs() < 1e-5 && q.z.abs() < 1e-5);
    }

    #[test]
    fn look_at_matches_glam() {
        let a = look_at_rh(Vec3::new(1.0, 5.0, 3.0), Vec3::ZERO, Vec3::Y);
        // A view matrix maps the eye to the origin and the target onto −Z.
        let eye = a.transform_point3(Vec3::new(1.0, 5.0, 3.0));
        let t = a.transform_point3(Vec3::ZERO);
        assert!(eye.length() < 1e-5);
        assert!(t.x.abs() < 1e-5 && t.y.abs() < 1e-5 && t.z < 0.0);
        assert!((a.transform_vector3(Vec3::Y).x).abs() < 1e-5);
    }

    #[test]
    fn two_cascades_in_play() {
        let p = ShadowParam { resolution_mode: 0, cam_offset: -100.0, split: [13.0, 80.0, 100.0, 400.0], margin: [1.2, 2.5, 0.5, 1.0], pixel_offset: [0.5; 4], nki_base: 0.8 };
        let cam = ShadowCamera { world_from_view: Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0)), near: 0.1, tan_half: [0.7, 0.4] };
        let mut fit = ShadowFit::default();
        let f = fit.fit(&cam, Vec3::new(0.3, 0.8, 0.2).normalize(), &p, false);
        assert_eq!(f.cascades.len(), 2);
        assert!(f.far > 100.0);
        // A point 5 m ahead of the camera projects inside cascade 0.
        let c = f.cascades[0].proj * f.view * glam::Vec4::new(0.0, 2.0, -5.0, 1.0);
        assert!(c.x.abs() <= 1.0 && c.y.abs() <= 1.0 && (0.0..=1.0).contains(&c.z), "{c:?} far {}", f.far);
    }
}
