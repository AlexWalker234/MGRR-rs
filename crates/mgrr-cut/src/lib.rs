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
//! This crate is the geometric part, following the exe's `MeshCut`
//! (docs/blademode.md "Slicing"; its job staging, work heaps, 16-bit
//! sub-batches and threads are not reproduced):
//!
//! * [`slice`] splits a triangle mesh by a [`Plane`] into the part above
//!   (normal side) and below, interpolating every vertex attribute on the
//!   cut edges (`0x00970120`, `0x009702E0`, `0x0096F200`);
//! * the cut segments are linked into loops, a loop inside another becomes
//!   its hole, and each outer loop is ear-clipped into a cap that closes
//!   both pieces, facing away from each piece ([`cap`], `0x0097EAA0` ..
//!   `0x0097F600`);
//! * cap UVs come from the model's cut-surface views ([`CapUv::Views`],
//!   `0x0097C5A0` / `0x0097CAD0`), the inferred `css` box atlas
//!   ([`CapUv::BoxAtlas`]) or the surface's own coordinates
//!   ([`CapUv::Boundary`]);
//! * pieces are again [`CutMesh`]es in the same (object) space, so they can be
//!   cut again any number of times.
//!
//! Pure Rust, no I/O; `wmb` builds meshes from `mgrr-formats` WMB4 batches.

pub mod box_states;
pub mod cap;
pub mod ctrl;
pub mod cutter;
pub mod jobs;
pub mod permit;
pub mod render_cut;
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
    /// Skinned vertices (WMB element 0x30): four bone indices (into the
    /// batch's bone set) and their weights in 1/255 (all 0: unskinned).
    pub bones: [u8; 4],
    pub weights: [u8; 4],
}

impl Default for Vertex {
    fn default() -> Self {
        Vertex { position: Vec3::ZERO, normal: Vec3::Y, tangent: Vec4::new(1.0, 0.0, 0.0, 1.0), uv0: Vec2::ZERO, uv1: Vec2::ZERO, color: Vec4::ONE, bones: [0; 4], weights: [0; 4] }
    }
}

impl Vertex {
    /// Attributes interpolated at `t` from `self` (0) to `o` (1); directions
    /// are renormalised, the bitangent sign is `self`'s.
    ///
    /// Original: 0x0097DD90 (MeshCut per-element split-point interpolation:
    /// position, normal 0x0097D690, tangent 0x0097DA70, skin 0x0097AED0,
    /// UV 0x0097B3B0, RGBA8 colour 0x0097B450)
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
            ..skin_lerp(self, o, t)
        }
    }
}

/// `1/255` as the exe's single constant (`0.003921569`).
const BYTE: f32 = 0.003_921_569;

/// The skin of a split point (`0x0097DD90`, element 0x30): the bones and
/// weights of `a` and `b` merged at `t`, as a [`Vertex`] carrying only them.
///
/// Original: 0x0097AED0 (MeshCut skin weights at a split point)
///
/// `a`'s non-zero weights (byte / 255) × (1 − t), then `b`'s × t, each
/// added to `a`'s entry of the same bone or appended (a weight of 0 after
/// the factor is left out); the four largest are kept (the first of equal
/// ones, none under 1/255), normalised to their sum, and written smallest
/// first: each weight byte truncated from w × 255, the last (the largest)
/// getting what is left of 255. When nothing is left the remaining entries
/// are not written in the exe; here they are 0. (At t = 1 the exe also
/// reads stale entries for `a`'s bones; here they are simply absent.)
pub fn skin_lerp(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
    let mut list: Vec<(u8, f32)> = Vec::with_capacity(8);
    for k in 0..4 {
        if a.weights[k] != 0 {
            let w = (1.0 - t) * (a.weights[k] as f32 * BYTE);
            if w > 0.0 {
                list.push((a.bones[k], w));
            }
        }
    }
    let from_a = list.len();
    for k in 0..4 {
        if b.weights[k] != 0 {
            let w = b.weights[k] as f32 * BYTE * t;
            if w > 0.0 {
                match list[..from_a].iter_mut().find(|e| e.0 == b.bones[k]) {
                    Some(e) => e.1 += w,
                    None => list.push((b.bones[k], w)),
                }
            }
        }
    }
    // The four largest, largest first.
    let mut taken = [false; 8];
    let mut top: Vec<(u8, f32)> = Vec::with_capacity(4);
    let mut sum = 0.0;
    for _ in 0..list.len().min(4) {
        let mut best: Option<usize> = None;
        let mut bw = f32::MIN;
        for (i, e) in list.iter().enumerate() {
            if !taken[i] && bw < e.1 {
                bw = e.1;
                best = Some(i);
            }
        }
        let Some(i) = best else { continue };
        if list[i].1 < BYTE {
            break;
        }
        taken[i] = true;
        top.push(list[i]);
        sum += list[i].1;
    }
    let mut out = Vertex { bones: [0; 4], weights: [0; 4], ..Vertex::default() };
    let n = top.len();
    let inv = 1.0 / sum;
    let mut left: i32 = 255;
    for i in 0..n {
        if left < 1 {
            break;
        }
        // Smallest first: entry i is the (n − 1 − i)-th largest.
        let (bone, w) = top[n - 1 - i];
        let byte = if i == n - 1 { left } else { ((w * inv * 255.0) as i32) & 0xFF };
        out.weights[i] = byte as u8;
        out.bones[i] = bone;
        left -= byte;
    }
    out
}

/// Triangles drawn with one material (index into the model's materials).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    pub material: u32,
    /// Triangle list into [`CutMesh::vertices`].
    pub indices: Vec<u32>,
    /// Per triangle: the cut data's cluster it belongs to
    /// ([`wmb::CutData::clusters`], [`NO_CLUSTER`] = none); empty when the
    /// mesh is not tagged.
    pub clusters: Vec<u32>,
}

/// [`Surface::clusters`] of a triangle in no cluster.
pub const NO_CLUSTER: u32 = u32::MAX;

impl Surface {
    /// The cluster of triangle `t` (`None`: untagged or in none).
    pub fn cluster(&self, t: usize) -> Option<u32> {
        if self.clusters.len() * 3 != self.indices.len() {
            return None;
        }
        self.clusters.get(t).copied().filter(|&c| c != NO_CLUSTER)
    }

    /// Appends a triangle with its cluster (keeps the tags in step: a
    /// tagged surface stays tagged, an untagged one gets tags once one is
    /// given).
    pub fn push(&mut self, tri: [u32; 3], cluster: Option<u32>) {
        let tagged = self.clusters.len() * 3 == self.indices.len() && (!self.clusters.is_empty() || cluster.is_some());
        if tagged {
            self.clusters.push(cluster.unwrap_or(NO_CLUSTER));
        } else if cluster.is_some() && self.clusters.is_empty() {
            self.clusters = vec![NO_CLUSTER; self.indices.len() / 3];
            self.clusters.push(cluster.unwrap());
        }
        self.indices.extend_from_slice(&tri);
    }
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
                self.surfaces.push(Surface { material, ..Surface::default() });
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

    /// Appends `other`'s vertices and triangles (cluster tags kept).
    pub fn append(&mut self, other: &CutMesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        for s in &other.surfaces {
            let d = self.surface_mut(s.material);
            for (k, t) in s.indices.as_chunks::<3>().0.iter().enumerate() {
                d.push(t.map(|i| base + i), s.cluster(k));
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
    /// The model's cut-surface views (WMB cut data table 2,
    /// [`wmb::CutData::view_sets`]): each cap picks one ([`pick_view`]).
    Views(Vec<wmb::CssView>),
}

impl CapUv {
    /// UV of cap point `p` for a cut plane with (object space) `normal`;
    /// `boundary` = the interpolated UV of the cut edge at `p`.
    pub fn uv(&self, p: Vec3, normal: Vec3, boundary: Vec2) -> Vec2 {
        match self {
            CapUv::Boundary => boundary,
            CapUv::Views(views) => pick_view(views, p, Some(normal)).map_or(boundary, |v| v.uv(p)),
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
    /// The cut data's cap groups ([`wmb::CutData::cap_groups`]): with them
    /// the caps follow the exe (per group, its cap mesh's view set, none
    /// without one); without them every segment is one group (no limit)
    /// drawn with `uv` (*inferred*: meshes without cut data).
    pub groups: Option<std::sync::Arc<wmb::CapGroups>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceOptions {
    pub front: FrontFace,
    /// Cut faces (none = open pieces).
    pub cap: Option<CapStyle>,
    /// The cutter's frame in the mesh's space ([`cap::Frame`]); `None`:
    /// [`cap::Frame::of_plane`].
    pub frame: Option<cap::Frame>,
}

impl Default for SliceOptions {
    fn default() -> Self {
        SliceOptions { front: FrontFace::Cw, cap: Some(CapStyle { material: None, uv: CapUv::Boundary, groups: None }), frame: None }
    }
}

/// Result of [`slice`].
#[derive(Debug, Clone, Default)]
pub struct SliceResult {
    /// The piece on the normal side (`distance ≥ 0`).
    pub above: Option<CutMesh>,
    pub below: Option<CutMesh>,
    /// The uncut clusters (their cut group in state 3), whole, one mesh per
    /// piece model ([`wmb::CapGroups::uncut_models`]): the exe's piece of
    /// side 3, its own model apart from the above / below pieces.
    pub whole: Vec<CutMesh>,
    /// Loops kept (outer loops and holes, [`cap::build`], all groups).
    pub loops: usize,
    /// Why every cap of a group was dropped ([`cap::Caps::dropped`]; the
    /// first group that dropped).
    pub caps_dropped: Option<&'static str>,
    /// Cap groups with segments, and those of them left without caps
    /// because their cap mesh has no view set (`0x009814C0`).
    pub cap_groups: usize,
    pub groups_without_views: usize,
    pub cap_triangles: usize,
    /// The cut faces: one per cap, as the exe's
    /// cut-face records (`0x00A1C5B0` reads a point and a normal per face,
    /// face `+0x00` / `+0x10`). The above piece's face looks along
    /// −normal, the below piece's along +normal.
    pub faces: Vec<CutFace>,
}

/// One cut face (a cap) in the mesh's space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutFace {
    /// The centre of the cap's bounds in the plane frame (`0x00977C00`).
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
    /// Original: 0x00975080 (per part: one output record for state 0/1/3, an
    /// above and a below record for state 2), 0x00974640 / 0x00974790 /
    /// 0x00974E50 / 0x00976B00 / 0x00976BE0 (work and output buffer
    /// allocation; the port grows `Vec`s instead).
    fn new(n: usize, surfaces: &[Surface]) -> Side {
        Side {
            mesh: CutMesh { vertices: Vec::new(), surfaces: surfaces.iter().map(|s| Surface { material: s.material, ..Surface::default() }).collect() },
            remap: vec![u32::MAX; n],
            split: Vec::new(),
        }
    }

    /// Original: 0x00975960 (vertex remap: a source vertex is copied into the
    /// side once, the remap slot starts at -1), 0x009710A0 / 0x00971BB0
    /// (copy of the indexed vertex attributes).
    fn source(&mut self, src: &[Vertex], i: u32) -> u32 {
        let r = &mut self.remap[i as usize];
        if *r == u32::MAX {
            *r = self.mesh.vertices.len() as u32;
            self.mesh.vertices.push(src[i as usize]);
        }
        *r
    }

    /// Original: 0x009707E0 / 0x00971440 (split vertices interpolated from
    /// their two corners and appended to the side; the bounds it grows are
    /// [`CutMesh::bounds`]).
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

/// `DAT_01646D90`: distance within which a vertex does not decide whether
/// the plane cuts (`0x00970120`), and the edge-crossing denominator floor
/// (`0x009702E0`).
pub const PLANE_EPS: f32 = 1e-5;

/// Splits `mesh` by `plane` into pieces with caps (see the crate docs).
///
/// Original: 0x00970120 (MeshCut vertex sides), 0x009702E0 / 0x0097A8D0
/// (edge crossings), 0x0096F200 / 0x0096F360 (triangle split), 0x0097DF20
/// (split points), 0x009814C0 (cap groups), 0x00975200 (edge side
/// classification), 0x0097E0F0 / 0x0097E150 (side/cap builder dispatch),
/// 0x00976C70 / 0x00975AE0 (per-part index lists), 0x00979C70 /
/// 0x0097BD80 / 0x009796D0 / 0x00976640 / 0x0097A2B0 (side and cap
/// cluster records; Vec-backed here, so no capacity warnings),
/// 0x00A1B1F0 (runs the cap groups; its failure cleanup of the piece
/// object is not ported).
///
/// * A vertex is on the normal side ("above", side 0) when its distance is
///   > 0; on the plane or below it is side 1. The plane cuts only when some
///   vertex is farther than [`PLANE_EPS`] on each side; otherwise the whole
///   mesh is one piece (above when nothing is below, also when every vertex
///   is within the epsilon). With cut data the exe decides that case on the
///   cut parts: a box whose parts all lie within the epsilon ends in state
///   3 and leaves its group at 3 ([`wmb::CutData::box_state`]), so with no
///   other group in state 2 the object stays whole (`none_cut`); without
///   cut data the mesh-level rule is *inferred*. Clusters whose group is
///   not in state 2 stay whole in [`SliceResult::whole`].
/// * Every split triangle makes its own split points (a record of the two
///   corners and t per crossing edge, `0x0097DF20`; the two triangles of an
///   edge do not share one): for the edge from corner a to the next corner
///   b, t = −d_a / (d_b − d_a), t = 0 when |d_b − d_a| < 1e-5, clamped to
///   0..1, every attribute interpolated ([`Vertex::lerp`], skin weights by
///   [`skin_lerp`]).
/// * Each split triangle is walked corner by corner: a corner joins the
///   current side's polygon, a crossing edge adds its point to both and
///   switches sides; a 3-gon is one triangle, a 4-gon two (0, 1, 2) /
///   (0, 2, 3). Degenerate triangles are kept as in the exe. The pieces'
///   triangles keep their cluster.
/// * Caps: per cap group ([`CapStyle::groups`]) the segments of its
///   clusters' triangles ([`cap::build`] with the 16-loop limit), drawn
///   with its cap mesh's view set; a group whose cap mesh has no view set
///   gets no caps (`0x009814C0` makes no cap work for it), nor do
///   triangles in no group.
pub fn slice(mesh: &CutMesh, plane: &Plane, opts: &SliceOptions) -> SliceResult {
    let src = &mesh.vertices;
    let dist: Vec<f32> = src.iter().map(|v| plane.distance(v.position)).collect();
    let above: Vec<bool> = dist.iter().map(|&d| d > 0.0).collect();
    let mut result = SliceResult::default();
    let groups = opts.cap.as_ref().and_then(|c| c.groups.as_deref());
    if groups.is_some_and(|g| g.none_cut) {
        // 0x00A1B2B0: no cut group in state 2, the render cut is abandoned.
        result.above = Some(mesh.clone());
        return result;
    }
    // Clusters left uncut (their cut group is not in state 2) stay whole in
    // a piece of side 3 (0x00974F40, 0x00976060), their own model
    // (`CapGroups::uncut_models`).
    let uncut_model: Vec<Option<u32>> = groups.filter(|g| g.cluster_uncut.contains(&true)).map(|g| g.uncut_models()).unwrap_or_default();
    let mut whole: Vec<Side> = Vec::new();
    let (pos, neg) = dist.iter().filter(|d| d.abs() > PLANE_EPS).fold((0, 0), |(p, n), &d| if d <= 0.0 { (p, n + 1) } else { (p + 1, n) });
    if uncut_model.is_empty() {
        if neg == 0 {
            result.above = Some(mesh.clone());
            return result;
        }
        if pos == 0 {
            result.below = Some(mesh.clone());
            return result;
        }
    }

    let mut hi = Side::new(src.len(), &mesh.surfaces);
    let mut lo = Side::new(src.len(), &mesh.surfaces);
    let mut splits: Vec<Vertex> = Vec::new();
    // The cut segment of every split triangle, with the triangle's cluster.
    let mut segments: Vec<((u32, u32), Option<u32>)> = Vec::new();
    let mut cut_per_surface = vec![0usize; mesh.surfaces.len()];

    // 0x009702E0: the split point of edge a → b.
    let split_edge = |splits: &mut Vec<Vertex>, a: u32, b: u32| -> u32 {
        let (da, db) = (dist[a as usize], dist[b as usize]);
        let den = db - da;
        let t = if den.abs() < PLANE_EPS { 0.0 } else { (-da / den).clamp(0.0, 1.0) };
        splits.push(src[a as usize].lerp(&src[b as usize], t));
        splits.len() as u32 - 1
    };

    for (si, s) in mesh.surfaces.iter().enumerate() {
        for (ti, t) in s.indices.as_chunks::<3>().0.iter().enumerate() {
            let cluster = s.cluster(ti);
            let side = |i: u32| above[i as usize];
            if let Some(m) = cluster.and_then(|c| uncut_model.get(c as usize).copied().flatten()) {
                while whole.len() <= m as usize {
                    whole.push(Side::new(src.len(), &mesh.surfaces));
                }
                let piece = &mut whole[m as usize];
                let tri = t.map(|i| piece.source(src, i));
                piece.mesh.surfaces[si].push(tri, cluster);
                continue;
            }
            if side(t[0]) == side(t[1]) && side(t[1]) == side(t[2]) {
                let piece = if side(t[0]) { &mut hi } else { &mut lo };
                let tri = t.map(|i| piece.source(src, i));
                piece.mesh.surfaces[si].push(tri, cluster);
                continue;
            }
            cut_per_surface[si] += 1;
            // 0x0096F200: polygon per side (index 0 = above).
            let mut poly: [Vec<V>; 2] = [Vec::new(), Vec::new()];
            let mut cur = usize::from(!side(t[0]));
            let mut seg: Vec<u32> = Vec::new();
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                poly[cur].push(V::Src(a));
                if side(a) != side(b) {
                    let x = split_edge(&mut splits, a, b);
                    seg.push(x);
                    poly[cur].push(V::Split(x));
                    cur ^= 1;
                    poly[cur].push(V::Split(x));
                }
            }
            if let [x, y] = seg[..] {
                segments.push(((x, y), cluster));
            }
            // 0x0096F360: 3 → one triangle, 4 → (0, 1, 2), (0, 2, 3).
            for (k, piece) in [&mut hi, &mut lo].into_iter().enumerate() {
                let idx: Vec<u32> = poly[k]
                    .iter()
                    .map(|v| match *v {
                        V::Src(i) => piece.source(src, i),
                        V::Split(x) => piece.split_vertex(&splits, x),
                    })
                    .collect();
                // 0x00971120: the side's triangles, indices offset by the
                // side's vertex base.
                let out = &mut piece.mesh.surfaces[si];
                match idx.len() {
                    3 => out.push([idx[0], idx[1], idx[2]], cluster),
                    4 => {
                        out.push([idx[0], idx[1], idx[2]], cluster);
                        out.push([idx[0], idx[2], idx[3]], cluster);
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(style) = &opts.cap {
        let material = style.material.unwrap_or_else(|| {
            let best = cut_per_surface.iter().enumerate().max_by_key(|(_, n)| **n).map_or(0, |(i, _)| i);
            mesh.surfaces.get(best).map_or(0, |s| s.material)
        });
        let positions: Vec<Vec3> = splits.iter().map(|v| v.position).collect();
        let frame = opts.frame.unwrap_or_else(|| cap::Frame::of_plane(plane));
        // The segments per cap group, in group order (`0x00A1B1F0` runs the
        // cap meshes and their groups in order).
        let mut by_group: std::collections::BTreeMap<Option<u32>, Vec<(u32, u32)>> = std::collections::BTreeMap::new();
        for &(sg, cluster) in &segments {
            match &style.groups {
                None => by_group.entry(None).or_default().push(sg),
                Some(g) => {
                    if let Some(gi) = cluster.and_then(|c| g.group_of(c)) {
                        by_group.entry(Some(gi)).or_default().push(sg);
                    }
                }
            }
        }
        for (gi, segs) in by_group {
            result.cap_groups += 1;
            let (uv, limit, tag) = match (gi, &style.groups) {
                (Some(gi), Some(g)) => {
                    let group = &g.groups[gi as usize];
                    let Some(views) = g.views(gi) else {
                        result.groups_without_views += 1;
                        continue;
                    };
                    // Each cap becomes a new cluster of the piece's cap mesh
                    // (0x0097A2B0: the view's material, the cap mesh's bone
                    // set, no source cluster) appended to the same list
                    // after the list's clusters (0x00976640, 0x00975AE0).
                    // The port keeps the original cut data: the caps are
                    // tagged with a cluster of this list, which re-cuts
                    // them in the same cap group.
                    let tag = group.clusters.iter().map(|&c| c as u32).find(|&c| g.group_of(c) == Some(gi));
                    (CapUv::Views(views.to_vec()), Some(cap::MAX_LOOPS), tag)
                }
                _ => (style.uv.clone(), None, None),
            };
            let caps = cap::build(&positions, &segs, &frame, limit);
            result.loops += caps.loops;
            if result.caps_dropped.is_none() {
                result.caps_dropped = caps.dropped;
            }
            result.cap_triangles += caps.triangle_count();
            for c in &caps.caps {
                let look = CapLook::new(&c.triangles, &positions, material, &uv);
                if let Some(face) = cut_face(&positions, c, plane, &frame) {
                    result.faces.push(face);
                }
                let cap = CapOut { tris: &c.triangles, look: &look, uv: &uv, cluster: tag };
                add_cap(&mut hi.mesh, &cap, &splits, plane, -plane.normal, opts.front);
                add_cap(&mut lo.mesh, &cap, &splits, plane, plane.normal, opts.front);
            }
        }
    }

    for side in [&mut hi, &mut lo].into_iter().chain(whole.iter_mut()) {
        side.mesh.surfaces.retain(|s| !s.indices.is_empty());
    }
    result.whole = whole.into_iter().map(|s| s.mesh).filter(|m| !m.is_empty()).collect();
    result.above = Some(hi.mesh).filter(|m| !m.is_empty());
    result.below = Some(lo.mesh).filter(|m| !m.is_empty());
    result
}

/// A cap's cut face: the centre of its loop's bounds in the cut frame
/// (`0x00977C00`), its area.
fn cut_face(positions: &[Vec3], c: &cap::Cap, plane: &Plane, frame: &cap::Frame) -> Option<CutFace> {
    let area: f32 = c
        .triangles
        .iter()
        .map(|t| {
            let [a, b, d] = t.map(|i| positions[i as usize]);
            (b - a).cross(d - a).length() * 0.5
        })
        .sum();
    if area <= 0.0 {
        return None;
    }
    Some(CutFace { point: frame.point((c.min + c.max) * 0.5, plane), area })
}

/// The material and view of one cap.
struct CapLook {
    material: u32,
    view: Option<wmb::CssView>,
}

impl CapLook {
    /// `0x0097FBB0`: with [`CapUv::Views`], the cap's normal (`0x0097F830`)
    /// and the centre of its bounds pick the view (`0x0097C5A0`), whose
    /// material draws it (0xFF: the style's).
    fn new(tris: &[[u32; 3]], positions: &[Vec3], material: u32, uv: &CapUv) -> CapLook {
        let CapUv::Views(views) = uv else { return CapLook { material, view: None } };
        let normal = cap_normal(tris, positions);
        let pts = tris.iter().flatten().map(|&i| positions[i as usize]);
        let (lo, hi) = pts.fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let view = pick_view(views, (lo + hi) * 0.5, normal);
        let material = match view {
            Some(v) if v.material != 0xFF => v.material as u32,
            _ => material,
        };
        CapLook { material, view }
    }
}

/// `0x0097F830`: Σ e₂ × e₁ over the cap triangles (edges from the first
/// corner, normalised; both longer than the point epsilon and not
/// parallel), normalised; `None` when the sum is under 1e-8.
fn cap_normal(tris: &[[u32; 3]], positions: &[Vec3]) -> Option<Vec3> {
    let mut sum = Vec3::ZERO;
    let mut any = false;
    for t in tris {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let (e1, e2) = (b - a, c - a);
        if e1.length_squared() > cap::POINT_EPS2 && e2.length_squared() > cap::POINT_EPS2 {
            let (e1, e2) = (e1.normalize(), e2.normalize());
            if e2.dot(e1).abs() < 1.0 {
                sum += e2.cross(e1);
                any = true;
            }
        }
    }
    (any && sum.length_squared() > 1e-8).then(|| sum.normalize())
}

/// `0x0097C5A0`: the view whose plane is most parallel to the cap
/// (largest |n_view · n|); within 0.017 of that, the one whose plane is
/// closest to `centre`. Without a cap normal the closest plane
/// (*inferred*: Ghidra shows that branch reading an unset normal).
pub fn pick_view(views: &[wmb::CssView], centre: Vec3, normal: Option<Vec3>) -> Option<wmb::CssView> {
    let mut best: Option<wmb::CssView> = None;
    let (mut best_dot, mut best_dist) = (f32::MIN, f32::MIN);
    for v in views {
        let dot = normal.map_or(0.0, |n| v.normal.dot(n).abs());
        if normal.is_some() && dot < best_dot {
            continue;
        }
        let dist = (v.normal.dot(centre) - v.d).abs();
        if (best_dot - dot).abs() < 0.017 && best_dist < dist {
            continue;
        }
        (best_dot, best_dist, best) = (dot, dist, Some(*v));
    }
    best
}

/// One cap's triangles (split vertex ids) and look.
struct CapOut<'a> {
    tris: &'a [[u32; 3]],
    look: &'a CapLook,
    uv: &'a CapUv,
    /// The cluster the cap triangles are tagged with: the group's first
    /// (*inferred*: the exe draws caps from the group's own buffers; the
    /// tag lets a re-cut cap join its group).
    cluster: Option<u32>,
}

/// Appends a cap facing `facing` to `mesh`.
///
/// With a view (`0x0097CB90` → `0x0097A000`, per vertex element): the
/// view's UV (`0x0097CAD0`) in both UV sets (elements 0x100 and 0x200),
/// the tangent its U axis with w = sign((n × U) · V) (`0x0097C8E0`), the
/// colour 0xFFFFFFFF, the split point's skin (element 0x30), the normal
/// `facing`. Without a view (the *inferred* atlas / boundary styles): the
/// plane's basis as tangent, the cut edge's second UV, white.
///
/// Original: 0x009768F0 (cap cluster record: vertex and index ranges taken
/// from the side's free space, fails when the cluster list is full).
fn add_cap(mesh: &mut CutMesh, cap: &CapOut, splits: &[Vertex], plane: &Plane, facing: Vec3, front: FrontFace) {
    if cap.tris.is_empty() {
        return;
    }
    let tangent = match cap.look.view {
        Some(v) => v.u_axis.extend(if facing.cross(v.u_axis).dot(v.v_axis) < 0.0 { -1.0 } else { 1.0 }),
        None => plane.basis().0.extend(1.0),
    };
    let mut local: HashMap<u32, u32> = HashMap::new();
    let mut tris = Vec::with_capacity(cap.tris.len());
    for t in cap.tris {
        let mut idx = [0u32; 3];
        for (k, &s) in t.iter().enumerate() {
            idx[k] = *local.entry(s).or_insert_with(|| {
                let b = &splits[s as usize];
                let (uv0, uv1) = match cap.look.view {
                    Some(v) => (v.uv(b.position), v.uv(b.position)),
                    None => (cap.uv.uv(b.position, plane.normal, b.uv0), b.uv1),
                };
                mesh.vertices.push(Vertex { position: b.position, normal: facing, tangent, uv0, uv1, color: Vec4::ONE, bones: b.bones, weights: b.weights });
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
        tris.push(idx);
    }
    let surface = mesh.surface_mut(cap.look.material);
    for t in tris {
        surface.push(t, cap.cluster);
    }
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
        m.surfaces.push(Surface { material: 0, indices: idx, clusters: Vec::new() });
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
        let opts = SliceOptions { cap: Some(CapStyle { material: Some(7), uv: CapUv::Boundary, groups: None }), ..Default::default() };
        let r = slice(&c, &plane, &opts);
        assert!(r.is_cut());
        assert_eq!(r.loops, 1);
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
        assert_eq!(r.loops, 1);
        assert!((a.volume(FrontFace::Cw) - 4.0).abs() < 1e-3 && (b.volume(FrontFace::Cw) - 4.0).abs() < 1e-3);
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
        // The exe's ear clipping leaves T-junctions where the hole's bridge
        // drops collinear points, so check the volumes: (4³ - 2³) / 2 each.
        assert!((a.volume(FrontFace::Cw) - 28.0).abs() < 1e-3, "{}", a.volume(FrontFace::Cw));
        assert!((b.volume(FrontFace::Cw) - 28.0).abs() < 1e-3, "{}", b.volume(FrontFace::Cw));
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

    /// 0x0096F200: a triangle whose last corner is alone splits its quad
    /// (a, b, X, Y) as (a, b, X), (a, X, Y); on-plane corners are below.
    #[test]
    fn exe_triangle_split() {
        let v = |x: f32, y: f32| Vertex { position: Vec3::new(x, y, 0.0), ..Default::default() };
        let mesh = CutMesh { vertices: vec![v(0.0, 1.0), v(1.0, 1.0), v(0.5, -1.0), v(2.0, 0.0)], surfaces: vec![Surface { material: 0, indices: vec![0, 1, 2], clusters: Vec::new() }] };
        let opts = SliceOptions { cap: None, ..Default::default() };
        let r = slice(&mesh, &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), &opts);
        let a = r.above.unwrap();
        let p: Vec<Vec3> = a.surfaces[0].indices.iter().map(|&i| a.vertices[i as usize].position).collect();
        let (x, y) = (Vec3::new(0.75, 0.0, 0.0), Vec3::new(0.25, 0.0, 0.0));
        let near = |a: Vec3, b: Vec3| a.distance(b) < 1e-5;
        assert!(near(p[0], Vec3::new(0.0, 1.0, 0.0)) && near(p[1], Vec3::new(1.0, 1.0, 0.0)) && near(p[2], x));
        assert!(near(p[3], Vec3::new(0.0, 1.0, 0.0)) && near(p[4], x) && near(p[5], y));
        // Vertex 3 (on the plane) is unused; a triangle touching the plane
        // at a corner is not cut.
        let mesh = CutMesh { vertices: vec![v(0.0, 1.0), v(1.0, 1.0), v(2.0, 0.0)], surfaces: vec![Surface { material: 0, indices: vec![0, 1, 2], clusters: Vec::new() }] };
        let r = slice(&mesh, &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), &opts);
        assert!(!r.is_cut() && r.above.is_some());
    }

    #[test]
    fn view_pick_and_uv() {
        let view = |n: Vec3, d: f32| wmb::CssView { normal: n, d, origin: Vec3::ZERO, u_axis: Vec3::X, v_axis: Vec3::Z, u_scale: 0.5, v_scale: 0.25, material: 5 };
        let views = [view(Vec3::Z, 0.0), view(Vec3::Y, 3.0), view(Vec3::Y, 1.0)];
        // Most parallel to the cap; of the equal ones the closest plane.
        let v = pick_view(&views, Vec3::new(0.0, 1.2, 0.0), Some(Vec3::NEG_Y)).unwrap();
        assert_eq!(v.d, 1.0);
        // UV: projected onto the plane, along the axes times the scales.
        assert_eq!(v.uv(Vec3::new(2.0, 7.0, 4.0)), Vec2::new(1.0, 1.0));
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

    /// 0x0097AED0: a's weights × (1 − t) and b's × t merged by bone, the
    /// largest four normalised, written smallest first with the remainder
    /// of 255 on the largest.
    #[test]
    fn skin_weights_at_a_split() {
        let a = Vertex { bones: [1, 2, 0, 0], weights: [200, 55, 0, 0], ..Default::default() };
        let b = Vertex { bones: [2, 3, 0, 0], weights: [128, 127, 0, 0], ..Default::default() };
        let m = skin_lerp(&a, &b, 0.25);
        assert_eq!((m.bones, m.weights), ([3, 2, 1, 0], [31, 73, 151, 0]));
        assert_eq!(a.lerp(&b, 0.25).weights, [31, 73, 151, 0]);
        let u = Vertex::default();
        assert_eq!(skin_lerp(&u, &u, 0.5).weights, [0; 4]);
    }

    /// 0x009814C0: caps per cap group; a group whose cap mesh has no view
    /// set gets none; cap triangles carry the group's cluster.
    #[test]
    fn cap_groups() {
        let mut m = cube(1.0);
        let n = m.surfaces[0].indices.len() / 3;
        m.surfaces[0].clusters = vec![0; n];
        let view = wmb::CssView { normal: Vec3::Y, d: 0.0, origin: Vec3::ZERO, u_axis: Vec3::X, v_axis: Vec3::Z, u_scale: 0.5, v_scale: 0.5, material: 9 };
        let groups = |set: Option<u32>| wmb::CapGroups {
            cluster_group: vec![Some(0)],
            groups: vec![wmb::CapGroup { cap_mesh: 0, clusters: vec![0], view_set: set }],
            view_sets: vec![vec![view]],
            ..Default::default()
        };
        let opts = |set| SliceOptions { cap: Some(CapStyle { material: Some(7), uv: CapUv::Boundary, groups: Some(std::sync::Arc::new(groups(set))) }), ..Default::default() };
        let plane = Plane::from_point_normal(Vec3::ZERO, Vec3::Y);
        let r = slice(&m, &plane, &opts(None));
        assert_eq!((r.cap_groups, r.groups_without_views, r.cap_triangles), (1, 1, 0));
        let r = slice(&m, &plane, &opts(Some(0)));
        assert_eq!((r.cap_groups, r.groups_without_views, r.cap_triangles), (1, 0, 6));
        let a = r.above.unwrap();
        let cap = a.surfaces.iter().find(|s| s.material == 9).unwrap();
        assert_eq!(cap.clusters, vec![0; 6]);
        // Both UV sets carry the view's UV, the colour is white.
        let v = a.vertices[cap.indices[0] as usize];
        assert_eq!((v.uv0, v.color), (v.uv1, Vec4::ONE));
        // Untagged triangles are in no group: no caps.
        let r = slice(&cube(1.0), &plane, &opts(Some(0)));
        assert_eq!((r.cap_groups, r.cap_triangles), (0, 0));
    }

    /// 0x00A1B2B0 / 0x00980A70: a cluster whose cut group is not in state 2
    /// is not cut; with no group in state 2 nothing is.
    #[test]
    fn cut_group_gating() {
        let mut m = cube(1.0);
        let n = m.surfaces[0].indices.len() / 3;
        m.surfaces[0].clusters = vec![0; n];
        let plane = Plane::from_point_normal(Vec3::new(0.0, 0.2, 0.0), Vec3::Y);
        let opts = |g: wmb::CapGroups| SliceOptions { cap: Some(CapStyle { material: Some(7), uv: CapUv::Boundary, groups: Some(std::sync::Arc::new(g)) }), ..Default::default() };
        let data = wmb::CutData {
            cut_groups: vec![wmb::CutGroup::default(), wmb::CutGroup::default()],
            cap_meshes: vec![wmb::CapMesh { id: 0, cut_group: 1, bone_set: 0xFFFF, view_set: 0, groups: vec![vec![0]] }],
            clusters: vec![wmb::Cluster { centre: Vec3::ZERO, half: Vec3::ONE, cap_mesh: 0, batch: 0, bone_set: 0xFFFF, vertex_start: 0, vertex_count: 8, index_start: 0, index_count: 36, material: 0, batch_flag: 1, array_offset: 0 }],
            boxes: vec![wmb::CutBox { bone: -1, centre: Vec3::ZERO, axes: [Vec3::X, Vec3::Y, Vec3::Z], half: Vec3::ONE, cut_group: 1, first_part: 0, part_count: 0 }],
            ..Default::default()
        };
        // Group 1 has a box: state 2, the cluster is cut.
        let st = data.group_states(|_| true, |_| true);
        assert_eq!(st, vec![wmb::GroupState::Untouched, wmb::GroupState::Cut]);
        assert!(slice(&m, &plane, &opts(data.cap_groups_with(&st))).is_cut());
        // Group 1 disabled: no group in state 2, the object stays whole.
        let st = data.group_states(|g| g != 1, |_| true);
        let g = data.cap_groups_with(&st);
        assert!(g.none_cut && !g.is_cut(0));
        let r = slice(&m, &plane, &opts(g));
        assert!(!r.is_cut() && r.above.unwrap().triangle_count() == n);
        // The box on group 0, the cap mesh on group 1: the cluster stays
        // whole in its own piece of side 3 (0x00974F40, 0x00976060).
        let mut d2 = data.clone();
        d2.boxes[0].cut_group = 0;
        let g = d2.cap_groups();
        assert!(!g.none_cut && !g.is_cut(0));
        assert_eq!(g.uncut_models(), vec![Some(0)]);
        let r = slice(&m, &plane, &opts(g));
        assert!(r.above.is_none() && r.below.is_none());
        assert_eq!(r.whole.len(), 1);
        assert_eq!(r.whole[0].triangle_count(), n);
    }

    /// 0x00970120 / 0x00973C90 / 0x00971FC0: a box whose parts all lie
    /// within 1e-5 of the plane ends in state 3 and leaves its group at 3.
    #[test]
    fn all_on_plane_box_keeps_its_group() {
        use cutter::BoxState;
        use wmb::{part_state, CutPart, GroupState, PartState};
        let flat = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 5e-6, 0.0), Vec3::new(0.0, -5e-6, 1.0)];
        let tall = vec![Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        let plane = Plane::from_point_normal(Vec3::ZERO, Vec3::Y);
        assert_eq!(part_state(&flat, &plane), PartState::OnPlane);
        assert_eq!(part_state(&tall, &plane), PartState::Cut);
        assert_eq!(part_state(&tall[1..], &plane), PartState::Above);
        assert_eq!(part_state(&[Vec3::new(0.0, 2e-6, 0.0), Vec3::new(0.0, -3.0, 0.0)], &plane), PartState::Below);
        let part = |p: Vec<Vec3>| CutPart { positions: Some(p), ..Default::default() };
        let bx = |first, count| wmb::CutBox { bone: -1, centre: Vec3::ZERO, axes: [Vec3::X, Vec3::Y, Vec3::Z], half: Vec3::ONE, cut_group: 0, first_part: first, part_count: count };
        let data = wmb::CutData {
            cut_groups: vec![wmb::CutGroup::default()],
            boxes: vec![bx(0, 2), bx(2, 1)],
            parts: vec![part(flat.clone()), part(flat.clone()), part(tall.clone())],
            ..Default::default()
        };
        // Box 0: both parts on the plane, 3 (also when crossed out of the
        // cutter's reach, 0x00971ED0); box 1 cut, 2; a missed box 0.
        assert_eq!(data.box_state(0, BoxState::Cut, &plane), 3);
        assert_eq!(data.box_state(0, BoxState::Crossed, &plane), 3);
        assert_eq!(data.box_state(1, BoxState::Cut, &plane), 2);
        assert_eq!(data.box_state(1, BoxState::Missed, &plane), 0);
        // One on-plane part and one above: above (the 3 is skipped).
        let d2 = wmb::CutData { parts: vec![part(flat.clone()), part(tall[1..].to_vec())], ..data.clone() };
        assert_eq!(d2.box_state(0, BoxState::Cut, &plane), 0);
        // Missing vertex data: −1.
        let d3 = wmb::CutData { parts: vec![CutPart::default(), part(flat)], ..data.clone() };
        assert_eq!(d3.box_state(0, BoxState::Cut, &plane), -1);
        // The group: 3 while each box is 3 or −1, else 2.
        assert_eq!(data.fold_groups(&[3, -1]), vec![GroupState::Untouched]);
        assert_eq!(data.fold_groups(&[3, 2]), vec![GroupState::Cut]);
        assert_eq!(data.fold_groups(&[0, -1]), vec![GroupState::Cut]);
        assert!(data.cap_groups_with(&data.fold_groups(&[3, 3])).none_cut);
    }

    /// 0x00976410 / 0x00975270 / 0x009751A0: an uncut group's piece joins
    /// its parent's piece of the same side (3) when their bounds touch.
    #[test]
    fn uncut_pieces_join_a_touching_parent() {
        let cl = |cap_mesh, centre: Vec3| wmb::Cluster { centre, half: Vec3::splat(0.5), cap_mesh, batch: 0, bone_set: 0xFFFF, vertex_start: 0, vertex_count: 0, index_start: 0, index_count: 0, material: 0, batch_flag: 0, array_offset: 0 };
        let cm = |g: u16, c: u16| wmb::CapMesh { id: 0, cut_group: g, bone_set: 0xFFFF, view_set: 0, groups: vec![vec![c]] };
        let grp = |parent: u16| wmb::CutGroup { name: String::new(), link: [parent, 0xFFFF] };
        // Groups: 0 cut; 1 (parent 2) and 2 uncut and touching; 3 (parent
        // 2) uncut, apart; 4 (parent 0) uncut: never joins a cut group.
        let data = wmb::CutData {
            cut_groups: vec![grp(0xFFFF), grp(2), grp(0xFFFF), grp(2), grp(0)],
            cap_meshes: (0..5).map(|g| cm(g, g)).collect(),
            clusters: vec![cl(0, Vec3::ZERO), cl(1, Vec3::X), cl(2, Vec3::X * 2.0), cl(3, Vec3::X * 9.0), cl(4, Vec3::ZERO)],
            ..Default::default()
        };
        let st = [wmb::GroupState::Cut, wmb::GroupState::Untouched, wmb::GroupState::Untouched, wmb::GroupState::Untouched, wmb::GroupState::Untouched];
        let g = data.cap_groups_with(&st);
        assert_eq!(g.uncut_models(), vec![None, Some(0), Some(0), Some(1), Some(2)]);
    }

    /// The per-box cap (0x00A1AA20): one loop (the first segment's), wound
    /// by its area sign.
    #[test]
    fn box_cap_takes_the_first_loop() {
        let sq = |o: f32| [Vec3::new(o, 0.0, 0.0), Vec3::new(o + 1.0, 0.0, 0.0), Vec3::new(o + 1.0, 0.0, 1.0), Vec3::new(o, 0.0, 1.0)];
        let pts: Vec<Vec3> = sq(0.0).into_iter().chain(sq(5.0)).collect();
        let segs = [(0, 1), (4, 5), (1, 2), (5, 6), (2, 3), (6, 7), (3, 0), (7, 4)];
        let fr = cap::Frame::of_plane(&Plane::from_point_normal(Vec3::ZERO, Vec3::Y));
        let c = cap::box_cap(&pts, &segs, &fr).unwrap();
        assert_eq!(c.triangles.len(), 2);
        assert!(c.triangles.iter().flatten().all(|&i| i < 4));
        assert!(cap::box_cap(&pts, &[(0, 1)], &fr).is_none());
    }

}
