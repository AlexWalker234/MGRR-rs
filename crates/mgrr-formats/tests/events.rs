//! In-engine events (`.evn`) against the retail install: every scene event
//! `event/ev*.evn` and every phase event inside `pha/*.dat` → `<phase>.evn`
//! parses; R-00's camera keys are where `docs/cutscenes.md` says.
//! Needs the game: `cargo test -p mgrr-formats --test events -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::evn::{self, Event};
use mgrr_vfs::Vfs;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

#[test]
#[ignore = "needs the retail game install"]
fn every_event_parses() {
    let vfs = vfs();
    let (mut scene, mut phase, mut seqs) = (0, 0, 0);
    let paths: Vec<String> = vfs.files().map(|p| p.0.to_string()).collect();
    for p in paths.iter().filter(|p| p.starts_with("event/") && p.ends_with(".evn")) {
        let ev = Event::parse(&vfs.read(p).unwrap()).unwrap_or_else(|e| panic!("{p}: {e}"));
        seqs += ev.seqs.iter().map(|s| s.1.len()).sum::<usize>();
        scene += 1;
    }
    // Phase DATs (`pha/`, `ph*/`) and room DATs (`st*/`) carry `<name>.evn`.
    for p in paths.iter().filter(|p| p.ends_with(".dat") && (p.starts_with("ph") || p.starts_with("st"))) {
        let bytes = vfs.read(p).unwrap();
        let dat = Dat::parse(&bytes).unwrap();
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".evn")) {
            for (id, b) in evn::phase_events(dat.bytes(e).unwrap()).unwrap() {
                let ev = Event::parse(&b).unwrap_or_else(|err| panic!("{p} ev{id:04x}: {err}"));
                assert!(ev.frames() > 0, "{p} ev{id:04x}");
                seqs += ev.seqs.iter().map(|s| s.1.len()).sum::<usize>();
                phase += 1;
            }
        }
    }
    eprintln!("{scene} scene events, {phase} phase events, {seqs} commands");
    assert!(scene >= 50 && phase >= 100);
}

#[test]
#[ignore = "needs the retail game install"]
fn r00_ray_event_cameras() {
    let vfs = vfs();
    let bytes = vfs.read("pha/pa15.dat").unwrap();
    let dat = Dat::parse(&bytes).unwrap();
    let evs = evn::phase_events(dat.get("pa15.evn").unwrap()).unwrap();
    let cf01 = Event::parse(&evs.iter().find(|e| e.0 == 0xCF01).unwrap().1).unwrap();
    assert_eq!(cf01.cuts, vec![116, 64, 221]);
    let cam = cf01.seq("Camera");
    assert_eq!(cam.len(), 3);
    assert!(cam.iter().all(|s| s.id == evn::SYSTEM_ID && s.i("Type") == 1 && s.i("MotionNo") == 0xA010 + s.cut as i64));
    let w = Event::parse(&evs.iter().find(|e| e.0 == 0x2000).unwrap().1).unwrap();
    let c = w.seq("Camera");
    assert_eq!(c.len(), 5);
    assert_eq!(c[0].i("InterType"), 1);
    assert!((c[0].f("Fovy") - 0.191986).abs() < 1e-6);
}
