//! Finds which DAT/DTT members hold given texture ids (WTA/WTB id tables).
//! `MGRR_TEX_IDS=0da7bff1,3619f83e cargo test -p mgrr-d3d9 --test find_textures -- --ignored --nocapture`

use mgrr_formats::dat::Dat;
use mgrr_formats::wta::Wta;
use mgrr_vfs::Vfs;

#[test]
#[ignore = "needs the game install"]
fn find_textures() {
    let ids: Vec<u32> = std::env::var("MGRR_TEX_IDS")
        .unwrap_or_else(|_| "0da7bff1,7fd4929a,3619f83e,4e9c16f4,50e2db38,1fbc0984".into())
        .split(',')
        .filter_map(|s| u32::from_str_radix(s.trim(), 16).ok())
        .collect();
    let vfs = Vfs::open_default().unwrap();
    let paths: Vec<String> = vfs.files().map(|(p, _, _)| p.to_string()).filter(|p| p.ends_with(".dat") || p.ends_with(".dtt")).collect();
    for p in &paths {
        let Ok(d) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&d) else { continue };
        for e in &dat.entries {
            let n = e.name.to_ascii_lowercase();
            if !(n.ends_with(".wta") || n.ends_with(".wtb")) {
                continue;
            }
            let Some(b) = dat.bytes(e) else { continue };
            let Ok(wta) = Wta::parse(b) else { continue };
            for t in &wta.entries {
                if ids.contains(&t.id) {
                    println!("{:08x} in {p} / {} (flags {:08x}, {} bytes)", t.id, e.name, t.flags, t.size);
                }
            }
        }
    }
}
