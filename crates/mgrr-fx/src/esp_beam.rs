//! `esp28`: a beam from its emitter to a point, drawn as a camera-facing
//! band (vtable `0x0165A810`: init `0x00F352F0`, update `0x00F23880`, draw
//! positions `0x00EF1C70`, UVs `0x00ED8B40`, colours `0x00EFFA20`). RAY's
//! lasers (em0200 EST 5, the `ShotEstId` of `EffectBullet.bxm` BulletId 20)
//! are two of them.
//!
//! * shared init `0x00F12B50` (`FWK` = block 8): `+0x450` points 4 + s0,
//!   `+0x454` subdivisions 1 + s1, s2 a rate, s3 `+0x45C`, s4 / s5 the V
//!   length / U width + n · 0.1 (`+0x474` / `+0x478`, `FVWK` f12 / f13
//!   override, 0 → 1), byte 0x16 the V scroll speed, byte 0x17 bit 0 the
//!   UV mode (`+0x480`), byte 0x13 (`+0x490`, 0..2) and byte 0x14 (`+0x49C`,
//!   must be 0..2); every point starts at the object's position.
//! * `0x00F352F0`: needs a bone (`+0x50`); `FWK` byte 0x10 the mode
//!   (`+0x548`, 1 = a fixed-length beam `0x00F195B0`), byte 0x11 = take the
//!   end from the controller (`+0x4D8`, `0x00EA9E80`: a bullet's hit point);
//!   `FVWK` f0 / f1 × 0.001 the U / V scroll a frame (`+0x4A0` / `+0x4A4`),
//!   f2 the V tile length (`+0x4D0`), f3 the U tile width and the fixed
//!   length (`+0x4CC` / `+0x544`; 0 → the size x), f4 an extension past the
//!   end (`+0x54C`); the start `+0x4E0` = the position at spawn; the local
//!   copies of the points (`+0x540`) = the position (+ its sine offset).
//! * `0x00F23880`, each frame after the shared step: the start = the bone ×
//!   `+0x4E0`; mode 0: a ray (`EffectHitSystemProxy`, `0x009E0F30`) from the
//!   start to the object's moving world position: a hit (pushed `+0x54C`
//!   further) is the end, kept in bone space, and the object's position
//!   resumes from it once the ray is clear again; without a hit the end is
//!   the object's position. Point 0 = the end, the others the bone × their
//!   local copies (the start); the length `+0x4C8` = |start − end|; the UVs
//!   scroll.
//! * draw: a band through the points (Hermite with the previous segment as
//!   tangent), facing the camera, half-width from the drawn size x at the
//!   end to y at the start.

use crate::esp::{Blk, Esp};
use crate::esp_debris::RayFn;
use glam::{Mat4, Vec2, Vec3};

/// `0x00F23880`'s state.
#[derive(Debug, Clone, Default)]
pub struct BeamProxy {
    /// `+0x450` points, `+0x454` subdivisions, `+0x480` UV mode.
    pub n: usize,
    pub sub: usize,
    pub uv_mode: bool,
    /// `+0x474` V length.
    pub vlen: f32,
    /// `+0x548` mode, `+0x4D8` the end from the controller.
    pub mode: i32,
    pub use_target: bool,
    /// `+0x4A0` / `+0x4A4` scroll speeds, `+0x4A8` / `+0x4AC` the scroll.
    pub scroll_speed: Vec2,
    pub scroll: Vec2,
    /// `+0x4D0` V tile length, `+0x4CC` U tile width, `+0x544` fixed
    /// length, `+0x54C` the end's extension.
    pub vtile: f32,
    pub utile: f32,
    pub fixed_len: f32,
    pub ext: f32,
    /// `+0x4E0` the start (bone space), `+0x4F0` in the world.
    pub start_local: Vec3,
    pub start: Vec3,
    /// `+0x4B0` the end (bone space when attached), `+0x4C0` clear.
    pub end_local: Vec3,
    pub clear: bool,
    /// `+0x4C8` the length, `+0x4C4` the start's drawn size x.
    pub len: f32,
    pub size_x: f32,
    /// `+0x458` the points (world), `+0x540` their local copies.
    pub points: Vec<Vec3>,
    pub local: Vec<Vec3>,
}

fn through(m: Option<&Mat4>, p: Vec3) -> Vec3 {
    m.map_or(p, |m| m.transform_point3(p))
}

impl BeamProxy {
    /// `0x00F12B50` + `0x00F352F0`; `None` refuses the object.
    pub fn init(o: &mut Esp, fwk: &Blk, fvwk: &Blk) -> Option<BeamProxy> {
        if !o.attached || o.detach_at != -1 {
            return None;
        }
        let mut p = BeamProxy { n: 4, sub: 1, vlen: 1.0, clear: true, ..Default::default() };
        let mut u490 = 0i32;
        let mut u49c = 0i32;
        if !fwk.is_empty() {
            p.n = (4 + fwk.s(0) as i32).max(0) as usize;
            p.sub = (1 + fwk.s(2) as i32).max(0) as usize;
            p.vlen += fwk.s(8) as f32 * 0.1;
            p.uv_mode = fwk.c(0x17) & 1 != 0;
            u490 = fwk.c(0x13) as i32;
            u49c = fwk.c(0x14) as i32;
            p.mode = fwk.c(0x10) as i32;
            p.use_target = fwk.b(0x11) != 0;
        }
        if !(0..=2).contains(&u490) || !(0..3).contains(&u49c) || p.n < 4 || p.sub == 0 {
            return None;
        }
        if !fvwk.is_empty() {
            p.vlen = fvwk.f(12);
            p.scroll_speed = Vec2::new(fvwk.f(0), fvwk.f(1)) * 0.001;
            p.vtile = fvwk.f(2);
            p.utile = fvwk.f(3);
            p.fixed_len = fvwk.f(3);
            p.ext = fvwk.f(4);
        }
        if p.vlen == 0.0 {
            p.vlen = 1.0;
        }
        if p.utile == 0.0 {
            p.utile = o.size.x;
        }
        if p.vtile == 0.0 {
            p.vtile = o.size.x;
        }
        // `+0x30` 0x800000 (the radius is the beam's) and 0x100000.
        o.f30 |= 0x0090_0000;
        p.start_local = o.pos.truncate();
        p.start = p.start_local;
        let first = (o.pssa_off + o.pos).truncate();
        p.local = vec![first; p.n];
        p.points = vec![first; p.n];
        Some(p)
    }

    /// `0x00F23880` after the shared step (`o.wpos` is the object's moving
    /// world point). `target`: the controller's point (`0x00EA9E80`).
    pub fn step(&mut self, o: &mut Esp, bone: Option<&Mat4>, ray: Option<RayFn>, target: Option<Vec3>) {
        self.size_x = o.draw_size.x;
        self.start = through(bone, self.start_local);
        let towards = o.wpos.truncate();
        let hit = if self.mode == 1 {
            None
        } else if self.use_target {
            target
        } else {
            ray.and_then(|r| r(self.start, towards)).filter(|h| h.2).map(|h| h.0)
        };
        if self.mode == 1 {
            // `0x00F195B0`: a fixed-length beam toward the point.
            let d = towards - self.start;
            let l = d.length();
            if l <= 0.0 {
                return;
            }
            let end = if self.fixed_len < l { self.start + d / l * self.fixed_len } else { towards };
            self.len = if self.fixed_len < l { self.fixed_len } else { l };
            self.end_local = bone.map_or(end, |m| m.inverse().transform_point3(end));
            self.clear = true;
            o.pos = self.end_local.extend(o.pos.w);
            self.points[0] = end;
            self.local[0] = self.end_local;
        } else if let Some(mut h) = hit {
            if self.ext != 0.0 {
                h += (towards - self.start).normalize_or_zero() * self.ext;
            }
            self.clear = false;
            self.end_local = bone.map_or(h, |m| m.inverse().transform_point3(h));
            self.len = self.start.distance(h);
            self.points[0] = h;
            self.local[0] = self.end_local;
        } else {
            if !self.clear {
                // The object resumes from the last end.
                self.clear = true;
                o.pos = self.end_local.extend(o.pos.w);
            }
            let end = through(bone, o.pos.truncate());
            self.points[0] = end;
            self.local[0] = bone.map_or(end, |m| m.inverse().transform_point3(end));
            self.len = self.start.distance(towards);
        }
        for i in 1..self.n {
            self.points[i] = through(bone, self.local[i]);
        }
        self.scroll += self.scroll_speed;
        let (a, b) = (self.points[0], self.points[self.n - 1]);
        o.radius = a.distance(b);
    }

    /// The band's vertex count: 2 · ((n − 4) · sub + 2).
    pub fn count(&self) -> usize {
        (self.n - 4) * self.sub + 2
    }

    /// `0x00EF1C70`: the band (pairs of vertices) facing `eye`; half-widths
    /// `w0` at the end (drawn size x) to `w1` at the start (y).
    pub fn positions(&self, eye: Vec3, w0: f32, w1: f32) -> Vec<Vec3> {
        let p = &self.points;
        let n = self.n;
        let side_of = |d: Vec3, at: Vec3| -> Vec3 {
            let e = (eye - at).normalize_or(Vec3::Y);
            let s = e.cross(d);
            if s.length_squared() > 0.0 {
                s.normalize()
            } else {
                Vec3::Y
            }
        };
        let mut out = Vec::with_capacity(self.count() * 2);
        let mut tan = p[1] - p[0];
        let mut side = side_of(if tan.length() <= 0.000_125 { tan.normalize_or(Vec3::Y) } else { tan }, p[0]);
        out.push(p[0] + side * w0);
        out.push(p[0] - side * w0);
        let inv = if self.sub > 1 { 1.0 / self.sub as f32 } else { 1.0 };
        let span = 1.0 / ((n - 4) * self.sub + 1) as f32;
        let herm = |s: f32| {
            let s2 = s * s;
            let s3 = s2 * s;
            ((s3 * 2.0 - s2 * 3.0) + 1.0, (s3 - s2 * 2.0) + s, s2 * 3.0 - s3 * 2.0, s3 - s2)
        };
        let mut t = inv;
        let mut prev = p[0];
        let mut seg = 1usize;
        while seg < n - 3 {
            for k in 0..self.sub {
                let j = (t as usize).min(n - 3);
                let s = t - j as f32;
                let (a, b, c) = (p[j], p[j + 1], p[(j + 2).min(n - 1)]);
                let pos = if b == a {
                    a
                } else {
                    let (h00, h10, h01, h11) = herm(s);
                    h00 * a + h01 * b + h10 * tan + h11 * (c - b)
                };
                tan = pos - prev;
                side = side_of(if tan.length() <= 0.000_125 { tan.normalize_or(Vec3::Y) } else { tan }, a);
                let idx = (self.sub * seg + k) as f32;
                let w = (1.0 - idx * span) * w0 + w1 * idx * span;
                out.push(pos + side * w);
                out.push(pos - side * w);
                prev = pos;
                t += inv;
            }
            seg += 1;
        }
        let j = (t as usize).min(n - 2);
        let s = t - j as f32;
        let (h00, h10, h01, h11) = herm(s);
        let pos = h00 * p[j] + h01 * p[j + 1] + (h10 + h11) * tan;
        out.push(pos + side * w1);
        out.push(pos - side * w1);
        out
    }

    /// `0x00ED8B40`: the UVs (`flags38` 0x40000 flips V, 0x80000 mirrors U).
    pub fn uvs(&self, flags38: u32) -> Vec<Vec2> {
        let cnt = self.count();
        let fv = self.len / self.vtile;
        let fu = self.size_x / self.utile;
        let flip_v = flags38 & 0x4_0000 != 0;
        let swap_u = flags38 & 0x8_0000 != 0;
        let (su, sv) = (self.scroll.x, self.scroll.y);
        if self.uv_mode {
            // Mode 1: V by vertex pair, clamped (the clock `+0x460` is 0).
            let f = (self.n as f32 - 1.0) * fv;
            let vmax = self.vlen - 2.0;
            let mut out = Vec::with_capacity(cnt * 2);
            for i in 0..cnt {
                let v = if flip_v { (1.0 - i as f32 * f).max(0.0) } else { (i as f32 * f).min(vmax) };
                let (u0, u1) = if swap_u { (fu, 0.0) } else { (0.0, fu) };
                out.push(Vec2::new(u0, v));
                out.push(Vec2::new(u1, v));
            }
            return out;
        }
        // The general path writes four UVs: the end's pair and the start's.
        let v0 = 1.0 - fv;
        let (va, vb) = if flip_v { (v0 - sv, -sv) } else { (v0 + sv, 1.0 + sv) };
        let (ua, ub) = if swap_u { (fu - su, -su) } else { (su, fu + su) };
        let mut out = vec![Vec2::new(ua, va), Vec2::new(ub, va)];
        for _ in 1..cnt {
            out.push(Vec2::new(ua, vb));
            out.push(Vec2::new(ub, vb));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_points_make_one_quad_from_the_end_to_the_start() {
        let mut b = BeamProxy { n: 4, sub: 1, vlen: 1.0, vtile: 80.0, utile: 1.7, size_x: 1.7, clear: true, ..Default::default() };
        b.points = vec![Vec3::new(0.0, 0.0, 40.0), Vec3::ZERO, Vec3::ZERO, Vec3::ZERO];
        b.len = 40.0;
        let p = b.positions(Vec3::new(0.0, 10.0, 0.0), 1.7, 1.0);
        assert_eq!(p.len(), 4);
        assert!(((p[0] - p[1]).length() - 3.4).abs() < 1e-4);
        assert!(p[2].z.abs() < 1e-4 && ((p[2] - p[3]).length() - 2.0).abs() < 1e-4);
        let uv = b.uvs(0);
        assert_eq!(uv.len(), 4);
        assert!((uv[0].y - 0.5).abs() < 1e-5 && (uv[2].y - 1.0).abs() < 1e-5);
    }
}
