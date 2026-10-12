//! Lists the tower objects `ba0015` / `ba0018` (members, meshes, bones, motions).
use bevy::prelude::*;
use mgrr_formats::dat::Dat;
use mgrr_game::game::GameVfs;
use mgrr_vfs::object::ObjectFiles;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let id = "pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2";
    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    for i in stage.instances.iter() {
        let n = &stage.models[i.model].name;
        if n.contains("ba0015") || n.contains("ba0018") || n.contains("ba0012") || n.contains("ba0017") {
            let (s, r, t) = i.transform.to_scale_rotation_translation();
            println!("inst {n}: t {t:.2?} yaw {:.1} scale {s:?}", r.to_euler(EulerRot::YXZ).0.to_degrees());
        }
    }
    bodies(&vfs)?;
    for o in ["ba0015", "ba0018"] {
        let f = ObjectFiles::load(&vfs, &format!("ba/{o}.dat"))?;
        let dat = Dat::parse(&f.dat)?;
        println!("== {o} dat {} dtt {}", f.dat.len(), f.dtt.len());
        for e in dat.entries.iter() { println!("  member {}", e.name); }
        let (wmb, _) = f.model()?;
        for (g, grp) in wmb.batch_data.iter().enumerate() { for d in grp { println!("  bd g{g} mesh {} bone_set {:#x} sets {:?}", wmb.meshes[d.mesh as usize].name, d.bone_set, wmb.bone_sets.get(d.bone_set as usize)); } }
        for m in &wmb.meshes { println!("  mesh {} bounds {:.1?}", m.name, m.bounds); }
        for (i, b) in wmb.bones.iter().enumerate() { println!("  bone {i} id {:#x} parent {} pos {:.2?}", b.id, b.parent, b.local_position); }
    }
    Ok(())
}

#[allow(dead_code)]
fn bodies(vfs: &mgrr_vfs::Vfs) -> anyhow::Result<()> {
    use mgrr_formats::hkx::physics::{convex_triangles, PhysicsScene};
    for o in ["ba0015", "ba0018"] {
        let bytes = vfs.read(&format!("ba/{o}.dat"))?;
        let dat = Dat::parse(&bytes)?;
        let h = dat.get(&format!("{o}_col.hkx")).unwrap();
        let sc = PhysicsScene::parse(h)?;
        for b in &sc.bodies {
            println!("{o} body {} xf {:?} shape {}", b.name, &b.transform[12..15], b.shape.kind());
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            let mut n = 0;
            b.shape.visit_leaves(b.transform, &mut |s, m| {
                println!("   leaf {} m_t {:?}", s.kind(), &m[12..15]);
                let _ = convex_triangles;
                if let mgrr_formats::hkx::physics::Shape::Mesh { triangles } = s {
                    for t in triangles { for p in t { let q = mgrr_formats::hkx::physics::transform_point(&m, *p); n += 1; for k in 0..3 { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]); } } }
                } else if let mgrr_formats::hkx::physics::Shape::ConvexVertices { vertices, .. } = s {
                    for p in vertices { let q = mgrr_formats::hkx::physics::transform_point(&m, *p); n += 1; for k in 0..3 { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]); } }
                }
            });
            println!("   pts {n} bounds {lo:.1?} .. {hi:.1?}");
        }
    }
    Ok(())
}
