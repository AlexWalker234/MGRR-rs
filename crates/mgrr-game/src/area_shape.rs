//! Area shapes: the volumes the stage's area tables (`Type` / `Trans` /
//! `Radius` / `Point0..3` / `WorldMatrixIm0..3` …) place in the world, their
//! readers, the box / OBB distance helpers, and the point-inside test.
//!
//! From the exe (`0x00D8D620..0x00D908F0`):
//! * `0x00D8D9F0` reads the common header (`Type`, `Flag`,
//!   `PreCheckRadiusSqr`, `oldTrans`, `Trans`, `RoomOffset`), the per-kind
//!   readers (`0x00D8DAE0` … `0x00D90660`) add their own fields.
//! * `0x00D90360` is each kind's record size, `0x00D903D0` the fix-up after
//!   reading, `0x00D90100` the point-inside test.
//!
//! The record layout is kept as named fields (the exe's offsets are noted on
//! each field). Matrices are D3DX row-major in the exe; here they are glam
//! column-major (`Mat4::from_cols(row0, row1, row2, row3)` of the D3DX rows),
//! so a D3DX `A × B` is glam `B * A`.

use bevy::math::{Mat4, Vec2, Vec3, Vec4};

/// `Type` byte values (`0x00D90360`'s switch).
pub mod kind {
    pub const SPHERE: u8 = 0;
    pub const CYLINDER: u8 = 1;
    pub const PRISM: u8 = 2;
    pub const PATH: u8 = 3;
    pub const LOCAL_CYLINDER: u8 = 4;
    pub const LOCAL_PRISM: u8 = 5;
    pub const ROT_6: u8 = 6;
    pub const ROT_7: u8 = 7;
    pub const NONE_8: u8 = 8;
}

/// Squared distance from `p` to the box `[min, max]` (0 inside). The terms
/// are summed in the exe's order: x below, x above, y below, y above, z
/// below, z above.
/// Original: 0x00D8D620
pub fn box_distance_sq(p: Vec3, max: Vec3, min: Vec3) -> f32 {
    let mut d = 0.0f32;
    if p.x < min.x {
        d = (min.x - p.x) * (min.x - p.x);
    }
    if max.x < p.x {
        d = (p.x - max.x) * (p.x - max.x) + d;
    }
    if p.y < min.y {
        d = (min.y - p.y) * (min.y - p.y) + d;
    }
    if max.y < p.y {
        d = (p.y - max.y) * (p.y - max.y) + d;
    }
    if p.z < min.z {
        d = (min.z - p.z) * (min.z - p.z) + d;
    }
    if max.z < p.z {
        d = (p.z - max.z) * (p.z - max.z) + d;
    }
    d
}

/// `min <= p <= max` on every axis.
/// Original: 0x00D8D6C0
pub fn box_contains(p: Vec3, max: Vec3, min: Vec3) -> bool {
    min.x <= p.x && min.y <= p.y && min.z <= p.z && p.x <= max.x && p.y <= max.y && p.z <= max.z
}

/// A sphere of radius `r` around `p` touches the box.
/// Original: 0x00D8D720
pub fn box_touches_sphere(p: Vec3, r: f32, max: Vec3, min: Vec3) -> bool {
    box_distance_sq(p, max, min) <= r * r
}

/// An oriented box as the exe lays it out (19 floats): centre `[0..3]`, the
/// three unit axes at `[4..7]`, `[8..11]`, `[12..15]`, the half extents at
/// `[16]`, `[17]`, `[18]`.
pub type Obb = [f32; 19];

/// Squared distance from `p` to an oriented box (0 inside). Per axis the
/// excess past ±half; summed `e1² + e0²`, then `+ e2²`.
/// Original: 0x00D908F0
pub fn obb_distance_sq(p: Vec3, b: &Obb) -> f32 {
    let dx = p.x - b[0];
    let dy = p.y - b[1];
    let dz = p.z - b[2];
    let excess = |proj: f32, h: f32| -> f32 {
        if h * -1.0 <= proj {
            if h < proj {
                proj - h
            } else {
                0.0
            }
        } else {
            proj + h
        }
    };
    let e0 = excess(b[6] * dz + dx * b[4] + b[5] * dy, b[16]);
    let e1 = excess(b[10] * dz + dx * b[8] + b[9] * dy, b[17]);
    let sum = e1 * e1 + e0 * e0;
    let p2 = dx * b[12] + b[13] * dy + b[14] * dz;
    if -1.0 * b[18] <= p2 {
        if p2 <= b[18] {
            return 0.0 * 0.0 + sum;
        }
        return (p2 - b[18]) * (p2 - b[18]) + sum;
    }
    (p2 + b[18]) * (p2 + b[18]) + sum
}

/// The record size for a kind (0 for an unknown kind).
/// Original: 0x00D90360
pub fn record_size(kind: u8) -> u32 {
    match kind {
        0 | 1 => 0x60,
        2 => 0x80,
        3 => 0x460,
        4 => 0xA0,
        5 => 0xC0,
        6 => 0x150,
        7 => 400,
        8 => 0xF0,
        _ => 0,
    }
}

/// One area shape record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AreaShape {
    /// `+0x00` `Type`.
    pub kind: u8,
    /// `+0x01` `Flag`.
    pub flag: u8,
    /// `+0x04` `PreCheckRadiusSqr`.
    pub pre_check_radius_sqr: f32,
    /// `+0x10` `oldTrans`.
    pub old_trans: Vec4,
    /// `+0x20` `Trans`.
    pub trans: Vec4,
    /// `+0x30` `RoomOffset`.
    pub room_offset: Vec4,
    /// `+0x40` `Radius` (kinds 0, 1, 3, 4).
    pub radius: f32,
    /// `+0x44` `Top` (kind 1).
    pub top: f32,
    /// `+0x48` `Bottom` (kind 1).
    pub bottom: f32,
    /// `+0x40..+0x5F` `Point0..3` (kinds 2, 5).
    pub points: [Vec2; 4],
    /// `+0x60` `Top` (kind 2).
    pub prism_top: f32,
    /// `+0x64` `Bottom` (kind 2).
    pub prism_bottom: f32,
    /// `+0x68` Point1 − Point0 (kind 2).
    pub e01: Vec2,
    /// `+0x70` Point3 − Point0 (kind 2).
    pub e03: Vec2,
    /// `+0x78` Point3 − Point2 (kind 2).
    pub e23: Vec2,
    /// `+0x44` `PointNum` (kind 3).
    pub point_num: u8,
    /// `+0x60 + 0x10·i` `PointList` (kind 3).
    pub point_list: Vec<Vec4>,
    /// `HeightHalf`: `+0x44` (kind 4) / `+0x60` (kind 5).
    pub height_half: f32,
    /// `WorldMatrixIm0..3` rows: `+0x60` (kind 4) / `+0x80` (kind 5).
    pub world_im: [Vec4; 4],
    /// `+0x50` `Rot` (kinds 6, 7).
    pub rot: Vec4,
    /// `+0xE0..+0xEC` `Quat_x/y/z/w` (kinds 6, 7).
    pub quat: Vec4,
    /// `+0xF0` `Radius` (kind 6).
    pub radius6: f32,
    /// `+0xF4` `Up` (kind 6).
    pub up6: f32,
    /// `+0x170..+0x180` `UP`, `LEFT`, `RIGHT`, `FLONG`, `BEHIND` (kind 7).
    pub extents7: [f32; 5],
}

/// The table reader the shape readers use (the exe's reader object).
pub trait ShapeReader {
    /// vt+0x18: the field `name` under `node`, or −1.
    fn find(&mut self, node: u32, name: &str) -> i32;
    /// vt+0x14: element `index` of the list field `list`.
    fn element(&mut self, list: i32, index: i32) -> i32;
    /// vt+0x70.
    fn read_u8(&mut self, field: i32, out: &mut u8);
    /// vt+0x54.
    fn read_f32(&mut self, field: i32, out: &mut f32);
    /// vt+0x44.
    fn read_vec4(&mut self, field: i32, out: &mut Vec4);
    /// vt+0x4C.
    fn read_vec2(&mut self, field: i32, out: &mut Vec2);
    /// vt+0x48: three floats (kind 8's `Point0..7`). Default: the vt+0x44
    /// read with `w` dropped (*inferred*: readers without a 3-float path).
    fn read_vec3(&mut self, field: i32, out: &mut Vec3) {
        let mut v = out.extend(0.0);
        self.read_vec4(field, &mut v);
        *out = v.truncate();
    }
}

fn rd_u8(r: &mut dyn ShapeReader, node: u32, name: &str, out: &mut u8) {
    let i = r.find(node, name);
    if i != -1 {
        r.read_u8(i, out);
    }
}
fn rd_f32(r: &mut dyn ShapeReader, node: u32, name: &str, out: &mut f32) {
    let i = r.find(node, name);
    if i != -1 {
        r.read_f32(i, out);
    }
}
fn rd_vec4(r: &mut dyn ShapeReader, node: u32, name: &str, out: &mut Vec4) {
    let i = r.find(node, name);
    if i != -1 {
        r.read_vec4(i, out);
    }
}
fn rd_vec2(r: &mut dyn ShapeReader, node: u32, name: &str, out: &mut Vec2) {
    let i = r.find(node, name);
    if i != -1 {
        r.read_vec2(i, out);
    }
}

const POINT_NAMES: [&str; 4] = ["Point0", "Point1", "Point2", "Point3"];
const IM_NAMES: [&str; 4] = ["WorldMatrixIm0", "WorldMatrixIm1", "WorldMatrixIm2", "WorldMatrixIm3"];

impl AreaShape {
    /// The common header.
    /// Original: 0x00D8D9F0
    pub fn read_header(&mut self, r: &mut dyn ShapeReader, node: u32) {
        rd_u8(r, node, "Type", &mut self.kind);
        rd_u8(r, node, "Flag", &mut self.flag);
        rd_f32(r, node, "PreCheckRadiusSqr", &mut self.pre_check_radius_sqr);
        rd_vec4(r, node, "oldTrans", &mut self.old_trans);
        rd_vec4(r, node, "Trans", &mut self.trans);
        rd_vec4(r, node, "RoomOffset", &mut self.room_offset);
    }

    /// Kind 0 (sphere).
    /// Original: 0x00D8DAE0
    pub fn read_sphere(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        rd_f32(r, node, "Radius", &mut self.radius);
    }

    /// Kind 1 (cylinder).
    /// Original: 0x00D8DB20
    pub fn read_cylinder(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        rd_f32(r, node, "Radius", &mut self.radius);
        rd_f32(r, node, "Top", &mut self.top);
        rd_f32(r, node, "Bottom", &mut self.bottom);
    }

    /// Kind 2 (prism): the four corners, top / bottom, then the edges.
    /// Original: 0x00D8DBC0
    pub fn read_prism(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        for (i, n) in POINT_NAMES.iter().enumerate() {
            rd_vec2(r, node, n, &mut self.points[i]);
        }
        rd_f32(r, node, "Top", &mut self.prism_top);
        rd_f32(r, node, "Bottom", &mut self.prism_bottom);
        let p = self.points;
        self.e01 = p[1] - p[0];
        self.e03 = p[3] - p[0];
        self.e23 = p[3] - p[2];
    }

    /// Kind 3 (path): `Radius`, `PointNum`, then `PointNum` entries of
    /// `PointList` (the list's lookup is not checked against −1).
    /// Original: 0x00D8DCF0
    pub fn read_path(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        rd_f32(r, node, "Radius", &mut self.radius);
        rd_u8(r, node, "PointNum", &mut self.point_num);
        let list = r.find(node, "PointList");
        let n = self.point_num as usize;
        if self.point_list.len() < n {
            self.point_list.resize(n, Vec4::ZERO);
        }
        for i in 0..n {
            let e = r.element(list, i as i32);
            r.read_vec4(e, &mut self.point_list[i]);
        }
    }

    /// Kind 4: `Radius`, `HeightHalf`, `WorldMatrixIm0..3`.
    /// Original: 0x00D8DDA0
    pub fn read_local_cylinder(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        rd_f32(r, node, "Radius", &mut self.radius);
        rd_f32(r, node, "HeightHalf", &mut self.height_half);
        for (i, n) in IM_NAMES.iter().enumerate() {
            rd_vec4(r, node, n, &mut self.world_im[i]);
        }
    }

    /// Kind 5: `Point0..3`, `HeightHalf`, `WorldMatrixIm0..3`.
    /// Original: 0x00D8DEA0
    pub fn read_local_prism(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        for (i, n) in POINT_NAMES.iter().enumerate() {
            rd_vec2(r, node, n, &mut self.points[i]);
        }
        rd_f32(r, node, "HeightHalf", &mut self.height_half);
        for (i, n) in IM_NAMES.iter().enumerate() {
            rd_vec4(r, node, n, &mut self.world_im[i]);
        }
    }

    /// The rotated kinds' header: `Rot` and `Quat_x/y/z/w`.
    /// Original: 0x00D904A0
    pub fn read_rotated(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_header(r, node);
        rd_vec4(r, node, "Rot", &mut self.rot);
        rd_f32(r, node, "Quat_x", &mut self.quat.x);
        rd_f32(r, node, "Quat_y", &mut self.quat.y);
        rd_f32(r, node, "Quat_z", &mut self.quat.z);
        rd_f32(r, node, "Quat_w", &mut self.quat.w);
    }

    /// Kind 7: `UP`, `LEFT`, `RIGHT`, `FLONG`, `BEHIND`.
    /// Original: 0x00D90580
    pub fn read_kind7(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_rotated(r, node);
        for (i, n) in ["UP", "LEFT", "RIGHT", "FLONG", "BEHIND"].iter().enumerate() {
            rd_f32(r, node, n, &mut self.extents7[i]);
        }
    }

    /// Kind 6: `Radius`, `Up`.
    /// Original: 0x00D90660
    pub fn read_kind6(&mut self, r: &mut dyn ShapeReader, node: u32) {
        self.read_rotated(r, node);
        rd_f32(r, node, "Radius", &mut self.radius6);
        rd_f32(r, node, "Up", &mut self.up6);
    }

    /// The local-space matrix rows as a glam matrix.
    pub fn world_im_matrix(&self) -> Mat4 {
        Mat4::from_cols(self.world_im[0], self.world_im[1], self.world_im[2], self.world_im[3])
    }

    /// After reading: a cylinder's top / bottom are re-centred on
    /// `Trans.y`; kind 5's matrix gets `oldTrans` as its inverse's
    /// translation.
    /// Original: 0x00D903D0
    pub fn finish(&mut self) {
        if self.kind == kind::CYLINDER {
            let half = (self.top - self.bottom) * 0.5;
            self.bottom = self.trans.y - half;
            self.top = half + self.trans.y;
        } else if self.kind == kind::LOCAL_PRISM {
            let mut l = self.world_im_matrix().inverse();
            l.w_axis.x = self.old_trans.x;
            l.w_axis.y = self.old_trans.y;
            l.w_axis.z = self.old_trans.z;
            let m = l.inverse();
            self.world_im = [m.x_axis, m.y_axis, m.z_axis, m.w_axis];
        }
    }

    /// The world-space prism test (kind 2's `Top` / `Bottom` and edges
    /// against `p` directly).
    /// Original: 0x00D8FB20
    pub fn prism_contains_world(&self, p: Vec3) -> bool {
        if self.prism_bottom < p.y && p.y < self.prism_top {
            let f = p.x - self.points[0].x;
            let g = p.z - self.points[0].y;
            if self.e01.y * f <= self.e01.x * g {
                let f2 = p.x - self.points[2].x;
                let g2 = p.z - self.points[2].y;
                if self.e23.y * f2 <= self.e23.x * g2 {
                    if self.e03.y * f < self.e03.x * g {
                        return false;
                    }
                    if (self.points[1].x - self.points[2].x) * g2
                        <= (self.points[1].y - self.points[2].y) * f2
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// The helpers `0x00D90100` calls that are not ported here.
pub trait AreaShapeHost {
    /// `thunk_FUN_00de19d0(p, a, b, 0)`: distance from `p` to the segment
    /// `a..b` (kind 3).
    fn segment_distance(&mut self, p: Vec3, a: Vec4, b: Vec4) -> f32;
    /// `FUN_00d9c6c0(local)` (kind 6).
    fn kind6_contains(&mut self, shape: &AreaShape, local: Vec3) -> bool;
    /// `FUN_00d95c60(local)` (kind 7).
    fn kind7_contains(&mut self, shape: &AreaShape, local: Vec3) -> bool;
}

/// Is `p` inside the shape placed by `m3 × m4` (D3DX order; pass the glam
/// matrices)? `M = m3 × m4`; `local` is `p` through `M⁻¹` as a point.
/// Original: 0x00D90100
pub fn contains(
    shape: Option<&AreaShape>,
    p: Vec3,
    m3: Mat4,
    m4: Mat4,
    host: &mut dyn AreaShapeHost,
) -> bool {
    let Some(s) = shape else { return false };
    let m = m4 * m3;
    if s.kind == kind::SPHERE {
        let t = m.w_axis;
        return (p.z - t.z) * (p.z - t.z) + (p.x - t.x) * (p.x - t.x) + (p.y - t.y) * (p.y - t.y)
            < s.radius * s.radius;
    }
    if s.kind == kind::NONE_8 {
        return false;
    }
    let local = m.inverse().transform_point3(p);
    match s.kind {
        kind::CYLINDER => {
            let half = (s.top - s.bottom) * 0.5;
            -half < local.y
                && local.y < half
                && local.z * local.z + local.x * local.x < s.radius * s.radius
        }
        kind::PRISM => {
            let half = (s.prism_top - s.prism_bottom) * 0.5;
            if !(-half < local.y && local.y < half) {
                return false;
            }
            let fx = local.x - (s.points[0].x - s.old_trans.x);
            let fz = local.z - (s.points[0].y - s.old_trans.z);
            if s.e01.y * fx - s.e01.x * fz <= 0.0 && 0.0 <= s.e03.y * fx - s.e03.x * fz {
                let fx = local.x - (s.points[2].x - s.old_trans.x);
                let fz = local.z - (s.points[2].y - s.old_trans.z);
                if s.e23.y * fx - s.e23.x * fz <= 0.0 {
                    return !((s.points[1].y - s.points[2].y) * fx
                        - (s.points[1].x - s.points[2].x) * fz
                        < 0.0);
                }
            }
            false
        }
        kind::PATH => {
            if local.z * local.z + local.y * local.y + local.x * local.x > s.pre_check_radius_sqr {
                return false;
            }
            let n = s.point_num as i32;
            let o = s.old_trans;
            if n != 1 && n - 1 >= 0 {
                for i in 0..(n - 1) as usize {
                    let (Some(a), Some(b)) = (s.point_list.get(i), s.point_list.get(i + 1)) else {
                        break;
                    };
                    if host.segment_distance(local, *a - o, *b - o) < s.radius {
                        return true;
                    }
                }
            }
            false
        }
        kind::LOCAL_CYLINDER => {
            -s.height_half < local.y
                && local.y < s.height_half
                && local.z * local.z + local.x * local.x < s.radius * s.radius
        }
        kind::ROT_6 => host.kind6_contains(s, local),
        kind::ROT_7 => host.kind7_contains(s, local),
        _ => {
            // Kind 5 (and the switch's default).
            if !(-s.height_half < local.y && local.y < s.height_half) {
                return false;
            }
            let pt = s.points;
            let f = local.x - pt[0].x;
            let g = local.z - pt[0].y;
            if 0.0 < (pt[1].y - pt[0].y) * f - (pt[1].x - pt[0].x) * g
                || (pt[3].y - pt[0].y) * f - (pt[3].x - pt[0].x) * g < 0.0
            {
                return false;
            }
            let f = local.x - pt[2].x;
            let g = local.z - pt[2].y;
            if 0.0 < (pt[3].y - pt[2].y) * f - (pt[3].x - pt[2].x) * g {
                return false;
            }
            0.0 <= (pt[1].y - pt[2].y) * f - (pt[1].x - pt[2].x) * g
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn box_helpers() {
        let max = Vec3::splat(1.0);
        let min = Vec3::splat(-1.0);
        assert_eq!(box_distance_sq(Vec3::ZERO, max, min), 0.0);
        assert_eq!(box_distance_sq(Vec3::new(3.0, 0.0, -2.0), max, min), 4.0 + 1.0);
        assert!(box_contains(Vec3::new(1.0, -1.0, 0.0), max, min));
        assert!(!box_contains(Vec3::new(1.1, 0.0, 0.0), max, min));
        assert!(box_touches_sphere(Vec3::new(3.0, 0.0, 0.0), 2.0, max, min));
        assert!(!box_touches_sphere(Vec3::new(3.0, 0.0, 0.0), 1.9, max, min));
    }

    #[test]
    fn obb_distance() {
        let mut b: Obb = [0.0; 19];
        b[4] = 1.0;
        b[9] = 1.0;
        b[14] = 1.0;
        b[16] = 1.0;
        b[17] = 2.0;
        b[18] = 3.0;
        assert_eq!(obb_distance_sq(Vec3::new(0.5, 1.0, -2.0), &b), 0.0);
        assert_eq!(obb_distance_sq(Vec3::new(2.0, -4.0, 5.0), &b), 1.0 + 4.0 + 4.0);
    }

    #[test]
    fn sizes() {
        assert_eq!(record_size(3), 0x460);
        assert_eq!(record_size(7), 400);
        assert_eq!(record_size(9), 0);
    }

    struct Table(HashMap<&'static str, f32>, Vec<&'static str>);
    impl ShapeReader for Table {
        fn find(&mut self, _node: u32, name: &str) -> i32 {
            self.1.iter().position(|n| *n == name).map_or(-1, |i| i as i32)
        }
        fn element(&mut self, _l: i32, _i: i32) -> i32 {
            -1
        }
        fn read_u8(&mut self, f: i32, out: &mut u8) {
            *out = self.0[self.1[f as usize]] as u8;
        }
        fn read_f32(&mut self, f: i32, out: &mut f32) {
            *out = self.0[self.1[f as usize]];
        }
        fn read_vec4(&mut self, f: i32, out: &mut Vec4) {
            *out = Vec4::splat(self.0[self.1[f as usize]]);
        }
        fn read_vec2(&mut self, f: i32, out: &mut Vec2) {
            let v = self.0[self.1[f as usize]];
            *out = Vec2::new(v, v * 2.0);
        }
    }

    #[test]
    fn cylinder_reads_and_recentres() {
        let vals: HashMap<_, _> =
            [("Type", 1.0), ("Trans", 5.0), ("Radius", 2.0), ("Top", 4.0), ("Bottom", 1.0)].into();
        let mut t = Table(vals.clone(), vals.keys().copied().collect());
        let mut s = AreaShape::default();
        s.read_cylinder(&mut t, 0);
        assert_eq!(s.kind, 1);
        assert_eq!(s.radius, 2.0);
        s.finish();
        assert_eq!((s.bottom, s.top), (5.0 - 1.5, 1.5 + 5.0));
    }

    #[test]
    fn prism_edges() {
        let vals: HashMap<_, _> = [("Point0", 1.0), ("Point1", 2.0), ("Point3", 4.0)].into();
        let mut t = Table(vals.clone(), vals.keys().copied().collect());
        let mut s = AreaShape::default();
        s.read_prism(&mut t, 0);
        assert_eq!(s.e01, Vec2::new(1.0, 2.0));
        assert_eq!(s.e03, Vec2::new(3.0, 6.0));
        assert_eq!(s.e23, Vec2::new(4.0, 8.0));
    }

    struct NoHost;
    impl AreaShapeHost for NoHost {
        fn segment_distance(&mut self, p: Vec3, a: Vec4, _b: Vec4) -> f32 {
            (p - a.truncate()).length()
        }
        fn kind6_contains(&mut self, _s: &AreaShape, _l: Vec3) -> bool {
            true
        }
        fn kind7_contains(&mut self, _s: &AreaShape, _l: Vec3) -> bool {
            false
        }
    }

    #[test]
    fn contains_kinds() {
        let mut h = NoHost;
        let place = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
        let sphere = AreaShape { kind: 0, radius: 1.0, ..Default::default() };
        assert!(contains(Some(&sphere), Vec3::new(10.5, 0.0, 0.0), Mat4::IDENTITY, place, &mut h));
        assert!(!contains(Some(&sphere), Vec3::ZERO, Mat4::IDENTITY, place, &mut h));
        assert!(!contains(None, Vec3::ZERO, Mat4::IDENTITY, place, &mut h));

        let cyl = AreaShape { kind: 1, radius: 1.0, top: 1.0, bottom: -1.0, ..Default::default() };
        assert!(contains(Some(&cyl), Vec3::new(10.2, 0.4, 0.2), place, Mat4::IDENTITY, &mut h));
        assert!(!contains(Some(&cyl), Vec3::new(10.2, 1.2, 0.2), place, Mat4::IDENTITY, &mut h));

        // A unit square prism (corner order the D90100 edge tests expect).
        let pts = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let mut lp = AreaShape { kind: 5, points: pts, height_half: 1.0, ..Default::default() };
        let inside = contains(Some(&lp), Vec3::new(0.5, 0.0, 0.5), Mat4::IDENTITY, Mat4::IDENTITY, &mut h);
        let outside = contains(Some(&lp), Vec3::new(1.5, 0.0, 0.5), Mat4::IDENTITY, Mat4::IDENTITY, &mut h);
        assert!(inside && !outside);
        lp.kind = 8;
        assert!(!contains(Some(&lp), Vec3::new(0.5, 0.0, 0.5), Mat4::IDENTITY, Mat4::IDENTITY, &mut h));
        lp.kind = 6;
        assert!(contains(Some(&lp), Vec3::ZERO, Mat4::IDENTITY, Mat4::IDENTITY, &mut h));

        let path = AreaShape {
            kind: 3,
            radius: 0.5,
            pre_check_radius_sqr: 100.0,
            point_num: 2,
            point_list: vec![Vec4::new(1.0, 0.0, 0.0, 0.0), Vec4::new(2.0, 0.0, 0.0, 0.0)],
            ..Default::default()
        };
        assert!(contains(Some(&path), Vec3::new(1.2, 0.0, 0.0), Mat4::IDENTITY, Mat4::IDENTITY, &mut h));
        assert!(!contains(Some(&path), Vec3::new(5.0, 0.0, 0.0), Mat4::IDENTITY, Mat4::IDENTITY, &mut h));
    }

    #[test]
    fn world_prism_matches_local_without_offset() {
        let pts = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let mut s = AreaShape { kind: 2, points: pts, prism_top: 1.0, prism_bottom: -1.0, ..Default::default() };
        s.e01 = pts[1] - pts[0];
        s.e03 = pts[3] - pts[0];
        s.e23 = pts[3] - pts[2];
        let mut h = NoHost;
        for p in [Vec3::new(0.5, 0.0, 0.5), Vec3::new(1.5, 0.0, 0.5), Vec3::new(0.5, 2.0, 0.5)] {
            assert_eq!(
                s.prism_contains_world(p),
                contains(Some(&s), p, Mat4::IDENTITY, Mat4::IDENTITY, &mut h)
            );
        }
    }
}
