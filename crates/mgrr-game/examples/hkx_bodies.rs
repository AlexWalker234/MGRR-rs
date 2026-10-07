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
            if std::env::var("HKX_ATTR").is_ok() {
                // The scene nodes' `hkAttr` groups (read by 0x008F92A0).
                let f = mgrr_formats::hkx::HkxFile::parse(dat.bytes(e).unwrap_or(&[]))?;
                let int = |o: Option<usize>| o.and_then(|i| f.object(i)).and_then(|v| v.array("ints").first().and_then(|x| x.as_int()));
                for (_, n) in f.of_class("hkxNode") {
                    for g in n.array("attributeGroups").iter().filter_map(|g| g.as_object().and_then(|i| f.object(i))) {
                        if g.str("name") != Some("hkAttr") {
                            continue;
                        }
                        let mut out = Vec::new();
                        for a in g.array("attributes").iter().filter_map(|a| a.as_struct()) {
                            out.push(format!("{} {:#x}", a.str("name").unwrap_or("?"), int(a.object("value")).unwrap_or(-1)));
                        }
                        println!("{path}/{}: {:<48} {}", e.name, n.str("name").unwrap_or("?"), out.join(", "));
                    }
                }
                continue;
            }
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
