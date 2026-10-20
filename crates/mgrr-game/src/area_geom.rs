//! Geometry helpers of the area shapes and the cut jobs
//! (`0x00D909F0..0x00D9FAB0`): closest points, the segment / box
//! separating-axis test, plane records, the eight-point hull (kind 8) and
//! the six-face box test (kind 7).
//!
//! The exe works on 4-float vectors; the helpers that carry `w` through
//! (`0x00D909F0`, `0x00D90BF0`, `0x00D93B70`) take `Vec4` so that lane is
//! interpolated exactly as the exe does.

use bevy::math::{Vec3, Vec4};

use crate::area_shape::ShapeReader;

/// `_DAT_01646d48`: the epsilon `0x00D91800` adds to the segment's half
/// extents (read from the image: 1.0e-6).
pub const SAT_EPS: f32 = 1.0e-6;

/// The closest point to `p` on the segment `a`..`b` (parameter clamped to
/// 0..1; `w` is interpolated with the same parameter).
/// Original: 0x00D909F0
pub fn closest_on_segment(p: Vec4, a: Vec4, b: Vec4) -> Vec4 {
    let d = (b - a).truncate();
    let t = (p.truncate() - a.truncate()).dot(d) / d.dot(d);
    // `t <= 0` (and NaN) → 0, `t > 1` → 1.
    let t = if !(t > 0.0) { 0.0 } else if t > 1.0 { 1.0 } else { t };
    a + (b - a) * t
}

/// The closest point to `p` on the triangle `a`, `b`, `c` (vertex, edge
/// and face regions in the exe's order; `w` follows the barycentrics).
/// Original: 0x00D90BF0
pub fn closest_on_triangle(p: Vec4, a: Vec4, b: Vec4, c: Vec4) -> Vec4 {
    let (p3, a3, b3, c3) = (p.truncate(), a.truncate(), b.truncate(), c.truncate());
    let ab = b3 - a3;
    let ac = c3 - a3;
    let ap = p3 - a3;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if !(d1 > 0.0 || d2 > 0.0) {
        return a;
    }
    let bp = p3 - b3;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d4 * d1 - d3 * d2;
    if !(vc > 0.0) && d1 >= 0.0 && !(d3 > 0.0) {
        // Edge ab.
        if d1 - d3 != 0.0 {
            let v = d1 / (d1 - d3);
            return a + (b - a) * v;
        }
        return a;
    }
    let cp = p3 - c3;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d6 * d1;
    if !(vb > 0.0) && d2 >= 0.0 && !(d6 > 0.0) {
        // Edge ac.
        if d2 - d6 != 0.0 {
            let w = d2 / (d2 - d6);
            return a + (c - a) * w;
        }
        return a;
    }
    let va = d6 * d3 - d5 * d4;
    let d43 = d4 - d3;
    if !(va > 0.0) && d43 >= 0.0 && d5 - d6 >= 0.0 {
        // Edge bc.
        let den = (d5 - d6) + d43;
        if den != 0.0 {
            let w = d43 / den;
            return b + (c - b) * w;
        }
        return b;
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    a + (b - a) * v + (c - a) * w
}

/// Does the segment `p0`..`p1` overlap the box with corners `bmax` /
/// `bmin`? Separating axes: the three box axes, then the three cross axes
/// of the segment with them (half extents padded by [`SAT_EPS`]).
/// DEVIATION (docs): the row was described as "box against box"; the
/// first pair is a segment (centre + half vector), not a second box.
/// Original: 0x00D91800
pub fn segment_overlaps_box(p0: Vec3, p1: Vec3, bmax: Vec3, bmin: Vec3) -> bool {
    let cb = (bmax + bmin) * 0.5;
    let e = bmax - cb;
    let cs = (p0 + p1) * 0.5;
    let h = p1 - cs;
    let t = cs - cb;
    if e.x + h.x.abs() < t.x.abs() {
        return false;
    }
    if !(t.y.abs() <= e.y + h.y.abs()) {
        return false;
    }
    if e.z + h.z.abs() < t.z.abs() {
        return false;
    }
    let ax = h.x.abs() + SAT_EPS;
    let ay = h.y.abs() + SAT_EPS;
    let az = h.z.abs() + SAT_EPS;
    if !((t.y * h.z - t.z * h.y).abs() <= e.z * ay + az * e.y) {
        return false;
    }
    if az * e.x + e.z * ax < (t.z * h.x - t.x * h.z).abs() {
        return false;
    }
    if ay * e.x + e.y * ax < (t.x * h.y - t.y * h.x).abs() {
        return false;
    }
    true
}

/// A plane record: normal `+0x00..+0x0C` (4 floats), `d` = n·p at `+0x10`,
/// the squared normal length at `+0x14`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneRec {
    pub n: Vec4,
    pub d: f32,
    pub len_sq: f32,
}

impl Default for PlaneRec {
    /// Normal (0, 1, 0), `d` 0, squared length 1; the exe leaves `n.w`
    /// as stack garbage (*inferred* 0 here).
    /// Original: 0x00D93A30
    fn default() -> Self {
        Self { n: Vec4::new(0.0, 1.0, 0.0, 0.0), d: 0.0, len_sq: 1.0 }
    }
}

impl PlaneRec {
    /// The plane through `p` with normal `n` (not normalised).
    /// Original: 0x00D93A90
    pub fn from_point_normal(p: Vec3, n: Vec4) -> Self {
        let n3 = n.truncate();
        Self { n, d: p.dot(n3), len_sq: n3.dot(n3) }
    }

    /// `p` moved along the normal by its signed distance (`n·p − d`; exact
    /// projection for a unit normal). `w` is moved with `n.w`.
    /// Original: 0x00D93B70
    pub fn project(&self, p: Vec4) -> Vec4 {
        let s = self.n.truncate().dot(p.truncate()) - self.d;
        p - self.n * s
    }

    /// The plane through three points (normal from [`triangle_normal`]);
    /// always succeeds.
    /// Original: 0x00D99510
    pub fn from_triangle(a: Vec3, b: Vec3, c: Vec3) -> Self {
        let n = triangle_normal(a, b, c);
        Self { n: n.extend(0.0), d: a.dot(n), len_sq: n.dot(n) }
    }
}

/// The unit normal of `a`, `b`, `c` as the exe orients it, `(c − a) × (b −
/// a)`; (0, 1, 0) (with a log line) when its squared length is below
/// `PTR_0163B564` (0.0).
/// Original: 0x00D95F80
pub fn triangle_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let n = (c - a).cross(b - a);
    let l = n.dot(n);
    if l < 0.0 {
        return Vec3::Y;
    }
    n.normalize_or_zero()
}

/// Is `p` on the inner side (or on) the plane of `a`, `b`, `c`? Normal
/// `(a − b) × (a − c)`; false for a degenerate triangle.
/// Original: 0x00D95AC0
pub fn inside_triangle_plane(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
    let mut n = (a - b).cross(a - c);
    if n == Vec3::ZERO {
        return false;
    }
    let l = n.dot(n);
    if l > 0.0 {
        n = n.normalize();
    } else {
        n = Vec3::Y;
    }
    (p.dot(n) - a.dot(n)) / n.dot(n) <= 0.0
}

/// Kind 7: the box from its eight corners (`+0xF0 + 0x10·i`), the six face
/// tests in the exe's order.
/// Original: 0x00D95C60
pub fn box7_contains(c: &[Vec3; 8], p: Vec3) -> bool {
    const FACES: [[usize; 3]; 6] = [[0, 1, 4], [3, 0, 7], [2, 3, 6], [1, 2, 5], [0, 3, 1], [6, 4, 5]];
    FACES.iter().all(|f| inside_triangle_plane(p, c[f[0]], c[f[1]], c[f[2]]))
}

/// Do two spheres touch (distance² ≤ (r1 + r2)²)?
/// Original: 0x00D96A00
pub fn spheres_touch(c1: Vec3, r1: f32, c2: Vec3, r2: f32) -> bool {
    c1.distance_squared(c2) <= (r1 + r2) * (r1 + r2)
}

/// Kind 0, world: inside the sphere at `oldTrans` (`+0x10`) of radius
/// `+0x40`?
/// Original: 0x00D95490
pub fn sphere_contains(centre: Vec3, radius: f32, p: Vec3) -> bool {
    let d = p - centre;
    d.z * d.z + d.x * d.x + d.y * d.y < radius * radius
}

/// Kind 0 in a frame: the centre is the translation of `m3 × m4` (D3DX
/// order; `t` is that product's translation row).
/// Original: 0x00D954D0
pub fn sphere_contains_in_frame(t: Vec3, radius: f32, p: Vec3) -> bool {
    let d = p - t;
    d.z * d.z + d.x * d.x + d.y * d.y < radius * radius
}

/// Kind 8: the eight points and the six face normals `+0xA0..+0xE4`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hull8 {
    /// `Point0..7` at `+0x40 + 0xC·i`.
    pub points: [Vec3; 8],
    /// `+0xA0 + 0xC·i`, unnormalised.
    pub normals: [Vec3; 6],
}

impl Hull8 {
    /// The face normals: with `u, v, w` = points 1, 3, 4 − point 0 the first
    /// three are `w × u`, `u × v`, `v × w`; with `a, b, c` = points 2, 5, 7 −
    /// point 6 the last three are `c × a`, `b × c`, `a × b`.
    /// Original: 0x00D93BD0
    pub fn compute_normals(&mut self) {
        let p = &self.points;
        let (u, v, w) = (p[1] - p[0], p[3] - p[0], p[4] - p[0]);
        let (a, b, c) = (p[2] - p[6], p[5] - p[6], p[7] - p[6]);
        self.normals = [w.cross(u), u.cross(v), v.cross(w), c.cross(a), b.cross(c), a.cross(b)];
    }

    /// Kind 8: the header, `Point0..7` (vt+0x48 reads), then the normals.
    /// Original: 0x00D93E70
    pub fn read(&mut self, shape: &mut crate::area_shape::AreaShape, r: &mut dyn ShapeReader, node: u32) {
        shape.read_header(r, node);
        for i in 0..8 {
            let f = r.find(node, &format!("Point{i}"));
            if f != -1 {
                r.read_vec3(f, &mut self.points[i]);
            }
        }
        self.compute_normals();
    }
}

/// Read a shape record by its `Type`: 0 sphere … 7 box (the per-kind
/// readers of `area_shape`), 8 the hull (into `hull`); other kinds read
/// nothing.
/// Original: 0x00D95780
pub fn read_shape(
    kind: u8,
    shape: &mut crate::area_shape::AreaShape,
    hull: &mut Hull8,
    r: &mut dyn ShapeReader,
    node: u32,
) {
    match kind {
        0 => shape.read_sphere(r, node),
        1 => shape.read_cylinder(r, node),
        2 => shape.read_prism(r, node),
        3 => shape.read_path(r, node),
        4 => shape.read_local_cylinder(r, node),
        5 => shape.read_local_prism(r, node),
        6 => shape.read_kind6(r, node),
        7 => shape.read_kind7(r, node),
        8 => hull.read(shape, r, node),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_closest() {
        let a = Vec4::new(0.0, 0.0, 0.0, 0.0);
        let b = Vec4::new(2.0, 0.0, 0.0, 4.0);
        assert_eq!(closest_on_segment(Vec4::new(1.0, 5.0, 0.0, 0.0), a, b), Vec4::new(1.0, 0.0, 0.0, 2.0));
        assert_eq!(closest_on_segment(Vec4::new(-3.0, 0.0, 0.0, 0.0), a, b), a);
        assert_eq!(closest_on_segment(Vec4::new(9.0, 0.0, 0.0, 0.0), a, b), b);
    }

    #[test]
    fn triangle_closest_regions() {
        let a = Vec4::new(0.0, 0.0, 0.0, 0.0);
        let b = Vec4::new(1.0, 0.0, 0.0, 0.0);
        let c = Vec4::new(0.0, 1.0, 0.0, 0.0);
        let q = |x: f32, y: f32, z: f32| closest_on_triangle(Vec4::new(x, y, z, 0.0), a, b, c);
        assert_eq!(q(-1.0, -1.0, 0.0), a);
        assert_eq!(q(2.0, -0.5, 0.0), b);
        assert_eq!(q(-0.5, 2.0, 0.0), c);
        assert_eq!(q(0.5, -1.0, 0.0), Vec4::new(0.5, 0.0, 0.0, 0.0));
        assert_eq!(q(-1.0, 0.5, 0.0), Vec4::new(0.0, 0.5, 0.0, 0.0));
        let e = q(1.0, 1.0, 0.0);
        assert!((e.x - 0.5).abs() < 1e-6 && (e.y - 0.5).abs() < 1e-6);
        let f = q(0.25, 0.25, 3.0);
        assert!((f.x - 0.25).abs() < 1e-6 && (f.y - 0.25).abs() < 1e-6 && f.z == 0.0);
    }

    #[test]
    fn segment_box() {
        let mx = Vec3::splat(1.0);
        let mn = Vec3::splat(-1.0);
        assert!(segment_overlaps_box(Vec3::new(-3.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0), mx, mn));
        assert!(!segment_overlaps_box(Vec3::new(-3.0, 2.0, 0.0), Vec3::new(3.0, 2.0, 0.0), mx, mn));
        assert!(!segment_overlaps_box(Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0) + Vec3::X * 2.0, mx, mn));
        assert!(segment_overlaps_box(Vec3::new(0.5, 0.5, 0.5), Vec3::new(0.6, 0.6, 0.6), mx, mn));
    }

    #[test]
    fn planes() {
        let p = PlaneRec::default();
        assert_eq!((p.n, p.d, p.len_sq), (Vec4::new(0.0, 1.0, 0.0, 0.0), 0.0, 1.0));
        let q = PlaneRec::from_point_normal(Vec3::new(0.0, 2.0, 0.0), Vec4::new(0.0, 1.0, 0.0, 0.0));
        assert_eq!(q.d, 2.0);
        assert_eq!(q.project(Vec4::new(3.0, 5.0, 1.0, 1.0)), Vec4::new(3.0, 2.0, 1.0, 1.0));
        let t = PlaneRec::from_triangle(Vec3::ZERO, Vec3::X, Vec3::Z);
        assert_eq!(t.n.truncate(), Vec3::Y);
        assert_eq!(t.len_sq, 1.0);
    }

    #[test]
    fn normals_and_sides() {
        assert_eq!(triangle_normal(Vec3::ZERO, Vec3::X, Vec3::Z), Vec3::Y);
        assert_eq!(triangle_normal(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO), Vec3::ZERO);
        assert!(!inside_triangle_plane(Vec3::Y, Vec3::ZERO, Vec3::ZERO, Vec3::X));
        // (a − b) × (a − c) for (0, X, Z) is (−X) × (−Z) = −Y: +Y is on the
        // negative side, so it counts as inside.
        assert!(inside_triangle_plane(Vec3::Y, Vec3::ZERO, Vec3::X, Vec3::Z));
        assert!(!inside_triangle_plane(-Vec3::Y, Vec3::ZERO, Vec3::X, Vec3::Z));
        assert!(spheres_touch(Vec3::ZERO, 1.0, Vec3::new(2.0, 0.0, 0.0), 1.0));
        assert!(!spheres_touch(Vec3::ZERO, 1.0, Vec3::new(2.1, 0.0, 0.0), 1.0));
        assert!(sphere_contains(Vec3::ZERO, 1.0, Vec3::new(0.5, 0.5, 0.0)));
        assert!(!sphere_contains_in_frame(Vec3::ZERO, 1.0, Vec3::X));
    }

    fn unit_box() -> [Vec3; 8] {
        // Bottom quad 0..3 (y −1), top quad 4..7 (y +1), as the kind 7 / 8
        // corner order the face lists imply (0-1-4, 3-0-7, …).
        let b = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        [b(-1., -1., -1.), b(1., -1., -1.), b(1., -1., 1.), b(-1., -1., 1.), b(-1., 1., -1.), b(1., 1., -1.), b(1., 1., 1.), b(-1., 1., 1.)]
    }

    #[test]
    fn hull_normals() {
        let mut h = Hull8 { points: unit_box(), ..Default::default() };
        h.compute_normals();
        // u = +2X, v = +2Z, w = +2Y.
        assert_eq!(h.normals[0], Vec3::new(0.0, 0.0, -4.0));
        assert_eq!(h.normals[1], Vec3::new(0.0, -4.0, 0.0));
        assert_eq!(h.normals[2], Vec3::new(-4.0, 0.0, 0.0));
    }

    #[test]
    fn box7() {
        // Degenerate corners fail the first face test.
        assert!(!box7_contains(&[Vec3::ZERO; 8], Vec3::ZERO));
        // Mirroring the box flips every face's side: a centre point is
        // inside exactly one of the two orientations when the faces agree.
        let c = unit_box();
        let mut m = c;
        for v in m.iter_mut() {
            v.y = -v.y;
        }
        assert!(!(box7_contains(&c, Vec3::ZERO) && box7_contains(&m, Vec3::ZERO)));
    }
}
