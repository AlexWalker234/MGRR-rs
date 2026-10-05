//! `esp20`, the camera shake: while it lives the object sets the camera
//! shake (`cCameraShakeAxis`, the 16 slots at `0x01DC5F60`; the effect
//! objects use the first) every update, faded by the distance to the
//! camera. The shake itself (`CameraShake`) is evaluated by the camera.
//!
//! * init `0x00F34640`: `FWK` byte 0 priority `+0x470`, byte 4 mode `+0x471`
//!   (0 jitter, 1 axis), s1 1 / 2 → runs while the game is paused
//!   (`+0x468`), s1 2 → only at full speed (`+0x46C`); `FVWK` f0 far
//!   `+0x450` (≥ 0; 0 = no distance fade), f1 near `+0x454` (≤ far),
//!   `+0x458` = 1 / (far − near).
//! * update `0x00F17840`: the shared step (`0x00F0B530`, `0x00EFB130`,
//!   `0x00EFBD40`), then the strength `k` = the distance fade × the
//!   visibility (`0x00EFED20`) × the instance alpha; mode 0
//!   `0x00DB1FC0`(k · alpha, k · red · 3, 1, 1, priority), mode 1
//!   `0x00DA39C0`(k · alpha · the sine position offset `+0x170`,
//!   k · alpha · the drawn rotation `+0x1C0`, priority).
//! * draw `0x00ED8630`: nothing.

use crate::esp::{Blk, Blocks, Esp};
use glam::{Mat4, Vec3};

/// The type-20 state (`+0x450..+0x471`).
#[derive(Debug, Clone, Default)]
pub struct ShakeProxy {
    pub far: f32,
    pub near: f32,
    pub inv: f32,
    pub priority: u8,
    pub mode: u8,
    /// `+0x468`: also while paused.
    pub always: bool,
    /// `+0x46C`: only when the step is a full frame (`+0x110` ≥ 1).
    pub full_rate: bool,
}

/// A shake set this update (`0x00DB1FC0` / `0x00DA39C0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShakeRequest {
    /// Random-sign jitter of `amp` (cm-ish units × 0.1 in the camera's yaw
    /// frame), over `period` frames.
    Jitter { amp: f32, period: f32, duration: f32, decay: f32, priority: u8 },
    /// A one-frame offset: `pos` in the camera's yaw frame and `rot`.
    Axis { pos: Vec3, rot: Vec3, priority: u8 },
}

impl ShakeProxy {
    /// `0x00F34640` (after the shared init).
    pub fn init(fwk: &Blk, fvwk: &Blk) -> ShakeProxy {
        let mut p = ShakeProxy::default();
        if !fwk.is_empty() {
            let s1 = fwk.s(2);
            p.always = s1 == 1 || s1 == 2;
            p.full_rate = s1 == 2;
            p.priority = fwk.b(0);
            p.mode = fwk.b(4);
        }
        if !fvwk.is_empty() {
            let far = fvwk.f(0).max(0.0);
            p.far = far;
            p.near = fvwk.f(1).min(far);
            p.inv = if far - p.near == 0.0 { 0.0 } else { 1.0 / (far - p.near) };
        }
        p
    }

    /// `0x00F17840` after the shared step: the shake this update sets, if
    /// any. `cam` = the camera position (`0x00E9FE70`), `inst_alpha` = the
    /// instance's alpha (`+0x84` flag 8 → `+0x3C`).
    pub fn fire(&self, o: &Esp, b: &Blocks, cam: Vec3, inst_alpha: f32) -> Option<ShakeRequest> {
        if self.full_rate && o.dt < 1.0 {
            return None;
        }
        let mut k = 1.0;
        if self.far != 0.0 {
            let d2 = (o.wpos.truncate() - cam).length_squared();
            if d2 >= self.near * self.near {
                if d2 >= self.far * self.far {
                    return None;
                }
                k = 1.0 - (d2.sqrt() - self.near) * self.inv;
            }
        }
        k *= o.visibility(&b.tex, cam) * inst_alpha;
        Some(match self.mode {
            0 => ShakeRequest::Jitter { amp: k * o.col.w, period: o.col.x * 3.0 * k, duration: 1.0, decay: 1.0, priority: self.priority },
            _ => {
                let a = k * o.col.w;
                ShakeRequest::Axis { pos: o.pssa_off.truncate() * a, rot: o.wrot.truncate() * a, priority: self.priority }
            }
        })
    }
}

/// One shake slot (`cCameraShakeAxis`, 0x44 bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraShake {
    /// `+0x04` active (1) and its bits: 4 / 8 = no amplitude / duration
    /// limit, 0x10 = updated once.
    pub flags: u32,
    /// `+0x08` priority.
    pub priority: u8,
    /// `+0x09` axis mode.
    pub axis: bool,
    /// `+0x0C` the jitter's phase clock, `+0x10` / `+0x14` its signs,
    /// `+0x18` its period, `+0x1C` time left, `+0x20` decay per cycle,
    /// `+0x24` / `+0x28` amplitudes.
    pub clock: f32,
    pub sign: [f32; 2],
    pub period: f32,
    pub left: f32,
    pub decay: f32,
    pub amp: [f32; 2],
    /// `+0x2C` / `+0x38` axis-mode offsets.
    pub pos: Vec3,
    pub rot: Vec3,
}

impl CameraShake {
    /// `0x00DA3ED0`: reset (active, priority 0, no rotation).
    fn reset(&mut self) {
        self.flags = 1;
        self.priority = 0;
        self.axis = false;
        self.rot = Vec3::ZERO;
    }

    /// `0x00DB1FC0` / `0x00DA39C0`: set by a request unless a stronger
    /// priority holds the slot. `rand` = the game's generator in [−1, 1]
    /// (`0x00DDE300`).
    pub fn set(&mut self, r: &ShakeRequest, mut rand: impl FnMut() -> f32) {
        let pri = match *r {
            ShakeRequest::Jitter { priority, .. } | ShakeRequest::Axis { priority, .. } => priority,
        };
        if self.flags != 0 && (pri as i8) < (self.priority as i8) {
            return;
        }
        self.reset();
        match *r {
            ShakeRequest::Jitter { amp, period, duration, decay, priority } => {
                let a = amp * decay;
                let period = if period == 0.0 { 1.0 } else { period };
                self.left = duration;
                self.decay = decay;
                self.clock = period + period;
                self.period = period;
                self.amp = [a, a];
                let sgn = |v: f32| if v <= 0.0 { -1.0 } else { 1.0 };
                self.sign = [sgn(rand()), sgn(rand())];
                self.priority = priority;
                if decay == 0.0 {
                    self.flags |= 8;
                }
                if duration == 0.0 {
                    self.flags |= 4;
                }
                self.axis = false;
            }
            ShakeRequest::Axis { pos, rot, priority } => {
                self.pos = pos;
                self.rot = rot;
                self.priority = priority;
                self.axis = true;
            }
        }
    }

    /// `0x00DA3EF0` (→ `0x00DA3B30` for the jitter): once per camera frame.
    /// `dt` = the frame time (`0x01BE942C`, frames).
    pub fn update(&mut self, dt: f32, mut rand: impl FnMut() -> f32) {
        if self.flags & 1 == 0 {
            return;
        }
        if self.axis {
            if self.flags & 0x10 != 0 {
                self.flags = 0;
            } else {
                self.flags |= 0x10;
            }
            return;
        }
        let f = self.flags;
        let amp_ok = self.amp[0] >= 0.05 && self.amp[1] >= 0.05;
        let alive = self.period > 0.0
            && (f & 8 == 0 || self.left >= 0.0)
            && (f & 4 == 0 || amp_ok)
            && (f & 0xC != 0 || (amp_ok && self.left >= 0.0));
        if !alive {
            self.flags = 0;
            return;
        }
        if self.left >= 0.0 {
            self.left -= dt;
        }
        if self.period + self.period <= self.clock {
            let sgn = |v: f32| if v <= 0.0 { -1.0 } else { 1.0 };
            self.sign = [sgn(rand()), sgn(rand())];
            self.clock = 0.0;
            if self.decay != 0.0 {
                self.amp[0] *= self.decay;
                self.amp[1] *= self.decay;
            }
        }
        self.flags |= 0x10;
        // DEVIATION (*as in the listing*): the clock is stored as 1 every
        // update (`0x00DA3C85`).
        self.clock = 1.0;
    }

    /// `0x00DA3F20` / `0x00DA3CA0`: the camera offset (added to the eye and
    /// the target) and the rotation offset, in the frame turned by the
    /// camera's yaw (`atan2(eye − target)` on x / z).
    pub fn evaluate(&self, eye: Vec3, target: Vec3) -> (Vec3, Vec3) {
        if self.flags & 1 == 0 {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let d = eye - target;
        let yaw = Mat4::from_rotation_y(d.x.atan2(d.z));
        if self.axis {
            return (yaw.transform_vector3(self.pos), yaw.transform_vector3(self.rot));
        }
        let mut t = self.clock;
        if self.period < t {
            t = self.period + self.period - t;
        }
        let t = t.max(0.0) / self.period;
        let off = Vec3::new(self.amp[0] * 0.1 * self.sign[0], self.amp[1] * 0.1 * self.sign[1], 0.0);
        (yaw.transform_vector3(off) * t, Vec3::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_lives_while_set() {
        let mut s = CameraShake::default();
        let mut r = [0.5f32, -0.5, 0.3, 0.3].into_iter().cycle();
        s.set(&ShakeRequest::Jitter { amp: 2.0, period: 3.0, duration: 1.0, decay: 1.0, priority: 0 }, || r.next().unwrap());
        assert_eq!(s.sign, [1.0, -1.0]);
        s.update(1.0, || r.next().unwrap());
        let (off, _) = s.evaluate(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        // Clock 1 of period 3: a third of 0.2.
        assert!((off.x.abs() - 0.2 / 3.0).abs() < 1e-5, "{off:?}");
        s.update(1.0, || r.next().unwrap());
        s.update(1.0, || r.next().unwrap());
        assert_eq!(s.flags, 0);
    }
}
