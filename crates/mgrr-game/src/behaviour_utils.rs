//! Behaviour utilities (`0x00A826C0`..`0x00AC7100`, "Blade engine:
//! Behaviour utilities"): look-at / aim controller defaults, the enemy
//! set-info flags, the on-screen test, the bone chain, the lead aim, the
//! angle and horizontal steps and the stored point.

use bevy::math::{Mat4, Vec2, Vec3, Vec4};
use std::f32::consts::FRAC_PI_2;

/// Look-at controller limits and rates (`+0x08`..`+0x9C`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookAtDefaults {
    /// `+0x08` / `+0x0C`: current yaw / pitch.
    pub angle: Vec2,
    /// `+0x10` / `+0x14`: maxima, `+0x18` / `+0x1C`: minima.
    pub max: Vec2,
    pub min: Vec2,
    /// `+0x20` / `+0x24`: rates.
    pub rate: Vec2,
    /// `+0x28` / `+0x2C`: dead zone (30°).
    pub dead_zone: Vec2,
    /// `+0x30` / `+0x34`: epsilon (0.1°).
    pub epsilon: Vec2,
    /// `+0x60`..`+0x9C`.
    pub matrix: Mat4,
}

impl Default for LookAtDefaults {
    /// Original: 0x00A826E0 (look-at controller defaults).
    fn default() -> Self {
        LookAtDefaults {
            angle: Vec2::ZERO,
            max: Vec2::splat(FRAC_PI_2),
            min: Vec2::splat(-FRAC_PI_2),
            rate: Vec2::splat(0.1),
            dead_zone: Vec2::splat(0.523_598_8),
            epsilon: Vec2::splat(0.001_745_329_2),
            matrix: Mat4::IDENTITY,
        }
    }
}

impl LookAtDefaults {
    /// Original: 0x00A828A0 (the yaw rate `+0x20`, dead zone `+0x28` and
    /// epsilon `+0x30`).
    pub fn set_yaw_params(&mut self, rate: f32, dead_zone: f32, epsilon: f32) {
        self.rate.x = rate;
        self.dead_zone.x = dead_zone;
        self.epsilon.x = epsilon;
    }
}

/// Bone controller state (`0x00A829B0` reset: all zero, two identity
/// matrices `+0x60` / `+0x88` columns).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneCtrl {
    pub bone: i32,
    pub offset: Vec3,
    pub matrix: Mat4,
}

impl Default for BoneCtrl {
    /// Original: 0x00A829B0 (bone controller reset).
    fn default() -> Self {
        BoneCtrl { bone: 0, offset: Vec3::ZERO, matrix: Mat4::IDENTITY }
    }
}

/// Aim controller target (`0x00A83270`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AimTarget {
    pub point: Vec4,
    pub angles: Vec3,
    /// `+0xC0` / `+0xC4` maxima (pitch, yaw), `+0xC8` / `+0xCC` minima.
    pub pitch: (f32, f32),
    pub yaw: (f32, f32),
}

impl AimTarget {
    /// Original: 0x00A83270 (aim controller target: angles 0, yaw ±a,
    /// pitch ±b).
    pub fn new(point: Vec4, a: f32, b: f32) -> Self {
        AimTarget { point, angles: Vec3::ZERO, pitch: (b, -b), yaw: (a, -a) }
    }
}

/// The enemy set-info binding flags (`+0x134`).
pub mod set_flags {
    pub const BOUND: u32 = 0x0100_0000;
    pub const INDEXED: u32 = 0x0010_0000;
    pub const BIT27: u32 = 0x0800_0000;
    pub const BIT28: u32 = 0x1000_0000;
    pub const BIT29: u32 = 0x2000_0000;
    pub const LIVE: u32 = 0x8000_0000;
}

/// An enemy's set-info binding (`+0x10` object, `+0x3C` kind, `+0x44` set
/// index, `+0x134` flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetBinding {
    pub flags: u32,
    pub object: Option<u64>,
    pub kind: u32,
    pub index: i16,
}

impl SetBinding {
    /// Original: 0x00A82AC0 (enemy set-info binding). `busy` is `0x00D466F0`
    /// (clears bit 31 first); the registration `0x00C54F40` is the caller's.
    pub fn bind(&mut self, busy: bool, object: u64, kind: u32, index: Option<i16>) -> bool {
        if busy {
            self.flags &= !set_flags::LIVE;
        }
        self.flags |= set_flags::BOUND;
        if let Some(i) = index {
            self.flags |= set_flags::INDEXED;
            self.index = i;
        }
        self.object = Some(object);
        self.kind = kind;
        self.flags |= set_flags::LIVE;
        true
    }

    /// Original: 0x00A82D10 (release the object; `0x00905E50` / `0x00C49590`
    /// are the caller's).
    pub fn release(&mut self) {
        self.object = None;
    }

    /// Original: 0x00A82D50 (kind `+0x3C`).
    pub fn kind(&self) -> u32 {
        self.kind
    }

    /// Original: 0x00A82E70 (kind == 2).
    pub fn is_kind2(&self) -> bool {
        self.kind == 2
    }

    fn flag(&mut self, bit: u32, on: bool) {
        if on {
            self.flags |= bit;
        } else {
            self.flags &= !bit;
        }
    }

    /// Original: 0x00A82DD0 (bit 28).
    pub fn set_bit28(&mut self, on: bool) {
        self.flag(set_flags::BIT28, on);
    }

    /// Original: 0x00A82E00 (bit 29).
    pub fn set_bit29(&mut self, on: bool) {
        self.flag(set_flags::BIT29, on);
    }

    /// Original: 0x00A82E30 (bit 27).
    pub fn set_bit27(&mut self, on: bool) {
        self.flag(set_flags::BIT27, on);
    }
}

/// Original: 0x00A84000 (is the bone on screen): the projected point
/// (`0x00D9FA80`) in front (depth > 1) and inside the screen (centre ± half
/// size on both axes, exclusive).
pub fn on_screen(projected: Vec3, screen: Vec2) -> bool {
    let h = screen * 0.5;
    projected.z > 1.0 && h.x - h.x < projected.x && projected.x < h.x + h.x && h.y - h.y < projected.y && projected.y < h.y + h.y
}

/// Original: 0x00A84D60 (bone chain): `bone` and its parents up to the root,
/// root first. `parent` gives a bone's parent (`+0xA8`).
pub fn bone_chain(bone: Option<usize>, parent: impl Fn(usize) -> Option<usize>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut b = bone;
    while let Some(i) = b {
        out.push(i);
        b = parent(i);
    }
    out.reverse();
    out
}

/// Original: 0x00A8CF30 (lead aim): the time `t` a projectile of `speed`
/// from `from` needs to meet `target` moving with `vel` (the positive root
/// of the quadratic, the second one preferred, capped at 9000), and the
/// predicted point `target + vel × t × factor`; `target` when the quadratic
/// is degenerate (a² < 0.0001).
pub fn lead_point(target: Vec4, vel: Vec4, from: Vec4, speed: f32, factor: f32) -> Vec4 {
    let v = vel.truncate();
    let d = (target - from).truncate();
    let a = v.length_squared() - speed * speed;
    let b = d.dot(v);
    if a * a < 0.0001 {
        return target;
    }
    let s = (b * b - a * 4.0 * d.length_squared()).sqrt();
    let r1 = (s - b) / (a + a);
    let r2 = (-b - s) / (a + a);
    let mut t = 0.0;
    if r1 > 0.0 {
        t = r1;
    }
    if r2 > 0.0 {
        t = r2;
    }
    t = t.min(9000.0);
    target + vel * t * factor
}

/// Original: 0x00A8DB10 (angle step, as `0x00A828E0`): `cur` toward
/// `target`; returns (new angle, arrived).
pub fn angle_step(cur: f32, target: f32, rate: f32, step: f32, cap: f32) -> (f32, bool) {
    let d = crate::boss::lookat::wrap(target - cur);
    (crate::boss::lookat::ease(cur, target, rate, step, cap), d < step && -step < d)
}

/// Original: 0x00A980D0 (horizontal step toward `to`): arrive (x, z of `to`)
/// within `radius`; else move by `(to − from) × speed`, clamped to
/// `max_step` and at least `radius`. Only x / z are written.
pub fn horizontal_step(from: Vec3, to: Vec3, speed: f32, radius: f32, max_step: f32) -> (Vec2, bool) {
    let d = Vec2::new(to.x - from.x, to.z - from.z);
    let dist = d.length();
    if dist < radius && -radius < dist {
        return (Vec2::new(to.x, to.z), true);
    }
    let mut m = d * speed;
    // The radius test and scale below use the unclamped length, as the exe.
    let l = m.length();
    if max_step < l {
        m *= max_step / l;
    }
    let base = Vec2::new(from.x, from.z);
    if radius <= l {
        (base + m, false)
    } else {
        (base + m * (radius / l), false)
    }
}

/// A stored point with its lock (`+0x9A0`, `+0x9B0`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StoredPoint {
    pub point: Vec4,
    pub locked: bool,
}

impl StoredPoint {
    /// Original: 0x00AC7060 (store unless locked).
    pub fn store(&mut self, p: Vec4) {
        if !self.locked {
            self.point = p;
        }
    }

    /// Original: 0x00AC70A0 (the stored point).
    pub fn get(&self) -> Vec4 {
        self.point
    }

    /// Original: 0x00AC70B0 (lock it).
    pub fn lock(&mut self) {
        self.locked = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_flags() {
        let mut s = SetBinding::default();
        s.bind(false, 9, 2, Some(3));
        assert_eq!(s.flags, set_flags::BOUND | set_flags::INDEXED | set_flags::LIVE);
        assert!(s.is_kind2() && s.index == 3);
        s.set_bit28(true);
        s.set_bit28(false);
        assert_eq!(s.flags & set_flags::BIT28, 0);
    }

    #[test]
    fn lead_and_steps() {
        // Static target: meets it at distance / speed.
        let p = lead_point(Vec4::new(10.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 1.0, 0.0, 0.0), Vec4::ZERO, 2.0, 1.0);
        assert!(p.y > 0.0);
        let same = lead_point(Vec4::X, Vec4::new(2.0, 0.0, 0.0, 0.0), Vec4::ZERO, 2.0, 1.0);
        assert_eq!(same, Vec4::X);
        let (q, done) = horizontal_step(Vec3::ZERO, Vec3::new(10.0, 5.0, 0.0), 0.5, 1.0, 2.0);
        assert!(!done && (q.x - 2.0).abs() < 1e-6);
        assert!(horizontal_step(Vec3::ZERO, Vec3::new(0.5, 0.0, 0.0), 1.0, 1.0, 2.0).1);
        assert!(on_screen(Vec3::new(5.0, 5.0, 2.0), Vec2::new(10.0, 10.0)));
        assert!(!on_screen(Vec3::new(5.0, 5.0, 0.5), Vec2::new(10.0, 10.0)));
        assert_eq!(bone_chain(Some(3), |b| if b > 0 { Some(b - 1) } else { None }), vec![0, 1, 2, 3]);
        let mut sp = StoredPoint::default();
        sp.lock();
        sp.store(Vec4::ONE);
        assert_eq!(sp.get(), Vec4::ZERO);
        assert_eq!(AimTarget::new(Vec4::ZERO, 1.0, 2.0).pitch, (2.0, -2.0));
        assert_eq!(LookAtDefaults::default().max.x, FRAC_PI_2);
        assert!(angle_step(0.0, 0.01, 0.1, 0.1, 1.0).1);
    }
}
