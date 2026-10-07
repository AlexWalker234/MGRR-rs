//! Headless player simulation: runs the controller (`player::controller`)
//! and the follow camera on a stage's collision with an input script, the
//! same way the game's fixed step does, and prints the state. Handy to lay
//! out a capture route before rendering it.
//!
//! ```text
//! cargo run --release -p mgrr-game --example player_sim -- \
//!     crates/mgrr-game/examples/pa10_player.input [every_ticks=15] [seconds] [stage=pa10]
//! ```
//!
//! Lines: time, state, motion, feet position, yaw, grounded, camera yaw /
//! pitch / distance and camera factor entry; a line is also printed on every
//! state change, and `pop` lines report ticks where the body rose more than
//! 8 cm outside a jump or vault (with the contacts that caused it).

use bevy::prelude::*;
use mgrr_anim::Skeleton;
use mgrr_game::collision::load_stage_collision;
use mgrr_game::follow_cam::{CamFactors, FollowCam};
use mgrr_game::game::GameVfs;
use mgrr_game::input::{pad_from_raw, InputScript, Key};
use mgrr_game::player::controller::Controller;
use mgrr_game::player::motion::MotionLib;
use mgrr_game::player::{motion_number, physics};
use std::collections::BTreeSet;
use std::sync::Arc;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        anyhow::bail!("usage: player_sim <input script> [every_ticks] [seconds] [stage]");
    };
    let script = InputScript::load(std::path::Path::new(path))?;
    let every: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(15).max(1);
    let secs: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(script.end_tick() as f32 / 60.0 + 2.0);
    let stage_id = args.get(4).map_or("pa10", String::as_str);

    let vfs = GameVfs(Arc::new(mgrr_vfs::Vfs::open_default()?));
    let desc = mgrr_stage::resolve(&vfs, stage_id)?;
    let stage = mgrr_stage::Stage::load(&vfs, desc)?;
    let start = stage.desc.player.unwrap_or(mgrr_stage::PlayerStart { position: Vec3::ZERO, yaw_degrees: 0.0 });
    let objects: Vec<(String, Mat4)> = stage
        .instances
        .iter()
        .filter(|i| stage.models[i.model].kind == mgrr_stage::ModelKind::Object)
        .map(|i| (stage.models[i.model].name.clone(), i.transform))
        .collect();
    let world = load_stage_collision(&vfs, &stage.desc, &objects);
    let files = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat")?;
    let (wmb, _) = files.model()?;
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat")?, "pl0010", Skeleton::from_wmb(&wmb))?;
    let yaw = start.yaw_degrees.to_radians();
    let mut c = Controller::new(lib, start.position, yaw);
    let mut cam = FollowCam::new(CamFactors::load(&vfs)?, start.position, yaw);
    let phase = stage.desc.phase.as_deref().and_then(mgrr_stage::costume::phase_number).unwrap_or(0);
    c.prologue = mgrr_stage::costume::Loadout::for_phase(phase, &mgrr_stage::costume::SaveLoadout::default()).category == 1;
    let mut cam_yaw = yaw;
    let mut prev_held = 0;
    let mut contacts = Vec::new();
    for tick in 0..(secs * 60.0) as u64 {
        let raw = script.at(tick);
        let prev = if tick > 0 { script.at(tick - 1).keys } else { BTreeSet::new() };
        let pressed: BTreeSet<Key> = raw.keys.difference(&prev).copied().collect();
        let pad = pad_from_raw(&raw, prev_held, &pressed);
        prev_held = pad.held;
        let before = c.act.name();
        let p0 = c.body.pos;
        let out = c.tick(&pad, cam_yaw, &world);
        for fx in &out.fx {
            println!("   fx {:.2}: EST {} at {:?} (gear {}, {})", tick as f32 / 60.0, fx.est, fx.at, c.gear, c.player.name());
        }
        for cut in &out.cuts {
            println!("   cut {:.2}: normal {:.2?} through {:.2?} (slow world {:.2} player {:.2}, energy {:.0})", tick as f32 / 60.0, cut.plane.normal, cut.plane.normal * cut.plane.d, c.slow.world_rate(), c.slow.player_rate(), c.energy.total());
        }
        if c.body.pos.y - p0.y > 0.08 && !before.starts_with("Jump") && !before.starts_with("Vault") {
            for h in physics::SPHERES {
                world.sphere_contacts(p0 + Vec3::Y * h, physics::RADIUS, &mut contacts);
                for (n, depth, tri) in &contacts {
                    println!("   pop {:.2}: sphere {h:.2} normal {n:.2?} depth {depth:.3} body {:?}", tick as f32 / 60.0, world.body_of(*tri).map(|b| &b.name));
                }
            }
        }
        if c.blade.is_some() {
            cam.yaw = c.yaw;
        }
        cam.tick(c.body.pos, c.yaw, motion_number(c.player.name()), phase, &pad, Some(&world));
        cam_yaw = cam.yaw;
        if tick % every == 0 || before != c.act.name() {
            let p = c.body.pos;
            println!(
                "{:6.2} {:10} {:14}{} {} g{} lean {:5.1} pos ({:7.2} {:6.2} {:7.2}) yaw {:6.1} ground {} cam yaw {:6.1} pitch {:5.1} dist {:4.2} {:?}",
                tick as f32 / 60.0,
                c.act.name(),
                c.player.name(),
                if c.player.mirrored() { "m" } else { " " },
                format!("{}{}{}", if c.drawn { "D" } else { "s" }, c.player.overlay_name().map_or(String::new(), |n| format!("+{}", &n[n.len() - 4..])), if c.sheath_in_hand { "h" } else { "" }),
                c.gear,
                c.lean,
                p.x,
                p.y,
                p.z,
                c.yaw.to_degrees(),
                c.body.grounded as u8,
                cam.yaw.to_degrees(),
                cam.pitch.to_degrees(),
                (cam.eye - cam.target_point).length(),
                cam.entry.map(|i| cam.factors.entries[i].name.as_str()),
            );
        }
    }
    Ok(())
}
