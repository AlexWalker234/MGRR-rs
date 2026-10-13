//! Root motion of animation-map units: frames and the root's travel.
//!
//! ```text
//! cargo run --release -p mgrr-game --example motion_root -- em/em0200.dat em0200 0x1d 0x1e 0x89
//! ```
//!
//! `MODEL_DAT=em/em0142.dat` names the body when the motion library is a separate pack
//! (the soldiers' `em/em0012.dat`).

use mgrr_game::player::motion::MotionLib;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let vfs = mgrr_vfs::Vfs::open_default()?;
    // Raiden's motions (`pl/pl0010.dat`) have no model: his body's skeleton.
    let model_dat = if a[1].contains("pl0010") { "pl/pl0100.dat".to_string() } else { std::env::var("MODEL_DAT").unwrap_or_else(|_| a[1].clone()) };
    let files = mgrr_vfs::object::ObjectFiles::load(&vfs, &model_dat)?;
    let (wmb, _) = files.model()?;
    let mut lib = MotionLib::load(vfs.read(&a[1])?, &a[2], mgrr_anim::Skeleton::from_wmb(&wmb))?;
    for id in &a[3..] {
        let id = u32::from_str_radix(id.trim_start_matches("0x"), 16)?;
        let Some(u) = lib.map.get(id).cloned() else { println!("{id:#x}: no unit"); continue };
        let Some(m) = lib.motion(&u.motion) else { println!("{id:#x} {}: no motion", u.motion); continue };
        let n = m.loop_frames();
        let (r0, _) = m.sample_root(0.0);
        let (r1, e1) = m.sample_root(n);
        let mut path = 0.0;
        let mut prev = r0;
        for f in 1..=n as usize {
            let (r, _) = m.sample_root(f as f32);
            path += (r - prev).length();
            prev = r;
        }
        println!("{id:#x} {}: {n} frames, root {r0:.2?} -> {r1:.2?} (net {:.2} m, path {path:.2} m), yaw {:.1}°", u.motion, (r1 - r0).length(), e1.y.to_degrees());
    }
    Ok(())
}
