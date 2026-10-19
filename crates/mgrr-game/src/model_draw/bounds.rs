//! Model bounds and the occlusion fade (`0x00A10CF0`, `0x00A10F90`,
//! `0x00A11250`). Both of the first two decompile garbled in Ghidra; they are
//! ported from their x87 listings. Matrices follow `camera_core`: D3D9
//! row-major arrays, row vectors.

#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::area_shape::{box_contains, box_touches_sphere};
use crate::camera_core::{inverse, transform_normal, translation, Mat};

/// The bounds block of a model (`this` of `0x00A10CF0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelBounds {
    /// +0x00 world centre (vec4).
    pub world_center: [f32; 4],
    /// +0x10 world half extents.
    pub world_ext: Vec3,
    /// +0x1C.
    pub world_w: f32,
    /// +0x20 local centre (vec4).
    pub local_center: [f32; 4],
    /// +0x30 local half extents.
    pub local_ext: Vec3,
}

/// `D3DXVec4Transform`: the vec4 times the full matrix.
fn vec4_transform(v: [f32; 4], m: &Mat) -> [f32; 4] {
    let mut o = [0.0; 4];
    for (c, out) in o.iter_mut().enumerate() {
        *out = v[0] * m[c] + v[1] * m[4 + c] + v[2] * m[8 + c] + v[3] * m[12 + c];
    }
    o
}

/// Original: 0x00A10CF0 (model bounds to world space). The centre is
/// `D3DXVec4Transform`ed. With `exact` the three local axes scaled by the
/// extents are each `D3DXVec3TransformNormal`ed and their absolute values
/// summed (the tight box of the rotated box), and +0x1C becomes 1.0; without
/// it the extents vector itself is transformed. The world extents are the
/// absolute values of the result.
pub fn update_world_bounds(b: &mut ModelBounds, m: &Mat, exact: bool) {
    let center = vec4_transform(b.local_center, m);
    let acc = if exact {
        let e = b.local_ext;
        let mut acc = Vec3::ZERO;
        for axis in [Vec3::new(e.x, 0.0, 0.0), Vec3::new(0.0, e.y, 0.0), Vec3::new(0.0, 0.0, e.z)] {
            let t = transform_normal(axis, m);
            acc.x += t.x.abs();
            acc.y += t.y.abs();
            acc.z += t.z.abs();
        }
        b.world_w = 1.0;
        acc
    } else {
        // DEVIATION: on this path the exe copies an uninitialised stack float
        // into +0x1C; the port leaves the field unchanged.
        transform_normal(b.local_ext, m)
    };
    b.world_center = center;
    b.world_ext = Vec3::new(acc.x.abs(), acc.y.abs(), acc.z.abs());
}

/// The viewer object handed to `0x00A10F90` / `0x00A11250` (their `param_1` /
/// `param_2`): a position at +0x00, a vector at +0x10 whose length is the
/// sphere radius, and an offset at +0x40 added to every occluder box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewer {
    pub pos: [f32; 4],
    pub v10: Vec3,
    pub offset: [f32; 4],
}

/// One occluder of the list (`param_5` of `0x00A10F90`): the flag byte at
/// +0x38 of its 0x70-byte record (bit 0 = active) and its box from the
/// 0x50-byte array (`max` at +0x00, `min` at +0x10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Occluder {
    pub flags: u8,
    pub max: [f32; 4],
    pub min: [f32; 4],
}

/// The occluder list (`int *`: records, boxes, count, radius at +0xC, mode at +0x10).
#[derive(Debug, Clone, PartialEq)]
pub struct OccluderList {
    pub items: Vec<Occluder>,
    pub radius: f32,
    pub mode: i32,
}

fn add4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

fn v3(a: [f32; 4]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// Original: 0x00A10F90 (segment `a`..`b` blocked by an occluder). First a
/// sphere test `d96a00(radius = |viewer.v10|, centre = (a + b) * 0.5, half =
/// 0.5 * |b - a|)`; false ends the query. Both points are then taken into the
/// space of `m` (inverse; `TransformNormal` plus the translation row). For
/// every active occluder (box + viewer offset): the box must touch the sphere
/// around `a` (`0x00D8D720` with the list radius), `b` must lie outside it
/// (`0x00D8D6C0`) and `d91800(b, a, max, min)` must hit; the first such box
/// returns true.
pub fn segment_blocked(
    viewer: &Viewer,
    m: &Mat,
    a: [f32; 4],
    b: [f32; 4],
    list: &OccluderList,
    d96a00: impl FnOnce(f32, [f32; 4], f32) -> bool,
    mut d91800: impl FnMut(Vec3, Vec3, [f32; 4], [f32; 4]) -> bool,
) -> bool {
    let center = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5, (a[3] + b[3]) * 0.5];
    let d = v3(b) - v3(a);
    let half = 0.5 * d.length();
    if !d96a00(viewer.v10.length(), center, half) {
        return false;
    }
    let inv = inverse(m);
    let t = translation(&inv);
    let lb = transform_normal(v3(b), &inv) + t;
    let la = transform_normal(v3(a), &inv) + t;
    for o in &list.items {
        if o.flags & 1 == 0 {
            continue;
        }
        let max = add4(o.max, viewer.offset);
        let min = add4(o.min, viewer.offset);
        if box_touches_sphere(la, list.radius, v3(max), v3(min))
            && !box_contains(lb, v3(max), v3(min))
            && d91800(lb, la, max, min)
        {
            return true;
        }
    }
    false
}

/// Original: 0x00A11250 (occlusion fade). `alpha` is `this`: current alpha
/// [0] and the faded-out alpha [1]. The blocked test is chosen by the list
/// mode (+0x10): mode 0 uses `a07cf0` when there is no second point, else
/// `0x00A10F90`; any other mode builds the `0x00A10ED0` box and tests the
/// sphere around `a` against it. The alpha then steps 0.05 toward its target
/// (`fade_step`).
#[allow(clippy::too_many_arguments)]
pub fn occlusion_fade(
    alpha: &mut [f32; 2],
    viewer: &Viewer,
    m: &Mat,
    a: [f32; 4],
    b: Option<[f32; 4]>,
    list: &OccluderList,
    a07cf0: impl FnOnce() -> bool,
    d96a00: impl FnOnce(f32, [f32; 4], f32) -> bool,
    d91800: impl FnMut(Vec3, Vec3, [f32; 4], [f32; 4]) -> bool,
) {
    let blocked = if list.mode == 0 {
        match b {
            None => a07cf0(),
            Some(b) => segment_blocked(viewer, m, a, b, list, d96a00, d91800),
        }
    } else {
        let p5 = [m[12], m[13], m[14], m[15]];
        let (max, min) = super::occlusion_box(list.mode, viewer.pos, p5);
        box_touches_sphere(v3(a), list.radius, v3(max), v3(min))
    };
    alpha[0] = super::fade_step(alpha[0], alpha[1], blocked);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_core::IDENTITY;

    fn rot_z90() -> Mat {
        [0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 10., 0., 0., 1.]
    }

    #[test]
    fn world_bounds_rotate_and_translate() {
        let mut b = ModelBounds {
            world_center: [0.0; 4],
            world_ext: Vec3::ZERO,
            world_w: 7.0,
            local_center: [1.0, 0.0, 0.0, 1.0],
            local_ext: Vec3::new(2.0, 3.0, 4.0),
        };
        update_world_bounds(&mut b, &rot_z90(), true);
        assert_eq!(b.world_center, [10.0, 1.0, 0.0, 1.0]);
        assert_eq!(b.world_ext, Vec3::new(3.0, 2.0, 4.0));
        assert_eq!(b.world_w, 1.0);
        b.world_w = 7.0;
        update_world_bounds(&mut b, &rot_z90(), false);
        assert_eq!(b.world_ext, Vec3::new(3.0, 2.0, 4.0));
        assert_eq!(b.world_w, 7.0);
    }

    fn list(mode: i32) -> OccluderList {
        OccluderList {
            items: vec![Occluder { flags: 1, max: [1.0, 1.0, 1.0, 0.0], min: [-1.0, -1.0, -1.0, 0.0] }],
            radius: 0.5,
            mode,
        }
    }

    fn viewer() -> Viewer {
        Viewer { pos: [0.0; 4], v10: Vec3::new(3.0, 4.0, 0.0), offset: [0.0; 4] }
    }

    #[test]
    fn segment_query_order() {
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [5.0, 0.0, 0.0, 1.0];
        let mut seen = None;
        let hit = segment_blocked(&viewer(), &IDENTITY, a, b, &list(0), |r, c, h| {
            assert_eq!((r, c, h), (5.0, [2.5, 0.0, 0.0, 1.0], 2.5));
            true
        }, |lb, la, _, _| {
            seen = Some((lb, la));
            true
        });
        assert!(hit);
        assert_eq!(seen, Some((Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO)));
        // Sphere test failing ends the query.
        assert!(!segment_blocked(&viewer(), &IDENTITY, a, b, &list(0), |_, _, _| false, |_, _, _, _| true));
        // `b` inside the box: skipped.
        assert!(!segment_blocked(&viewer(), &IDENTITY, a, a, &list(0), |_, _, _| true, |_, _, _, _| true));
    }

    #[test]
    fn fade_uses_a07cf0_without_second_point() {
        let mut alpha = [1.0, 0.2];
        occlusion_fade(&mut alpha, &viewer(), &IDENTITY, [0.0; 4], None, &list(0), || true, |_, _, _| true, |_, _, _, _| true);
        assert!((alpha[0] - 0.95).abs() < 1e-6);
        occlusion_fade(&mut alpha, &viewer(), &IDENTITY, [0.0; 4], None, &list(0), || false, |_, _, _| true, |_, _, _, _| true);
        assert_eq!(alpha[0], 1.0);
    }
}
