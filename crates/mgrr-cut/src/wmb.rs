//! Cut meshes from WMB4 models (`mgrr-formats`).

use crate::{AtlasView, CapStyle, CapUv, CutMesh, Vertex};
use glam::{Vec2, Vec3, Vec4};
use mgrr_formats::wmb::Wmb;

impl CutMesh {
    /// Appends WMB4 batch `batch` drawn with `material` (bind pose; skinned
    /// vertices stay where the bind pose puts them).
    pub fn add_wmb_batch(&mut self, wmb: &Wmb, batch: usize, material: u32) -> bool {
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
        }));
        let n = verts.len() as u32;
        let s = self.surface_mut(material);
        let (tris, _) = idx.as_chunks::<3>();
        for t in tris {
            if t.iter().all(|&i| i < n) {
                s.indices.extend(t.iter().map(|&i| base + i));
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
        Some(m) => CapStyle { material: Some(m as u32), uv: CapUv::BoxAtlas { min: bounds.0, max: bounds.1, views: CSS_ATLAS_VIEWS } },
        None => CapStyle { material: None, uv: CapUv::Boundary },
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
        let mut mesh = CutMesh::default();
        for (mi, m) in wmb.meshes.iter().enumerate() {
            if m.name.contains("LOD") || mi == 2 {
                continue;
            }
            for &e in &m.batch_lists[0] {
                let d = wmb.batch_data[0][e as usize];
                mesh.add_wmb_batch(&wmb, d.batch as usize, d.material as u32);
            }
        }
        let bounds = mesh.bounds().unwrap();
        let style = cap_style(&wmb, bounds);
        assert_eq!(style.material, Some(5));
        let opts = SliceOptions { front: FrontFace::Cw, cap: Some(style), ..Default::default() };
        let mid = (bounds.0 + bounds.1) * 0.5;
        let r = slice(&mesh, &Plane::from_point_normal(mid, Vec3::new(0.2, 1.0, 0.1)), &opts);
        println!("car {} tris, bounds {bounds:?}: loops {} open {} cap tris {}", mesh.triangle_count(), r.loops, r.open_chains, r.cap_triangles);
        assert!(r.is_cut());
        assert!(r.cap_triangles > 0);
        let (a, b) = (r.above.unwrap(), r.below.unwrap());
        assert!(a.triangle_count() + b.triangle_count() >= mesh.triangle_count());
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
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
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

impl CutData {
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
    }
}
