//! The cutter's reach: which cut boxes a cut request reaches
//! (`docs/blademode.md` "The cutter's reach").
//!
//! A cut request carries the plane matrix (its translation row is the
//! cutter's **origin**, its Y row the plane normal) and a radius (3 m for
//! Blade Mode's cutter `Pl001c`, 5 m in some states). The cutter
//! (`0x00D8B880`) keeps the origin, the normal and the radius (`max(r, 0)`;
//! the request's angle is clamped and stored but never read). A model's cut
//! control tests each of its cut boxes (`0x00973B50`): the box as an
//! oriented box in the world (`0x00973570`), then
//!
//! 1. the plane must cross it (`0x00D91DC0`), else state 0;
//! 2. the sphere of radius r around the origin must touch it (`0x00D91D90`);
//! 3. one of its six faces must have a point within r of the origin in the
//!    cutter's frame (`0x00973A70` with the closest point on each face,
//!    `0x00973720`);
//!
//! all three → state 2 (cut), the plane crossing it out of reach → state 1.
//! The object is cut when one box is in state 2 (`0x00A1C430`).

use glam::{Mat4, Vec3};

/// An oriented box in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb {
    pub centre: Vec3,
    /// Unit axes.
    pub axes: [Vec3; 3],
    /// Half extents along the axes.
    pub half: Vec3,
}

impl Obb {
    /// `0x00973570`: a cut box (centre, three axis rows, half extents in
    /// its bone's space) under the bone's world matrix `m`: each axis row
    /// goes through `m`; the half extent is scaled by the axis's new length
    /// and the axis normalised ((0, 1, 0) when it has none).
    pub fn from_box(centre: Vec3, axes: [Vec3; 3], half: Vec3, m: Mat4) -> Obb {
        let mut out = Obb { centre: m.transform_point3(centre), axes: [Vec3::X, Vec3::Y, Vec3::Z], half };
        for k in 0..3 {
            let a = m.transform_vector3(axes[k]);
            let len = a.length();
            out.half[k] = len * half[k];
            out.axes[k] = if a.length_squared() > 0.0 { a / len } else { Vec3::Y };
        }
        out
    }

    /// An axis-aligned box `(min, max)` under `m` (a piece's bounds in its
    /// body space).
    pub fn from_aabb(b: (Vec3, Vec3), m: Mat4) -> Obb {
        let (lo, hi) = b;
        Obb::from_box((lo + hi) * 0.5, [Vec3::X, Vec3::Y, Vec3::Z], (hi - lo) * 0.5, m)
    }

    /// Corner `k` (bit 0 / 1 / 2 = + along axis 0 / 1 / 2).
    pub fn corner(&self, k: usize) -> Vec3 {
        let mut p = self.centre;
        for (i, (axis, h)) in self.axes.iter().zip(self.half.to_array()).enumerate() {
            p += *axis * if k & (1 << i) != 0 { h } else { -h };
        }
        p
    }

    /// Corner `k` (0..8) in the exe's order: the centre plus, for each axis,
    /// `axis * half * sign` with the signs from the 8 x 3 table `DAT_01651B88`.
    /// The corner set equals [`Obb::corner`]'s, in another order.
    ///
    /// Original: 0x00971CB0 (box corner k)
    pub fn exe_corner(&self, k: usize) -> Vec3 {
        let signs = &EXE_CORNER_SIGNS[k & 7];
        let mut p = self.centre;
        for i in 0..3 {
            p += self.axes[i] * (signs[i] * self.half[i]);
        }
        p
    }

    /// The closest point of the box (solid) to `p`.
    pub fn closest(&self, p: Vec3) -> Vec3 {
        let d = p - self.centre;
        let mut q = self.centre;
        for (axis, h) in self.axes.iter().zip(self.half.to_array()) {
            q += *axis * d.dot(*axis).clamp(-h, h);
        }
        q
    }
}

/// The cutter of one request (`0x00D8B880`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutter {
    pub origin: Vec3,
    /// Unit plane normal (the matrix's Y row).
    pub normal: Vec3,
    /// Reach, `max(r, 0)`.
    pub radius: f32,
}

/// A cut box's state (`0x00973B50`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoxState {
    /// The plane misses it.
    Missed = 0,
    /// The plane crosses it, out of the cutter's reach.
    Crossed = 1,
    /// Cut.
    Cut = 2,
}

/// The corner sign table `DAT_01651B88` (8 corners x 3 axes).
const EXE_CORNER_SIGNS: [[f32; 3]; 8] = [
    [-1.0, 1.0, -1.0],
    [-1.0, 1.0, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 1.0, -1.0],
    [-1.0, -1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [1.0, -1.0, -1.0],
];

/// The 6 faces of a box as corner indices: a corner and its two edge
/// neighbours (`0x00973A70`'s face table `DAT_01887C14` names four corners a
/// face; the closest-point test `0x00973720` uses a corner and two edges).
const FACES: [[usize; 3]; 6] = [[0, 2, 4], [1, 3, 5], [0, 1, 4], [2, 3, 6], [0, 1, 2], [4, 5, 6]];

/// `0x00973720`: the point of the parallelogram (corner `a`, edges to `b`
/// and `c`) closest to `p`, clamped to the edge lengths; `None` for a
/// degenerate face.
fn face_closest(a: Vec3, b: Vec3, c: Vec3, p: Vec3) -> Option<Vec3> {
    let (u, v) = (b - a, c - a);
    let (lu, lv) = (u.length(), v.length());
    if lu <= 0.0 || lv <= 0.0 {
        return None;
    }
    let (u, v) = (u / lu, v / lv);
    let d = p - a;
    Some(a + u * d.dot(u).clamp(0.0, lu) + v * d.dot(v).clamp(0.0, lv))
}

impl Cutter {
    /// The cutter of a request: `origin` is the plane matrix's translation,
    /// `normal` its Y row (`0x00D8B880`).
    pub fn new(origin: Vec3, normal: Vec3, radius: f32) -> Cutter {
        Cutter { origin, normal: normal.normalize_or_zero(), radius: radius.max(0.0) }
    }

    /// `0x00D91DC0`: the plane through the origin crosses the box.
    pub fn crosses(&self, b: &Obb) -> bool {
        let r: f32 = b.axes.iter().zip(b.half.to_array()).map(|(a, h)| h * a.dot(self.normal).abs()).sum();
        (b.centre - self.origin).dot(self.normal).abs() < r
    }

    /// `0x00D91D90`: the sphere of the reach touches the box.
    pub fn touches(&self, b: &Obb) -> bool {
        b.closest(self.origin).distance_squared(self.origin) <= self.radius * self.radius
    }

    /// `0x00973A70`: one face has a point within the reach. The exe takes
    /// the face point into the cutter's frame (the request matrix's inverse,
    /// a rigid transform), which keeps the distance to the origin.
    pub fn face_in_reach(&self, b: &Obb) -> bool {
        let r2 = self.radius * self.radius;
        FACES.iter().any(|f| face_closest(b.corner(f[0]), b.corner(f[1]), b.corner(f[2]), self.origin).is_some_and(|q| q.distance_squared(self.origin) <= r2))
    }

    /// `0x00973B50`: the box's state for this cutter.
    pub fn box_state(&self, b: &Obb) -> BoxState {
        if !self.crosses(b) {
            return BoxState::Missed;
        }
        if self.touches(b) && self.face_in_reach(b) {
            BoxState::Cut
        } else {
            BoxState::Crossed
        }
    }

    /// The same tests as [`Cutter::box_state`], true when the box is cut.
    ///
    /// Original: 0x00973C00
    pub fn cuts(&self, b: &Obb) -> bool {
        self.box_state(b) == BoxState::Cut
    }

    /// A cut box against its bone: bone −1 is the model's own matrix, any
    /// other index must name a bone of the model (or its parent model, record
    /// `+0x360`) with 0xB0-byte bone records; `bone_world` returns that
    /// bone's world matrix, `None` when it does not exist. With no matrix the
    /// test is skipped (the exe returns whatever `eax` held; false here).
    /// `box_local` is the box (centre, axes, half) in the bone's space.
    ///
    /// Original: 0x009748A0 (box test against the box's bone)
    pub fn cuts_on_bone(&self, bone: i16, box_local: (Vec3, [Vec3; 3], Vec3), model: Mat4, bone_world: impl Fn(usize) -> Option<Mat4>) -> bool {
        let m = if bone == -1 { Some(model) } else { usize::try_from(bone).ok().and_then(bone_world) };
        m.is_some_and(|m| self.cuts(&Obb::from_box(box_local.0, box_local.1, box_local.2, m)))
    }

    /// `0x009749C0`: [`Cutter::cuts_on_bone`] when a cutter is set, else false.
    ///
    /// Original: 0x009749C0 (caller 0x00A1A480)
    pub fn cuts_on_bone_if_set(cutter: Option<&Cutter>, bone: i16, box_local: (Vec3, [Vec3; 3], Vec3), model: Mat4, bone_world: impl Fn(usize) -> Option<Mat4>) -> bool {
        cutter.is_some_and(|c| c.cuts_on_bone(bone, box_local, model, bone_world))
    }

    // Original: 0x0096FD00, 0x00971230, 0x009712C0, 0x00972E10, 0x00973FF0,
    // 0x009745B0, 0x00974720, 0x009749E0, 0x00974A40, 0x00974AE0, 0x009793A0,
    // 0x00979550, 0x00979970, 0x0097CFE0, 0x00A19BE0, 0x00A19C00, 0x00A1AC70,
    // 0x00980110, 0x009804B0, 0x009809A0, 0x00980DA0, 0x00980EC0, 0x009817E0,
    // 0x009818F0 (mesh cut work: piece, cluster and cap work records):
    // the MeshCut work records' clear / free / reset routines (buffers on the
    // CUT WORK heap, bone 0xFFF, id -1). Rust owns those buffers (Vec, Drop)
    // and `CutMesh` pieces are rebuilt per cut, so no port is needed.

    /// `0x00A1C430`: any box cut.
    pub fn cuts_any<'a>(&self, boxes: impl IntoIterator<Item = &'a Obb>) -> bool {
        boxes.into_iter().any(|b| self.box_state(b) == BoxState::Cut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_box(centre: Vec3, half: f32) -> Obb {
        Obb::from_aabb((centre - Vec3::splat(half), centre + Vec3::splat(half)), Mat4::IDENTITY)
    }

    #[test]
    fn exe_corner_order_covers_the_same_corners() {
        let b = Obb { centre: Vec3::new(1.0, 2.0, 3.0), axes: [Vec3::X, Vec3::Y, Vec3::Z], half: Vec3::new(1.0, 2.0, 3.0) };
        for k in 0..8 {
            assert!((0..8).any(|j| b.corner(j).distance(b.exe_corner(k)) < 1e-6));
        }
    }

    #[test]
    fn reach_is_a_sphere_crossed_by_the_plane() {
        let c = Cutter::new(Vec3::ZERO, Vec3::Y, 3.0);
        // In the plane, 2 m away: cut.
        assert_eq!(c.box_state(&unit_box(Vec3::new(2.5, 0.0, 0.0), 0.5)), BoxState::Cut);
        // In the plane, 4 m away: crossed, out of reach.
        assert_eq!(c.box_state(&unit_box(Vec3::new(4.0, 0.0, 0.0), 0.5)), BoxState::Crossed);
        // Off the plane: missed.
        assert_eq!(c.box_state(&unit_box(Vec3::new(1.0, 2.0, 0.0), 0.5)), BoxState::Missed);
        // A long box crossing the plane far off but reaching into the
        // sphere is cut: the reach is not a disc in the plane.
        let tall = Obb::from_aabb((Vec3::new(3.5, -0.5, -0.5), Vec3::new(4.5, 6.0, 0.5)), Mat4::IDENTITY);
        assert_eq!(c.box_state(&tall), BoxState::Crossed);
        let near = Obb::from_aabb((Vec3::new(2.0, -0.5, -0.5), Vec3::new(3.0, 6.0, 0.5)), Mat4::IDENTITY);
        assert_eq!(c.box_state(&near), BoxState::Cut);
    }

    #[test]
    fn origin_inside_a_big_box_needs_a_face_in_reach() {
        let c = Cutter::new(Vec3::ZERO, Vec3::Y, 3.0);
        // The origin inside a 20 m box: the sphere touches (distance 0) but
        // no face is within 3 m.
        assert_eq!(c.box_state(&unit_box(Vec3::ZERO, 10.0)), BoxState::Crossed);
        assert_eq!(c.box_state(&unit_box(Vec3::ZERO, 2.0)), BoxState::Cut);
    }

    #[test]
    fn box_through_a_scaled_bone() {
        // A 1 m box under a ×2 scale and a 90° turn about Z.
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(2.0), glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), Vec3::new(1.0, 0.0, 0.0));
        let b = Obb::from_box(Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z], Vec3::new(1.0, 0.5, 0.5), m);
        assert!((b.half - Vec3::new(2.0, 1.0, 1.0)).length() < 1e-5);
        assert!((b.axes[0] - Vec3::Y).length() < 1e-5);
        assert!((b.centre - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5);
    }
}
