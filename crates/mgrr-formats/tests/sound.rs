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

/// Interactive-music objects: every music object in every bank parses
/// exactly (checked above) and is self-consistent: children / playlist
/// segments / switch targets resolve, clips reference their track's sources,
/// segments have entry ≤ exit ≤ duration, meters are sane.
#[test]
#[ignore = "needs the retail game install"]
fn music_hierarchy_consistent() {
    use mgrr_formats::bnk::PlaylistItem;
    let vfs = vfs();
    let banks = all_banks(&vfs);
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut problems = Vec::new();
    let mut streamed = std::collections::BTreeSet::new();
    for (p, b) in &banks {
        let bank = Bank::parse(b).unwrap();
        let ids: std::collections::HashSet<u32> = bank.hirc.iter().map(|o| o.id).collect();
        let check = |problems: &mut Vec<String>, what: &str, id: u32, owner: u32| {
            if id != 0 && !ids.contains(&id) {
                problems.push(format!("{p}: {what} {id} of {owner} missing"));
            }
        };
        for o in &bank.hirc {
            if let Some(m) = o.music() {
                for c in &m.children {
                    check(&mut problems, "child", *c, o.id);
                }
                if !(1.0..=400.0).contains(&m.meter.tempo) || m.meter.beats_per_bar == 0 {
                    problems.push(format!("{p}: {} meter {:?}", o.id, m.meter));
                }
            }
            match &o.kind {
                HircKind::MusicSegment(s) => {
                    *counts.entry("segments").or_default() += 1;
                    *counts.entry("markers").or_default() += s.markers.len();
                    if s.markers.len() < 2 || s.entry_ms() > s.exit_ms() + 1e-3 || s.exit_ms() > s.duration_ms + 1.0 {
                        problems.push(format!("{p}: segment {} cues {:?} duration {}", o.id, s.markers, s.duration_ms));
                    }
                }
                HircKind::MusicTrack(t) => {
                    *counts.entry("tracks").or_default() += 1;
                    *counts.entry("clips").or_default() += t.clips.len();
                    for c in &t.clips {
                        if !t.sources.iter().any(|s| s.source_id == c.source_id) {
                            problems.push(format!("{p}: track {} clip source {} not in sources", o.id, c.source_id));
                        }
                    }
                    for s in &t.sources {
                        if s.stream_type != 0 {
                            streamed.insert(s.file_id);
                        }
                    }
                    if t.track_type > 3 {
                        problems.push(format!("{p}: track {} type {}", o.id, t.track_type));
                    }
                }
                HircKind::MusicSwitch(s) => {
                    *counts.entry("switches").or_default() += 1;
                    *counts.entry("transition rules").or_default() += s.rules.len();
                    for (_, n) in &s.switches {
                        check(&mut problems, "switch target", *n, o.id);
                    }
                    if s.group_type > 1 {
                        problems.push(format!("{p}: switch {} group type {}", o.id, s.group_type));
                    }
                }
                HircKind::MusicRanSeq(s) => {
                    *counts.entry("playlists").or_default() += 1;
                    *counts.entry("transition rules").or_default() += s.rules.len();
                    fn walk(it: &PlaylistItem, out: &mut Vec<(u32, u32)>) {
                        if it.children.is_empty() {
                            out.push((it.segment, it.rs_type));
                        }
                        for c in &it.children {
                            walk(c, out);
                        }
                    }
                    let mut leaves = Vec::new();
                    walk(&s.playlist, &mut leaves);
                    for (seg, _) in leaves {
                        check(&mut problems, "playlist segment", seg, o.id);
                    }
                    if s.playlist.rs_type > 3 {
                        problems.push(format!("{p}: playlist {} type {}", o.id, s.playlist.rs_type));
                    }
                }
                HircKind::State(props) => {
                    *counts.entry("states").or_default() += 1;
                    if props.is_empty() {
                        problems.push(format!("{p}: state {} without properties", o.id));
                    }
                }
                _ => {}
            }
        }
    }
    // Streamed music media are in the stream archives.
    let mut in_cpk = std::collections::HashSet::new();
    for c in ["stream.cpk", "stream_dlc1.cpk", "stream_dlc2.cpk", "stream_dlc3.cpk"] {
        for e in &vfs.open_loose_cpk(&format!("sound/{c}")).unwrap().cpk.entries {
            if let Ok(id) = e.path.rsplit('/').next().unwrap_or("").trim_end_matches(".wem").parse::<u32>() {
                in_cpk.insert(id);
            }
        }
    }
    let missing: Vec<_> = streamed.iter().filter(|id| !in_cpk.contains(id)).collect();
    eprintln!("music objects {counts:?}; streamed music files {} ({} not in stream*.cpk)", streamed.len(), missing.len());
    for p in problems.iter().take(20) {
        eprintln!("PROBLEM {p}");
    }
    assert!(problems.is_empty(), "{} problems", problems.len());
    assert!(missing.is_empty(), "missing streamed music {missing:?}");
    assert!(counts["segments"] > 500 && counts["switches"] > 50);
    // Init.bnk STMG: bgm_High_Low Low -> High 1 s, High -> Low 5 s.
    let init = vfs.read_any("sound/Init.bnk").unwrap();
    let st = Bank::parse(&init).unwrap().settings.expect("STMG");
    let hl = st.state_groups.iter().find(|g| g.id == 1_800_213_327).expect("bgm_High_Low");
    assert_eq!(hl.transition_ms(545_371_365, 3_550_808_449), 1000);
    assert_eq!(hl.transition_ms(3_550_808_449, 545_371_365), 5000);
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
