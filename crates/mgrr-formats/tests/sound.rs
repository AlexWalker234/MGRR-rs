//! Sound format tests (Wwise banks, wem headers, wai, sfs tables) against the
//! retail install. `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::bnk::{Bank, HircKind};
use mgrr_formats::dat::Dat;
use mgrr_formats::sfs::Sfs;
use mgrr_formats::wai::Wai;
use mgrr_formats::wem::Wem;
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// Every `.bnk` in the install: DAT members plus the loose banks under
/// `GameData/sound`.
fn all_banks(vfs: &Vfs) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    for p in &paths {
        if p.ends_with(".bnk") {
            out.push((p.clone(), vfs.read(p).unwrap()));
            continue;
        }
        if !p.ends_with(".dat") {
            continue;
        }
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in &dat.entries {
            if e.name.ends_with(".bnk") {
                out.push((format!("{p}/{}", e.name), dat.bytes(e).unwrap_or(&[]).to_vec()));
            }
        }
    }
    for f in ["Init.bnk", "InitDLC3.bnk", "bgm/BGM.bnk", "bgm/BGM_DLC2.bnk", "bgm/BGM_DLC3.bnk"] {
        let p = format!("sound/{f}");
        if let Ok(b) = vfs.read_any(&p) {
            out.push((p, b));
        }
    }
    out
}

#[test]
#[ignore = "needs the retail game install"]
fn all_banks_and_wems_parse() {
    let vfs = vfs();
    let banks = all_banks(&vfs);
    let mut ok = 0usize;
    let mut objects = BTreeMap::<u8, usize>::new();
    let mut inexact = 0usize;
    let mut failures = Vec::new();
    let mut wem = (0usize, 0usize);
    let mut codecs = BTreeMap::<String, usize>::new();
    for (p, b) in &banks {
        match Bank::parse(b) {
            Ok(bank) => {
                ok += 1;
                inexact += bank.warnings.len();
                for w in bank.warnings.iter().take(3) {
                    failures.push(format!("{p}: {w}"));
                }
                for o in &bank.hirc {
                    *objects.entry(o.type_id()).or_default() += 1;
                }
                for m in &bank.media {
                    wem.1 += 1;
                    match bank.media_entry(m).map(Wem::parse) {
                        Some(Ok(w)) => {
                            wem.0 += 1;
                            *codecs.entry(format!("{:?}", w.codec)).or_default() += 1;
                        }
                        Some(Err(e)) => failures.push(format!("{p} wem {}: {e}", m.id)),
                        None => failures.push(format!("{p} wem {}: out of DATA", m.id)),
                    }
                }
            }
            Err(e) => failures.push(format!("{p}: {e}")),
        }
    }
    // Streamed media.
    let mut streams = (0usize, 0usize);
    for c in [
        "stream.cpk",
        "streamEnglish(US).cpk",
        "stream_dlc1.cpk",
        "stream_dlc1English(US).cpk",
        "stream_dlc2.cpk",
        "stream_dlc2English(US).cpk",
        "stream_dlc3.cpk",
        "stream_dlc3English(US).cpk",
    ] {
        let cpk = vfs.open_loose_cpk(&format!("sound/{c}")).unwrap();
        for e in &cpk.cpk.entries {
            streams.1 += 1;
            let d = cpk.read_entry(e).unwrap();
            match Wem::parse(&d) {
                Ok(w) => {
                    streams.0 += 1;
                    *codecs.entry(format!("stream {:?}", w.codec)).or_default() += 1;
                }
                Err(err) => failures.push(format!("{c}/{}: {err}", e.path)),
            }
        }
    }
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!("HIRC objects by type {objects:?}");
    eprintln!("codecs {codecs:?}");
    eprintln!(
        "banks {ok}/{} (inexact objects {inexact}), embedded wems {}/{}, streamed wems {}/{}",
        banks.len(),
        wem.0,
        wem.1,
        streams.0,
        streams.1
    );
    assert!(banks.len() > 440);
    assert!(failures.is_empty(), "{} failures", failures.len());
    assert!(codecs.get("Vorbis").copied().unwrap_or(0) > 1000);
}

#[test]
#[ignore = "needs the retail game install"]
fn pl0010_bank_structure() {
    let vfs = vfs();
    let d = vfs.read("pl/pl0010.dat").unwrap();
    let dat = Dat::parse(&d).unwrap();
    let bank = Bank::parse(dat.get("pl0010.bnk").unwrap()).unwrap();
    assert_eq!(bank.header.version, 72);
    assert_eq!(bank.header.id, 0x91eb264e);
    // pl0010_se_footstep_run = 557954248 (Debug/sound/pl/pl0010.txt).
    let ev = bank.hirc.iter().find(|o| o.id == 557_954_248).expect("footstep event");
    let HircKind::Event(actions) = &ev.kind else { panic!("not an event") };
    assert!(!actions.is_empty());
    let sounds = bank.hirc.iter().filter(|o| matches!(o.kind, HircKind::Sound(_))).count();
    assert!(sounds > 300);
    assert!(bank.hirc.iter().any(|o| matches!(o.kind, HircKind::Attenuation(_))));
}

#[test]
#[ignore = "needs the retail game install"]
fn wai_and_sfs_parse() {
    let vfs = vfs();
    for f in ["sound/WwiseInfo.wai", "sound/WwiseInfoDLC.wai"] {
        let w = Wai::parse(&vfs.read_any(f).unwrap()).unwrap();
        assert!(w.entries.len() > 9000, "{f}");
        assert!(w.entries.windows(2).all(|p| p[0].0 < p[1].0), "{f} not sorted");
        eprintln!("{f}: {} events", w.entries.len());
    }
    let w = Wai::parse(&vfs.read_any("sound/WwiseInfo.wai").unwrap()).unwrap();
    assert_eq!(w.radius(800_547), Some(80.0)); // et0020_se_mov_hovering_up
    for f in ["SeFootstep", "SeFootstep_DLC2", "SeFootstep_DLC3", "SeCollision", "SeCollision_DLC2", "SeCollision_DLC3"] {
        let s = Sfs::parse(&vfs.read_any(&format!("sound/{f}.bin")).unwrap()).unwrap();
        eprintln!("{f}: {} records of {} bytes, {} groups", s.records.len(), s.record_size, s.groups.len());
        assert_eq!(s.record_size, if f.starts_with("SeFoot") { 24 } else { 32 });
    }
}
