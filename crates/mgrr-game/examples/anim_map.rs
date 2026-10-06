//! Dumps an animation map: unit id → motion, loop / mirror, cancel frames.
//!
//! ```text
//! cargo run --release -p mgrr-game --example anim_map -- pl/pl0010.dat pl0010 [filter]
//! ```

use mgrr_game::player::motion::AnimationMap;

fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let dat = a.next().unwrap_or_else(|| "pl/pl0010.dat".into());
    let prefix = a.next().unwrap_or_else(|| "pl0010".into());
    let filter = a.next().unwrap_or_default();
    let vfs = mgrr_vfs::Vfs::open_default()?;
    let bytes = vfs.read(&dat)?;
    let d = mgrr_formats::dat::Dat::parse(&bytes)?;
    let e = d.entries.iter().find(|e| e.name == format!("{prefix}_animationMap.bxm")).ok_or_else(|| anyhow::anyhow!("no map"))?;
    let map = AnimationMap::parse(d.bytes(e).unwrap(), &prefix)?;
    let mut ids: Vec<_> = map.units.keys().copied().collect();
    ids.sort();
    for id in ids {
        let u = &map.units[&id];
        if !u.motion.contains(&filter) {
            continue;
        }
        println!("{id:5} {id:#06x} {} loop {} mirror {} cancel {}+{} interp {:?}", u.motion, u.looping as u8, u.mirror as u8, u.cancel_start, u.cancel_valid, u.interpolate);
    }
    Ok(())
}
