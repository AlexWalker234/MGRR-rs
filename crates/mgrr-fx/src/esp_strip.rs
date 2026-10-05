//! `cEspStrip2p`: a strip between two moving points that keeps a history of
//! both and draws a smoothed band through it (PART types 5, 34; the class
//! of 6 / 21 too, whose point sources differ and are not translated yet).
//!
//! * shared init `0x00F2E1E0`: `FWK` s0 history length 4 + n (`+0x450`),
//!   s1 subdivisions 1 + n (`+0x454`), s2 history rate 1 / (n + 1)
//!   (`+0x530`), s4 / s5 V length / U width + n · 0.1 (`+0x538` / `+0x53C`,
//!   `FVWK` f12 / f13 override), s6 the layers (`+0x540`, ≤ 5), byte 0x16
//!   the V scroll per frame (`+0x580`), byte 0x17 the UV mode (`+0x570`);
//!   the clock `+0x528` starts at −0.001.
//! * type 5 init `0x00F2E570`: point A = the object (its bone), point B =
//!   `FVWK` xyz on the owner's bone `FWK` s3 (byte 0x10 = 1: B moves with
//!   the object, from its start); s4 the frames the history grows; byte
//!   0x15 freezes it once it moved; byte 0x11 the mask UV mode.
//! * type 34 init `0x00F360D0`: A / B = the object ± its rotated Y axis ·
//!   the drawn height.
//! * update (5 `0x00F13B20`, 34 `0x00F1A9B0`): the shared step; the clock
//!   advances by `+0x530` · dt and the history shifts when its integer part
//!   changes (unless stopped, `0x00ED7C20` / `0x00ED90D0`); the newest
//!   points are taken again; `0x00ED7CE0` scrolls the UVs.
//! * draw `0x00F27B30`: positions `0x00EE29D0` (Hermite through the history,
//!   no layers) or `0x00EE3FD0` (natural cubic splines of `layers` bands
//!   between A and B), UVs `0x00ED6550` / `0x00ED6FF0`.

use crate::esp::{Blk, Blocks, Esp};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// `0x00E13960`: the natural-spline elimination factors `k[i] = 1 / (4 −
/// k[i − 1])`, `k[0] = 0` (`0x01DD8F60`, 128 entries).
fn spline_k() -> &'static [f32; 128] {
    static K: std::sync::OnceLock<[f32; 128]> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let mut k = [0.0f32; 128];
        for i in 1..128 {
            k[i] = (1.0f64 / (4.0f64 - k[i - 1] as f64)) as f32;
        }
        k
    })
}

/// The strip state (`+0x450..+0x5CC`).
#[derive(Debug, Clone, Default)]
pub struct StripProxy {
    pub kind: i16,
    /// `+0x450` history length, `+0x454` subdivisions.
    pub n: usize,
    pub sub: usize,
    /// `+0x530` history rate, `+0x528` / `+0x52C` the clock and its last
    /// value, `+0x534` frames held.
    pub rate: f32,
    pub clock: f32,
    pub prev: f32,
    pub hold: i32,
    /// `+0x538` V length, `+0x53C` U width, `+0x540` layers.
    pub vlen: f32,
    pub width: f32,
    pub layers: usize,
    /// `+0x578` / `+0x57C` V / U scroll, `+0x580` / `+0x584` their speeds,
    /// `+0x570` UV mode, `+0x588` mask UV mode.
    pub vscroll: f32,
    pub uscroll: f32,
    pub vspeed: f32,
    pub uspeed: f32,
    pub uv_mode: i32,
    pub mask_mode: i32,
    /// The two histories (`+0x45C` A, `+0x460` B), newest first.
    pub a: Vec<Vec3>,
    pub b: Vec<Vec3>,
    /// Type 5: `+0x5C4` B's bone, `+0x5C8` B mode, `+0x58C` frames grown,
    /// `+0x5C7` frozen once moved, `+0x5C6` frozen, `+0x590` B's offset,
    /// `+0x5A0` the start position, `+0x5B0` A's first point.
    pub bone_b: i16,
    pub b_mode: i32,
    pub stop_at: i32,
    pub moved_only: bool,
    pub frozen: bool,
    pub b_local: Vec4,
    pub start: Vec4,
    pub a_start: Vec3,
}

/// `0x00F00870` / `0x00F0DCB0`: a point local to the object (+ its sine
/// offset with `pssa`) through a bone matrix (rotation only with `PART+8`
/// 0x40000000, which divides out the axes' lengths first).
fn through(o: &Esp, p: Vec4, bone: Option<&Mat4>, pssa: bool) -> Vec3 {
    let p = if pssa { p + o.pssa_off } else { p };
    let Some(m) = bone else { return p.truncate() };
    let mut v = p.truncate();
    if o.f3c & 0x4000_0000 != 0 {
        let l = Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
        v /= l;
    }
    m.transform_vector3(v) + m.w_axis.truncate()
}

impl StripProxy {
    /// `0x00F2E1E0`: the shared part.
    fn common(kind: i16, fwk: &Blk, fvwk: &Blk) -> Option<StripProxy> {
        let mut p = StripProxy { kind, n: 4, sub: 1, rate: 1.0, vlen: 1.0, width: 1.0, clock: -0.001, prev: -1.001, ..Default::default() };
        if !fwk.is_empty() {
            p.n = (4 + fwk.s(0) as i32).max(0) as usize;
            p.sub = (1 + fwk.s(2) as i32).max(0) as usize;
            if fwk.s(4) != 0 {
                p.rate /= (fwk.s(4) as i32 + 1) as f32;
            }
            p.vlen += fwk.s(8) as f32 * 0.1;
            p.width += fwk.s(0xA) as f32 * 0.1;
            let l = fwk.s(0xC) as i32;
            if l > 5 {
                return None;
            }
            p.layers = l.max(0) as usize;
            let c = fwk.c(0x16) as i32;
            p.vspeed = c as f32 * 0.0005;
            if c > 50 {
                p.vspeed += (c - 50) as f32 * 0.0035;
            }
            if c < -50 {
                p.vspeed += (c + 50) as f32 * 0.0035;
            }
            p.uv_mode = fwk.c(0x17) as i32;
        }
        if !fvwk.is_empty() {
            p.vlen = fvwk.f(12);
            p.width = fvwk.f(13);
        }
        if p.vlen == 0.0 {
            p.vlen = 1.0;
        }
        if p.width == 0.0 {
            p.width = 1.0;
        }
        if p.n < 4 || (p.layers + 1) * p.sub * p.n > 0xF0 {
            return None;
        }
        p.a = vec![Vec3::ZERO; p.n];
        p.b = vec![Vec3::ZERO; p.n];
        Some(p)
    }

    /// Type 5 init (`0x00F2E570`). `bone` = the object's bone matrix,
    /// `bone_of(id)` the owner's bones (−1 its root); `None` = the effect
    /// follows no model (the exe's init fails then).
    pub fn init_5(o: &mut Esp, b: &Blocks, fwk: &Blk, fvwk: &Blk, bone: Option<&Mat4>, bone_of: &dyn Fn(i16) -> Option<Mat4>) -> Option<StripProxy> {
        let mut p = StripProxy::common(5, fwk, fvwk)?;
        if b.part.s(0x10) != -1 {
            return None;
        }
        if !fwk.is_empty() {
            p.bone_b = fwk.s(6);
            p.b_mode = fwk.c(0x10) as i32;
            if p.b_mode == 1 {
                p.start = o.pos;
            } else if p.b_mode > 1 {
                return None;
            }
            p.stop_at = fwk.s(8) as i32;
            p.mask_mode = fwk.c(0x11) as i32;
            p.moved_only = fwk.b(0x15) == 1;
        }
        p.b_local = if fvwk.is_empty() { Vec4::ZERO } else { Vec4::new(fvwk.f(0), fvwk.f(1), fvwk.f(2), 1.0) };
        if p.bone_b < -1 {
            return None;
        }
        let bm = bone_of(p.bone_b)?;
        let a = through(o, o.pos, bone, true);
        let bb = through(o, p.b_local, Some(&bm), true);
        p.a.fill(a);
        p.b.fill(bb);
        if p.moved_only {
            p.a_start = a;
        }
        Some(p)
    }

    /// Type 34 init (`0x00F360D0`).
    pub fn init_34(o: &mut Esp, fwk: &Blk, fvwk: &Blk, bone: Option<&Mat4>) -> Option<StripProxy> {
        let mut p = StripProxy::common(34, fwk, fvwk)?;
        if !fwk.is_empty() {
            p.stop_at = fwk.s(6) as i32;
            p.moved_only = fwk.c(0x15) == 1;
        }
        let (a, bb) = p.segment_34(o, bone);
        p.a.fill(a);
        p.b.fill(bb);
        if p.moved_only {
            p.a_start = a;
        }
        Some(p)
    }

    /// Type 34's points: the object ± its rotated Y axis (through the bone's
    /// rotation) · the drawn height.
    fn segment_34(&self, o: &Esp, bone: Option<&Mat4>) -> (Vec3, Vec3) {
        let r = o.wrot.truncate();
        let mut axis = crate::esp::euler_xyz(r).transform_vector3(Vec3::Y);
        if let (true, Some(m)) = (o.attached, bone) {
            axis = m.transform_vector3(axis);
        }
        let h = o.draw_size.y;
        let w = o.wpos.truncate();
        (w + axis * h, w - axis * h)
    }

    /// `0x00ED7C20` (type 5) / `0x00ED90D0` (34, *inferred* the same rule):
    /// the history stops growing.
    fn stopped(&self) -> bool {
        if !self.moved_only {
            self.stop_at != 0 && (self.clock as i32) >= self.stop_at
        } else {
            self.a_start != self.a[self.n - 1]
        }
    }

    fn shift(&mut self) {
        if (self.clock as i32) != (self.prev as i32) {
            self.a.rotate_right(1);
            self.b.rotate_right(1);
            let (a1, b1) = (self.a[1], self.b[1]);
            self.a[0] = a1;
            self.b[0] = b1;
        }
    }

    /// The update after the shared step: type 5 `0x00F13B20`, 34
    /// `0x00F1A9B0` (the parent's motion `+0x3B0` is not added: the
    /// instance follow vector is not modelled).
    pub fn step(&mut self, o: &Esp, bone: Option<&Mat4>, bone_of: &dyn Fn(i16) -> Option<Mat4>) {
        match self.kind {
            34 => {
                self.prev = self.clock;
                self.clock += self.rate * o.dt;
                if !self.stopped() {
                    self.shift();
                    let (a, b) = self.segment_34(o, bone);
                    self.a[0] = a;
                    self.b[0] = b;
                }
            }
            _ => {
                if o.dt <= 0.01 {
                    self.hold = 2;
                }
                if self.hold < 1 {
                    self.prev = self.clock;
                    self.clock += self.rate * o.dt;
                    if !self.stopped() {
                        self.shift();
                    } else {
                        self.frozen = true;
                        self.rate = 1.0;
                    }
                } else {
                    self.hold -= 1;
                }
                if !self.frozen {
                    self.a[0] = through(o, o.pos, if o.attached { bone } else { None }, true);
                    let bm = bone_of(self.bone_b);
                    self.b[0] = if self.b_mode == 1 {
                        let l = o.pos + self.b_local + o.pssa_off - self.start;
                        through(o, l, bm.as_ref(), false)
                    } else {
                        through(o, self.b_local, bm.as_ref(), true)
                    };
                }
            }
        }
        // `0x00ED7CE0`.
        if self.vspeed != 0.0 {
            self.vscroll = wrap01(self.vscroll + self.vspeed);
        }
        if self.uspeed != 0.0 {
            self.uscroll = wrap01(self.uscroll + self.uspeed);
        }
    }

    /// Pairs drawn per band (`+0x450 − 4` · subdivisions + 2).
    pub fn count(&self) -> usize {
        (self.n - 4) * self.sub + 2
    }

    /// The draw's vertices (`0x00F27B30`): a triangle strip of position /
    /// UV pairs; bands after the first start with two degenerate vertices.
    pub fn vertices(&self, flags38: u32) -> Vec<(Vec3, Vec2)> {
        let (pos, uv) = if self.layers == 0 { (self.positions_single(), self.uvs_single(flags38)) } else { (self.positions_layered(flags38), self.uvs_layered(flags38)) };
        pos.into_iter().zip(uv).collect()
    }

    /// `0x00EE29D0`: Hermite segments through both histories.
    fn positions_single(&self) -> Vec<Vec3> {
        let (n, sub) = (self.n, self.sub);
        let cnt = self.count();
        let mut out = Vec::with_capacity(cnt * 2);
        let frac = self.clock - self.clock.trunc();
        let off = 1.0 - frac;
        let inv = if sub > 1 { 1.0 / sub as f32 } else { 1.0 };
        let (a, b) = (&self.a, &self.b);
        out.push(a[0]);
        out.push(b[0]);
        let mut ta = a[1] - a[0];
        let mut tb = b[1] - b[0];
        let (mut prev_a, mut prev_b) = (a[0], b[0]);
        let mut cur_b = b[0];
        let mut acc = inv;
        let herm = |s: f32| {
            let s2 = s * s;
            let s3 = s2 * s;
            ((s3 * 2.0 - s2 * 3.0) + 1.0, (s3 - s2 * 2.0) + s, s2 * 3.0 - s3 * 2.0, s3 - s2)
        };
        let mut seg = 1;
        while seg < n.saturating_sub(3) {
            for _ in 0..sub {
                let t = acc + off;
                let j = (t as i32).max(0) as usize;
                let s = t - j as f32;
                let at = |v: &Vec<Vec3>, i: usize| v[i.min(n - 1)];
                let (h00, h10, h01, h11) = herm(s);
                // A.
                let dn = at(a, j + 2) - at(a, j + 1);
                let mut cur_a = if at(a, j + 1) == at(a, j) {
                    at(a, j)
                } else if (at(a, j) - at(a, j + 1)).length() >= 0.01 {
                    h00 * at(a, j) + h01 * at(a, j + 1) + h10 * ta + h11 * dn
                } else {
                    s * at(a, j) + (1.0 - s) * at(a, j + 1)
                };
                ta = cur_a - prev_a;
                out.push(cur_a);
                // B (the game tests A's segment length here and, for short
                // ones, writes A's blend instead of B's).
                let dn = at(b, j + 2) - at(b, j + 1);
                if at(b, j + 1) == at(b, j) {
                    cur_b = at(b, j);
                } else if (at(a, j) - at(a, j + 1)).length() >= 0.01 {
                    cur_b = h00 * at(b, j) + h01 * at(b, j + 1) + h10 * tb + h11 * dn;
                } else {
                    cur_a = s * at(a, j) + (1.0 - s) * at(a, j + 1);
                }
                tb = cur_b - prev_b;
                out.push(cur_b);
                prev_b = cur_b;
                prev_a = cur_a;
                acc += inv;
            }
            seg += 1;
        }
        // The last pair: between the history's points n − 3 and n − 2.
        let t = acc + off;
        let s = t - t.trunc();
        let (h00, h10, h01, h11) = herm(s);
        let k = n - 2;
        out.push(h01 * a[k] + h10 * ta + h00 * a[k - 1] + h11 * ta);
        out.push(h01 * b[k] + h10 * tb + h00 * b[k - 1] + h11 * tb);
        out
    }

    /// `0x00ED6550`.
    fn uvs_single(&self, flags38: u32) -> Vec<Vec2> {
        let cnt = self.count();
        let mut f1 = self.vlen;
        if self.clock == 0.0 {
            if cnt != 2 {
                f1 /= (cnt - 2) as f32;
            }
        } else {
            f1 /= (cnt - 1) as f32;
        }
        let w = self.width;
        let mut out = Vec::with_capacity(cnt * 2);
        let flip_v = flags38 & 0x4_0000 != 0;
        let swap_u = flags38 & 0x8_0000 != 0;
        let n = self.n as f32;
        if self.uv_mode == 1 && self.clock - 1.0 < n {
            let c = self.clock.max(3.0);
            f1 *= (n - 1.0) / (-2.0 + c);
            let vmax = self.vlen - 0.01;
            let (u0, u1) = if swap_u { (w, 0.0) } else { (0.0, w) };
            for i in 0..cnt {
                let v = if flip_v { (1.0 - i as f32 * f1).max(0.0) } else { (i as f32 * f1).min(vmax) };
                out.push(Vec2::new(self.uscroll + u0, self.vscroll + v));
                out.push(Vec2::new(self.uscroll + u1, self.vscroll + v));
            }
            return out;
        }
        let (u0, u1) = if swap_u { (w, 0.0) } else { (0.0, w) };
        for i in 0..cnt {
            let v = if flip_v { 1.0 - i as f32 * f1 } else { i as f32 * f1 };
            out.push(Vec2::new(self.uscroll + u0, self.vscroll + v));
            out.push(Vec2::new(self.uscroll + u1, self.vscroll + v));
        }
        out
    }

    /// `0x00EE3FD0`: per band, natural cubic splines through the two
    /// lines `A + (B − A) · l / L` and `· (l + 1) / L` (`B` first with
    /// `PART+4` 0x80000), sampled `count` times; one band (L = 1): A and B.
    fn positions_layered(&self, flags38: u32) -> Vec<Vec3> {
        let cnt = self.count();
        let l = self.layers;
        let swap = flags38 & 0x8_0000 != 0;
        let (first, second) = if swap { (&self.b, &self.a) } else { (&self.a, &self.b) };
        let mut out = vec![Vec3::ZERO; if l > 1 { (cnt * 2 + 2) * l } else { cnt * 2 }];
        let limit = (self.clock as i32) * self.sub as i32 + 2;
        let fr = self.clock - self.clock.trunc();
        if l > 1 {
            let inv = 1.0 / l as f32;
            let (mut f0, mut f1) = (0.0f32, inv);
            for band in 0..l {
                let base = (cnt * 2 + 2) * band;
                let line = |f: f32| -> Vec<Vec3> { first.iter().zip(second).map(|(&x, &y)| (y - x) * f + x).collect() };
                for (half, f) in [(0usize, f0), (1, f1)] {
                    let pts = line(f);
                    self.sample(&pts, cnt, limit, fr, |j, p| out[base + j * 2 + half] = p);
                }
                f0 += inv;
                f1 += inv;
            }
            // Degenerate joins between bands.
            for band in 1..l {
                let e = (cnt * 2 + 2) * band;
                out[e - 2] = out[e - 3];
                out[e - 1] = out[e];
            }
        } else {
            self.sample(first, cnt, limit, fr, |j, p| out[j * 2] = p);
            self.sample(second, cnt, limit, fr, |j, p| out[j * 2 + 1] = p);
        }
        out
    }

    /// The natural cubic spline through `pts` (the solve in `0x00EE3FD0`)
    /// sampled at `j · (n − 2) / count`, shifted by the clock's fraction;
    /// samples past `limit` repeat the last one.
    fn sample(&self, pts: &[Vec3], cnt: usize, limit: i32, fr: f32, mut put: impl FnMut(usize, Vec3)) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        let k = spline_k();
        let mut c = vec![Vec3::ZERO; n];
        for i in 1..n - 1 {
            c[i] = ((pts[i + 1] + pts[i - 1]) - pts[i] * 2.0) * 3.0;
        }
        for i in 1..n - 1 {
            c[i] = k[i.min(127)] * (c[i] - c[i - 1]);
        }
        for i in (1..=n - 2).rev() {
            let next = c[i + 1];
            c[i] += next * -k[i.min(127)];
        }
        let mut d = vec![Vec3::ZERO; n];
        let mut bco = vec![Vec3::ZERO; n];
        for i in 0..n - 1 {
            d[i] = (c[i + 1] - c[i]) * 0.333_333_34;
        }
        for i in 0..n - 1 {
            bco[i] = (pts[i + 1] - pts[i]) - (c[i] + d[i]);
        }
        let step = (self.n as f32 - 2.0) / cnt as f32;
        let mut t = 0.0f32;
        let mut last = pts[0];
        for j in 0..cnt {
            let mut u = t;
            if fr < t {
                u = t - (fr - 1.0);
            }
            if j as i32 <= limit {
                let i = u.floor().clamp(0.0, (n - 1) as f32);
                let ii = i as usize;
                let u = u - i;
                last = (bco[ii] + (c[ii] + u * d[ii]) * u) * u + pts[ii];
            }
            put(j, last);
            t += step;
        }
    }

    /// `0x00ED6FF0`. The UV mode 1 terms `0x01EE11F8` / `0x01EE11FC` are
    /// runtime fields never written in the code: taken as 0 (*inferred*).
    fn uvs_layered(&self, flags38: u32) -> Vec<Vec2> {
        let cnt = self.count();
        let l = self.layers;
        let mut f1 = self.vlen;
        if self.clock == 0.0 {
            if cnt != 2 {
                f1 /= (cnt - 2) as f32;
            }
        } else {
            f1 /= (cnt - 1) as f32;
        }
        let inv = 1.0 / l as f32;
        let total = if l > 1 { (cnt * 2 + 2) * l } else { cnt * 2 };
        let mut out = vec![Vec2::ZERO; total];
        let n = self.n as f32;
        let flip_v = flags38 & 0x4_0000 != 0;
        let mode1 = self.uv_mode == 1 && self.clock < n;
        let vmax = self.vlen - 0.01;
        if mode1 {
            f1 *= n / self.clock.max(1.0);
        }
        let (mut u0, mut k) = (0.0f32, inv);
        for band in 0..l {
            let base = if l > 1 { (cnt * 2 + 2) * band } else { 0 };
            let u1 = self.width * k;
            for i in 0..cnt {
                let v = match (mode1, flip_v) {
                    (true, false) => (i as f32 * f1).min(vmax),
                    (true, true) => (1.0 - i as f32 * f1).max(0.0),
                    (false, false) => i as f32 * f1,
                    (false, true) => 1.0 - i as f32 * f1,
                };
                if let Some(s) = out.get_mut(base + i * 2) {
                    *s = Vec2::new(u0 + self.uscroll, self.vscroll + v);
                }
                if let Some(s) = out.get_mut(base + i * 2 + 1) {
                    *s = Vec2::new(self.uscroll + u1, self.vscroll + v);
                }
            }
            u0 += inv;
            k += inv;
        }
        out
    }
}

/// `0x00ED7CE0`: wrapped into [0, 1].
fn wrap01(mut v: f32) -> f32 {
    while v > 1.0 {
        v -= 1.0;
    }
    while v < 0.0 {
        v += 1.0;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spline_factors() {
        let k = spline_k();
        assert_eq!(k[0], 0.0);
        assert_eq!(k[1], 0.25);
        assert!((k[2] - 1.0 / 3.75).abs() < 1e-7);
    }

    #[test]
    fn straight_history_stays_straight() {
        let mut p = StripProxy { kind: 34, n: 6, sub: 2, rate: 1.0, vlen: 1.0, width: 1.0, clock: 3.0, layers: 1, ..Default::default() };
        p.a = (0..6).map(|i| Vec3::new(i as f32, 0.0, 0.0)).collect();
        p.b = (0..6).map(|i| Vec3::new(i as f32, 1.0, 0.0)).collect();
        let v = p.vertices(0);
        assert_eq!(v.len(), p.count() * 2);
        for (i, (pos, _)) in v.iter().enumerate() {
            assert!(pos.z.abs() < 1e-5);
            assert!((pos.y - (i % 2) as f32).abs() < 1e-5, "{i} {pos}");
        }
    }
}
