//! Lists an effect's emitter records: primitive kind, lifetime, bone, flags.
//!
//! ```text
//! cargo run --release -p mgrr-game --example est_dump -- em/em0200.dat 2
//! ```

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let vfs = mgrr_vfs::Vfs::open_default()?;
    let mut lib = mgrr_fx::EffectLibrary::load_core(&vfs)?;
    let pack = if a[1] == "core" { mgrr_fx::CORE_PACK } else { lib.add_dat(&vfs, &a[1])?.ok_or_else(|| anyhow::anyhow!("no effects in {}", a[1]))? };
    for id in &a[2..] {
        let id: u32 = id.parse()?;
        let Some(e) = lib.effect(pack, id) else { println!("{id}: none"); continue };
        println!("EST {id}: {} records", e.records.len());
        for (i, r) in e.records.iter().enumerate() {
            println!("  {i}: kind {} life {} bone {} flags {:#x} model {:?} frames {}", r.part.kind, r.part.lifetime, r.part.bone, r.part.flags, r.model, r.frames);
            println!("     blend {} shader {} variant {} rate {} flags2 {:#x} sub {}", r.texture.blend, r.texture.shader, r.texture.shimmer, r.texture.rate, r.part.flags2, r.part.sub_id);
        }
    }
    Ok(())
}
