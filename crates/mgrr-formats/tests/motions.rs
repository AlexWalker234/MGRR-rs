//! Motion (`.mot`) tests against the retail install. They need the game, so
//! they are `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::mot::{Curve, Mot};
use mgrr_formats::wmb::Wmb;
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// Parses every `.mot` inside every DAT (and loose `.mot`) in the install.
#[test]
#[ignore = "needs the retail game install"]
fn all_mots_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    let (mut ok, mut total) = (0usize, 0usize);
    let mut failures = Vec::new();
    let mut encodings = BTreeMap::<i8, usize>::new();
    let mut tracks = BTreeMap::<u8, usize>::new();
    let mut flags = BTreeMap::<u16, usize>::new();
    let mut unk14 = BTreeMap::<u32, usize>::new();
    let mut unk_rec = BTreeMap::<i16, usize>::new();
    let mut keys_past_end = 0usize;
    let mut versions = BTreeMap::<u32, usize>::new();
    let mut anomalies = Vec::new();
    let mut check = |name: &str, d: &[u8], failures: &mut Vec<String>| {
        total += 1;
        match Mot::parse(d) {
            Ok(m) => {
                ok += 1;
                *flags.entry(m.flags).or_default() += 1;
                *versions.entry(m.version).or_default() += 1;
                *unk14.entry(m.unknown_14).or_default() += 1;
                for r in &m.records {
                    *encodings.entry(r.encoding).or_default() += 1;
                    *tracks.entry(r.track).or_default() += 1;
                    *unk_rec.entry(r.unknown).or_default() += 1;
                    if let Curve::Hermite(k) = &r.curve {
                        if k.last().is_some_and(|k| k.frame >= m.frame_count.max(1)) {
                            keys_past_end += 1;
                        }
                    }
                    let v = r.curve.sample(m.frame_count as f32 * 0.5);
                    if !v.is_finite() {
                        // Retail data bug: em0205_907f bone 0x908 track 0 is a
                        // type-5 curve whose base value is -inf.
                        anomalies.push(format!("{name}: non-finite sample in bone {:#x} track {}", r.bone, r.track));
                    }
                }
            }
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    };
    for p in &paths {
        if p.ends_with(".mot") {
            let d = vfs.read(p).unwrap();
            check(p, &d, &mut failures);
            continue;
        }
        if !(p.ends_with(".dat") || p.ends_with(".evn") || p.ends_with(".eff")) {
            continue;
        }
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".mot")) {
            let Some(d) = dat.bytes(e) else { continue };
            check(&format!("{p}/{}", e.name), d, &mut failures);
        }
    }
    eprintln!("versions {versions:x?}");
    eprintln!("encodings {encodings:?}");
    eprintln!("tracks {tracks:?}");
    eprintln!("flags {flags:x?}");
    eprintln!("header +0x14 {unk14:x?}");
    eprintln!("record +0x06 {unk_rec:?}");
    eprintln!("hermite curves with a key at/after frame_count: {keys_past_end}");
    for a in &anomalies {
        eprintln!("data anomaly: {a}");
    }
    assert!(anomalies.len() <= 1, "unexpected non-finite samples");
    for f in failures.iter().take(40) {
        eprintln!("FAIL {f}");
    }
    eprintln!("MOT parse: {ok}/{total}");
    assert!(total > 0);
    assert!(failures.is_empty(), "{} of {total} MOTs failed", failures.len());
}

/// Raiden's motions (pl0010) address bones of his body model (pl0100) by
/// global bone id.
#[test]
#[ignore = "needs the retail game install"]
fn raiden_motion_bones_resolve() {
    let vfs = vfs();
    let body = vfs.read("pl/pl0100.dat").unwrap();
    let body = Dat::parse(&body).unwrap();
    let wmb = Wmb::parse(body.get("pl0100.wmb").unwrap()).unwrap();
    let anims = vfs.read("pl/pl0010.dat").unwrap();
    let anims = Dat::parse(&anims).unwrap();
    let idle = Mot::parse(anims.get("pl0010_0000.mot").unwrap()).unwrap();
    assert_eq!(idle.name, "pl0010_0000");
    assert_eq!(idle.frame_count, 131);
    let mut missing = BTreeMap::<i16, usize>::new();
    let mut hit = 0;
    for r in &idle.records {
        if r.bone < 0 {
            continue;
        }
        match wmb.bone_by_id(r.bone) {
            Some(_) => hit += 1,
            None => *missing.entry(r.bone).or_default() += 1,
        }
    }
    eprintln!("resolved {hit} records; ids not in pl0100: {:x?}", missing.keys().collect::<Vec<_>>());
    assert!(hit > 150);
}
