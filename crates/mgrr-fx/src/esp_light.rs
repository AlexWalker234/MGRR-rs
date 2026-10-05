//! `esp08`, the effect light: every update (`0x00F14900`: the shared step,
//! then `0x00F00AD0` when the object is enabled, `0x009D5B00`) it hands the
//! scene a light (`0x00EC70E0` slot).
//!
//! * init `0x00F2F2D0`: `FWK` s0 id `+0x450`, s1 kind `+0x458` (0 point,
//!   1 / 2 directional shapes, 3 / 4), s2 `+0x45C`, s3 `+0x454`, s4 `+0x478`;
//!   `FVWK` f0 (`+0x464`, default 30), f1 (`+0x468`, default 0.1), f2 the
//!   far fade (`+0x474`), f9..f14 + 1 (≥ 0) the falloff terms
//!   (`+0x47C..+0x490`).
//! * `0x00F00AD0`: the visibility (`TEX` f3 / f4: 0 within f3 of the
//!   camera, rising over f4; the far fade from 0.2 · far to far), × the
//!   stop fade; the position moved `TEX` f2 towards the camera; the colour
//!   × alpha × visibility × the instance colour; the radii from the drawn
//!   size (point lights: y only with `MOVE` 0x100000).

use crate::esp::{Blk, Blocks, Esp};
use glam::{Vec2, Vec3};

/// The type-8 state.
#[derive(Debug, Clone, Default)]
pub struct LightProxy {
    pub id: i16,
    pub kind: i16,
    pub b45c: i16,
    pub priority: i16,
    pub b478: i16,
    pub p464: f32,
    pub p468: f32,
    pub far: f32,
    pub falloff: [f32; 6],
}

/// A light handed to the scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightRequest {
    pub kind: i16,
    pub position: Vec3,
    /// Colour × intensity (alpha, visibility).
    pub color: Vec3,
    /// Drawn size (x, y).
    pub radius: Vec2,
    /// Rotation (radians).
    pub rot: Vec3,
    pub id: i16,
    pub priority: i16,
    pub params: [f32; 2],
    pub falloff: [f32; 6],
}

impl LightProxy {
    /// `0x00F2F2D0` (after the shared init).
    pub fn init(fwk: &Blk, fvwk: &Blk) -> LightProxy {
        let s = |i: usize| if fwk.is_empty() { 0 } else { fwk.s(i * 2) };
        let mut p = LightProxy { id: s(0), kind: s(1), b45c: s(2), priority: s(3), b478: s(4), p464: 30.0, p468: 0.1, falloff: [1.0; 6], ..Default::default() };
        if !fvwk.is_empty() {
            if fvwk.f(0) != 0.0 {
                p.p464 = fvwk.f(0);
            }
            if fvwk.f(1) != 0.0 {
                p.p468 = fvwk.f(1);
            }
            if fvwk.f(2) != 0.0 {
                p.far = fvwk.f(2);
            }
            for (i, f) in p.falloff.iter_mut().enumerate() {
                *f = (fvwk.f(9 + i) + 1.0).max(0.0);
            }
        }
        p
    }

    /// `0x00F00AD0`: the light this update; `inst` = the instance's colour
    /// multiplier (rgb, alpha).
    pub fn light(&self, o: &Esp, b: &Blocks, eye: Vec3, inst_alpha: f32) -> Option<LightRequest> {
        if o.f30 & 0xC000_0000 != 0 {
            return None;
        }
        let tex = &b.tex;
        let p = o.wpos.truncate();
        let mut vis = 1.0;
        let near = tex.f(3) + tex.f(4);
        if near != 0.0 || self.far != 0.0 {
            let d = eye.distance(p);
            if near != 0.0 && d <= near {
                vis = if tex.f(3) <= d {
                    if tex.f(4) != 0.0 { (d - tex.f(3)) / tex.f(4) } else { 1.0 }
                } else {
                    0.0
                };
            }
            if self.far != 0.0 {
                let start = self.far * 0.2;
                if start < d {
                    vis *= 1.0 - (d - start) / (self.far - start);
                }
            }
        }
        let position = if tex.f(2) == 0.0 { p } else { p + (eye - p).normalize_or(Vec3::Y) * tex.f(2) };
        vis *= o.stop_fade();
        let a = vis * o.col.w * inst_alpha;
        if a < 0.01 {
            return None;
        }
        let mut radius = Vec2::new(o.draw_size.x, o.draw_size.y);
        if matches!(self.kind, 0 | 3 | 4) && b.mv.u(0) & 0x10_0000 == 0 {
            radius.y = 0.0;
        }
        Some(LightRequest {
            kind: self.kind,
            position,
            color: o.col.truncate() * a,
            radius,
            rot: o.wrot.truncate(),
            id: self.id,
            priority: self.priority,
            params: [self.p464, self.p468],
            falloff: self.falloff,
        })
    }
}
