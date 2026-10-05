//! `esp13`, the tiled / border-faded quad: a quad (camera-facing or
//! oriented, like type 0) whose UVs scroll (`FVWK`, `0x00EC94A0`), can
//! repeat by its world size and turn by quarter turns, and whose border
//! fades out (a 9-slice with zero alpha on the outside).
//!
//! * init `0x00F2FBC0`: `TEX` h22 (`+0x2C`) must be ≤ 0; `FWK` s4 the mode
//!   (`+0x480`: 1 fades with the camera's pitch), s5 the border in % of the
//!   quad (`+0x484`, ≤ 100), s7 an angle (`+0x490`), byte 0x10 the tiling
//!   (1 U and V, 2 U, 3 V by the quad's axis lengths).
//! * update `0x00F23340` → `0x00F16B60`: the shared step on the saved alpha
//!   and rotation, the UV scroll (`0x00EC9530`); mode ≠ 0: the alpha fades
//!   when |sin(camera pitch)| > 0.6.
//! * draw `0x00F2FF00`: the quad (`0x00F20370`) with the UV rectangle; with
//!   a border, a 9-slice: the inner quad, four edges and four corners whose
//!   outer vertices have alpha 0 (`0x00F280B0` per quad).

use crate::esp::{Blk, Esp, Quad};
use crate::esp_model::UvScroll;
use glam::{Vec2, Vec3, Vec4};

/// One vertex of the draw (`0x00F280B0`): world position, UV, colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileVertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub color: Vec4,
}

/// The type-13 state (`+0x450..+0x4BC`).
#[derive(Debug, Clone, Default)]
pub struct TileProxy {
    pub mode: i32,
    /// `+0x484` the border (fraction of the quad).
    pub border: f32,
    /// `+0x490` FWK s7 in radians (mode 2, not used by the data).
    pub angle: f32,
    /// `+0x4B0` / `+0x4B4`: U / V repeat by the quad's size.
    pub tile_u: bool,
    pub tile_v: bool,
    /// `+0x450` the `FVWK` UV scroll.
    pub scroll: Option<UvScroll>,
    /// `+0x488` / `+0x4A0` the alpha and rotation kept between updates.
    pub alpha: f32,
    pub rot: Vec4,
}

impl TileProxy {
    /// `0x00F2FBC0` after the shared init.
    pub fn init(o: &mut Esp, tex: &Blk, fwk: &Blk, fvwk: &Blk) -> Option<TileProxy> {
        if tex.s(0x2C) > 0 {
            return None;
        }
        let mut p = TileProxy { alpha: o.col.w, rot: o.wrot, ..Default::default() };
        if !fwk.is_empty() {
            p.mode = fwk.s(8) as i32;
            p.border = fwk.s(0xA) as f32 / 100.0;
            p.angle = fwk.s(0xE) as f32 / 360.0 * 2.0 * std::f32::consts::PI;
            match fwk.c(0x10) {
                1 => {
                    p.tile_u = true;
                    p.tile_v = true;
                }
                2 => p.tile_u = true,
                3 => p.tile_v = true,
                _ => {}
            }
        }
        if !fvwk.is_empty() {
            p.scroll = Some(UvScroll::from_words(std::array::from_fn(|i| fvwk.f(i)), &mut o.rng));
        }
        if p.mode >= 3 || p.border > 1.0 {
            return None;
        }
        Some(p)
    }

    /// `0x00F16B60` around the shared step `step`. `forward` = the camera's
    /// view direction.
    pub fn step(&mut self, o: &mut Esp, forward: Vec3, step: impl FnOnce(&mut Esp)) {
        o.col.w = self.alpha;
        o.wrot = self.rot;
        step(o);
        self.alpha = o.col.w;
        self.rot = o.wrot;
        if let Some(s) = self.scroll.as_mut() {
            s.step(o.dt);
        }
        if self.mode != 0 {
            // DEVIATION: the camera roll (`+8` of the camera block) is taken
            // as 0.
            let h = (forward.x * forward.x + forward.z * forward.z).sqrt();
            let s = forward.y.atan2(h).sin().abs();
            if s > 0.6 {
                let k = ((s.min(1.0) - 0.6) / 0.399_999_98).clamp(0.0, 1.0);
                o.col.w *= 1.0 - k;
            }
        }
    }

    /// `0x00F2FF00`: the triangles of the quad `q` (`0x00F20370`) at
    /// visibility `vis`; `blend` = `TEX+0x25`, `rate` = `TEX` f10,
    /// `inst_alpha` the instance's alpha. Empty when invisible.
    pub fn draw(&self, o: &Esp, q: &Quad, vis: f32, blend: u8, rate: f32, inst_alpha: f32) -> Vec<TileVertex> {
        if vis <= 0.01 {
            return Vec::new();
        }
        let (mut su, mut sv) = match &self.scroll {
            Some(s) if s.flags & 1 != 0 => (s.scale[0], s.scale[1]),
            _ => (1.0, 1.0),
        };
        if self.tile_u {
            su *= q.x.length();
        }
        if self.tile_v {
            sv *= q.y.length();
        }
        let (u0, v0) = self.scroll.map_or((0.0, 0.0), |s| (s.offset[0], s.offset[1]));
        let (u1, v1) = (u0 + su, v0 + sv);
        // DEVIATION: the stage light scale `0x018D5DF0` is taken as 1.
        let mut rgb = o.col.truncate();
        let mut a = o.col.w * vis * inst_alpha;
        if matches!(blend, 6 | 10 | 12 | 15) {
            rgb *= a;
            a = if blend == 15 { 1.0 } else { rate * 0.5 * a };
        }
        let color = rgb.extend(a);
        // Quad space: x, y ∈ [−1, 0] (`esp::Quad`).
        let at = |x: f32, y: f32| q.origin + q.x * x + q.y * y;
        let mut out = Vec::new();
        let mut quad = |p: [Vec2; 4], uv: [Vec2; 4], c: [Vec4; 4]| {
            for k in [0usize, 1, 2, 2, 1, 3] {
                out.push(TileVertex { position: at(p[k].x, p[k].y), uv: uv[k], color: c[k] });
            }
        };
        if self.border == 0.0 {
            let mut uv = [Vec2::new(u0, v0), Vec2::new(u1, v0), Vec2::new(u0, v1), Vec2::new(u1, v1)];
            let t = self.scroll.map_or(0.0, |s| s.turns);
            if t != 0.0 {
                for c in &mut uv {
                    *c = turn(*c, t);
                }
            }
            quad([Vec2::new(-1.0, 0.0), Vec2::new(0.0, 0.0), Vec2::new(-1.0, -1.0), Vec2::new(0.0, -1.0)], uv, [color; 4]);
            return out;
        }
        // The 9-slice (the inner quad, then the edges left, bottom, right,
        // top and the corners top-left, bottom-left, bottom-right, top-right);
        // the edge pieces take the object's raw alpha.
        let h = self.border * 0.5;
        let xs = [-1.0, h - 1.0, -h, 0.0];
        let ys = [0.0, -h, h - 1.0, -1.0];
        let us = [u0, (u1 - u0) * h + u0, u1 - (u1 - u0) * h, u1];
        let vs = [v0, (v1 - v0) * h + v0, v1 - (v1 - v0) * h, v1];
        let raw = o.col.w * vis;
        let cell = |i: usize, j: usize, inner: Vec4| -> ([Vec2; 4], [Vec2; 4], [Vec4; 4]) {
            let idx = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
            let alpha = |x: usize, y: usize| if (1..=2).contains(&x) && (1..=2).contains(&y) { inner.w } else { 0.0 };
            (idx.map(|(x, y)| Vec2::new(xs[x], ys[y])), idx.map(|(x, y)| Vec2::new(us[x], vs[y])), idx.map(|(x, y)| inner.truncate().extend(alpha(x, y))))
        };
        let (p, uv, c) = cell(1, 1, color);
        quad(p, uv, c);
        let edge = rgb.extend(raw);
        for (i, j) in [(0, 1), (1, 2), (2, 1), (1, 0), (0, 0), (0, 2), (2, 2), (2, 0)] {
            let (p, uv, c) = cell(i, j, edge);
            quad(p, uv, c);
        }
        out
    }
}

/// The UV corner turned by `t` quarter turns (`(u, v)` → `(v, 1 − u)` per
/// turn, blended for fractions).
fn turn(c: Vec2, t: f32) -> Vec2 {
    let steps = [Vec2::new(c.y, 1.0 - c.x), Vec2::new(1.0 - c.x, 1.0 - c.y), Vec2::new(1.0 - c.y, c.x), c];
    let mut r = c;
    for (i, s) in steps.iter().enumerate() {
        let k = (t - i as f32).clamp(0.0, 1.0);
        r = r + (*s - r) * k;
    }
    r
}
