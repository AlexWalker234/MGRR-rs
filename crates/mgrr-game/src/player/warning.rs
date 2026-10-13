//! The "attack coming" areas (`AttackTrack` entries with `No` 0) and the
//! shape Raiden receives them with.
//!
//! * `0x00A9F960` hands a `No` 0 entry to `0x00C63390` (manager
//!   `DAT_01D61B88`): the entry is turned into an area record
//!   (`0x00C1DD20`: parts `+6`, shape `+2`, offset, rotation, `Size`) and
//!   queued (list `+0x18`).
//! * Raiden registers a receiver every frame from his update `0x00C064C0`
//!   (`0x00C60300(.., +0x648, 1)`, list `+0x34`) with his shape `+0x644`,
//!   made in his init `0x00C02660` (`0x00ABAD90` defaults): shape 1 (a
//!   capsule) on bone 0 (`+4` = 0), no offset or rotation, radius `+0x30`
//!   = 0.3, `+0x2C` = 0.65, mask `+0x34` = −1.
//! * After the collision manager, `0x00C64890` tests every receiver
//!   against every queued area (`0x00C63470`): both shapes go to world
//!   space by `0x00C46FF0` (the bone, `+4`, its mirror partner in a
//!   mirrored motion with `Offset.x` / `Rot.y` negated; `T(Offset)` and
//!   Rz · Ry · Rx), areas of the same owner are skipped, the masks must
//!   share a bit, and the test is by the area's shape (`0x00C30FD0` for a
//!   capsule receiver): 0 a sphere of radius `Size.x` (point to segment <
//!   r1 + r2, `0x00D96AC0`); 1 a capsule of radius `Size.x` with ends ±
//!   (`Size.x` + `Size.y`) along the local Y; 4 the same with ends ±
//!   `Size.y` (both segment to segment ≤ r1 + r2, `0x00D917A0`); 2 a box
//!   (`Size` into `+0xA0`): either end of the receiver within its radius
//!   of the box (`0x00D91D90`) or its segment through the box
//!   (`0x00D91BA0`); others nothing. Hits go to the receiver's list.
//!
//! So Raiden's receiver is a capsule of radius 0.3 with ends ± 0.95 m
//! along bone 0's Y (not his character capsule nor the body `DefenseCol`).
//! *Inferred*: the box's `Size` taken as half extents (as the attack box's,
//! `0x00D787D0`); `0x00D91D90` / `0x00D91BA0` were not read.

use crate::player::motion::AttackSeq;
use bevy::prelude::*;

/// Raiden's receiver (`0x00C02660` → `+0x644`): radius and `+0x2C`.
pub const RECEIVER_RADIUS: f32 = 0.3;
pub const RECEIVER_LENGTH: f32 = 0.65;

/// An area in world space (`0x00C46FF0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area {
    Sphere { c: Vec3, r: f32 },
    Capsule { a: Vec3, b: Vec3, r: f32 },
    Box { m: Mat4, half: Vec3 },
}

/// The area of a `No` 0 entry under `frame` (the bone or the owner's
/// matrix); `None` for shapes the test skips.
/// Original: 0x00C1DD20, 0x00C46FF0
pub fn area(a: &AttackSeq, frame: Mat4) -> Option<Area> {
    let m = frame * crate::player::attack_collision::entry_local(a, false);
    let ends = |h: f32| (m.transform_point3(Vec3::new(0.0, h, 0.0)), m.transform_point3(Vec3::new(0.0, -h, 0.0)));
    match a.shape {
        0 => Some(Area::Sphere { c: m.w_axis.truncate(), r: a.size.x }),
        1 => {
            let (p, q) = ends(a.size.x + a.size.y);
            Some(Area::Capsule { a: p, b: q, r: a.size.x })
        }
        4 => {
            let (p, q) = ends(a.size.y);
            Some(Area::Capsule { a: p, b: q, r: a.size.x })
        }
        2 => Some(Area::Box { m, half: a.size.abs() }),
        _ => None,
    }
}

/// Raiden's receiver on bone 0's world matrix: ends ± (0.3 + 0.65) along
/// its Y, radius 0.3.
/// Original: 0x00C02660 (`+0x644`), 0x00C46FF0 (shape 1)
pub fn receiver(bone0: Mat4) -> (Vec3, Vec3, f32) {
    let h = RECEIVER_RADIUS + RECEIVER_LENGTH;
    (bone0.transform_point3(Vec3::new(0.0, h, 0.0)), bone0.transform_point3(Vec3::new(0.0, -h, 0.0)), RECEIVER_RADIUS)
}

/// Does the area reach the receiver capsule `p`-`q` of radius `r`?
/// Original: 0x00C30FD0 (from 0x00C63470 / 0x00C64890; areas queued by 0x00C63390, the receiver by 0x00C60300)
pub fn touches(area: &Area, p: Vec3, q: Vec3, r: f32) -> bool {
    match *area {
        Area::Sphere { c, r: ar } => crate::combat::segment_distance2(c, c, p, q) < (ar + r) * (ar + r),
        Area::Capsule { a, b, r: ar } => crate::combat::segment_distance2(a, b, p, q) <= (ar + r) * (ar + r),
        Area::Box { m, half } => {
            let inv = m.inverse();
            let (lp, lq) = (inv.transform_point3(p), inv.transform_point3(q));
            let near = |x: Vec3| x.distance_squared(x.clamp(-half, half)) <= r * r;
            near(lp) || near(lq) || segment_through_box(lp, lq, half)
        }
    }
}

/// Slab test: does the segment cross the box `-half..half`?
fn segment_through_box(a: Vec3, b: Vec3, half: Vec3) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if a[i] < -half[i] || a[i] > half[i] {
                return false;
            }
        } else {
            let (mut u, mut v) = ((-half[i] - a[i]) / d[i], (half[i] - a[i]) / d[i]);
            if u > v {
                std::mem::swap(&mut u, &mut v);
            }
            t0 = t0.max(u);
            t1 = t1.min(v);
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(shape: u8, size: Vec3) -> AttackSeq {
        AttackSeq { start: 0.0, end: 1.0, no: 0, shape, dir: 0, power: 0, parts: -1, offset: Vec3::ZERO, rot: Vec3::ZERO, size }
    }

    #[test]
    fn receiver_and_areas() {
        let (p, q, r) = receiver(Mat4::from_translation(Vec3::Y));
        assert!((p.y - 1.95).abs() < 1e-5 && (q.y + 0.0 - 0.05).abs() < 1e-5 && r == 0.3);
        // A capsule area reaches Size.x + Size.y along its axis.
        let Some(Area::Capsule { a, .. }) = area(&seq(1, Vec3::new(0.5, 1.0, 0.0)), Mat4::IDENTITY) else { panic!() };
        assert!((a.y - 1.5).abs() < 1e-5);
        let far = area(&seq(0, Vec3::new(1.0, 0.0, 0.0)), Mat4::from_translation(Vec3::new(1.4, 1.0, 0.0))).unwrap();
        assert!(!touches(&far, p, q, r));
        let near = area(&seq(0, Vec3::new(1.0, 0.0, 0.0)), Mat4::from_translation(Vec3::new(1.2, 1.0, 0.0))).unwrap();
        assert!(touches(&near, p, q, r));
        let bx = area(&seq(2, Vec3::new(1.0, 0.1, 1.0)), Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0))).unwrap();
        assert!(touches(&bx, p, q, r));
        assert!(area(&seq(3, Vec3::ONE), Mat4::IDENTITY).is_none());
    }
}
