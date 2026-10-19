//! Cloth / soft-body work block (`Engine: Object base`). The exe keeps it as
//! a 0x2F7-word struct; the members ported here only reset words and push
//! points out of the block's collision spheres (count at word 9, list at
//! word 10, 0x40-byte records with the radius at +0xC and the centre at
//! +0x30, scaled by the float at word 0x2C5 = byte +0xB14).

use crate::engine_math::normalize_or_copy;
use bevy::prelude::Vec3;

pub const WORDS: usize = 0x2F7;

#[derive(Clone, Debug, PartialEq)]
pub struct ClothWork {
    pub w: [u32; WORDS],
}

impl Default for ClothWork {
    fn default() -> Self {
        Self { w: [0; WORDS] }
    }
}

impl ClothWork {
    fn setf(&mut self, i: usize, v: f32) {
        self.w[i] = v.to_bits();
    }

    /// Original: 0x009F79C0 (reset). `keep` preserves words 0x2E5 and 0x2E8.
    pub fn reset(&mut self, keep: bool) {
        self.setf(0x2E2, 1.0);
        self.setf(0x2E3, 1.047_197_6);
        self.setf(0x2F0, 0.1);
        self.w[0x2E9] = 1;
        if !keep {
            self.w[0x2E5] = 0;
            self.setf(0x2E8, 1.5);
        }
        for i in [
            0, 3, 5, 6, 8, 9, 0xB, 0x24C, 0x24D, 0x2BC, 0x2BD, 0x2BE, 0x2BF, 0x2C0, 0x2E4, 0x2E6,
            0x2E7, 0x2EA, 0x2EB, 0x2EC, 0x2F1, 0x2F3, 0x2F4, 0x2F5, 0x2F6,
        ] {
            self.w[i] = 0;
        }
    }

    /// Original: 0x009FAD80 (clear): word 0x2F2 = 2, the sphere list and the
    /// words 6, 7, 0xB cleared, then `reset(false)`.
    pub fn clear(&mut self) {
        self.w[0x2F2] = 2;
        for i in [6, 9, 0xB, 7, 0xA] {
            self.w[i] = 0;
        }
        self.reset(false);
    }
}

/// Settings block initialised by 0x009FAC50 (28 words; half-words 1 at +0x10
/// and +0x12).
pub fn settings_init() -> [u32; 28] {
    let mut w = [0u32; 28];
    w[1] = 0.7f32.to_bits();
    w[2] = 0.9f32.to_bits();
    w[3] = 0.1f32.to_bits();
    w[4] = 0x0001_0001;
    w[7] = (-0.01f32).to_bits();
    w[9] = 0xFFFF_FFFE;
    w[0xE] = 0xFFFF_FFFF;
    w[0x13] = 1.0f32.to_bits();
    w[0x1B] = 1.5f32.to_bits();
    w
}

/// A collision sphere record (centre with its w, and radius).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sphere {
    pub centre: [f32; 4],
    pub radius: f32,
}

fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

/// One push step shared by 0x009FADB0 / 0x009FAFB0: `fallback` is the
/// direction used when the point sits exactly on the centre, `up` the
/// replacement when that direction is zero as well.
fn push_one(p: [f32; 4], s: &Sphere, r: f32, k: f32, fallback: [f32; 4]) -> Option<[f32; 4]> {
    let mut d = sub4(p, s.centre);
    let dist2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let reach = s.radius + r;
    if dist2 > reach * reach {
        return None;
    }
    if dist2 == 0.0 {
        d = fallback;
    }
    let dist = dist2.sqrt();
    let len = (reach - dist) * k + dist;
    let v = Vec3::new(d[0], d[1], d[2]);
    let n = if v.length_squared() <= 0.0 { Vec3::Y } else { normalize_or_copy(v) };
    let c = s.centre;
    Some([c[0] + n.x * len, c[1] + n.y * len, c[2] + n.z * len, c[3] + d[3] * len])
}

/// Original: 0x009FADB0 (push a particle out of every sphere in place). `p`
/// is the particle position (+0x50), `prev` its +0x30 vector used as the
/// direction when it sits on a centre; `r` is scaled by `scale` (+0xB14) and
/// `k` blends from the current distance (0) to fully outside (1).
pub fn push_out(p: &mut [f32; 4], prev: [f32; 4], spheres: &[Sphere], scale: f32, r: f32, k: f32) {
    let r = scale * r;
    for s in spheres {
        if let Some(np) = push_one(*p, s, r, k, prev) {
            *p = np;
        }
    }
}

/// Original: 0x009FAFB0 (offset that pushes `pt` out of every sphere,
/// chained; a point on a centre is pushed along +z).
pub fn push_out_offset(pt: [f32; 4], spheres: &[Sphere], scale: f32, r: f32, k: f32) -> [f32; 4] {
    let r = scale * r;
    let mut q = pt;
    for s in spheres {
        if let Some(nq) = push_one(q, s, r, k, [0.0, 0.0, 1.0, q[3]]) {
            q = nq;
        }
    }
    sub4(q, pt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_and_clear() {
        let mut c = ClothWork::default();
        c.w[0x2E5] = 7;
        c.w[0] = 9;
        c.reset(true);
        assert_eq!((c.w[0x2E5], c.w[0]), (7, 0));
        assert_eq!(f32::from_bits(c.w[0x2E3]), 1.047_197_6);
        c.w[9] = 3;
        c.clear();
        assert_eq!((c.w[0x2E5], c.w[9], c.w[0x2F2]), (0, 0, 2));
        assert_eq!(f32::from_bits(c.w[0x2E8]), 1.5);
        let s = settings_init();
        assert_eq!(f32::from_bits(s[7]), -0.01);
    }

    #[test]
    fn pushes() {
        let s = [Sphere { centre: [0.0, 0.0, 0.0, 1.0], radius: 1.0 }];
        let mut p = [0.5, 0.0, 0.0, 1.0];
        push_out(&mut p, [0.0; 4], &s, 1.0, 0.0, 1.0);
        assert_eq!(p, [1.0, 0.0, 0.0, 1.0]);
        // Outside: untouched.
        let mut q = [2.0, 0.0, 0.0, 1.0];
        push_out(&mut q, [0.0; 4], &s, 1.0, 0.0, 1.0);
        assert_eq!(q, [2.0, 0.0, 0.0, 1.0]);
        // On the centre: +z for the offset form.
        let o = push_out_offset([0.0, 0.0, 0.0, 1.0], &s, 2.0, 0.5, 1.0);
        assert_eq!(&o[..3], &[0.0, 0.0, 2.0]);
    }
}
