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
use glam::{Mat4, Vec2, Vec3, Vec4};

/// `0x00F23880`'s state.
#[derive(Debug, Clone, Default)]
pub struct BeamProxy {
    /// `+0x450` points, `+0x454` subdivisions, `+0x480` UV mode.
    pub n: usize,
    pub sub: usize,
    pub uv_mode: bool,
    /// `+0x474` V length, `+0x478` U width (`0x00F12B50`: 1 + s4 / s5 ·
    /// 0.1, `FVWK` f12 / f13 override, 0 → 1).
    pub vlen: f32,
    pub width: f32,
    /// `+0x468` rate 1 / (s2 + 1), `+0x45C` s3, `+0x494` the V scroll
    /// speed from byte 0x16, `+0x484` byte 0x17 bit 2 (`0x00F12B50`; the
    /// beam's own code does not read them).
    pub rate: f32,
    pub stop_at: u32,
    pub vspeed: f32,
    pub tilt: bool,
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
    /// `+0x4D4`: the length over |start − point 0| (`0x00F195B0`).
    pub end_ratio: f32,
    /// `+0x130`: the middle of point 0 and the last point (`0x00F195B0`).
    pub centre: Vec3,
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
        let mut p = BeamProxy { n: 4, sub: 1, vlen: 1.0, width: 1.0, rate: 1.0, clear: true, ..Default::default() };
        let mut u490 = 0i32;
        let mut u49c = 0i32;
        if !fwk.is_empty() {
            p.n = (4 + fwk.s(0) as i32).max(0) as usize;
            p.sub = (1 + fwk.s(2) as i32).max(0) as usize;
            if fwk.s(4) != 0 {
                p.rate /= (fwk.s(4) as i32 + 1) as f32;
            }
            p.stop_at = fwk.s(6) as i32 as u32;
            p.vlen += fwk.s(8) as f32 * 0.1;
            p.width += fwk.s(0xA) as f32 * 0.1;
            // The V scroll speed: 0.0005 a step, steeper past ±50 (as
            // `esp_trail`).
            let c = fwk.c(0x16) as i32;
            p.vspeed = c as f32 * 0.0005;
            if c > 50 {
                p.vspeed += (c - 50) as f32 * 0.0035;
            }
            if c < -50 {
                p.vspeed += (c + 50) as f32 * 0.0035;
            }
            p.uv_mode = fwk.c(0x17) & 1 != 0;
            p.tilt = fwk.c(0x17) & 2 != 0;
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
            p.width = fvwk.f(13);
            p.scroll_speed = Vec2::new(fvwk.f(0), fvwk.f(1)) * 0.001;
            p.vtile = fvwk.f(2);
            p.utile = fvwk.f(3);
            p.fixed_len = fvwk.f(3);
            p.ext = fvwk.f(4);
        }
        if p.vlen == 0.0 {
            p.vlen = 1.0;
        }
        if p.width == 0.0 {
            p.width = 1.0;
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
            self.fixed_step(o, bone, self.start, towards);
            return;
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

    /// `0x00F195B0`: the fixed-length beam (mode 1) from `start` toward
    /// `towards`. Nothing happens when the two meet. The end is `fixed_len`
    /// along the way, or `towards` when that is nearer; the length
    /// `+0x4C8` is the distance to the end. The end (in bone space when
    /// attached) becomes the object's position `+0x180` with `+0x4C0` set;
    /// `+0x4D4` = the length over |start − point 0|. Attached, the local
    /// copy of point 0 is the end in bone space and the other points are
    /// the bone × their local copies (left alone when free). Then the UVs
    /// scroll, `+0x130` = the middle of the first and last point and the
    /// radius `+0x12C` = their distance.
    ///
    /// Original: 0x00F195B0
    pub fn fixed_step(&mut self, o: &mut Esp, bone: Option<&Mat4>, start: Vec3, towards: Vec3) {
        let l = start.distance(towards);
        if l <= 0.0 {
            return;
        }
        // A zero direction cannot happen past the test above; the exe
        // warns and uses +Y there.
        let dir = (towards - start).normalize_or(Vec3::Y);
        let (end, len) = if self.fixed_len < l { (start + dir * self.fixed_len, self.fixed_len) } else { (towards, l) };
        self.len = len;
        self.points[0] = end;
        self.end_local = bone.map_or(end, |m| m.inverse().transform_point3(end));
        self.clear = true;
        o.pos = self.end_local.extend(o.pos.w);
        self.end_ratio = len / start.distance(self.points[0]);
        if let Some(m) = bone {
            self.local[0] = self.end_local;
            for i in 1..self.n {
                self.points[i] = m.transform_point3(self.local[i]);
            }
        }
        self.scroll += self.scroll_speed;
        let (a, b) = (self.points[0], self.points[self.n - 1]);
        self.centre = (a + b) * 0.5;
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

/// `0x00EFFA20`: the one colour every vertex of the band gets.
/// * rgb = the colour `+0x250` × the stage light scale `light`
///   (`DAT_018D5DF0`) unless the object is unlit (`+0x30` bit 0x1000000) or
///   the global bit `DAT_01BEA070 & 0x1000000` (`global_unlit`) is set;
///   alpha = `+0x25C` × the visibility `+0x124` (no draw-type exception);
/// * the controller's tint (`+0x84` → `+0x30..+0x3C`, valid with bit 8 of
///   its `+0x68`) multiplies all four;
/// * blend modes 6, 10, 12 and 15 (`+0x440`) pre-multiply rgb by alpha;
///   alpha is then 1 for 15, else `TEX` f10 (`+0x28`) × 0.5 × alpha.
///
/// Original: 0x00EFFA20
pub fn beam_color(o: &Esp, vis: f32, light: f32, global_unlit: bool, ctl_tint: Option<Vec4>, tex: &Blk) -> Vec4 {
    let mut rgb = o.col.truncate();
    let mut a = o.col.w * vis;
    if o.f30 & 0x0100_0000 == 0 && !global_unlit {
        rgb *= light;
    }
    if let Some(t) = ctl_tint {
        rgb *= t.truncate();
        a *= t.w;
    }
    if matches!(o.blend, 6 | 10 | 12 | 15) {
        rgb *= a;
        a = if o.blend == 15 { 1.0 } else { tex.f(10) * 0.5 * a };
    }
    rgb.extend(a)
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

    #[test]
    fn fixed_step_clamps_to_the_fixed_length() {
        let mut o = Esp::default();
        let mut b = BeamProxy { n: 4, sub: 1, fixed_len: 10.0, scroll_speed: Vec2::new(0.5, 0.0), ..Default::default() };
        b.points = vec![Vec3::ZERO; 4];
        b.local = vec![Vec3::ZERO; 4];
        b.fixed_step(&mut o, None, Vec3::ZERO, Vec3::new(0.0, 0.0, 40.0));
        assert_eq!(b.points[0], Vec3::new(0.0, 0.0, 10.0));
        assert_eq!(b.len, 10.0);
        assert_eq!(b.end_ratio, 1.0);
        assert_eq!(b.centre, Vec3::new(0.0, 0.0, 5.0));
        assert_eq!(o.radius, 10.0);
        assert_eq!(b.scroll.x, 0.5);
        // Nearer than the fixed length: the end is the point itself.
        b.fixed_step(&mut o, None, Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0));
        assert_eq!((b.points[0], b.len), (Vec3::new(3.0, 0.0, 0.0), 3.0));
        // Same point: nothing moves, no scroll.
        b.fixed_step(&mut o, None, Vec3::ONE, Vec3::ONE);
        assert_eq!(b.scroll.x, 1.0);
    }

    #[test]
    fn beam_color_light_tint_and_blend() {
        let mut o = Esp::default();
        o.col = Vec4::new(0.5, 0.25, 1.0, 0.8);
        let tex = Blk(&[]);
        let c = beam_color(&o, 0.5, 2.0, false, None, &tex);
        assert_eq!(c, Vec4::new(1.0, 0.5, 2.0, 0.4));
        // Unlit: no light scale; the tint multiplies all four.
        o.f30 |= 0x0100_0000;
        let c = beam_color(&o, 1.0, 2.0, false, Some(Vec4::new(2.0, 2.0, 2.0, 0.5)), &tex);
        assert_eq!(c, Vec4::new(1.0, 0.5, 2.0, 0.4));
        // Blend 15: pre-multiplied, alpha 1.
        o.blend = 15;
        let c = beam_color(&o, 1.0, 1.0, true, None, &tex);
        assert_eq!(c, Vec4::new(0.4, 0.2, 0.8, 1.0));
    }
}
