//! Cut meshes from WMB4 models (`mgrr-formats`).

use crate::{AtlasView, CapStyle, CapUv, CutMesh, Vertex};
use glam::{Vec2, Vec3, Vec4};
use mgrr_formats::wmb::Wmb;

impl CutMesh {
    /// Appends WMB4 batch `batch` drawn with `material` (bind pose; skinned
    /// vertices stay where the bind pose puts them), untagged.
    pub fn add_wmb_batch(&mut self, wmb: &Wmb, batch: usize, material: u32) -> bool {
        self.add_wmb_batch_clusters(wmb, batch, material, &[])
    }

    /// [`CutMesh::add_wmb_batch`] with each triangle tagged with the cut
    /// data cluster ([`CutData::clusters`]) whose index range on this
    /// batch holds it (`0x00980A70` cuts a cluster's index range).
    pub fn add_wmb_batch_clusters(&mut self, wmb: &Wmb, batch: usize, material: u32, clusters: &[Cluster]) -> bool {
        let Some(b) = wmb.batches.get(batch) else { return false };
        let (Some(verts), Some(idx)) = (wmb.batch_vertices(b), wmb.batch_indices(b)) else { return false };
        let base = self.vertices.len() as u32;
        self.vertices.extend(verts.iter().map(|v| Vertex {
            position: Vec3::from(v.position),
            normal: Vec3::from(v.normal),
            tangent: Vec4::from(v.tangent),
            uv0: Vec2::from(v.uv),
            uv1: Vec2::from(v.uv2),
            color: Vec4::new(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32, v.color[3] as f32) / 255.0,
            bones: v.bone_indices,
            weights: v.bone_weights.map(|w| (w * 255.0).round() as u8),
        }));
        let n = verts.len() as u32;
        let s = self.surface_mut(material);
        let (tris, _) = idx.as_chunks::<3>();
        for (k, t) in tris.iter().enumerate() {
            if t.iter().all(|&i| i < n) {
                let first = (k * 3) as u32;
                let cluster = clusters.iter().position(|c| c.batch as usize == batch && (c.index_start..c.index_start + c.index_count).contains(&first));
                s.push(t.map(|i| base + i), cluster.map(|c| c as u32));
            }
        }
        true
    }
}

/// The cut-surface material of a WMB: `css*` shaders (`modelshadercss00` /
/// `css01`, docs/blademode.md), always the last material and used by no mesh.
pub fn cut_surface_material(wmb: &Wmb) -> Option<usize> {
    wmb.materials.iter().rposition(|m| m.shader_name.to_ascii_lowercase().starts_with("css"))
}

/// The three views of a `css` atlas (inferred from the textures: a large
/// side view on top, the front view bottom left, the top view bottom right;
/// see docs/blademode.md). Index = the object axis the cut plane faces.
pub const CSS_ATLAS_VIEWS: [AtlasView; 3] = [
    // Plane across X (side view): length (Z) across, height (Y) down.
    AtlasView { rect: [0.02, 0.02, 0.977, 0.693], u_axis: 2, v_axis: 1, flip_u: false, flip_v: true },
    // Plane across Y (top view): X across, Z down.
    AtlasView { rect: [0.605, 0.703, 0.977, 0.977], u_axis: 0, v_axis: 2, flip_u: false, flip_v: false },
    // Plane across Z (front view): X across, height down.
    AtlasView { rect: [0.035, 0.732, 0.488, 0.967], u_axis: 0, v_axis: 1, flip_u: false, flip_v: true },
];

/// How a model's cut faces look: its `css` material with the atlas mapped
/// over `bounds` (the uncut object's), or the cut surfaces' own material.
pub fn cap_style(wmb: &Wmb, bounds: (Vec3, Vec3)) -> CapStyle {
    match cut_surface_material(wmb) {
        Some(m) => CapStyle { material: Some(m as u32), uv: CapUv::BoxAtlas { min: bounds.0, max: bounds.1, views: CSS_ATLAS_VIEWS }, groups: None },
        None => CapStyle { material: None, uv: CapUv::Boundary, groups: None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{slice, FrontFace, Plane, SliceOptions};

    /// Cuts the R-00 car `bm0080` (the install is needed): both halves keep
    /// most of the triangles and get a css cap.
    #[test]
    #[ignore]
    fn cuts_a_car() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let files = mgrr_vfs::object::ObjectFiles::load(&vfs, "bm/bm0080.dat").unwrap();
        let (wmb, _) = files.model().unwrap();
        let raw = mgrr_formats::dat::Dat::parse(&vfs.read("bm/bm0080.dat").unwrap()).unwrap().get("bm0080.wmb").unwrap().to_vec();
        let cut = CutData::parse(&raw).unwrap();
        assert_eq!(cut.clusters.len(), 75);
        let mut mesh = CutMesh::default();
        for (mi, m) in wmb.meshes.iter().enumerate() {
            if m.name.contains("LOD") || mi == 2 {
                continue;
            }
            for &e in &m.batch_lists[0] {
                let d = wmb.batch_data[0][e as usize];
                mesh.add_wmb_batch_clusters(&wmb, d.batch as usize, d.material as u32, &cut.clusters);
            }
        }
        let bounds = mesh.bounds().unwrap();
        let style = cap_style(&wmb, bounds);
        assert_eq!(style.material, Some(5));
        let groups = cut.cap_groups();
        let style = CapStyle { groups: Some(std::sync::Arc::new(groups)), ..style };
        let opts = SliceOptions { front: FrontFace::Cw, cap: Some(style), ..Default::default() };
        let mid = (bounds.0 + bounds.1) * 0.5;
        let r = slice(&mesh, &Plane::from_point_normal(mid, Vec3::new(0.2, 1.0, 0.1)), &opts);
        println!(
            "car {} tris, bounds {bounds:?}: groups {} (no views {}) loops {} cap tris {} dropped {:?}",
            mesh.triangle_count(),
            r.cap_groups,
            r.groups_without_views,
            r.loops,
            r.cap_triangles,
            r.caps_dropped
        );
        assert!(r.is_cut());
        // Per cap group (0x009814C0): 19 groups cut, the windows' cap mesh
        // (no view set) uncapped, 23 loops (none over 16 in a group).
        assert_eq!((r.cap_groups, r.groups_without_views, r.loops, r.cap_triangles, r.caps_dropped), (19, 1, 23, 349, None));
        let (a, b) = (r.above.unwrap(), r.below.unwrap());
        assert!(a.triangle_count() + b.triangle_count() >= mesh.triangle_count());
        // The caps (material 5) map into the atlas.
        let cap = a.surfaces.iter().find(|s| s.material == 5).unwrap();
        assert!(cap.indices.iter().all(|&i| a.vertices[i as usize].uv0.cmpge(Vec2::splat(-0.05)).all() && a.vertices[i as usize].uv0.cmple(Vec2::splat(1.05)).all()));
    }
}

/// One cut box of a model's cut data, in its bone's space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutBox {
    /// Bone (`−1` = the model's root, i.e. the object's own matrix).
    pub bone: i16,
    pub centre: Vec3,
    /// Axis rows (not normalised: their lengths scale the half extents,
    /// `0x00973570`).
    pub axes: [Vec3; 3],
    pub half: Vec3,
}

/// A WMB4's cut data: the section at header `+0x6C` (`0x00A0F9D0`, which
/// marks the model data's cut flag `+0xD8`), nine (offset, count) tables
/// read by `0x00A0E8D0` .. `0x00A0F740`. The cut control uses two of them
/// (`0x00A1A1F0`): the boxes (table 7, 0x58-byte records: centre, three
/// axis rows, half extents at `+0x30`, then fields the box test does not
/// read) and the box groups (table 8, 12-byte records: bone `i16` at `+0`,
/// first box `u16` at `+4`, count `i16` at `+6`); each group member is
/// one cut box on the group's bone (`0x00974AA0`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutData {
    pub boxes: Vec<CutBox>,
    /// The cut-surface view sets (table 2, header `+0x10` / `+0x14`, kept
    /// at model data `+0x78` / `+0x7C` by `0x00A0EC70`): (offset, count)
    /// pairs of 0x40-byte [`CssView`] records. The render cut (`0x00981360`)
    /// makes one cap group per set; a cap takes its set's views
    /// (`0x009805D0` copies the pair into the cap record `+0x68` / `+0x6C`).
    pub view_sets: Vec<Vec<CssView>>,
    /// The cap meshes (table 4, header `+0x20` / `+0x24`, 0x14-byte records
    /// read by `0x00A0F210`; one render cut per record, `0x00A1A330` /
    /// `0x00981860`).
    pub cap_meshes: Vec<CapMesh>,
    /// The clusters (table 3, header `+0x18` / `+0x1C`, 0x3C-byte records
    /// read by `0x00A0ED40` into 0x50-byte ones at model data `+0x90`).
    pub clusters: Vec<Cluster>,
}

/// Original: 0x00A0ED40 (cut data clusters)
///
/// One cluster of the cut data (`0x00A0ED40`; used by `0x00980A70`, which
/// cuts it on its own, one 0x98-byte record per cluster): a run of one WMB
/// batch's triangles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cluster {
    /// Bounds: centre (`+0x00`) and half extents (`+0x0C`); the exe keeps
    /// max / min.
    pub centre: Vec3,
    pub half: Vec3,
    /// `+0x18`: its cap mesh (table 4): the cluster is cut only when that
    /// cap mesh's render cut is in state 2 (`0x00980A70` reads the state of
    /// `ModelCutCtrl +0x28`'s 0x1C-byte record, `0x00981860` / `0x00981360`:
    /// the state of the cap mesh's cut group).
    pub cap_mesh: u32,
    /// `+0x1C`: the WMB batch (`0x00A04840` / `0x00A048E0` read the batch's
    /// vertex group and its vertex / index starts).
    pub batch: u32,
    /// `+0x20`: the bone set (0xFFFF = the model's own palette).
    pub bone_set: u16,
    /// `+0x2C` / `+0x30`: vertex range; `+0x34` / `+0x38`: index range,
    /// both relative to the batch's (`0x00980A70` checks every index lies in
    /// the vertex range). `+0x22` (`u16`), `+0x24` (`u8`) and the offset at
    /// `+0x28` are copied but not read by the cut (*not traced*).
    pub vertex_start: u32,
    pub vertex_count: u32,
    pub index_start: u32,
    pub index_count: u32,
}

/// A cap mesh of the cut data (`0x00A0F210`): its view set (`u16` at
/// `+8`, none when out of range: then its cuts get no caps, `0x00981860` /
/// `0x009814C0`) and its cap groups: lists of the cut data's clusters
/// (`u16` indices into table 3, header `+0x18` / `+0x1C`, [`Cluster`]) whose cut faces are capped together (16 loops at most per
/// group, `0x0097EC70`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CapMesh {
    /// `+0` (`0x00981860` passes it to `0x00A06F70`, *not traced*).
    pub id: u32,
    /// `+4`: the cut group (the cut data's `+0x74` groups, `0x00A1AF00`)
    /// whose state the render cut takes (`0x00981360`: 2 = cut).
    pub cut_group: u16,
    pub view_set: u16,
    pub groups: Vec<Vec<u16>>,
}

/// One cut-surface view of a `css` atlas (`0x00A0EC70`, read by `0x0097C5A0`
/// and `0x0097CAD0`): an object-space plane, an origin on it, two axes
/// spanning the atlas rectangle and their scales, the material the cap is
/// drawn with (`u16` at `+0x3C`, 0xFF = none; `0x00A0EC70` flags those
/// materials).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CssView {
    pub normal: Vec3,
    pub d: f32,
    pub origin: Vec3,
    pub u_axis: Vec3,
    pub v_axis: Vec3,
    pub u_scale: f32,
    pub v_scale: f32,
    pub material: u16,
}

impl CssView {
    /// `0x0097CAD0`: the cap point projected onto the view's plane, taken
    /// relative to the origin, along the two axes times their scales (the
    /// exe packs them as half floats).
    pub fn uv(&self, p: Vec3) -> Vec2 {
        let q = p - self.normal * (self.normal.dot(p) - self.d) - self.origin;
        Vec2::new(q.dot(self.u_axis) * self.u_scale, q.dot(self.v_axis) * self.v_scale)
    }

    fn parse(b: &[u8], o: usize) -> Option<CssView> {
        Some(CssView {
            normal: vec3_at(b, o)?,
            d: f32_at(b, o + 0x0C)?,
            origin: vec3_at(b, o + 0x10)?,
            u_axis: vec3_at(b, o + 0x1C)?,
            v_axis: vec3_at(b, o + 0x28)?,
            u_scale: f32_at(b, o + 0x34)?,
            v_scale: f32_at(b, o + 0x38)?,
            material: u16::from_le_bytes(b.get(o + 0x3C..o + 0x3E)?.try_into().ok()?),
        })
    }
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
}
fn b2(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes(s.try_into().unwrap()))
}
fn i16_at(b: &[u8], o: usize) -> Option<i16> {
    b.get(o..o + 2).map(|s| i16::from_le_bytes(s.try_into().unwrap()))
}
fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    u32_at(b, o).map(f32::from_bits)
}
fn vec3_at(b: &[u8], o: usize) -> Option<Vec3> {
    Some(Vec3::new(f32_at(b, o)?, f32_at(b, o + 4)?, f32_at(b, o + 8)?))
}

/// The cap groups of a model (`0x009814C0` per cap mesh group): which
/// group each cluster is capped in and each group's views.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CapGroups {
    /// Per cluster: its group (a cluster listed twice: the later listing,
    /// whose cap work `0x009814C0` writes last).
    pub cluster_group: Vec<Option<u32>>,
    pub groups: Vec<CapGroup>,
    pub view_sets: Vec<Vec<CssView>>,
}

/// One cap group: the clusters of one list of a [`CapMesh`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CapGroup {
    pub cap_mesh: u32,
    pub clusters: Vec<u16>,
    /// Index into [`CapGroups::view_sets`]; `None`: the cap mesh's set is
    /// out of range (`0x00981860` keeps no views), so no caps.
    pub view_set: Option<u32>,
}

impl CapGroups {
    pub fn group_of(&self, cluster: u32) -> Option<u32> {
        self.cluster_group.get(cluster as usize).copied().flatten()
    }

    /// The views of group `g` (`None`: the group gets no caps).
    pub fn views(&self, g: u32) -> Option<&[CssView]> {
        let set = self.groups.get(g as usize)?.view_set?;
        self.view_sets.get(set as usize).map(Vec::as_slice)
    }
}

impl CutData {
    /// The cap groups, in cap mesh and list order.
    ///
    /// Original: 0x009814C0 (render cut groups), 0x00981860 (view set)
    pub fn cap_groups(&self) -> CapGroups {
        let mut out = CapGroups { cluster_group: vec![None; self.clusters.len()], view_sets: self.view_sets.clone(), ..CapGroups::default() };
        for (mi, m) in self.cap_meshes.iter().enumerate() {
            let view_set = ((m.view_set as usize) < self.view_sets.len()).then_some(m.view_set as u32);
            for g in &m.groups {
                let gi = out.groups.len() as u32;
                for &c in g {
                    if let Some(slot) = out.cluster_group.get_mut(c as usize) {
                        *slot = Some(gi);
                    }
                }
                out.groups.push(CapGroup { cap_mesh: mi as u32, clusters: g.clone(), view_set });
            }
        }
        out
    }

    /// The views of the first cap mesh with a view set: what a mesh
    /// without cluster tags draws its caps with (*inferred*; the exe picks
    /// per cap group, [`CutData::cap_groups`]).
    pub fn cap_views(&self) -> Vec<CssView> {
        let set = self.cap_meshes.iter().find_map(|m| self.view_sets.get(m.view_set as usize));
        set.or(self.view_sets.first()).cloned().unwrap_or_default()
    }

    /// The cut data of a WMB4 file (`None`: no cut section, so the model
    /// has no cut control).
    pub fn parse(wmb: &[u8]) -> Option<CutData> {
        if wmb.get(0..4)? != b"WMB4" {
            return None;
        }
        let sec = u32_at(wmb, 0x6C)? as usize;
        if sec == 0 {
            return None;
        }
        let (box_off, box_n) = (u32_at(wmb, sec + 0x38)? as usize, u32_at(wmb, sec + 0x3C)? as usize);
        let (grp_off, grp_n) = (u32_at(wmb, sec + 0x40)? as usize, u32_at(wmb, sec + 0x44)? as usize);
        let mut out = CutData::default();
        let (set_off, set_n) = (u32_at(wmb, sec + 0x10)? as usize, u32_at(wmb, sec + 0x14)? as usize);
        for k in 0..set_n {
            let (o, n) = (u32_at(wmb, set_off + k * 8)? as usize, u32_at(wmb, set_off + k * 8 + 4)? as usize);
            out.view_sets.push((0..n).filter_map(|i| CssView::parse(wmb, o + i * 0x40)).collect());
        }
        let (cm_off, cm_n) = (u32_at(wmb, sec + 0x20)? as usize, u32_at(wmb, sec + 0x24)? as usize);
        for k in 0..cm_n {
            let r = cm_off + k * 0x14;
            let (go, gn) = (u32_at(wmb, r + 0x0C)? as usize, u32_at(wmb, r + 0x10)? as usize);
            let mut groups = Vec::new();
            for g in 0..gn {
                let (lo, ln) = (u32_at(wmb, go + g * 8)? as usize, u32_at(wmb, go + g * 8 + 4)? as usize);
                groups.push((0..ln).filter_map(|i| b2(wmb, lo + i * 2)).collect());
            }
            out.cap_meshes.push(CapMesh { id: u32_at(wmb, r)?, cut_group: b2(wmb, r + 4)?, view_set: b2(wmb, r + 8)?, groups });
        }
        let (cl_off, cl_n) = (u32_at(wmb, sec + 0x18)? as usize, u32_at(wmb, sec + 0x1C)? as usize);
        for k in 0..cl_n {
            let r = cl_off + k * 0x3C;
            out.clusters.push(Cluster {
                centre: vec3_at(wmb, r)?,
                half: vec3_at(wmb, r + 0x0C)?,
                cap_mesh: u32_at(wmb, r + 0x18)?,
                batch: u32_at(wmb, r + 0x1C)?,
                bone_set: b2(wmb, r + 0x20)?,
                vertex_start: u32_at(wmb, r + 0x2C)?,
                vertex_count: u32_at(wmb, r + 0x30)?,
                index_start: u32_at(wmb, r + 0x34)?,
                index_count: u32_at(wmb, r + 0x38)?,
            });
        }
        for g in 0..grp_n {
            let r = grp_off + g * 12;
            let bone = i16_at(wmb, r)?;
            let first = i16_at(wmb, r + 4)? as u16 as usize;
            let count = i16_at(wmb, r + 6)?.max(0) as usize;
            for k in first..first + count {
                if k >= box_n {
                    break;
                }
                let o = box_off + k * 0x58;
                out.boxes.push(CutBox {
                    bone,
                    centre: vec3_at(wmb, o)?,
                    axes: [vec3_at(wmb, o + 0x0C)?, vec3_at(wmb, o + 0x18)?, vec3_at(wmb, o + 0x24)?],
                    half: vec3_at(wmb, o + 0x30)?,
                });
            }
        }
        Some(out)
    }
}

/// `0x00A13390`: the model's radius, the largest half extent of the WMB's
/// bounding box (header `+0x1C`, the max of three by `0x004FBD80`, kept at
/// model data `+0x30` by `0x00A0F9D0`) × the largest axis length of the
/// object's matrix.
pub fn model_radius(wmb: &[u8], scale: Vec3) -> Option<f32> {
    let e = vec3_at(wmb, 0x1C)?;
    Some(e.max_element() * scale.abs().max_element())
}

/// `0x009FD240`: the object gets a cut control when its model has cut data
/// and a radius of at least 0.1 (the exe tests the radius only while the
/// model data's `+0xCC` count is positive, *not traced*: here always).
pub const MIN_CUT_RADIUS: f32 = 0.1;

#[cfg(test)]
mod cut_data_tests {
    use super::*;

    #[test]
    #[ignore]
    fn cut_boxes_of_r00_objects() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let dat = |p: &str, m: &str| {
            let bytes = vfs.read(p).unwrap();
            mgrr_formats::dat::Dat::parse(&bytes).unwrap().get(m).unwrap().to_vec()
        };
        // The car: one box on the root around the whole body.
        let car = CutData::parse(&dat("bm/bm0080.dat", "bm0080.wmb")).unwrap();
        assert_eq!(car.boxes.len(), 1);
        assert_eq!(car.boxes[0].bone, -1);
        assert!((car.boxes[0].half - Vec3::new(1.1136, 1.0673, 2.4780)).length() < 1e-3);
        assert!((model_radius(&dat("bm/bm0080.dat", "bm0080.wmb"), Vec3::ONE).unwrap() - 2.498).abs() < 1e-2);
        // The palm bm00bb: three boxes; the gate ba0012 has no cut data.
        assert_eq!(CutData::parse(&dat("bm/bm00bb.dat", "bm00bb.wmb")).unwrap().boxes.len(), 3);
        assert!(CutData::parse(&dat("ba/ba0012.dat", "ba0012.wmb")).is_none());
        for id in ["bm0080", "bm00bb"] {
            let c = CutData::parse(&dat(&format!("bm/{id}.dat"), &format!("{id}.wmb"))).unwrap();
            println!("{id}: {} view sets, cap meshes {:?}", c.view_sets.len(), c.cap_meshes);
            for (i, cl) in c.clusters.iter().enumerate() {
                println!("  cluster {i}: {cl:?}");
            }
            let raw = dat(&format!("bm/{id}.dat"), &format!("{id}.wmb"));
            let w = mgrr_formats::wmb::Wmb::parse(&raw).unwrap();
            for (i, b) in w.batches.iter().enumerate() {
                println!("  batch {i}: {b:?}");
            }
            for (i, s) in c.view_sets.iter().enumerate() {
                for v in s {
                    println!("  set {i}: {v:?}");
                }
            }
        }
    }
}
