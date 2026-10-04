//! Top-down map of a stage's collision around the player start: ground
//! height in grey, obstacles at knee height in red (room collision), orange
//! (placed objects) and blue (`*_bar_*` invisible barriers), the start and
//! its facing in green. Also lists the placed objects' collision bounds.
//!
//! ```text
//! cargo run --release -p mgrr-game --example collision_map -- pa10 re/shots/colmap.png [half_extent_m=50]
//! ```
//! Image: +x to the right, +z down, 0.25 m per pixel. Env `KNEE` (m above
//! the start height, default 0.6) moves the obstacle slice.

use bevy::prelude::*;
use mgrr_game::collision::load_stage_collision;
use mgrr_game::game::GameVfs;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let id = args.get(1).map_or("pa10", String::as_str);
    let out = args.get(2).map_or("colmap.png", String::as_str);
    let half: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(50.0);
    let knee: f32 = std::env::var("KNEE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.6);
    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    let start = stage.desc.player.unwrap_or(mgrr_stage::PlayerStart { position: Vec3::ZERO, yaw_degrees: 0.0 });
    let objects: Vec<(String, Mat4)> = stage
        .instances
        .iter()
        .filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object)
        .map(|i| (stage.models[i.model].name.clone(), i.transform))
        .collect();
    let world = load_stage_collision(&vfs, &stage.desc, &objects);
    let c = start.position;

    // Placed objects' collision bounds near the start.
    let mut bounds = vec![(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); world.bodies.len()];
    for t in &world.tris {
        let b = &mut bounds[t.body as usize];
        for p in [t.a, t.b, t.c] {
            b.0 = b.0.min(p);
            b.1 = b.1.max(p);
        }
    }
    for (i, b) in world.bodies.iter().enumerate() {
        let (lo, hi) = bounds[i];
        let mid = (lo + hi) * 0.5;
        if !b.source.contains('/') && Vec2::new(mid.x - c.x, mid.z - c.z).length() < half {
            println!("{} [{}] x {:.1}..{:.1} y {:.2}..{:.2} z {:.1}..{:.1}", b.source, b.name, lo.x, hi.x, lo.y, hi.y, lo.z, hi.z);
        }
    }

    let px = 0.25;
    let n = (half * 2.0 / px) as u32;
    let mut img = image::RgbImage::new(n, n);
    let mut contacts = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let x = c.x - half + (i as f32 + 0.5) * px;
            let z = c.z - half + (j as f32 + 0.5) * px;
            world.sphere_contacts(Vec3::new(x, c.y + knee, z), px * 0.6, &mut contacts);
            let col = if let Some(b) = contacts.first().and_then(|&(_, _, tri)| world.body_of(tri)) {
                if b.name.contains("_bar_") {
                    [60, 60, 255]
                } else if !b.source.contains('/') {
                    [255, 160, 0]
                } else {
                    [220, 40, 40]
                }
            } else {
                match world.raycast(Vec3::new(x, c.y + 3.0, z), Vec3::NEG_Y, 10.0) {
                    Some(h) => {
                        let v = (128.0 + (h.point.y - c.y) * 40.0).clamp(0.0, 255.0) as u8;
                        [v, v, v]
                    }
                    None => [0, 0, 0],
                }
            };
            img.put_pixel(i, j, image::Rgb(col));
        }
    }
    let yaw = start.yaw_degrees.to_radians();
    for k in 0..40 {
        let p = c + Vec3::new(yaw.sin(), 0.0, yaw.cos()) * (k as f32 * px);
        let (i, j) = (((p.x - (c.x - half)) / px) as u32, ((p.z - (c.z - half)) / px) as u32);
        if i < n && j < n {
            img.put_pixel(i, j, image::Rgb([0, 255, 0]));
        }
    }
    img.save(out)?;
    println!("start {c:?} yaw {}°; {out}: origin ({}, {}), {px} m/px, +x right, +z down", start.yaw_degrees, c.x - half, c.z - half);
    Ok(())
}
