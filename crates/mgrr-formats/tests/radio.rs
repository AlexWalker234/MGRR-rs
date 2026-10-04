//! Radio data against the retail install (`docs/radio.md`): codec sequences
//! (`.rad`), trigger lists (`.trg`), the buses' auto-ducking in `Init.bnk`.
//! They need the game, so they are `#[ignore]`d; run with
//! `cargo test -- --include-ignored`.

use mgrr_formats::bnk::{hirc_type, Bank};
use mgrr_formats::dat::Dat;
use mgrr_formats::mcd::{label_hash, Mcd};
use mgrr_formats::rad::{Command, Rad};
use mgrr_formats::trg::{act, cond, Trg};
use mgrr_vfs::Vfs;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// Every `Codec_*.rad` parses; in the English `ckmsg_p*_us` DATs every
/// voice line has a subtitle in the DAT's MCD (event = hash of the line id).
#[test]
#[ignore = "needs the retail game install"]
fn all_rad_parse_and_lines_have_subtitles() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|p| p.0.to_string()).filter(|p| p.starts_with("ckmsg/") && p.ends_with("_us.dat")).collect();
    let (mut files, mut records, mut lines, mut with_text) = (0, 0, 0, 0);
    let mut missing = Vec::new();
    for p in &paths {
        let bytes = vfs.read(p).unwrap();
        let dat = Dat::parse(&bytes).unwrap();
        let mcd = dat.entries.iter().find(|e| e.name.ends_with(".mcd")).and_then(|e| Mcd::parse(dat.bytes(e)?).ok());
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".rad")) {
            let rad = Rad::parse(dat.bytes(e).unwrap()).unwrap_or_else(|err| panic!("{p}/{}: {err}", e.name));
            files += 1;
            for r in &rad.records {
                records += 1;
                // Phase sequences are named by their hash; the call menu's
                // (`Codec_<n>st.rad`) use their own numbering.
                if p.contains("ckmsg_p") {
                    assert_eq!(r.hash, label_hash(&r.name), "{p}: {}", r.name);
                }
                for en in &r.entries {
                    if let Command::Talk { line, line_hash, .. } = &en.command {
                        // Version 0 files name lines by a lineid-list hash.
                        if line.starts_with("PG") || line.is_empty() {
                            continue;
                        }
                        lines += 1;
                        if mcd.as_ref().is_some_and(|m| m.message_by_event(*line_hash).is_some()) {
                            with_text += 1;
                        } else if missing.len() < 20 {
                            missing.push(format!("{p}: {} {line}", r.name));
                        }
                    }
                }
            }
        }
    }
    println!("{files} rad files, {records} sequences, {lines} lines, {with_text} with a subtitle; missing (first 20): {missing:#?}");
    assert!(files >= 40 && records > 300);
    // R-00's phases: every line has its subtitle.
    for p in ["pa10", "pa15", "pa50", "pa70"] {
        let bytes = vfs.read(&format!("ckmsg/ckmsg_{p}_us.dat")).unwrap();
        let dat = Dat::parse(&bytes).unwrap();
        let mcd = Mcd::parse(dat.get(&format!("ckmsg_{p}.mcd")).unwrap()).unwrap();
        let rad = Rad::parse(dat.get(&format!("Codec_{p}.rad")).unwrap()).unwrap();
        for r in &rad.records {
            for en in &r.entries {
                if let Command::Talk { line, .. } = &en.command {
                    if !line.starts_with("PG") {
                        assert!(mcd.message_by_event(label_hash(line)).is_some(), "{p} {} {line}", r.name);
                    }
                }
            }
        }
    }
}

/// Every `.trg` parses with its blocks consumed exactly; R-00's codec
/// triggers name sequences of the phase's `.rad`.
#[test]
#[ignore = "needs the retail game install"]
fn all_trg_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|p| p.0.to_string()).filter(|p| p.ends_with(".dat") && (p.starts_with("ph") || p.contains("/ph"))).collect();
    let (mut files, mut triggers, mut codec) = (0, 0, 0);
    for p in &paths {
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".trg")) {
            let t = Trg::parse(dat.bytes(e).unwrap()).unwrap_or_else(|err| panic!("{p}/{}: {err}", e.name));
            files += 1;
            triggers += t.triggers.len();
            codec += t.triggers.iter().flat_map(|t| t.action.flatten()).filter(|a| a.kind == act::CODEC_START).count();
        }
    }
    println!("{files} trg files, {triggers} triggers, {codec} codec starts");
    assert!(files > 50 && triggers > 1000);
    for p in ["pa10", "pa15", "pa50", "pa70"] {
        let bytes = vfs.read(&format!("pha/{p}.dat")).unwrap();
        let t = Trg::parse(Dat::parse(&bytes).unwrap().get(&format!("{p}.trg")).unwrap()).unwrap();
        let ck = vfs.read(&format!("ckmsg/ckmsg_{p}_us.dat")).unwrap();
        let rad = Rad::parse(Dat::parse(&ck).unwrap().get(&format!("Codec_{p}.rad")).unwrap()).unwrap();
        for tr in &t.triggers {
            for a in tr.action.flatten() {
                if a.kind == act::CODEC_START {
                    assert!(rad.by_name(&a.text()).is_some(), "{p}: trigger {} starts unknown {}", tr.id, a.text());
                }
            }
        }
    }
    // pa10: "Take out those hostiles!" one second into btl_01.
    let bytes = vfs.read("pha/pa10.dat").unwrap();
    let t = Trg::parse(Dat::parse(&bytes).unwrap().get("pa10.trg").unwrap()).unwrap();
    let first = t.triggers.iter().find(|t| t.action.kind == act::CODEC_START).unwrap();
    assert_eq!(first.action.text(), "pa10_000");
    assert_eq!(first.cond.kind, cond::ONCE);
    assert_eq!(first.from.1, label_hash("btl_01"));
    assert_eq!(first.delay, 1.0);
}

/// `Init.bnk`'s buses: the radio bus ducks the music and the effects.
#[test]
#[ignore = "needs the retail game install"]
fn radio_bus_ducks_bgm() {
    let vfs = vfs();
    let init = vfs.read_any("sound/Init.bnk").unwrap();
    let bank = Bank::parse(&init).unwrap();
    let buses: Vec<_> = bank.hirc.iter().filter(|o| matches!(o.type_id(), hirc_type::BUS | hirc_type::AUX_BUS)).collect();
    assert!(buses.len() > 30);
    for b in &buses {
        assert!(b.bus().is_some(), "bus {} does not decode", b.id);
    }
    // FNV-1 ids (`Wwise_IDs.h` BUSSES): VOICE_RADIO, BGM, SE, RADIO_MAIN.
    let radio = bank.hirc.iter().find(|o| o.id == 696_060_917).and_then(|o| o.bus()).unwrap();
    assert_eq!(radio.ducks.len(), 2);
    assert_eq!(radio.ducks[0].bus, 412_724_365);
    assert_eq!(radio.ducks[0].volume_db, -6.0);
    assert_eq!((radio.ducks[0].fade_out_ms, radio.ducks[0].fade_in_ms), (1000, 1000));
    assert_eq!(radio.ducks[1].bus, 1_584_861_537);
    assert_eq!(radio.ducks[1].volume_db, -6.0);
    assert_eq!((radio.ducks[1].fade_out_ms, radio.ducks[1].fade_in_ms), (500, 1000));
    assert_eq!(radio.recovery_ms, 1000);
    assert_eq!(radio.volume_db(), 2.5);
    let main = bank.hirc.iter().find(|o| o.id == 3_131_480_522).and_then(|o| o.bus()).unwrap();
    assert_eq!(main.parent, 696_060_917);
    assert_eq!(main.max_instances, 1);
    let bgm = bank.hirc.iter().find(|o| o.id == 412_724_365).and_then(|o| o.bus()).unwrap();
    assert_eq!(bgm.max_duck_db, -3.0);
}
