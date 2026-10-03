//! Effect format tests (EFF/EFT packs, EST/SST emitter tables) against the
//! retail install. `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::eff::EffPack;
use mgrr_formats::est::{Est, BLOCK_TYPES};
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// Every `.eff` member of every DAT (recursing into `.evn` event DATs),
/// paired with the `.eft` of the matching `.dtt`; every EST/SST, texture
/// file and effect model inside.
#[test]
#[ignore = "needs the retail game install"]
fn all_effects_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect();
    let mut eff = (0usize, 0usize, 0usize); // ok, total, empty
    let mut est = (0usize, 0usize);
    let mut records = 0usize;
    let mut tex = (0usize, 0usize);
    let mut models = (0usize, 0usize);
    let mut kinds = BTreeMap::<i16, usize>::new();
    let mut blocks = BTreeMap::<&str, usize>::new();
    let mut failures = Vec::new();

    fn effs<'a>(dat: &Dat<'a>, out: &mut Vec<(String, &'a [u8])>) {
        for e in &dat.entries {
            let Some(b) = dat.bytes(e) else { continue };
            if e.name.ends_with(".eff") {
                out.push((e.name.clone(), b));
            } else if e.name.ends_with(".evn") {
                if let Ok(inner) = Dat::parse(b) {
                    effs(&inner, out);
                }
            }
        }
    }

    for p in &paths {
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        let mut list = Vec::new();
        effs(&dat, &mut list);
        if list.is_empty() {
            continue;
        }
        // Localised DATs (`pl0800_us.dat`) share the base object's `.dtt`.
        let dtt_path = [p.replace(".dat", ".dtt"), p.replace("_us.dat", ".dtt")].into_iter().find(|d| vfs.exists(d));
        let dtt_bytes = dtt_path.map(|d| vfs.read(&d).unwrap_or_default()).unwrap_or_default();
        let dtt = Dat::parse(&dtt_bytes).ok();
        for (name, data) in list {
            eff.1 += 1;
            if data.is_empty() {
                eff.2 += 1;
                eff.0 += 1;
                continue;
            }
            let eft = dtt.as_ref().and_then(|d| d.get(&name.replace(".eff", ".eft")));
            let pack = match EffPack::parse(data, eft) {
                Ok(pk) => pk,
                Err(e) => {
                    failures.push(format!("{p}/{name}: {e}"));
                    continue;
                }
            };
            eff.0 += 1;
            for e in &pack.ests {
                est.1 += 1;
                match Est::parse(e.data) {
                    Ok(t) => {
                        est.0 += 1;
                        records += t.records.len();
                        for r in &t.records {
                            if let Some(pt) = r.part() {
                                *kinds.entry(pt.kind).or_default() += 1;
                            }
                            for b in &r.blocks {
                                *blocks.entry(BLOCK_TYPES[b.slot].2).or_default() += 1;
                            }
                        }
                    }
                    Err(err) => failures.push(format!("{p}/{name}/{}: {err}", e.id)),
                }
            }
            for t in &pack.textures {
                tex.1 += 1;
                match t.wtp.map(|wtp| TextureSet::from_wta_wtp(t.wta, wtp)) {
                    Some(Ok(_)) => tex.0 += 1,
                    Some(Err(err)) => failures.push(format!("{p}/{name}/tex {}: {err}", t.id)),
                    None => failures.push(format!("{p}/{name}/tex {}: no wtp in eft", t.id)),
                }
            }
            for m in &pack.models {
                models.1 += 1;
                let ok = Dat::parse(m.dat)
                    .ok()
                    .and_then(|d| d.find_ext("wmb").and_then(|e| d.bytes(e)).map(|w| Wmb::parse(w).is_ok()))
                    .unwrap_or(false);
                if ok {
                    models.0 += 1;
                } else {
                    failures.push(format!("{p}/{name}/model {:04x}", m.id));
                }
            }
        }
    }
    eprintln!("block counts {blocks:?}");
    eprintln!("PART kinds {kinds:?}");
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!(
        "EFF packs {}/{} ({} empty), EST/SST {}/{} ({records} records), texture files {}/{}, effect models {}/{}",
        eff.0, eff.1, eff.2, est.0, est.1, tex.0, tex.1, models.0, models.1
    );
    assert!(est.1 > 8000);
    assert!(failures.is_empty(), "{} failures", failures.len());
}
