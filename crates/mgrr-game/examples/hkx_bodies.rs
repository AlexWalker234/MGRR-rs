//! Lists the rigid bodies of every `*_col.hkx` in a DAT: name, broad-phase
//! quality and the stored `collisionFilterInfo` (low 5 bits = layer).
//!
//! ```text
//! cargo run --release -p mgrr-game --example hkx_bodies -- sta/ra04.dat
//! ```

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let vfs = mgrr_vfs::Vfs::open_default()?;
    for path in &a[1..] {
        let bytes = vfs.read(path)?;
        let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".hkx")) {
            let Ok(scene) = mgrr_formats::hkx::physics::PhysicsScene::parse(dat.bytes(e).unwrap_or(&[])) else {
                println!("{path}/{}: parse error", e.name);
                continue;
            };
            if std::env::var("HKX_RAW").is_ok() {
                let f = mgrr_formats::hkx::HkxFile::parse(dat.bytes(e).unwrap_or(&[]))?;
                for (_, b) in f.of_class("hkpRigidBody") {
                    let mut b = b.clone();
                    b.fields.retain(|(n, _)| n != "motion");
                    println!("{path}/{}: {:?}", e.name, b);
                }
                continue;
            }
            for b in &scene.bodies {
                println!("{path}/{}: {:<48} quality {} filter {:#x} (layer {})", e.name, b.name, b.quality, b.collision_filter, b.collision_filter & 0x1F);
            }
        }
    }
    Ok(())
}
