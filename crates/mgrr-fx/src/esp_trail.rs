//! `cEspStrip`: a particle that drags a camera-facing ribbon through its
//! own position history (PART types 3 and 24; the class's other types feed
//! the points differently: 27 jitters a type-3 history (lightning), 29 / 50
//! run the ribbon along a bone chain or between two bones (50 with UVs by
//! the chain's length, `0x00EDA250`), 31 is a rope hanging from the object,
//! 33 keeps its history in the bone's space).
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
    /// Type 27: the raw history (`+0x4A0`) the drawn one jitters around,
    /// the jitter amplitudes (`+0x4AC`), the period (`+0x4B8`, 0 = new
    /// offsets every frame), whether the ends jitter too (`+0x4BC`), the
    /// offsets blended between (`+0x4A4` → `+0x4A8`).
    /// Type 33: the bone-local history (`+0x4A0`).
    /// Type 31: the points' velocities (`+0x4A4`).
    pub raw: Vec<Vec3>,
    pub amp: Vec3,
    pub period: u32,
    pub ends: bool,
    pub jit_a: Vec<Vec3>,
    pub jit_b: Vec<Vec3>,
    /// Types 29 / 50: the chain's last index (`+0x4A0`, n − 4) or the
    /// second bone (`+0x4A4`, 0 = a chain); 50: the chain's length
    /// (`+0x4A8`, the V scale). 31: the moving points' last index
    /// (`+0x4A0`, n − 3).
    pub chain_last: usize,
    pub second: i16,
    pub length: f32,
    /// Type 31 (`+0x4A8..+0x4C8`): pull toward the previous point, segment
    /// length, damping, gravity, the length's rate, the frames before it
    /// changes, the gravity frame (0 world, 1 the bone, 2 the root).
    pub pull: f32,
    pub seg: f32,
    pub damp: f32,
    pub gravity: Vec3,
    pub seg_rate: f32,
    pub seg_wait: f32,
    pub gravity_mode: i32,
}

/// `0x00F0DB60` / `0x00EFFCF0` on an explicit bone: the object's position
/// with its sine offset through `m` (none: the position itself).
fn at_bone(o: &Esp, m: Option<&Mat4>) -> Vec3 {
    let p = o.pos + o.pssa_off;
    match m {
        Some(m) => {
            let mut v = p.truncate();
            if o.f3c & 0x4000_0000 != 0 {
                v /= Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
            }
            m.transform_vector3(v) + m.w_axis.truncate()
        }
        None => p.truncate(),
    }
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

/// Type 27's offset of one point: `0x00DDE300(−a, a)` per axis (the
/// object's generator, *inferred* from the other `0x00DDE300` callers).
fn jitter(o: &mut Esp, a: Vec3) -> Vec3 {
    let x = o.rng.range(-a.x, a.x);
    let y = o.rng.range(-a.y, a.y);
    let z = o.rng.range(-a.z, a.z);
    Vec3::new(x, y, z)
}

impl TrailProxy {
    /// `0x00ED8FA0`: type 31's gravity, in the world (mode 0 or no bone),
    /// turned by the object's bone (1) or by the owner's root (2).
    fn gravity_now(&self, o: &Esp, bone: Option<&Mat4>, bone_of: &dyn Fn(i16) -> Option<Mat4>) -> Vec3 {
        if self.gravity_mode == 0 || !o.attached || bone.is_none() {
            return self.gravity;
        }
        if self.gravity_mode != 2 {
            return bone.map_or(self.gravity, |m| m.transform_vector3(self.gravity));
        }
        bone_of(-1).map_or(Vec3::ZERO, |m| m.transform_vector3(self.gravity))
    }

    /// `0x00F12B50` + the type's init (3 `0x00F2DF00`, 24 `0x00F34B70`).
    pub fn init(kind: i16, o: &mut Esp, fwk: &Blk, fvwk: &Blk, bone: Option<&Mat4>, bone_of: &dyn Fn(i16) -> Option<Mat4>) -> Option<TrailProxy> {
        let mut p = TrailProxy { kind, n: 4, sub: 1, rate: 1.0, vlen: 1.0, width: 1.0, ..Default::default() };
        // 29 `0x00F35560` / 50 `0x00F38380`: on a bone, not let go; `FWK`
        // s7 (else byte 0x10) a second bone, which needs s0 = 0.
        if matches!(kind, 29 | 50) {
            if !o.attached || o.detach_at != -1 {
                return None;
            }
            if !fwk.is_empty() {
                let s7 = fwk.s(0xE);
                let c10 = fwk.c(0x10) as i16;
                if (s7 != 0 || c10 != 0) && fwk.s(0) != 0 {
                    return None;
                }
                p.second = if s7 == 0 { c10 } else { s7 };
                if fwk.s(0) < 0 {
                    return None;
                }
            }
        }
        // 33 `0x00F35FA0`: on a bone, not let go.
        if kind == 33 && (!o.attached || o.detach_at != -1) {
            return None;
        }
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
            // `0x00F34FF0`: the raw history, `FVWK` f0 · 0.1 the longest
            // segment, f1..f3 the jitter; `FWK` byte 0x10 the period, 0x11
            // the ends jitter too; the offsets of a period (`0x00ED8880`).
            27 => {
                p.raw = vec![head(o, bone); p.n];
                if !fvwk.is_empty() {
                    p.max_seg = fvwk.f(0) * 0.1;
                    p.amp = Vec3::new(fvwk.f(1), fvwk.f(2), fvwk.f(3));
                }
                if !fwk.is_empty() {
                    p.period = fwk.c(0x10) as i32 as u32;
                    p.ends = fwk.c(0x11) != 0;
                    p.jit_a = vec![Vec3::ZERO; p.n];
                    p.jit_b = vec![Vec3::ZERO; p.n];
                }
                if p.period != 0 {
                    for i in 0..p.n {
                        p.jit_a[i] = jitter(o, p.amp);
                        p.jit_b[i] = jitter(o, p.amp);
                    }
                }
            }
            // A chain of n − 3 bones from the object's, or two bones.
            29 | 50 => {
                if p.second == 0 {
                    p.chain_last = p.n - 4;
                    for i in 0..=p.chain_last {
                        bone_of(o.bone + i as i16)?;
                    }
                } else {
                    // A missing bone is only reported.
                    let _ = (bone_of(o.bone), bone_of(p.second));
                }
                p.length = 0.0;
            }
            // `0x00F358C0`: the rope.
            31 => {
                if !fwk.is_empty() {
                    p.seg_wait = fwk.s(0xC) as f32;
                    p.gravity_mode = fwk.c(0x10) as i32;
                    if p.gravity_mode as u32 > 2 {
                        return None;
                    }
                }
                if !fvwk.is_empty() {
                    p.pull = fvwk.f(0) * 0.01;
                    p.seg = fvwk.f(1) * 0.02;
                    p.damp = 1.0 - fvwk.f(2) * 0.02;
                    p.gravity = Vec3::new(fvwk.f(3), fvwk.f(4), fvwk.f(5)) * 0.01;
                    p.seg_rate = fvwk.f(6) * 0.002;
                    p.seg += o.rng.sym() * fvwk.f(7) * 0.02;
                    p.seg_rate += fvwk.f(8) * 0.002 * o.rng.sym();
                }
                p.chain_last = p.n - 3;
                let g = p.gravity_now(o, bone, bone_of);
                p.raw = (0..p.n).map(|i| if i <= p.chain_last { g * i as f32 } else { Vec3::ZERO }).collect();
            }
            // The bone-local history: the position with its sine offset.
            33 => {
                p.raw = vec![(o.pos + o.pssa_off).truncate(); p.n];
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
    pub fn step(&mut self, o: &mut Esp, bone: Option<&Mat4>, ray: Option<RayFn>, bone_of: &dyn Fn(i16) -> Option<Mat4>) {
        match self.kind {
            27 => return self.step_27(o, bone),
            29 | 50 => return self.step_chain(o, bone_of),
            31 => return self.step_31(o, bone, bone_of),
            33 => return self.step_33(o, bone),
            _ => {}
        }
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

    fn scroll(&mut self) {
        // `0x00ED6110`.
        if self.vspeed != 0.0 {
            self.vscroll = wrap01(self.vscroll + self.vspeed);
        }
        if self.uspeed != 0.0 {
            self.uscroll = wrap01(self.uscroll + self.uspeed);
        }
    }

    /// Type 27 (`0x00F18F60`): type 3's step on the raw history (no rate
    /// reset once it stops growing), then `0x00EF1980` jitters it into the
    /// drawn one: new offsets every frame (period 0), else a blend from
    /// one set of offsets to the next over the period, the sets moving on
    /// (`0x00ED89F0`) when the clock's integer part reaches a multiple of
    /// it; the ends stay put unless `+0x4BC`.
    fn step_27(&mut self, o: &mut Esp, bone: Option<&Mat4>) {
        self.prev = self.clock;
        self.clock += self.rate * o.dt * 1.001;
        self.frames += 1.0;
        let grows = self.stop_at == 0 || (self.clock as i32 as u32) < self.stop_at;
        if grows {
            if (self.clock as i32) != (self.prev as i32) {
                self.raw.rotate_right(1);
            }
            self.raw[0] = if o.attached && bone.is_some() { head(o, bone) } else { (o.pos + o.pssa_off).truncate() };
            if self.max_seg != 0.0 {
                for i in 1..self.n {
                    let d = self.raw[i] - self.raw[i - 1];
                    if self.max_seg < d.length() {
                        self.raw[i] = self.raw[i - 1] + d.try_normalize().unwrap_or(Vec3::Y) * self.max_seg;
                    }
                }
            }
            let (n, ends) = (self.n, self.ends);
            let fixed = |i: usize| !ends && (i == 0 || i == n - 1);
            if self.period == 0 {
                for i in 0..n {
                    self.hist[i] = if fixed(i) { self.raw[i] } else { self.raw[i] + jitter(o, self.amp) };
                }
            } else {
                let k = self.clock as i64 as u32;
                if k.is_multiple_of(self.period) &&(self.clock as i32) != (self.prev as i32) {
                    for i in 0..n {
                        self.jit_a[i] = self.jit_b[i];
                        self.jit_b[i] = jitter(o, self.amp);
                    }
                }
                let t = (k % self.period) as f32 / self.period as f32;
                for i in 0..n {
                    self.hist[i] = if fixed(i) { self.raw[i] } else { self.raw[i] + (self.jit_b[i] - self.jit_a[i]) * t + self.jit_a[i] };
                }
            }
        }
        self.scroll();
    }

    /// Types 29 (`0x00F19B60`) / 50 (`0x00F1D470`): no history — the
    /// points are the object's position through each bone of the chain
    /// (the rest repeat the last), or through the object's bone and the
    /// second bone (points 2 and 3 repeat point 1). 50 also sums the
    /// chain's length for its UVs.
    fn step_chain(&mut self, o: &mut Esp, bone_of: &dyn Fn(i16) -> Option<Mat4>) {
        if self.stop_at != 0 && (self.clock as i32 as u32) >= self.stop_at {
            self.scroll();
            return;
        }
        if self.second == 0 {
            let m = self.chain_last;
            for i in 0..=m {
                let b = bone_of(o.bone + i as i16);
                self.hist[i] = at_bone(o, b.as_ref());
            }
            for i in m + 1..self.n {
                self.hist[i] = self.hist[m];
            }
            if self.kind == 50 {
                self.length = (0..m).map(|i| (self.hist[i] - self.hist[i + 1]).length()).sum();
                if m == 0 {
                    return;
                }
            }
        } else {
            self.hist[0] = at_bone(o, bone_of(o.bone).as_ref());
            self.hist[1] = at_bone(o, bone_of(self.second).as_ref());
            self.hist[2] = self.hist[1];
            self.hist[3] = self.hist[1];
            self.length = (self.hist[0] - self.hist[1]).length();
        }
        self.scroll();
    }

    /// Type 31 (`0x00F1A100`): a rope from the object: every point after
    /// the head is pulled toward the one before (`+0x4A8`) and by gravity,
    /// damped (`+0x4B0` per frame), moved, and held at most the segment
    /// length (`+0x4AC`) from it; the last point repeats the one before.
    /// After `+0x4C4` frames the segment length changes by `+0x4C0` per
    /// frame and the object ends when it drops below 0.
    fn step_31(&mut self, o: &mut Esp, bone: Option<&Mat4>, bone_of: &dyn Fn(i16) -> Option<Mat4>) {
        let g = self.gravity_now(o, bone, bone_of);
        self.seg_wait -= self.rate * o.dt;
        if self.seg_wait < 0.0 {
            self.seg_wait = 0.0;
        }
        if self.stop_at != 0 && (self.clock as i32 as u32) >= self.stop_at {
            self.scroll();
            return;
        }
        let dt = o.dt;
        self.hist[0] = o.wpos.truncate();
        let k = rate(self.damp, dt);
        for i in 1..=self.chain_last {
            let d = self.hist[i - 1] - self.hist[i];
            self.raw[i] += (g + d * self.pull) * dt;
            self.raw[i] *= k;
            self.hist[i] += self.raw[i] * dt;
            if 0.0 < self.seg {
                let d = self.hist[i - 1] - self.hist[i];
                if self.seg < d.length() {
                    let dir = d.try_normalize().unwrap_or(Vec3::Y);
                    self.hist[i] = self.hist[i - 1] + dir * -self.seg;
                }
            }
        }
        self.hist[self.chain_last + 1] = self.hist[self.chain_last];
        if self.seg_wait <= 0.0 {
            self.seg += self.seg_rate;
            if self.seg < 0.0 {
                self.seg = 0.0;
                o.f30 |= crate::esp::F30_DEAD;
            }
        }
        self.scroll();
    }

    /// Type 33 (`0x00F1A6E0`): the history kept in the bone's space (the
    /// position with its sine offset; the clock without the 1.001), drawn
    /// through the bone's current matrix — the trail moves with the bone.
    fn step_33(&mut self, o: &mut Esp, bone: Option<&Mat4>) {
        self.prev = self.clock;
        self.clock += self.rate * o.dt;
        self.frames += 1.0;
        if self.stop_at == 0 || (self.clock as i64 as u32) < self.stop_at {
            if (self.clock as i32) != (self.prev as i32) {
                self.raw.rotate_right(1);
            }
            self.raw[0] = (o.pos + o.pssa_off).truncate();
            if let (true, Some(m)) = (o.attached, bone) {
                for i in 0..self.n {
                    self.hist[i] = m.transform_vector3(self.raw[i]) + m.w_axis.truncate();
                }
            }
        }
        self.scroll();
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
        let uv = if self.kind == 50 { self.uvs_50(o.f38) } else { self.uvs(o.f38) };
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

    /// `0x00EDA250` (type 50): `0x00ED5520`'s V steps times the chain's
    /// length (`+0x4A8`), no U scroll; a flipped V counts down from
    /// scroll + 1.
    fn uvs_50(&self, flags38: u32) -> Vec<Vec2> {
        let segs = (self.n - 4) * self.sub;
        let cnt = segs + 2;
        let mut f = self.vlen / (segs + 1) as f32 * self.length;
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
                out.push(Vec2::new(u0, self.vscroll + v));
                out.push(Vec2::new(u1, self.vscroll + v));
            }
            return out;
        }
        for i in 0..cnt {
            let v = if flip_v { (self.vscroll + 1.0) - i as f32 * f } else { self.vscroll + i as f32 * f };
            out.push(Vec2::new(u0, v));
            out.push(Vec2::new(u1, v));
        }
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
