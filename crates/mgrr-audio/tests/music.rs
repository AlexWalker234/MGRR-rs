//! Interactive music over the retail install (`#[ignore]`d; run with
//! `cargo test -p mgrr-audio -- --include-ignored`).

use mgrr_audio::bgm::{BgmDirector, EnemyInfo};
use mgrr_audio::{SoundEngine, OUTPUT_RATE};
use mgrr_vfs::Vfs;

fn rms_db(buf: &[f32]) -> f32 {
    let ms = buf.iter().map(|s| s * s).sum::<f32>() / buf.len().max(1) as f32;
    10.0 * (ms + 1e-20).log10()
}

/// Renders R-00's stage BGM through the BGM director for `seconds`, with an
/// enemy in combat from `battle_at` (if any). Returns the soundtrack and the
/// music log.
fn render_pa10(vfs: &Vfs, seconds: f32, battle_at: Option<f32>) -> (Vec<f32>, Vec<String>, Vec<String>) {
    let mut e = SoundEngine::from_install(vfs).unwrap();
    e.load_bank("BGM.bnk", vfs.read_any("sound/bgm/BGM.bnk").unwrap()).unwrap();
    e.load_dat_banks(vfs, "sta/ra00.dat").unwrap();
    let mut d = BgmDirector::new(0xa10);
    d.boot(&mut e);
    d.phase_start(&mut e, "start");
    let mut out = Vec::new();
    for tick in 0..(seconds * 60.0) as usize {
        let t = tick as f32 / 60.0;
        let enemy = battle_at.filter(|&b| t >= b).map(|_| EnemyInfo { nearest: 10.0, combat: Some(10.0) });
        d.tick(&mut e, enemy);
        out.extend(e.render_ticks(1));
    }
    let log = e.music_log().iter().map(|m| format!("{:.3} {}", m.at as f64 / OUTPUT_RATE as f64, m.what)).collect();
    (out, log, d.log.clone())
}

/// Every event of every BGM bank that plays a music object starts music and
/// renders 3 s without panicking; most produce sound.
#[test]
#[ignore = "needs the retail game install"]
fn every_music_event_plays() {
    use mgrr_formats::bnk::{Bank, HircKind};
    use mgrr_formats::dat::Dat;
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let mut sources: Vec<(String, Vec<u8>)> = ["sound/bgm/BGM.bnk", "sound/bgm/BGM_DLC2.bnk", "sound/bgm/BGM_DLC3.bnk"]
        .iter()
        .map(|p| (p.to_string(), vfs.read_any(p).unwrap()))
        .collect();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat") && !p.starts_with("ui/")).collect();
    for p in paths {
        let Ok(bytes) = vfs.read(&p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.starts_with("BGM_") && e.name.ends_with(".bnk")) {
            sources.push((format!("{p}/{}", e.name), dat.bytes(e).unwrap_or(&[]).to_vec()));
        }
    }
    let (mut events, mut started, mut audible) = (0, 0, 0);
    let mut silent = Vec::new();
    for (name, bytes) in &sources {
        let bank = Bank::parse(bytes).unwrap();
        let objs: std::collections::HashMap<u32, &HircKind> = bank.hirc.iter().map(|o| (o.id, &o.kind)).collect();
        let music_events: Vec<u32> = bank
            .hirc
            .iter()
            .filter(|o| match &o.kind {
                HircKind::Event(actions) => actions.iter().any(|a| match objs.get(a) {
                    Some(HircKind::Action(act)) => {
                        act.kind == 0x0403 && matches!(objs.get(&act.target), Some(HircKind::MusicSwitch(_) | HircKind::MusicRanSeq(_) | HircKind::MusicSegment(_)))
                    }
                    _ => false,
                }),
                _ => false,
            })
            .map(|o| o.id)
            .collect();
        if music_events.is_empty() {
            continue;
        }
        // A fresh engine per bank keeps the decoded-media cache small.
        let mut e = SoundEngine::from_install(&vfs).unwrap();
        e.load_bank("BGM.bnk", vfs.read_any("sound/bgm/BGM.bnk").unwrap()).unwrap();
        e.load_bank(name, bytes.clone()).unwrap();
        for ev in music_events {
            events += 1;
            e.stop_all();
            let before = e.stats.music_started;
            e.post_event(ev, 0);
            if e.stats.music_started > before {
                started += 1;
            }
            let buf = e.render_ticks(180);
            if rms_db(&buf) > -60.0 {
                audible += 1;
            } else {
                silent.push(format!("{name}: {}", e.names.label(ev)));
            }
        }
    }
    eprintln!("music events {events}, started {started}, audible within 3 s {audible}; silent: {silent:?}");
    assert_eq!(started, events);
    assert!(audible * 10 >= events * 8, "{audible}/{events} audible");
}

/// A switch change while the next playlist segment is already scheduled:
/// `bgm_Stage_Prologue = Break` at 8 s leaves the first Main segment on the
/// next bar (rule `* -> Break`: sync next bar, 200 ms fade-out), not after
/// the pre-scheduled second segment.
#[test]
#[ignore = "needs the retail game install"]
fn pa10_break_on_next_bar() {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let mut e = SoundEngine::from_install(&vfs).unwrap();
    e.load_bank("BGM.bnk", vfs.read_any("sound/bgm/BGM.bnk").unwrap()).unwrap();
    e.load_dat_banks(&vfs, "sta/ra00.dat").unwrap();
    let mut d = BgmDirector::new(0xa10);
    d.boot(&mut e);
    d.phase_start(&mut e, "start");
    let (g, v) = (e.names.resolve("bgm_Stage_Prologue"), e.names.resolve("Break"));
    let mut during = Vec::new();
    for tick in 0..(14 * 60) {
        if tick == 8 * 60 {
            e.set_switch(0, g, v);
        }
        if tick == 10 * 60 {
            during = e.music_status();
        }
        d.tick(&mut e, None);
        e.render_ticks(1);
    }
    let log: Vec<String> = e.music_log().iter().map(|m| m.what.clone()).collect();
    eprintln!("{log:#?}");
    // Main segment 1: entry cue at 2.217 s; it inherits the switch's meter
    // (115 bpm 4/4, bar 2.087 s) → bars at 2.217 + 2.087k s; the first after
    // 8 s is 8.478 s (its exit cue, where segment 2 was already scheduled, is
    // 10.565 s).
    assert!(log.iter().any(|l| l.contains("= Break: node 715346925 -> 839389111 at 8.478s (sync type 2)")), "{log:?}");
    assert_eq!(during[0].segments, vec![839389111], "{during:?}");
    // Break is a single segment: the switch has nothing after it.
    assert!(e.music_status().is_empty());
}

#[test]
#[ignore = "needs the retail game install"]
fn pa10_stage_bgm_and_battle_layer() {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let (calm, log, _) = render_pa10(&vfs, 16.0, None);
    let (battle, log_b, dir_b) = render_pa10(&vfs, 16.0, Some(8.0));
    for l in &log_b {
        eprintln!("{l}");
    }
    // Intro (switch Intro) → Main at the Intro's exit cue (2217 ms), then the
    // playlist's second segment at the first one's exit cue (2087 + 8478 ms).
    assert!(log.iter().any(|l| l.contains("-> 715346925 at 2.217s")), "{log:?}");
    assert!(log.iter().any(|l| l.contains("1057745232 -> 329672866 at exit cue 10.565s")), "{log:?}");
    // The director saw the enemy and posted the battle status → High layer.
    assert!(dir_b.iter().any(|l| l == "bgm_pa10_statusSB_battle"), "{dir_b:?}");
    assert!(log_b.iter().any(|l| l.contains("bgm_High_Low Low -> High at 8.00s over 1.00s")), "{log_b:?}");
    // Identical until the transition, different (and louder) after it.
    let at = |t: f32| (t * OUTPUT_RATE as f32) as usize * 2;
    assert_eq!(calm[..at(7.99)], battle[..at(7.99)]);
    let diff: Vec<f32> = calm[at(9.5)..at(16.0)].iter().zip(&battle[at(9.5)..at(16.0)]).map(|(a, b)| a - b).collect();
    let (c, b) = (rms_db(&calm[at(9.5)..at(16.0)]), rms_db(&battle[at(9.5)..at(16.0)]));
    eprintln!("after 9.5 s: calm {c:.1} dB, battle {b:.1} dB, difference {:.1} dB", rms_db(&diff));
    assert!(rms_db(&diff) > -40.0);
    assert!(b > c + 1.0);
    assert!(c > -40.0, "music is audible");
}
