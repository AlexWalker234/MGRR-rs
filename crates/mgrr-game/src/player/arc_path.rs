//! Raiden's arc path between two points (`0x00BC6E00`: the RAY missile run's
//! hops `0x00BEC070` / `0x00BEBA20` / `0x00BEBD30`, `0x00BF6FB0`, ...).
//!
//! Seven control points go into the curve object (`0x00A5E090`, which keeps
//! `(n − 1) / 3` cubic Bézier segments): the start, a point a sixth of the
//! distance along the direction to the first inner point, the apex's two
//! neighbours (a sixth of the start → end vector before and after it), the
//! apex, and the mirror of the first pair at the end. The apex is the
//! horizontal middle lifted by `min(distance / 3, 2)` m above the start when
//! the end is not higher, else above the end. (`0x00BC6E00` also halves the
//! lift when the end is more than 5 m below the start, but only inside the
//! "end higher" branch, so it never applies.)
//!
//! *inferred*: sampling with one uniform parameter over both segments (the
//! curve object's evaluation was not traced).

use bevy::math::Vec3;

/// The seven control points.
/// Original: 0x00BC6E00 (Pl0000_arcPath)
pub fn arc_points(from: Vec3, to: Vec3) -> [Vec3; 7] {
    let d = to - from;
    let len = d.length();
    let lift = (len / 3.0).min(2.0);
    let sixth = len / 6.0;
    let mid = (from + to) * 0.5;
    let apex = Vec3::new(mid.x, if to.y <= from.y { from.y + lift } else { to.y + lift }, mid.z);
    let step = d / 6.0;
    let before = apex - step;
    let after = apex + step;
    // `D3DXVec3Normalize` with the (0, 1, 0) fallback of a zero vector.
    let dir = |v: Vec3| if v.length_squared() > 0.0 { v.normalize() } else { Vec3::Y };
    let p1 = from + dir(before - from) * sixth;
    let p5 = to - dir(to - after) * sixth;
    [from, p1, before, apex, after, p5, to]
}

/// A point at `p` (0..1) along the two Bézier segments.
pub fn arc_point(points: &[Vec3; 7], p: f32) -> Vec3 {
    let p = p.clamp(0.0, 1.0);
    let (seg, t) = if p < 0.5 { (0, p * 2.0) } else { (3, (p - 0.5) * 2.0) };
    let [a, b, c, d] = [points[seg], points[seg + 1], points[seg + 2], points[seg + 3]];
    let u = 1.0 - t;
    a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apex_and_ends() {
        let a = Vec3::ZERO;
        let b = Vec3::new(9.0, 0.0, 0.0);
        let pts = arc_points(a, b);
        assert_eq!(pts[3], Vec3::new(4.5, 2.0, 0.0));
        assert_eq!(arc_point(&pts, 0.0), a);
        assert!(arc_point(&pts, 1.0).distance(b) < 1e-5);
        assert!(arc_point(&pts, 0.5).distance(pts[3]) < 1e-5);
        // The end higher: the lift is over the end.
        let pts = arc_points(a, Vec3::new(3.0, 4.0, 0.0));
        assert!((pts[3].y - (4.0 + 5.0 / 3.0)).abs() < 1e-5);
    }
}
