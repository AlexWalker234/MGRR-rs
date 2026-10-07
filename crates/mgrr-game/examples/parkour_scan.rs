//! Which parkour kinds a stage's collision can produce: runs the free-run
//! analyzer (`player::freerun`, `0x00D89720` + `0x00B8B610`) on a grid of
//! standing spots (every upward surface with 1.8 m of headroom) in 8
//! headings and counts the kinds and the raw records.
//!
//! ```text
//! cargo run --release -p mgrr-game --example parkour_scan -- pa10 [step_m=1]
//! ```
//! Env `SCAN_KIND=<n>` prints the spots giving kind n.

use bevy::prelude::*;
use mgrr_game::collision::load_stage_collision;
use mgrr_game::game::GameVfs;
use mgrr_game::player::freerun::{kind, Query};
use mgrr_game::player::motion::Constants;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let id = args.get(1).map_or("pa10", String::as_str);
    let step: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let show: Option<u32> = std::env::var("SCAN_KIND").ok().and_then(|s| s.parse().ok());
    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    let objects: Vec<(String, Mat4)> = stage
        .instances
        .iter()
        .filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object)
        .map(|i| (stage.models[i.model].name.clone(), i.transform))
        .collect();
    let world = load_stage_collision(&vfs, &stage.desc, &objects);
    let bytes = vfs.0.read("pl/pl0010.dat")?;
    let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
    let k = dat.get("pl0010_constant.bxm").map(Constants::parse).transpose()?.unwrap_or_default();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for t in &world.tris {
        if world.bodies.get(t.body as usize).is_some_and(|b| b.name.to_ascii_lowercase().contains("_bar_")) {
            continue;
        }
        for p in [t.a, t.b, t.c] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    let mut kinds: BTreeMap<u32, usize> = BTreeMap::new();
    let mut records: BTreeMap<&str, usize> = BTreeMap::new();
    let mut spots = 0usize;
    let nx = ((hi.x - lo.x) / step) as i32;
    let nz = ((hi.z - lo.z) / step) as i32;
    for i in 0..=nx {
        for j in 0..=nz {
            let x = lo.x + i as f32 * step;
            let z = lo.z + j as f32 * step;
            let top = Vec3::new(x, hi.y + 1.0, z);
            for h in world.raycast_havok_all(top, Vec3::NEG_Y, hi.y - lo.y + 2.0) {
                if h.normal.y < 0.7 {
                    continue;
                }
                let feet = h.point + Vec3::Y * 0.01;
                if world.raycast(feet, Vec3::Y, 1.8).is_some() {
                    continue;
                }
                spots += 1;
                for d in 0..8 {
                    let a = d as f32 * std::f32::consts::FRAC_PI_4;
                    let fwd = Vec3::new(a.sin(), 0.0, a.cos());
                    let an = Query { world: &world, k: &k, pos: feet, fwd }.analyze();
                    let kd = an.kind();
                    *kinds.entry(kd).or_default() += 1;
                    if show == Some(kd) {
                        // The body straight ahead at the probes' heights (0.175 / 1.175 m).
                        let ahead: Vec<String> = [0.175f32, 1.175]
                            .iter()
                            .filter_map(|&up| world.raycast_havok(feet + Vec3::Y * up, fwd, 10.0))
                            .filter_map(|h| world.body_of(h.tri).map(|b| format!("{} [{}] {:#x}", b.source, b.name, b.attr_flags)))
                            .collect();
                        println!("kind {kd:#x} at {feet:.2?} heading {}° ahead {ahead:?}", d * 45);
                        if std::env::var_os("SCAN_PROFILE").is_some() {
                            // The first hit ahead every 0.25 m up to 3 m.
                            let prof: Vec<String> = (0..13)
                                .map(|i| {
                                    let up = i as f32 * 0.25;
                                    match world.raycast_havok(feet + Vec3::Y * up, fwd, 10.0) {
                                        Some(h) => format!("{up:.2}:{:.2}", h.t),
                                        None => format!("{up:.2}:-"),
                                    }
                                })
                                .collect();
                            println!("  profile {}", prof.join(" "));
                        }
                    }
                    for (n, v) in [
                        ("low", an.low.valid),
                        ("middle", an.middle.valid),
                        ("middle_cat", an.middle_cat.valid),
                        ("high", an.high.valid),
                        ("anyway_high", an.anyway_high.is_some()),
                        ("short_cliff", an.short_cliff.valid),
                        ("long_cliff", an.long_cliff.valid),
                        ("uneven", an.uneven.valid),
                        ("cat_leap", an.cat_leap.valid),
                        ("sliding", an.sliding.valid),
                        ("dive_roll", an.dive_roll.valid),
                    ] {
                        if v {
                            *records.entry(n).or_default() += 1;
                        }
                    }
                }
            }
        }
    }
    println!("{id}: {spots} spots x 8 headings");
    let name = |k: u32| match k {
        kind::NONE => "none",
        kind::LOW_OVER_JUMP => "LowOverJump",
        kind::MIDDLE_OVER_JUMP => "MiddleOverJump",
        kind::MIDDLE_WALL_POP => "MiddleWallPop",
        kind::MIDDLE_CAT_LEAP => "MiddleCatLeap",
        kind::HIGH_OVER_JUMP => "HighOverJump",
        kind::ANYWAY_HIGH_JUMP => "AnywayHighJump",
        kind::LONG_CLIFF => "LongCliff",
        kind::SHORT_CLIFF => "ShortCliff",
        kind::UNEVEN_CLIFF => "UnevenCliff",
        kind::CAT_LEAP => "CatLeap",
        kind::SLIDING => "Sliding",
        kind::DIVE_ROLL => "DiveRoll",
        _ => "?",
    };
    for (k, n) in &kinds {
        println!("kind {k:#04x} {:<15} {n}", name(*k));
    }
    for (r, n) in &records {
        println!("record {r:<12} {n}");
    }
    Ok(())
}
