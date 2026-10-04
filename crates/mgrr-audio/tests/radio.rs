//! Radio voices over the stage music (`#[ignore]`d: needs the retail
//! install; `cargo test -p mgrr-audio -- --include-ignored`).

use mgrr_audio::bgm::BgmDirector;
use mgrr_audio::SoundEngine;
use mgrr_vfs::Vfs;

/// `BUSSES::BGM` / `SE` / `RADIO_MAIN` (`Wwise_IDs.h`).
const BGM: u32 = 412_724_365;
const SE: u32 = 1_584_861_537;
const RADIO_MAIN: u32 = 3_131_480_522;

fn rms_db(buf: &[f32]) -> f32 {
    let ms = buf.iter().map(|s| s * s).sum::<f32>() / buf.len().max(1) as f32;
    10.0 * (ms + 1e-20).log10()
}

/// Boris's "choose between light and heavy strikes" (`R00h1000_101010`,
/// 4.3 s) at 5 s into R-00's BGM: the voice plays on `RADIO_MAIN`, the
/// music ducks to −3 dB (the radio's −6 dB floored by BGM's max duck),
/// the effects to −6 dB, and both recover a second after the line.
#[test]
#[ignore = "needs the retail game install"]
fn radio_line_ducks_the_music() {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let mut e = SoundEngine::from_install(&vfs).unwrap();
    e.load_dat_banks(&vfs, "pl/plffff_us.dat").unwrap();
    e.load_bank("BGM.bnk", vfs.read_any("sound/bgm/BGM.bnk").unwrap()).unwrap();
    e.load_dat_banks(&vfs, "sta/ra00.dat").unwrap();
    let mut d = BgmDirector::new(0xa10);
    d.boot(&mut e);
    d.phase_start(&mut e, "start");
    let mut out = Vec::new();
    let mut playing = 0;
    let (mut ducked_bgm, mut ducked_se, mut ended_at) = (0.0f32, 0.0f32, None);
    for tick in 0..(14 * 60) {
        if tick == 5 * 60 {
            playing = e.post_event_playing(e.names.resolve("R00h1000_101010"), 0, 0).expect("radio voice event");
        }
        d.tick(&mut e, None);
        out.extend(e.render_ticks(1));
        if tick == 5 * 60 + 2 {
            let v = e.voices().iter().find(|v| v.playing == playing).expect("voice started");
            assert_eq!(v.bus, RADIO_MAIN);
        }
        if tick == 8 * 60 {
            ducked_bgm = e.buses.duck_db(BGM);
            ducked_se = e.buses.duck_db(SE);
            assert!(e.is_playing(playing));
        }
        if ended_at.is_none() && tick > 5 * 60 && !e.is_playing(playing) {
            ended_at = Some(tick as f32 / 60.0);
        }
    }
    println!("BGM duck {ducked_bgm} dB, SE duck {ducked_se} dB, line ended at {ended_at:?} s");
    assert!((ducked_bgm + 3.0).abs() < 0.01);
    assert!((ducked_se + 6.0).abs() < 0.01);
    let end = ended_at.expect("line ends");
    assert!((9.2..9.5).contains(&end), "line of 4.34 s ended at {end}");
    assert_eq!(e.buses.duck_db(BGM), 0.0, "recovered 1 s + 1 s after the line");
    // Audible on its own: the line rendered without music.
    let mut v = SoundEngine::from_install(&vfs).unwrap();
    v.load_dat_banks(&vfs, "pl/plffff_us.dat").unwrap();
    v.post_event_name("R00h1000_101010", 0);
    let voice = v.render_ticks(4 * 60);
    let s = |t: f32| (t * 48_000.0) as usize * 2;
    println!("voice alone {:.1} dB, mix before {:.1} dB, during {:.1} dB", rms_db(&voice), rms_db(&out[s(2.0)..s(4.5)]), rms_db(&out[s(5.5)..s(9.0)]));
    assert!(rms_db(&voice) > -35.0);
}
