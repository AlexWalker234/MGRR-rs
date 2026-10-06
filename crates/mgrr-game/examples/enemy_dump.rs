//! Prints what the enemy code reads from an enemy object: the `<id>_col.hkx`
//! hit bodies (name, bone, shape), the skeleton and the `CutInfo.bxm` boxes.
//!
//! ```text
//! cargo run --release -p mgrr-game --example enemy_dump -- em/em0142.dat
//! ```

use mgrr_formats::dat::Dat;
use mgrr_formats::hkx::physics::{PhysicsScene, Shape};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "em/em0142.dat".into());
    let vfs = mgrr_vfs::Vfs::open_default()?;
    let bytes = vfs.read(&path)?;
    let dat = Dat::parse(&bytes)?;
    for e in &dat.entries {
        println!("member {} ({} bytes)", e.name, dat.bytes(e).map_or(0, |b| b.len()));
    }
    if let Some(e) = dat.entries.iter().find(|e| e.name.ends_with(".wmb")) {
        if let Ok(w) = mgrr_formats::wmb::Wmb::parse(dat.bytes(e).unwrap()) {
            println!("{}: wmb bones {} meshes {:?}", e.name, w.bones.len(), w.meshes.iter().map(|m| m.name.clone()).collect::<Vec<_>>());
            for b in &w.bones {
                println!("  bone {:#x} parent {} pos {:?}", b.id, b.parent, b.world_position);
            }
        }
    }
    if let Some(e) = dat.entries.iter().find(|e| e.name.ends_with("_col.hkx")) {
        let scene = PhysicsScene::parse(dat.bytes(e).unwrap())?;
        println!("{}: {} bodies", e.name, scene.bodies.len());
        for b in &scene.bodies {
            let t = &b.transform;
            println!("  body {:40} pos ({:.3} {:.3} {:.3}) quality {} filter {:#x}", b.name, t[12], t[13], t[14], b.quality, b.collision_filter);
            b.shape.visit_leaves(mgrr_formats::hkx::physics::IDENTITY, &mut |s, m| {
                let off = (m[12], m[13], m[14]);
                match s {
                    Shape::Capsule { a, b, radius } => println!("    capsule a {a:?} b {b:?} r {radius} at {off:?}"),
                    Shape::Sphere { radius } => println!("    sphere r {radius} at {off:?}"),
                    Shape::Box { half_extents, radius } => println!("    box {half_extents:?} r {radius} at {off:?}"),
                    Shape::ConvexVertices { vertices, .. } => println!("    convex {} verts at {off:?}", vertices.len()),
                    other => println!("    {} at {off:?}", other.kind()),
                }
            });
        }
    }
    Ok(())
}
