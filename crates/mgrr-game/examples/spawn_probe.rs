//! Why Raiden cannot move at a stage's player start: the capsule's contacts
//! there and a sweep in eight directions (hit fraction, normal, body).
//!
//! ```text
//! cargo run --release -p mgrr-game --example spawn_probe -- pa15:btl_ray01_movie
//! ```

use bevy::prelude::*;
use mgrr_game::collision::load_stage_collision;
use mgrr_game::game::GameVfs;
use mgrr_game::player::physics;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let id = std::env::args().nth(1).unwrap_or_else(|| "pa15:btl_ray01_movie".into());
    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, &id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    let start = stage.desc.player.expect("player start");
    let objects: Vec<(String, Mat4)> = stage
        .instances
        .iter()
        .filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object)
        .map(|i| (stage.models[i.model].name.clone(), i.transform))
        .collect();
    let world = load_stage_collision(&vfs, &stage.desc, &objects);
    let mut feet = start.position;
    let body = |tri: u32| world.body_of(tri).map_or("?".to_string(), |b| format!("{} [{}]", b.source, b.name));
    if let Some(h) = world.raycast(feet + Vec3::Y * 3.0, Vec3::NEG_Y, 10.0) {
        println!("ground under start: {:.2?} n {:.2?} {}", h.point, h.normal, body(h.tri));
        feet.y = h.point.y + 0.02;
    }
    let dep = physics::depenetrate(&world, feet);
    println!("start {feet:.2?} depenetrated {dep:.2?}");
    let mut contacts = Vec::new();
    for h in [0.4f32, 0.9, 1.4] {
        contacts.clear();
        world.sphere_contacts(dep + Vec3::Y * h, 0.38, &mut contacts);
        for (n, d, tri) in &contacts {
            println!("  contact at h {h}: n {n:.2?} depth {d:.3} {}", body(*tri));
        }
    }
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let d = Vec3::new(a.sin(), 0.0, a.cos()) * 0.5;
        match physics::sweep_capsule(&world, dep, d) {
            Some(h) => println!("dir {k}: hit t {:.3} n {:.2?} {}", h.t, h.normal, body(h.tri)),
            None => println!("dir {k}: free"),
        }
    }
    Ok(())
}
