//! Vertex extremes and centroids over collision meshes
//! (0x008F80D0..0x008F8E50, "Engine: Physics wrappers").
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::camera_core::{transform_normal, translation, Mat};

/// The eight probe directions of 0x008F80D0.
// DEVIATION: the exe builds its eight directions from a sign table the
// decompile garbles; the port uses the eight cube corners (+-1, +-1, +-1),
// normalised.
pub fn extreme_dirs() -> [Vec3; 8] {
    let mut d = [Vec3::ZERO; 8];
    for (i, v) in d.iter_mut().enumerate() {
        let s = |b: usize| if i & b != 0 { -1.0 } else { 1.0 };
        let raw = Vec3::new(s(1), s(2), s(4));
        // A zero-length direction is logged and replaced by +Y in the exe.
        *v = if raw.length() == 0.0 { Vec3::Y } else { raw.normalize() };
    }
    d
}

/// Original: 0x008F80D0 (track the farthest point along each direction).
pub fn update_extremes(points: &mut [Vec3; 8], max_dist: &mut [f32; 8], origin: Vec3, p: Vec3) {
    for (i, dir) in extreme_dirs().iter().enumerate() {
        let d = (p - origin).dot(*dir);
        if max_dist[i] <= d {
            max_dist[i] = d;
            points[i] = p;
        }
    }
}

fn to_world(v: Vec3, m: &Mat) -> Vec3 {
    transform_normal(v, m) + translation(m)
}

/// Original: 0x008F8280 (extremes over a transformed vertex list).
pub fn extremes_of(verts: &[Vec3], m: &Mat, points: &mut [Vec3; 8], max_dist: &mut [f32; 8], origin: Vec3) {
    for &v in verts {
        update_extremes(points, max_dist, origin, to_world(v, m));
    }
}

/// Original: 0x008F8320 (centroid of a transformed vertex list).
pub fn centroid_of(verts: &[Vec3], m: &Mat) -> Vec3 {
    let sum = verts.iter().fold(Vec3::ZERO, |a, &v| a + to_world(v, m));
    if verts.is_empty() {
        sum
    } else {
        sum / verts.len() as f32
    }
}

/// A sub-mesh of a collision mesh (stride 0x70; vertices +0x18, count +0x1C;
/// vertex stride 0xC when the short at +0x24 is 0xC, else 0x10 -- the port
/// keeps decoded vertices).
pub struct SubMesh {
    pub verts: Vec<Vec3>,
}

/// Original: 0x008F8D20 (extremes over every sub-mesh).
pub fn mesh_extremes(subs: &[SubMesh], m: &Mat, points: &mut [Vec3; 8], max_dist: &mut [f32; 8], origin: Vec3) {
    for s in subs {
        extremes_of(&s.verts, m, points, max_dist, origin);
    }
}

/// Original: 0x008F8E50 (centroid over every sub-mesh, divided by the total
/// vertex count).
pub fn mesh_centroid(subs: &[SubMesh], m: &Mat) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut n = 0usize;
    for s in subs {
        for &v in &s.verts {
            sum += to_world(v, m);
            n += 1;
        }
    }
    if n == 0 {
        sum
    } else {
        sum / n as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_core::IDENTITY;

    #[test]
    fn centroid_applies_translation() {
        let mut m = IDENTITY;
        m[12] = 1.0;
        let c = centroid_of(&[Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0)], &m);
        assert!((c - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-6);
        let subs = [SubMesh { verts: vec![Vec3::ZERO] }, SubMesh { verts: vec![Vec3::new(0.0, 4.0, 0.0)] }];
        assert!((mesh_centroid(&subs, &IDENTITY) - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn extremes_pick_corner() {
        let mut pts = [Vec3::ZERO; 8];
        let mut md = [f32::MIN; 8];
        extremes_of(&[Vec3::ONE, -Vec3::ONE], &IDENTITY, &mut pts, &mut md, Vec3::ZERO);
        assert_eq!(pts[0], Vec3::ONE);
        assert_eq!(pts[7], -Vec3::ONE);
    }
}
