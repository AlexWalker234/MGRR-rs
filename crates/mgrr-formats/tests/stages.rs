//! Stage format tests (BXM, SCR, LY2) against the retail install. They need
//! the game, so they are `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_formats::ly2::Ly2;
use mgrr_formats::scr::Scr;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::Wta;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashSet};

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

fn is_container(p: &str) -> bool {
    [".dat", ".dtt", ".evn", ".eff"].iter().any(|e| p.ends_with(e))
}

/// Every binary XML (`BXM\0` / `XML\0` magic), loose or inside a DAT.
#[test]
#[ignore = "needs the retail game install"]
fn all_bxm_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    let (mut ok, mut total) = (0usize, 0usize);
    let mut by_ext = BTreeMap::<String, usize>::new();
    let mut failures = Vec::new();
    let mut check = |name: &str, d: &[u8]| {
        if !Bxm::is_bxm(d) {
            return;
        }
        total += 1;
        *by_ext.entry(name.rsplit('.').next().unwrap_or("").to_string()).or_default() += 1;
        match Bxm::parse(d) {
            Ok(_) => ok += 1,
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    };
    for p in &paths {
        let Ok(bytes) = vfs.read(p) else { continue };
        if is_container(p) {
            let Ok(dat) = Dat::parse(&bytes) else { continue };
            for e in &dat.entries {
                if let Some(d) = dat.bytes(e) {
                    check(&format!("{p}/{}", e.name), d);
                }
            }
        } else {
            check(p, &bytes);
        }
    }
    eprintln!("by extension {by_ext:?}");
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!("BXM parse: {ok}/{total}");
    assert!(total > 1000);
    assert!(failures.is_empty(), "{} of {total} BXMs failed", failures.len());
}

/// Every `.scr` and its embedded WMB4 models; texture refs resolved against
/// the room's `<room>scr.wtb` plus the stage's common `<rX00>cmn.wtb`/`scr.wtb`.
#[test]
#[ignore = "needs the retail game install"]
fn all_scr_and_ly2_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    let (mut scr_ok, mut scr_total, mut wmb_ok, mut wmb_total) = (0, 0, 0, 0);
    let (mut ly2_ok, mut ly2_total, mut inst, mut inst_resolved) = (0, 0, 0, 0);
    let (mut tex_refs, mut tex_found) = (0usize, 0usize);
    let mut missing_objects = BTreeMap::<String, usize>::new();
    let mut missing_flags = BTreeMap::<(u32, u32), usize>::new();
    let mut albedo = (0usize, 0usize);
    let mut failures = Vec::new();
    // Texture ids per stage folder's common room (rX00.dtt).
    let mut common_ids = BTreeMap::<String, HashSet<u32>>::new();
    let wtb_ids = |dtt_path: &str| -> HashSet<u32> {
        let mut s = HashSet::new();
        if let Ok(b) = vfs.read(dtt_path) {
            if let Ok(d) = Dat::parse(&b) {
                for e in d.entries.iter().filter(|e| e.name.ends_with(".wtb")) {
                    if let Ok(w) = Wta::parse(d.bytes(e).unwrap_or(&[])) {
                        s.extend(w.entries.iter().map(|e| e.id));
                    }
                }
            }
        }
        s
    };
    for p in paths.iter().filter(|p| p.starts_with("st") && p.ends_with(".dat")) {
        let (dir, file) = p.split_once('/').unwrap();
        let common = format!("{dir}/r{}00.dtt", &file[1..2]);
        let common = common_ids.entry(dir.to_string()).or_insert_with(|| wtb_ids(&common)).clone();
        let own = wtb_ids(&p.replace(".dat", ".dtt"));
        let bytes = vfs.read(p).unwrap();
        let dat = Dat::parse(&bytes).unwrap();
        for e in &dat.entries {
            let d = dat.bytes(e).unwrap_or(&[]);
            if e.name.ends_with(".scr") {
                scr_total += 1;
                match Scr::parse(d) {
                    Ok(s) => {
                        scr_ok += 1;
                        for m in &s.models {
                            wmb_total += 1;
                            match Wmb::parse(m.wmb) {
                                Ok(w) => {
                                    wmb_ok += 1;
                                    // Per material slot (the same ref can serve several).
                                    for mt in w.materials.iter().flat_map(|m| &m.textures) {
                                        let Some(t) = w.textures.get(mt.texture as usize) else { continue };
                                        tex_refs += 1;
                                        let hit = own.contains(&t.id) || common.contains(&t.id);
                                        if mt.slot == 0 {
                                            albedo.0 += hit as usize;
                                            albedo.1 += 1;
                                        }
                                        if hit {
                                            tex_found += 1;
                                        } else {
                                            *missing_flags.entry((mt.slot, t.flags)).or_default() += 1;
                                        }
                                    }
                                }
                                Err(err) => failures.push(format!("{p}/{}/{}: {err}", e.name, m.name)),
                            }
                        }
                    }
                    Err(err) => failures.push(format!("{p}/{}: {err}", e.name)),
                }
            } else if e.name.ends_with(".ly2") {
                ly2_total += 1;
                match Ly2::parse(d) {
                    Ok(l) => {
                        ly2_ok += 1;
                        for g in &l.groups {
                            inst += g.instances.len();
                            let obj = format!("{}/{}.dat", g.prefix, g.object_id());
                            if vfs.exists(&obj) {
                                inst_resolved += g.instances.len();
                            } else {
                                *missing_objects.entry(obj).or_default() += g.instances.len();
                            }
                        }
                    }
                    Err(err) => failures.push(format!("{p}/{}: {err}", e.name)),
                }
            }
        }
    }
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!("SCR parse: {scr_ok}/{scr_total}, embedded WMB4: {wmb_ok}/{wmb_total}");
    eprintln!("SCR material texture slots found in room/common WTBs: {tex_found}/{tex_refs}");
    eprintln!("  albedo (slot 0): {}/{}", albedo.0, albedo.1);
    eprintln!("unresolved material texture slots by (slot, ref flags): {missing_flags:?}");
    eprintln!("LY2 parse: {ly2_ok}/{ly2_total}, instances {inst}, object DAT found for {inst_resolved}");
    eprintln!("missing objects: {missing_objects:?}");
    assert!(scr_total > 200 && ly2_total > 100);
    assert!(failures.is_empty(), "{} failures", failures.len());
}
