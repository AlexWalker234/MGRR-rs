//! `cEspStrip`: a particle that drags a camera-facing ribbon through its
//! own position history (PART types 3 and 24 translated here; 27 / 29 /
//! 31 / 33 / 50 share the class but feed the history differently).
//!
//! * shared init `0x00F12B50`: `FWK` s0 history length 4 + n (`+0x450`),
//!   s1 subdivisions 1 + n (`+0x454`), s2 rate 1 / (n + 1) (`+0x468`), s3
//!   the frames the history grows (`+0x45C`, 0 = always), s4 / s5 the V
//!   length / U width + n · 0.1 (`FVWK` f12 / f13 override), byte 0x16 the
//!   V scroll per frame, byte 0x17 bit 0 the UV mode, bit 1 the tilted
//!   view (`+0x484`); the history starts filled with the object's position.
//! * type 3 init `0x00F2DF00`: `FVWK` f0 · 0.1 the longest segment, f1..f8
//!   the UV scroll speeds / offsets (± random).
//! * type 24 init `0x00F34B70`: a bouncing trail: s6 bounces (≤ 0
//!   endless), bytes 0x10 / 0x11 the Y / XZ restitution %, s7 the frames
//!   before the speed decays by byte 0x12 % per frame, byte 0x15 the
//!   frames before it finds the ground (mode 1).
//! * update 3 `0x00F12E40`, 24 `0x00F2A260` → `0x00F233D0` / `0x00F18340`:
//!   the shared step; the clock advances by rate · dt · 1.001, the history
//!   shifts when its integer part changes, the newest point is the object
//!   (24: after its ray test and bounce), segments longer than the limit
//!   are pulled in; `0x00ED6110` scrolls the UVs.
//! * draw `0x00F27760`: the ribbon `0x00EE0D40` (Hermite through the
//!   history, sides ⟂ to the view, width from the drawn size x at the head
//!   to y at the tail, pushed `TEX` f2 m toward the camera), UVs
//!   `0x00ED5520`.

use crate::esp::{rate, Blk, Esp};
use crate::esp_debris::RayFn;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// The trail state (`+0x450..+0x4D0`).
#[derive(Debug, Clone, Default)]
pub struct TrailProxy {
    pub kind: i16,
    pub n: usize,
    pub sub: usize,
    /// `+0x468` rate, `+0x460` / `+0x464` the clock, `+0x46C` frames.
    pub rate: f32,
    pub clock: f32,
    pub prev: f32,
    pub frames: f32,
    /// `+0x45C` the frames the history grows (0 = always).
    pub stop_at: u32,
    /// `+0x474` V length, `+0x478` U width.
    pub vlen: f32,
    pub width: f32,
    /// `+0x480` UV mode 1, `+0x484` tilted view.
    pub uv_mode1: bool,
    pub tilt: bool,
    /// `+0x488` / `+0x48C` V / U scroll, `+0x494` / `+0x498` their speeds.
    pub vscroll: f32,
    pub uscroll: f32,
    pub vspeed: f32,
    pub uspeed: f32,
    /// `+0x47C` the longest segment (0 = no limit).
    pub max_seg: f32,
    /// `+0x458` the history, newest first.
    pub hist: Vec<Vec3>,
    /// Type 24: `+0x4A0` the last tested position, `+0x4B0` bounces left,
    /// `+0x4B4` / `+0x4B8` Y / XZ restitution %, `+0x4BC` frames before the
    /// decay `+0x4C0`, `+0x4C4` / `+0x4C8` the ground mode, `+0x4CC` the
    /// ground height, `+0x4D0` found.
    pub last: Vec4,
    pub bounces: i32,
    pub rest_y: f32,
    pub rest_xz: f32,
    pub delay: f32,
    pub decay: f32,
    pub ground_after: u32,
    pub ground_mode: bool,
    pub ground: f32,
    pub ground_found: bool,
}

/// The object's position through its bone (`0x00F0DB60` / `0x00EFFCF0`
/// with the sine offset).
fn head(o: &Esp, bone: Option<&Mat4>) -> Vec3 {
    let p = o.pos + o.pssa_off;
    match (o.attached, bone) {
        (true, Some(m)) => {
            let mut v = p.truncate();
            if o.f3c & 0x4000_0000 != 0 {
                v /= Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
            }
            m.transform_vector3(v) + m.w_axis.truncate()
        }
        _ => p.truncate(),
    }
}

impl TrailProxy {
    /// `0x00F12B50` + the type's init (3 `0x00F2DF00`, 24 `0x00F34B70`).
    pub fn init(kind: i16, o: &mut Esp, fwk: &Blk, fvwk: &Blk, bone: Option<&Mat4>) -> Option<TrailProxy> {
        let mut p = TrailProxy { kind, n: 4, sub: 1, rate: 1.0, vlen: 1.0, width: 1.0, ..Default::default() };
        let mut mask_mode = 0;
        let mut b14 = 0;
        if !fwk.is_empty() {
            p.n = (4 + fwk.s(0) as i32).max(0) as usize;
            p.sub = (1 + fwk.s(2) as i32).max(0) as usize;
            if fwk.s(4) != 0 {
                p.rate /= (fwk.s(4) as i32 + 1) as f32;
            }
            p.stop_at = fwk.s(6) as i32 as u32;
            p.vlen += fwk.s(8) as f32 * 0.1;
            p.width += fwk.s(0xA) as f32 * 0.1;
            let c = fwk.c(0x16) as i32;
            p.vspeed = c as f32 * 0.0005;
            if c > 50 {
                p.vspeed += (c - 50) as f32 * 0.0035;
            }
            if c < -50 {
                p.vspeed += (c + 50) as f32 * 0.0035;
            }
            p.uv_mode1 = fwk.c(0x17) & 1 != 0;
            p.tilt = fwk.c(0x17) & 2 != 0;
            mask_mode = fwk.c(0x13) as i32;
            b14 = fwk.c(0x14) as i32;
        }
        if !(0..=2).contains(&mask_mode) || !(0..3).contains(&b14) {
            return None;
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
        if p.n < 4 {
            return None;
        }
        p.hist = vec![head(o, bone); p.n];
        match kind {
            3 => {
                if !fvwk.is_empty() {
                    p.max_seg = fvwk.f(0) * 0.1;
                    p.vspeed = fvwk.f(1) * 0.001;
                    p.uspeed = fvwk.f(2) * 0.001;
                    p.vscroll = fvwk.f(3) + o.rng.sym() * fvwk.f(5);
                    p.uscroll = fvwk.f(4) + o.rng.sym() * fvwk.f(6);
                    p.vspeed += fvwk.f(7) * 0.001 * o.rng.sym();
                    p.uspeed += fvwk.f(8) * 0.001 * o.rng.sym();
                }
            }
            24 => {
                p.bounces = -1;
                if !fwk.is_empty() {
                    p.bounces = fwk.s(0xC) as i32;
                    if p.bounces < 1 {
                        p.bounces = -1;
                    }
                    p.rest_y = fwk.c(0x10) as f32;
                    p.rest_xz = fwk.c(0x11) as f32;
                    p.delay += fwk.s(0xE) as f32;
                    p.decay = fwk.c(0x12) as f32 * 0.01;
                    p.ground_after = fwk.c(0x15) as i32 as u32;
                    p.ground_mode = fwk.c(0x15) != 0;
                }
                if p.rest_y > 100.0 || p.rest_xz > 100.0 {
                    return None;
                }
                p.last = o.wpos;
            }
            _ => {}
        }
        o.f30 |= 0x80_0000;
        Some(p)
    }

    fn shift(&mut self) {
        if (self.clock as i32) != (self.prev as i32) {
            self.hist.rotate_right(1);
            self.hist[0] = self.hist[1];
        }
    }

    /// Pulls segments longer than `max_seg` in, from the head on.
    fn clamp_segments(&mut self) {
        if self.max_seg == 0.0 {
            return;
        }
        for i in 1..self.n {
            let d = self.hist[i] - self.hist[i - 1];
            if d.length() > self.max_seg {
                let d = d.try_normalize().unwrap_or(Vec3::Y);
                self.hist[i] = self.hist[i - 1] + d * self.max_seg;
            }
        }
    }

    /// The update after the shared step (type 3 `0x00F12E40`, 24
    /// `0x00F2A260`). The parent's motion (`+0x3B0`) is not added (the
    /// instance follow vector is not modelled).
    pub fn step(&mut self, o: &mut Esp, bone: Option<&Mat4>, ray: Option<RayFn>) {
        self.prev = self.clock;
        self.clock += o.dt * self.rate * 1.001;
        self.frames += 1.0;
        let grows = self.stop_at == 0 || (self.clock as i32 as u32) < self.stop_at;
        if self.kind == 24 {
            if grows {
                self.shift();
                // `0x00F233D0`: the speed decay after its delay.
                if self.decay != 0.0 {
                    if self.delay <= 0.0 {
                        let k = rate(self.decay, o.dt);
                        o.vel = (o.vel.truncate() * k).extend(o.vel.w);
                        if o.vel.truncate().length() < 0.01 {
                            o.vel = Vec4::new(0.0, 0.0, 0.0, o.vel.w);
                            o.acc = Vec4::new(0.0, 0.0, 0.0, o.acc.w);
                            o.wind = Vec4::new(0.0, 0.0, 0.0, o.wind.w);
                            o.spin = Vec4::new(0.0, 0.0, 0.0, o.spin.w);
                        }
                    } else {
                        self.delay -= o.dt;
                    }
                }
                self.bounce(o, bone, ray);
                self.clamp_segments();
            }
        } else if grows {
            self.shift();
            self.hist[0] = head(o, bone);
            self.clamp_segments();
        } else {
            self.rate = 1.0;
        }
        // `0x00ED6110`.
        if self.vspeed != 0.0 {
            self.vscroll = wrap01(self.vscroll + self.vspeed);
        }
        if self.uspeed != 0.0 {
            self.uscroll = wrap01(self.uscroll + self.uspeed);
        }
    }

    /// `0x00F18340`: the head with the world test (mode 0: the motion since
    /// the last test; mode 1: a ground height found once by a ray 50 m
    /// down).
    fn bounce(&mut self, o: &mut Esp, bone: Option<&Mat4>, ray: Option<RayFn>) {
        let reflect = |o: &mut Esp, n: Vec3, rest_xz: f32, rest_y: f32| {
            let v = o.vel.truncate();
            let r = v - 2.0 * v.dot(n) * n;
            let k = rest_xz / 100.0;
            o.vel = Vec3::new(r.x * k, r.y * (rest_y / 100.0), r.z * k).extend(o.vel.w);
        };
        let stop_all = |o: &mut Esp, w: f32| {
            o.vel = Vec4::new(0.0, 0.0, 0.0, w);
            o.acc = Vec4::new(0.0, 0.0, 0.0, w);
            o.wind = Vec4::new(0.0, 0.0, 0.0, w);
            o.spin = Vec4::new(0.0, 0.0, 0.0, w);
        };
        if !self.ground_mode {
            let from = self.last;
            let to = o.wpos + o.vel * o.dt;
            self.last = to;
            let hit = ray.and_then(|r| r(from.truncate(), to.truncate()));
            let Some((p, n, _)) = hit else {
                self.hist[0] = head(o, bone);
                return;
            };
            o.pos = p.extend(o.pos.w);
            reflect(o, n, self.rest_xz, self.rest_y);
            self.bounces -= 1;
            if self.bounces == 0 {
                stop_all(o, from.w);
            }
            self.last = (p + n * 0.001).extend(self.last.w);
            self.hist[0] = p;
            return;
        }
        if !self.ground_found && self.ground_after != 0 && (self.clock as i32 as u32) >= self.ground_after {
            let from = self.last;
            let to = o.wpos - Vec4::new(0.0, 50.0, 0.0, 0.0);
            self.last = to;
            if let Some((p, _, _)) = ray.and_then(|r| r(from.truncate(), to.truncate())) {
                self.ground = p.y;
                self.ground_found = true;
            }
        }
        if self.ground_found && o.wpos.y < self.ground {
            o.pos.y = self.ground;
            reflect(o, Vec3::Y, self.rest_xz, self.rest_y);
            self.bounces -= 1;
            if self.bounces == 0 {
                let w = o.vel.w;
                stop_all(o, w);
            }
            let p = o.pos.truncate();
            self.last = (p + Vec3::new(0.0, 0.001, 0.0)).extend(self.last.w);
            self.hist[0] = p;
            return;
        }
        self.hist[0] = head(o, bone);
    }

    /// The ribbon's vertices (`0x00EE0D40` / `0x00ED5520`): a triangle
    /// strip of (position, UV) pairs. `forward` = the camera's view
    /// direction, `eye` its position, `push` = `TEX` f2.
    pub fn vertices(&self, o: &Esp, forward: Vec3, eye: Vec3, push: f32) -> Vec<(Vec3, Vec2)> {
        let pos = self.positions(o, forward);
        let uv = self.uvs(o.f38);
        let shift = if push != 0.0 { (eye - o.wpos.truncate()).try_normalize().map_or(Vec3::ZERO, |d| d * push) } else { Vec3::ZERO };
        pos.into_iter().map(|p| p + shift).zip(uv).collect()
    }

    fn positions(&self, o: &Esp, forward: Vec3) -> Vec<Vec3> {
        let mut d = forward.try_normalize().unwrap_or(Vec3::Y);
        if self.tilt {
            d = (d + Vec3::new(0.2, 0.5, 0.0)).try_normalize().unwrap_or(Vec3::Y);
        }
        let (n, sub) = (self.n, self.sub);
        let off = if self.clock != 0.0 { 1.0 - (self.clock - self.clock.trunc()) } else { 0.0 };
        let inv_seg = 1.0 / ((n - 4) * sub + 1) as f32;
        let inv_sub = if sub > 1 { 1.0 / sub as f32 } else { 1.0 };
        let p = &self.hist;
        let at = |i: usize| p[i.min(n - 1)];
        let mut out = Vec::with_capacity(((n - 4) * sub + 2) * 2);
        let side_of = |t: Vec3| d.cross(t);
        let mut t = p[1] - p[0];
        let mut side = if t.length() <= 0.000_125 {
            if t != Vec3::ZERO { side_of(t.normalize()).try_normalize().unwrap_or(Vec3::ZERO) } else { Vec3::ZERO }
        } else {
            side_of(t).try_normalize().unwrap_or(Vec3::ZERO)
        };
        let w0 = o.draw_size.x;
        side *= w0;
        out.push(p[0] + side);
        out.push(p[0] - side);
        let mut prev = p[0];
        let mut acc = inv_sub;
        let herm = |s: f32| {
            let s2 = s * s;
            let s3 = s2 * s;
            ((s3 * 2.0 - s2 * 3.0) + 1.0, (s3 - s2 * 2.0) + s, s2 * 3.0 - s3 * 2.0, s3 - s2)
        };
        let mut seg = 1usize;
        while seg < n.saturating_sub(3) {
            for k in 0..sub {
                let tt = acc + off;
                let j = tt as i32 as usize;
                let s = tt - j as f32;
                let cur = if at(j + 1) == at(j) {
                    at(j)
                } else {
                    let (h00, h10, h01, h11) = herm(s);
                    h11 * (at(j + 2) - at(j + 1)) + h01 * at(j + 1) + h10 * t + h00 * at(j)
                };
                t = cur - prev;
                if t.length() > 0.000_125 {
                    side = side_of(t).try_normalize().unwrap_or(Vec3::Y);
                }
                let f = (sub * seg + k) as f32;
                let w = (1.0 - f * inv_seg) * o.draw_size.x + o.draw_size.y * f * inv_seg;
                side *= w;
                prev = cur;
                out.push(cur + side);
                out.push(cur - side);
                acc += inv_sub;
            }
            seg += 1;
        }
        if side.length() > 0.000_125 {
            side = side.try_normalize().unwrap_or(Vec3::ZERO) * o.draw_size.y;
        }
        let tt = acc + off;
        let j = tt as i32 as usize;
        let s = tt - j as f32;
        let cur = if at(j + 1) == at(j) {
            at(j)
        } else {
            let (h00, h10, h01, h11) = herm(s);
            h01 * at(j + 1) + h00 * at(j) + t * h10 + h11 * t
        };
        out.push(cur + side);
        out.push(cur - side);
        out
    }

    /// `0x00ED5520`.
    fn uvs(&self, flags38: u32) -> Vec<Vec2> {
        let cnt = (self.n - 4) * self.sub + 2;
        let mut f = self.vlen / ((self.n - 4) * self.sub + 1) as f32;
        let w = self.width;
        let flip_v = flags38 & 0x4_0000 != 0;
        let swap_u = flags38 & 0x8_0000 != 0;
        let (u0, u1) = if swap_u { (w, 0.0) } else { (0.0, w) };
        let n = self.n as f32;
        let mut out = Vec::with_capacity(cnt * 2);
        if self.uv_mode1 && self.frames - 1.0 < n {
            let c = self.clock.min(self.frames).max(3.0);
            f *= (n - 1.0) / (-2.0 + c);
            let vmax = self.vlen - 0.01;
            for i in 0..cnt {
                let v = if flip_v { (1.0 - i as f32 * f).max(0.0) } else { (i as f32 * f).min(vmax) };
                out.push(Vec2::new(self.uscroll + u0, self.vscroll + v));
                out.push(Vec2::new(self.uscroll + u1, self.vscroll + v));
            }
            return out;
        }
        for i in 0..cnt {
            let v = if flip_v { 1.0 - i as f32 * f } else { i as f32 * f };
            out.push(Vec2::new(self.uscroll + u0, self.vscroll + v));
            out.push(Vec2::new(self.uscroll + u1, self.vscroll + v));
        }
        out
    }
}

fn wrap01(mut v: f32) -> f32 {
    while v > 1.0 {
        v -= 1.0;
    }
    while v < 0.0 {
        v += 1.0;
    }
    v
}
