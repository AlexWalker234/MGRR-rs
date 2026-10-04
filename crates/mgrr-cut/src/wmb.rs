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
