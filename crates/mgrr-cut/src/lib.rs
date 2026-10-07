//! Real-time mesh slicing for Blade Mode (`docs/blademode.md`).
//!
//! MGR:R cuts models along the blade's plane at run time: the engine's mesh
//! cutter (`createNewMeshCutFaceData` `0x00977DD0`, driven by `ModelCutCtrl`
//! `0x00A1A540` from a 30 MB "CUT WORK" heap, `0x00A1E6F0`) splits the
//! model's clusters by the plane, builds the cut faces ("CutFace") and spawns
//! the two halves as new objects (`CutModel` / `CutParts`, `0x00A1BAF0`).
//! The cut face is drawn with the model's `css` material (the last WMB
//! material, never used by a mesh: `modelshadercss00/01`), whose texture is
//! an atlas of three orthographic cross-sections of the object.
//!
//! This crate is the geometric part, written from scratch (the exe's cluster
//! code is not ported 1:1, see the docs):
//!
//! * [`slice`] splits a triangle mesh by a [`Plane`] into the part above
//!   (normal side) and below, interpolating every vertex attribute on the
//!   cut edges;
//! * the cut edges are chained into loops on the plane, nested loops become
//!   holes, and each region is triangulated (Mapbox earcut) into a cap that
//!   closes both pieces, facing away from each piece;
//! * cap UVs come from the `css` atlas ([`CapUv::BoxAtlas`]) or keep the
//!   surface's own coordinates ([`CapUv::Boundary`]);
//! * pieces are again [`CutMesh`]es in the same (object) space, so they can be
//!   cut again any number of times.
//!
//! Pure Rust, no I/O; `wmb` builds meshes from `mgrr-formats` WMB4 batches.

pub mod cap;
pub mod cutter;
pub mod wmb;

use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;

/// One vertex with every attribute a WMB4 static vertex carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// xyz tangent, w = bitangent sign.
    pub tangent: Vec4,
    pub uv0: Vec2,
    /// Second UV set (stage objects: the baked light map, `A_Occ` slot 7).
    pub uv1: Vec2,
    /// Vertex colour 0..1 (file byte order).
    pub color: Vec4,
}

impl Default for Vertex {
    fn default() -> Self {
        Vertex { position: Vec3::ZERO, normal: Vec3::Y, tangent: Vec4::new(1.0, 0.0, 0.0, 1.0), uv0: Vec2::ZERO, uv1: Vec2::ZERO, color: Vec4::ONE }
    }
}

impl Vertex {
    /// Attributes interpolated at `t` from `self` (0) to `o` (1); directions
    /// are renormalised, the bitangent sign is `self`'s.
    pub fn lerp(&self, o: &Vertex, t: f32) -> Vertex {
        let n = self.normal.lerp(o.normal, t).normalize_or(self.normal);
        let tx = self.tangent.truncate().lerp(o.tangent.truncate(), t).normalize_or(self.tangent.truncate());
        Vertex {
            position: self.position.lerp(o.position, t),
            normal: n,
            tangent: tx.extend(self.tangent.w),
            uv0: self.uv0.lerp(o.uv0, t),
            uv1: self.uv1.lerp(o.uv1, t),
            color: self.color.lerp(o.color, t),
        }
    }
}

/// Triangles drawn with one material (index into the model's materials).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    pub material: u32,
    /// Triangle list into [`CutMesh::vertices`].
    pub indices: Vec<u32>,
}

/// A triangle mesh in one space (the object's), one surface per material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutMesh {
    pub vertices: Vec<Vertex>,
    pub surfaces: Vec<Surface>,
}

impl CutMesh {
    pub fn triangle_count(&self) -> usize {
        self.surfaces.iter().map(|s| s.indices.len() / 3).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.triangle_count() == 0
    }

    /// Axis-aligned bounds of the vertices used by triangles.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut it = self.surfaces.iter().flat_map(|s| s.indices.iter()).map(|&i| self.vertices[i as usize].position);
        let first = it.next()?;
        Some(it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
    }

    /// Positions of the vertices used by triangles (for collision hulls).
    pub fn used_positions(&self) -> Vec<Vec3> {
        let mut used = vec![false; self.vertices.len()];
        for s in &self.surfaces {
            for &i in &s.indices {
                used[i as usize] = true;
            }
        }
        self.vertices.iter().zip(used).filter(|(_, u)| *u).map(|(v, _)| v.position).collect()
    }

    /// Surface for `material` (created at the end when missing).
    pub fn surface_mut(&mut self, material: u32) -> &mut Surface {
        let i = match self.surfaces.iter().position(|s| s.material == material) {
            Some(i) => i,
            None => {
                self.surfaces.push(Surface { material, indices: Vec::new() });
                self.surfaces.len() - 1
            }
        };
        &mut self.surfaces[i]
    }

    /// Transforms positions, normals (inverse transpose) and tangents.
    pub fn transform(&mut self, m: Mat4) {
        let nm = m.inverse().transpose();
        let mirror = m.determinant() < 0.0;
        for v in &mut self.vertices {
            v.position = m.transform_point3(v.position);
            v.normal = nm.transform_vector3(v.normal).normalize_or(v.normal);
            let t = m.transform_vector3(v.tangent.truncate()).normalize_or(v.tangent.truncate());
            v.tangent = t.extend(if mirror { -v.tangent.w } else { v.tangent.w });
        }
        if mirror {
            for s in &mut self.surfaces {
                for t in s.indices.as_chunks_mut::<3>().0 {
                    t.swap(1, 2);
                }
            }
        }
    }

    /// Drops vertices no triangle uses (indices are remapped).
    pub fn compact(&mut self) {
        let mut remap = vec![u32::MAX; self.vertices.len()];
        let mut verts = Vec::with_capacity(self.vertices.len());
        for s in &mut self.surfaces {
            for i in &mut s.indices {
                let r = &mut remap[*i as usize];
                if *r == u32::MAX {
                    *r = verts.len() as u32;
                    verts.push(self.vertices[*i as usize]);
                }
                *i = *r;
            }
        }
        self.surfaces.retain(|s| !s.indices.is_empty());
        self.vertices = verts;
    }

    /// Volume enclosed by the triangles (closed meshes; the sign follows the
    /// winding, `front` = the winding seen from outside).
    pub fn volume(&self, front: FrontFace) -> f32 {
        let mut v = 0.0;
        for s in &self.surfaces {
            for t in s.indices.as_chunks::<3>().0 {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.vertices[i as usize].position);
                v += a.dot(b.cross(c));
            }
        }
        let v = v / 6.0;
        match front {
            FrontFace::Ccw => v,
            FrontFace::Cw => -v,
        }
    }
}

/// `normal · p = d`; the signed distance of `p` is `normal · p − d`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub d: f32,
}

impl Plane {
    /// The plane through `point` with (normalised) `normal`.
    pub fn from_point_normal(point: Vec3, normal: Vec3) -> Plane {
        let n = normal.normalize();
        Plane { normal: n, d: n.dot(point) }
    }

    pub fn distance(&self, p: Vec3) -> f32 {
        self.normal.dot(p) - self.d
    }

    /// The same plane expressed in the space `m` maps *from* (e.g. a world
    /// plane brought into object space with `m` = object → world).
    pub fn to_local(&self, m: Mat4) -> Plane {
        let inv = m.inverse();
        let p = inv.transform_point3(self.normal * self.d);
        let n = m.transpose().transform_vector3(self.normal);
        Plane::from_point_normal(p, n)
    }

    /// An orthonormal basis (u, v) of the plane with u × v = normal.
    pub fn basis(&self) -> (Vec3, Vec3) {
        let u = self.normal.any_orthonormal_vector();
        let v = self.normal.cross(u);
        (u, v)
    }
}

/// Which winding is a front face when seen from outside the mesh. WMB4 data
/// is clockwise (`docs/render.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontFace {
    Cw,
    Ccw,
}

/// One orthographic view of a `css` cut-surface atlas: the sub-rectangle
/// `rect` (u0, v0, u1, v1) of the texture shows the object projected along
/// one axis; `u_axis` / `v_axis` are the object axes spread over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasView {
    pub rect: [f32; 4],
    pub u_axis: usize,
    pub v_axis: usize,
    pub flip_u: bool,
    pub flip_v: bool,
}

/// How cap texture coordinates are made.
#[derive(Debug, Clone, PartialEq)]
pub enum CapUv {
    /// The `css` atlas: the cut plane's dominant object axis picks
    /// `views[axis]`; the cap point's other two coordinates, normalised by
    /// the object's bounds, map into that view's rectangle.
    BoxAtlas { min: Vec3, max: Vec3, views: [AtlasView; 3] },
    /// Keep the UVs of the cut edges (models without a cut-surface material).
    Boundary,
}

impl CapUv {
    /// UV of cap point `p` for a cut plane with (object space) `normal`;
    /// `boundary` = the interpolated UV of the cut edge at `p`.
    pub fn uv(&self, p: Vec3, normal: Vec3, boundary: Vec2) -> Vec2 {
        match self {
            CapUv::Boundary => boundary,
            CapUv::BoxAtlas { min, max, views } => {
                let a = normal.abs();
                let axis = if a.x >= a.y && a.x >= a.z { 0 } else if a.y >= a.z { 1 } else { 2 };
                let v = &views[axis];
                let size = (*max - *min).max(Vec3::splat(1e-4));
                let rel = (p - *min) / size;
                let mut s = rel[v.u_axis].clamp(0.0, 1.0);
                let mut t = rel[v.v_axis].clamp(0.0, 1.0);
                if v.flip_u {
                    s = 1.0 - s;
                }
                if v.flip_v {
                    t = 1.0 - t;
                }
                Vec2::new(v.rect[0] + (v.rect[2] - v.rect[0]) * s, v.rect[1] + (v.rect[3] - v.rect[1]) * t)
            }
        }
    }
}

/// The cut faces' material and texture coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct CapStyle {
    /// Material of the cut faces; `None` = the material of the surface with
    /// the most cut triangles.
    pub material: Option<u32>,
    pub uv: CapUv,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceOptions {
    pub front: FrontFace,
    /// Cut faces (none = open pieces).
    pub cap: Option<CapStyle>,
    /// Distance under which cut points are the same point (metres).
    pub weld: f32,
    /// Open chains whose ends are closer than this fraction of their extent
    /// are closed (meshes that are not watertight).
    pub close_gap: f32,
}

impl Default for SliceOptions {
    fn default() -> Self {
        SliceOptions { front: FrontFace::Cw, cap: Some(CapStyle { material: None, uv: CapUv::Boundary }), weld: 1e-4, close_gap: 0.05 }
    }
}

/// Result of [`slice`].
#[derive(Debug, Clone, Default)]
pub struct SliceResult {
    /// The piece on the normal side (`distance ≥ 0`).
    pub above: Option<CutMesh>,
    pub below: Option<CutMesh>,
    /// Closed loops capped / open chains left open.
    pub loops: usize,
    pub open_chains: usize,
    pub cap_triangles: usize,
    /// The cut faces: one per connected region of the cap, as the exe's
    /// cut-face records (`0x00A1C5B0` reads a point and a normal per face,
    /// face `+0x00` / `+0x10`). The above piece's face looks along
    /// −normal, the below piece's along +normal.
    pub faces: Vec<CutFace>,
}

/// One cut face (a connected region of the cap) in the mesh's space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutFace {
    /// Area-weighted centroid.
    pub point: Vec3,
    pub area: f32,
}

impl SliceResult {
    /// Both sides have triangles: the plane went through the mesh.
    pub fn is_cut(&self) -> bool {
        self.above.as_ref().is_some_and(|m| !m.is_empty()) && self.below.as_ref().is_some_and(|m| !m.is_empty())
    }
}

/// Accumulates one side's mesh.
struct Side {
    mesh: CutMesh,
    /// Source vertex → side vertex.
    remap: Vec<u32>,
    /// Split vertex → side vertex.
    split: Vec<u32>,
}

impl Side {
    fn new(n: usize, surfaces: &[Surface]) -> Side {
        Side {
            mesh: CutMesh { vertices: Vec::new(), surfaces: surfaces.iter().map(|s| Surface { material: s.material, indices: Vec::new() }).collect() },
            remap: vec![u32::MAX; n],
            split: Vec::new(),
        }
    }

    fn source(&mut self, src: &[Vertex], i: u32) -> u32 {
        let r = &mut self.remap[i as usize];
        if *r == u32::MAX {
            *r = self.mesh.vertices.len() as u32;
            self.mesh.vertices.push(src[i as usize]);
        }
        *r
    }

    fn split_vertex(&mut self, splits: &[Vertex], k: u32) -> u32 {
        if self.split.len() < splits.len() {
            self.split.resize(splits.len(), u32::MAX);
        }
        let r = &mut self.split[k as usize];
        if *r == u32::MAX {
            *r = self.mesh.vertices.len() as u32;
            self.mesh.vertices.push(splits[k as usize]);
        }
        *r
    }
}

/// A vertex of a split triangle: source vertex or split (edge) vertex.
#[derive(Clone, Copy)]
enum V {
    Src(u32),
    Split(u32),
}

/// Splits `mesh` by `plane` into closed pieces (see the crate docs).
pub fn slice(mesh: &CutMesh, plane: &Plane, opts: &SliceOptions) -> SliceResult {
    let src = &mesh.vertices;
    let dist: Vec<f32> = src.iter().map(|v| plane.distance(v.position)).collect();
    let above: Vec<bool> = dist.iter().map(|&d| d >= 0.0).collect();
    let mut result = SliceResult::default();
    let used = |pred: bool| mesh.surfaces.iter().flat_map(|s| s.indices.iter()).any(|&i| above[i as usize] == pred);
    if !used(false) {
        result.above = Some(mesh.clone());
        return result;
    }
    if !used(true) {
        result.below = Some(mesh.clone());
        return result;
    }

    let mut hi = Side::new(src.len(), &mesh.surfaces);
    let mut lo = Side::new(src.len(), &mesh.surfaces);
    let mut splits: Vec<Vertex> = Vec::new();
    let mut edge_split: HashMap<(u32, u32), u32> = HashMap::new();
    // Cut edges as they run along the above piece's boundary.
    let mut segments: Vec<(u32, u32)> = Vec::new();
    let mut cut_per_surface = vec![0usize; mesh.surfaces.len()];

    // The split vertex of edge (a, b), interpolated from the lower index so
    // both triangles sharing the edge get the same point.
    fn split_edge(edge_split: &mut HashMap<(u32, u32), u32>, splits: &mut Vec<Vertex>, src: &[Vertex], dist: &[f32], a: u32, b: u32) -> u32 {
        let key = (a.min(b), a.max(b));
        *edge_split.entry(key).or_insert_with(|| {
            let (p, q) = key;
            let (dp, dq) = (dist[p as usize], dist[q as usize]);
            let t = if (dp - dq).abs() > 1e-20 { (dp / (dp - dq)).clamp(0.0, 1.0) } else { 0.5 };
            splits.push(src[p as usize].lerp(&src[q as usize], t));
            splits.len() as u32 - 1
        })
    }

    for (si, s) in mesh.surfaces.iter().enumerate() {
        for t in s.indices.as_chunks::<3>().0 {
            let (a, b, c) = (t[0], t[1], t[2]);
            let (sa, sb, sc) = (above[a as usize], above[b as usize], above[c as usize]);
            if sa == sb && sb == sc {
                let side = if sa { &mut hi } else { &mut lo };
                let tri = [side.source(src, a), side.source(src, b), side.source(src, c)];
                side.mesh.surfaces[si].indices.extend_from_slice(&tri);
                continue;
            }
            cut_per_surface[si] += 1;
            // Rotate so the lone vertex comes first (winding kept).
            let (l, p, q) = if sa != sb && sa != sc {
                (a, b, c)
            } else if sb != sa && sb != sc {
                (b, c, a)
            } else {
                (c, a, b)
            };
            let lone_above = above[l as usize];
            let x = split_edge(&mut edge_split, &mut splits, src, &dist, l, p);
            let y = split_edge(&mut edge_split, &mut splits, src, &dist, l, q);
            let (lone, other) = if lone_above { (&mut hi, &mut lo) } else { (&mut lo, &mut hi) };
            let emit = |side: &mut Side, vs: [V; 3]| {
                let idx = vs.map(|v| match v {
                    V::Src(i) => side.source(src, i),
                    V::Split(k) => side.split_vertex(&splits, k),
                });
                let pos = idx.map(|i| side.mesh.vertices[i as usize].position);
                // Slivers from vertices on the plane add nothing.
                if (pos[1] - pos[0]).cross(pos[2] - pos[0]).length_squared() > 1e-16 {
                    side.mesh.surfaces[si].indices.extend_from_slice(&idx);
                }
            };
            emit(lone, [V::Src(l), V::Split(x), V::Split(y)]);
            emit(other, [V::Split(x), V::Src(p), V::Src(q)]);
            emit(other, [V::Split(x), V::Src(q), V::Split(y)]);
            // Above piece boundary: (L, X, Y) has X → Y; (X, Q, Y) has Y → X.
            segments.push(if lone_above { (x, y) } else { (y, x) });
        }
    }

    if let Some(style) = &opts.cap {
        let material = style.material.unwrap_or_else(|| {
            let best = cut_per_surface.iter().enumerate().max_by_key(|(_, n)| **n).map_or(0, |(i, _)| i);
            mesh.surfaces.get(best).map_or(0, |s| s.material)
        });
        let positions: Vec<Vec3> = splits.iter().map(|v| v.position).collect();
        let caps = cap::build(&positions, &segments, plane, opts.weld, opts.close_gap);
        result.loops = caps.loops;
        result.open_chains = caps.open_chains;
        result.cap_triangles = caps.triangles.len();
        result.faces = cap_faces(&positions, &caps.triangles);
        add_cap(&mut hi.mesh, &caps.triangles, &splits, plane, -plane.normal, material, &style.uv, opts.front);
        add_cap(&mut lo.mesh, &caps.triangles, &splits, plane, plane.normal, material, &style.uv, opts.front);
    }

    for side in [&mut hi, &mut lo] {
        side.mesh.surfaces.retain(|s| !s.indices.is_empty());
    }
    result.above = Some(hi.mesh).filter(|m| !m.is_empty());
    result.below = Some(lo.mesh).filter(|m| !m.is_empty());
    result
}

/// Connected regions of the cap triangles (sharing a split vertex) with
/// their area-weighted centroids.
fn cap_faces(positions: &[Vec3], tris: &[[u32; 3]]) -> Vec<CutFace> {
    let mut parent: HashMap<u32, u32> = HashMap::new();
    fn find(parent: &mut HashMap<u32, u32>, x: u32) -> u32 {
        let p = *parent.entry(x).or_insert(x);
        if p == x {
            return x;
        }
        let r = find(parent, p);
        parent.insert(x, r);
        r
    }
    for t in tris {
        let a = find(&mut parent, t[0]);
        for &v in &t[1..] {
            let b = find(&mut parent, v);
            if a != b {
                parent.insert(b, a);
            }
        }
    }
    let mut regions: Vec<(u32, Vec3, f32)> = Vec::new();
    for t in tris {
        let root = find(&mut parent, t[0]);
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let area = (b - a).cross(c - a).length() * 0.5;
        let centre = (a + b + c) / 3.0;
        match regions.iter_mut().find(|r| r.0 == root) {
            Some(r) => {
                r.1 += centre * area;
                r.2 += area;
            }
            None => regions.push((root, centre * area, area)),
        }
    }
    regions.into_iter().filter(|r| r.2 > 0.0).map(|(_, p, a)| CutFace { point: p / a, area: a }).collect()
}

/// Appends cap triangles (split vertex ids) facing `facing` to `mesh`.
#[allow(clippy::too_many_arguments)]
fn add_cap(mesh: &mut CutMesh, tris: &[[u32; 3]], splits: &[Vertex], plane: &Plane, facing: Vec3, material: u32, uv: &CapUv, front: FrontFace) {
    if tris.is_empty() {
        return;
    }
    let (u_axis, _) = plane.basis();
    let tangent = u_axis.extend(1.0);
    let mut local: HashMap<u32, u32> = HashMap::new();
    let mut indices = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        let mut idx = [0u32; 3];
        for (k, &s) in t.iter().enumerate() {
            idx[k] = *local.entry(s).or_insert_with(|| {
                let b = &splits[s as usize];
                // The light-map UV of the cut edge carries on inwards; the
                // vertex colour (baked shading of the outer surface) does not.
                mesh.vertices.push(Vertex {
                    position: b.position,
                    normal: facing,
                    tangent,
                    uv0: uv.uv(b.position, plane.normal, b.uv0),
                    uv1: b.uv1,
                    color: Vec4::ONE,
                });
                mesh.vertices.len() as u32 - 1
            });
        }
        let [a, b, c] = idx.map(|i| mesh.vertices[i as usize].position);
        let ccw_normal = (b - a).cross(c - a);
        let front_normal = match front {
            FrontFace::Ccw => ccw_normal,
            FrontFace::Cw => -ccw_normal,
        };
        if front_normal.dot(facing) < 0.0 {
            idx.swap(1, 2);
        }
        indices.extend_from_slice(&idx);
    }
    mesh.surface_mut(material).indices.extend(indices);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed axis-aligned box (clockwise front faces, like WMB4).
    pub(crate) fn cube(half: f32) -> CutMesh {
        let mut m = CutMesh::default();
        let mut idx = Vec::new();
        // 6 faces, 4 vertices each, outward normals.
        let faces: [(Vec3, Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        ];
        for (n, u, v) in faces {
            let base = m.vertices.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = (n + u * su + v * sv) * half;
                m.vertices.push(Vertex { position: p, normal: n, uv0: Vec2::new(su, sv), ..Default::default() });
            }
            // Quad (0,1,2,3) is counter-clockwise seen from outside when
            // u × v = n; WMB is clockwise, so emit (0,2,1), (0,3,2).
            let ccw = u.cross(v).dot(n) > 0.0;
            let q = if ccw { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
            idx.extend(q.iter().map(|k| base + k));
        }
        m.surfaces.push(Surface { material: 0, indices: idx });
        m
    }

    /// Every edge of a closed mesh appears once in each direction (by position).
    pub(crate) fn closed(m: &CutMesh) -> bool {
        let key = |p: Vec3| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64, (p.z * 1e4).round() as i64);
        type Key = (i64, i64, i64);
        let mut edges: HashMap<(Key, Key), i32> = HashMap::new();
        for s in &m.surfaces {
            for t in s.indices.as_chunks::<3>().0 {
                for k in 0..3 {
                    let a = key(m.vertices[t[k] as usize].position);
                    let b = key(m.vertices[t[(k + 1) % 3] as usize].position);
                    if a == b {
                        continue;
                    }
                    *edges.entry((a, b)).or_default() += 1;
                    *edges.entry((b, a)).or_default() -= 1;
                }
            }
        }
        let bad: Vec<_> = edges.iter().filter(|(_, &v)| v != 0).collect();
        if !bad.is_empty() {
            println!("unmatched edges: {:?}", &bad[..bad.len().min(8)]);
        }
        bad.is_empty()
    }

    #[test]
    fn cube_is_closed() {
        let c = cube(1.0);
        assert!(closed(&c));
        assert!((c.volume(FrontFace::Cw) - 8.0).abs() < 1e-4, "{}", c.volume(FrontFace::Cw));
    }

    #[test]
    fn slices_a_cube_into_two_closed_halves() {
        let c = cube(1.0);
        let plane = Plane::from_point_normal(Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.3, 1.0, 0.2));
        let opts = SliceOptions { cap: Some(CapStyle { material: Some(7), uv: CapUv::Boundary }), ..Default::default() };
        let r = slice(&c, &plane, &opts);
        assert!(r.is_cut());
        assert_eq!(r.loops, 1);
        assert_eq!(r.open_chains, 0);
        // One cut face on the plane.
        assert_eq!(r.faces.len(), 1);
        assert!(plane.distance(r.faces[0].point).abs() < 1e-4 && r.faces[0].area > 4.0);
        let (a, b) = (r.above.unwrap(), r.below.unwrap());
        assert!(closed(&a) && closed(&b));
        let (va, vb) = (a.volume(FrontFace::Cw), b.volume(FrontFace::Cw));
        assert!(va > 0.0 && vb > 0.0, "{va} {vb}");
        assert!((va + vb - 8.0).abs() < 1e-3, "{va} + {vb}");
        // Every vertex of each piece is on its side of the plane.
        assert!(a.vertices.iter().all(|v| plane.distance(v.position) >= -1e-4));
        assert!(b.vertices.iter().all(|v| plane.distance(v.position) <= 1e-4));
        // The caps use material 7 and face away from each piece.
        let cap = a.surfaces.iter().find(|s| s.material == 7).unwrap();
        for t in cap.indices.as_chunks::<3>().0 {
            assert!(a.vertices[t[0] as usize].normal.dot(plane.normal) < -0.99);
        }
    }

    #[test]
    fn pieces_can_be_cut_again() {
        let c = cube(1.0);
        let opts = SliceOptions::default();
        let r = slice(&c, &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), &opts);
        let top = r.above.unwrap();
        let r2 = slice(&top, &Plane::from_point_normal(Vec3::new(0.2, 0.0, 0.0), Vec3::new(1.0, 0.2, 0.4)), &opts);
        assert!(r2.is_cut());
        let (a, b) = (r2.above.unwrap(), r2.below.unwrap());
        assert!(closed(&a) && closed(&b));
        assert!((a.volume(FrontFace::Cw) + b.volume(FrontFace::Cw) - 4.0).abs() < 1e-3);
    }

    #[test]
    fn plane_through_vertices_and_misses() {
        let c = cube(1.0);
        let opts = SliceOptions::default();
        // Exactly through four vertices (diagonal plane).
        let r = slice(&c, &Plane::from_point_normal(Vec3::ZERO, Vec3::new(1.0, 1.0, 0.0)), &opts);
        let (a, b) = (r.above.unwrap(), r.below.unwrap());
        assert!(closed(&a) && closed(&b), "loops {} open {}", r.loops, r.open_chains);
        assert!((a.volume(FrontFace::Cw) - 4.0).abs() < 1e-3);
        // A plane that misses keeps the mesh on one side.
        let r = slice(&c, &Plane::from_point_normal(Vec3::new(0.0, 5.0, 0.0), Vec3::Y), &opts);
        assert!(r.above.is_none() && r.below.is_some() && !r.is_cut());
    }

    #[test]
    fn ring_cross_section_has_a_hole() {
        // A thick square ring (outer box minus inner box): the cap must be
        // an annulus (the inner loop is a hole).
        let mut m = cube(2.0);
        let mut inner = cube(1.0);
        // Inner box faces point inwards: flip its winding.
        for s in &mut inner.surfaces {
            for t in s.indices.as_chunks_mut::<3>().0 {
                t.swap(1, 2);
            }
        }
        let base = m.vertices.len() as u32;
        m.vertices.extend(inner.vertices.iter().copied());
        m.surfaces[0].indices.extend(inner.surfaces[0].indices.iter().map(|i| i + base));
        assert!(closed(&m));
        let r = slice(&m, &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), &SliceOptions::default());
        assert_eq!(r.loops, 2);
        let (a, b) = (r.above.unwrap(), r.below.unwrap());
        println!("cap tris {} vol {} {}", r.cap_triangles, a.volume(FrontFace::Cw), b.volume(FrontFace::Cw));
        assert!(closed(&a) && closed(&b));
        // (4³ - 2³) / 2 each.
        assert!((a.volume(FrontFace::Cw) - 28.0).abs() < 1e-3, "{}", a.volume(FrontFace::Cw));
    }

    #[test]
    fn atlas_uvs() {
        let views = [
            AtlasView { rect: [0.0, 0.0, 1.0, 0.5], u_axis: 2, v_axis: 1, flip_u: false, flip_v: true },
            AtlasView { rect: [0.5, 0.5, 1.0, 1.0], u_axis: 0, v_axis: 2, flip_u: false, flip_v: false },
            AtlasView { rect: [0.0, 0.5, 0.5, 1.0], u_axis: 0, v_axis: 1, flip_u: false, flip_v: true },
        ];
        let uv = CapUv::BoxAtlas { min: Vec3::splat(-1.0), max: Vec3::splat(1.0), views };
        // A horizontal cut (normal Y) uses view 1.
        let t = uv.uv(Vec3::new(1.0, 0.0, -1.0), Vec3::Y, Vec2::ZERO);
        assert_eq!(t, Vec2::new(1.0, 0.5));
        // A cut across X uses view 0 with v flipped.
        let t = uv.uv(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.9, 0.1, 0.0), Vec2::ZERO);
        assert_eq!(t, Vec2::new(0.5, 0.0));
    }

    #[test]
    fn local_planes() {
        let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.7), Vec3::new(3.0, 1.0, -2.0));
        let world = Plane::from_point_normal(Vec3::new(3.0, 1.5, -2.0), Vec3::new(0.2, 1.0, 0.1));
        let local = world.to_local(m);
        for p in [Vec3::new(0.3, 0.2, 0.1), Vec3::new(-1.0, 2.0, 0.5)] {
            assert!((local.distance(p) - world.distance(m.transform_point3(p))).abs() < 1e-4);
        }
    }
}
