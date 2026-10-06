//! RAY's tower run (`docs/bosses.md` "The tower"): probes the `NEWTOWER`
//! (`ba0015`) collision under Raiden's start of `btl_ray02_3_start` and down
//! its face: the hit point and normal every few metres of descent.
//!
//! ```text
//! cargo run --release -p mgrr-game --example tower_probe
//! ```

use bevy::prelude::*;
use mgrr_game::collision::load_stage_collision;
use mgrr_game::game::GameVfs;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let id = std::env::args().nth(1).unwrap_or_else(|| "pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2".into());
    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, &id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    let objects: Vec<(String, Mat4)> = stage
        .instances
        .iter()
        .filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object)
        .map(|i| (stage.models[i.model].name.clone(), i.transform))
        .collect();
    for (n, m) in &objects {
        if n.contains("ba0015") || n.contains("ba0018") || n.contains("ba0012") {
            let (s, r, t) = m.to_scale_rotation_translation();
            println!("{n}: t {t:?} rot {:?} scale {s:?}", r.to_euler(EulerRot::YXZ));
        }
    }
    let world = load_stage_collision(&vfs, &stage.desc, &objects);
    let start = Vec3::new(270.53, 191.64, 259.23);
    // Toward the tower's axis at several heights (the face is a wall).
    let axis = Vec3::new(283.70, 0.0, 246.57);
    for y in [200.0f32, 191.64, 180.0, 160.0, 140.0, 120.0, 100.0, 80.0, 60.0, 40.0, 20.0] {
        let from = Vec3::new(start.x, y, start.z);
        let dir = (Vec3::new(axis.x, y, axis.z) - from).normalize();
        match world.raycast(from, dir, 40.0) {
            Some(h) => {
                let body = world.tris.get(h.tri as usize).and_then(|t| world.bodies.get(t.body as usize)).map_or("?", |b| b.source.as_str());
                println!("y {y:6.1}: hit {:.2?} at {:.2} m, normal {:.3?} body {body}", h.point, h.point.distance(from), h.normal);
            }
            None => println!("y {y:6.1}: nothing"),
        }
    }
    // The face: down from above the start, then along the descent.
    let mut p = start + Vec3::Y * 3.0;
    for k in 0..60 {
        match world.raycast(p, Vec3::NEG_Y, 30.0) {
            Some(h) => {
                let body = world.tris.get(h.tri as usize).and_then(|t| world.bodies.get(t.body as usize)).map_or("?", |b| b.source.as_str());
                let n = h.normal;
                println!("{k:2} hit {:.2?} normal {n:.3?} slope {:.1}° body {body}", h.point, n.y.clamp(-1.0, 1.0).acos().to_degrees());
                // Down the steepest descent of the face, 4 m along it.
                let down = (Vec3::NEG_Y - n * Vec3::NEG_Y.dot(n)).normalize_or_zero();
                p = h.point + n * 1.0 + down * 4.0 + Vec3::Y * 2.0;
                if h.point.y < 40.0 {
                    break;
                }
            }
            None => {
                println!("{k:2} no hit under {p:.2?}");
                break;
            }
        }
    }
    Ok(())
}
