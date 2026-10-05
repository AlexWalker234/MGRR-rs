//! `esp09`, the screen overlay / radial screen blur: a full-screen quad
//! (`+0x30` 0x100) placed by the object's position on the screen. With
//! `FWK` s2 = 1 (nearly every record) it is `EspShaderScreenBlur` (0x66;
//! `EspShaderBlurMask` 0x6B with `PART+4` 0x8000000) blurring the frame
//! towards the object's screen position.
//!
//! * init `0x00F2F550`: fails for `TEX+0x2C` meshes; `FWK` s0 1 → also
//!   while paused (`+0x464`), s1 1 → only the newest such object lives
//!   (`+0x468`, the manager's counter `+0x1F2C`), s2 1 → the blur
//!   (`+0x474`), s3 → the frame-buffer frame (`+0x478`); `FVWK` f0 / f1 the
//!   far / near distance fade (`+0x458` / `+0x45C`, either < 0 fails).
//! * update `0x00F14960`: the shared step, then the screen position
//!   (`+0x450` / `+0x454`, 0..1, clamped to −0.1..1.1): of the object's
//!   pixels for screen records, else of its projection (mirrored behind the
//!   camera) with the distance fade on the alpha; the blur centre goes to
//!   `+0x18C` / `+0x19C`; the position is cleared.
//! * draw `0x00F2F790` → `0x00F27F10`: the quad (−6.9..5.9) × (3.1..−4.1)
//!   hundred pixels, shifted by the screen position unless blurring (sizes
//!   below 1 raised to 1 then), through the screen matrix.

use crate::esp::{Blk, Esp, Quad};
use glam::{Mat4, Vec2, Vec3};
use std::sync::atomic::{AtomicU32, Ordering};

/// The manager's counter of single-instance overlays (`+0x1F2C`).
static NEWEST: AtomicU32 = AtomicU32::new(0);

/// The screen size the effects assume (`0x00F98A90` / `0x00F98AA0`).
const W: f32 = 1280.0;
const H: f32 = 720.0;

/// The type-9 state (`+0x450..+0x480`).
#[derive(Debug, Clone, Default)]
pub struct ScreenProxy {
    /// `+0x450` / `+0x454` the screen position (0..1, y down).
    pub at: Vec2,
    /// `+0x458` / `+0x45C` far / near fade distances.
    pub far: f32,
    pub near: f32,
    /// `+0x460` the alpha before the fades.
    pub alpha: f32,
    pub always: bool,
    /// `+0x468` / `+0x480`: only the newest lives.
    pub single: Option<u32>,
    /// `+0x474` the blur.
    pub blur: bool,
    /// `+0x478` the frame-buffer frame.
    pub fb: i16,
}

impl ScreenProxy {
    /// `0x00F2F550` around the shared init (`o` already initialised).
    /// `None` when the init fails.
    pub fn init(o: &mut Esp, tex: &Blk, fwk: &Blk, fvwk: &Blk) -> Option<ScreenProxy> {
        if tex.s(0x2C) > 0 {
            return None;
        }
        let s = |i: usize| if fwk.is_empty() { 0 } else { fwk.s(i * 2) };
        let mut p = ScreenProxy { always: s(0) == 1, blur: s(2) == 1, fb: s(3), ..ScreenProxy::default() };
        if p.blur {
            o.f38 |= 0x20_0000;
            o.draw_type = 0x66;
            o.f30 |= 0x0100_0000;
            if o.f38 & 0x0800_0000 != 0 {
                o.draw_type = 0x6B;
            }
            if p.fb != 0 {
                o.f34 |= 0x80_0000;
            }
        }
        if !fvwk.is_empty() {
            p.far = fvwk.f(0);
            p.near = fvwk.f(1);
        }
        o.f30 |= 0x100;
        p.alpha = o.col.w;
        if p.far < 0.0 || p.near < 0.0 {
            return None;
        }
        o.bone_scale = 1.0;
        o.f30 &= !0x0200_0000;
        if s(1) == 1 {
            p.single = Some(NEWEST.fetch_add(1, Ordering::Relaxed) + 1);
        }
        Some(p)
    }

    /// `0x00F14960` after the shared step (the caller restored `col.w` to
    /// `self.alpha` before it). `view_proj` / `eye` = the camera.
    pub fn update(&mut self, o: &mut Esp, view_proj: Option<Mat4>, eye: Vec3) {
        let p = o.wpos.truncate();
        if o.bone == -3 {
            self.at = Vec2::new(p.x / W + 0.5, p.y / H + 0.5);
            self.alpha = o.col.w;
        } else {
            // `0x00EA0000`: the projection in pixels (y down); behind the
            // camera, the point mirrored through the eye, off the bottom.
            let px = view_proj.map_or(Vec2::new(W, H) * 0.5, |vp| {
                let c = vp * p.extend(1.0);
                if c.w > 0.0 {
                    Vec2::new((c.x / c.w * 0.5 + 0.5) * W, (0.5 - c.y / c.w * 0.5) * H)
                } else {
                    let m = vp * (eye - (p - eye)).extend(1.0);
                    let x = if m.w != 0.0 { (m.x / m.w * 0.5 + 0.5) * W } else { W * 0.5 };
                    Vec2::new(W * 0.5 - (x - W * 0.5), H + H * 0.5)
                }
            });
            self.alpha = o.col.w;
            if self.far > 0.0 {
                let d = p.distance(eye);
                if self.far < d {
                    o.col.w = 0.0;
                } else if self.near < d {
                    o.col.w *= 1.0 - (d - self.near) / (self.far - self.near);
                }
            }
            let q = px - Vec2::new(W, H) * 0.5;
            self.at = (q / Vec2::new(W, H) + 0.5).clamp(Vec2::splat(-0.1), Vec2::splat(1.1));
        }
        o.wpos.x = 0.0;
        o.wpos.y = 0.0;
        o.wpos.z = 0.0;
        if let Some(n) = self.single {
            if n != NEWEST.load(Ordering::Relaxed) {
                o.f30 |= crate::esp::F30_DEAD;
            }
        }
        if self.blur {
            o.pos.w = self.at.x;
            o.wpos.w = self.at.y;
        }
    }

    /// `0x00F2F790`: the quad, in our screen space (pixels of 1280×720 from
    /// the centre, y up), as `Quad` axes (full edges) and centre.
    /// Also returns the object as drawn (the blur's sizes raised to 1).
    pub fn quad(&self, o: &Esp, tex: &Blk) -> (Quad, Esp) {
        let mut o = o.clone();
        let (sx, sy) = if self.blur {
            o.draw_size.x = o.draw_size.x.max(1.0);
            o.draw_size.y = o.draw_size.y.max(1.0);
            (0.0, 0.0)
        } else {
            let s = o.draw_size;
            (((1.0 - self.at.x) - 0.5) * (s.x - 1.0) * W * 0.01 / s.x, (s.y - 1.0) * (self.at.y - 0.5) * H * 0.01 / s.y)
        };
        // The screen matrix (`0x00EFD280`; the position is cleared).
        let m = o.screen(tex);
        let at = |x: f32, y: f32| {
            let v = m.origin + m.x * x + m.y * y;
            Vec3::new(v.x - 640.0, 360.0 - v.y, 0.0)
        };
        let (tl, tr, bl) = (at(sx - 6.9, sy + 3.1), at(sx + 5.9, sy + 3.1), at(sx - 6.9, sy - 4.1));
        // Right edge `x`, upward edge `y`; `Quad::centre` = origin − (x + y) / 2.
        let x = tr - tl;
        let y = tl - bl;
        let centre = tl + x * 0.5 - y * 0.5;
        (Quad { origin: centre + (x + y) * 0.5, x, y }, o)
    }
}
