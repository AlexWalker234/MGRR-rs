//! The light manager on R-00's data (`sta/ra00.dat`): Works, graphic areas,
//! room lights, the Work blend. Needs the game:
//! `cargo test -p mgrr-stage --test lights -- --include-ignored --nocapture`.

use glam::Vec3;
use mgrr_formats::dat::Dat;
use mgrr_stage::gad::GadWork;
use mgrr_stage::light::{self, LightManager, WorkEntry};
use mgrr_vfs::Vfs;

fn r00() -> LightManager {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let bytes = vfs.read("sta/ra00.dat").unwrap();
    let dat = Dat::parse(&bytes).unwrap();
    let works = GadWork::parse_all(dat.get("ra00_00.gad").unwrap()).unwrap();
    let areas = light::parse_gaa(dat.get("ra00_gaa.bxm").unwrap()).unwrap();
    LightManager::new(works.into_iter().map(|work| WorkEntry { room: 0xA00, work }).collect(), areas, mgrr_stage::room_id("ra00"))
}

#[test]
#[ignore = "needs the retail game install"]
fn r00_areas_pick_works_and_blend() {
    let mut m = r00();
    assert_eq!(m.works.len(), 14);
    assert_eq!(m.areas.len(), 7);
    // Every lighting area names a Work of ra00 (room 0xA00).
    for a in &m.areas {
        let f = a.filter.expect("lighting area");
        assert_eq!(f.z as i32, 0xA00, "{}", a.name);
        assert!(m.find_work(0xA00, f.x as u32).is_some(), "{}", a.name);
    }
    // Outside every area: the common room's Work 0, at once.
    m.update(Some(Vec3::new(0.0, -1000.0, 0.0)), 1.0);
    let w0 = m.target.unwrap();
    assert_eq!(m.works[w0].work.no, 0);
    assert_eq!(m.counter, 0.0);
    // Into GID01 (Work 1): a 5 s (150-frame) blend.
    let inside = Vec3::new(300.0, 10.0, 150.0);
    m.update(Some(inside), 1.0);
    assert_eq!(m.works[m.target.unwrap()].work.no, 1);
    assert_eq!(m.counter, 149.0);
    for _ in 0..149 {
        m.update(Some(inside), 1.0);
    }
    assert_eq!(m.counter, 0.0);
    assert_eq!(m.current, light::LightState::from_work(&m.works[m.target.unwrap()].work));
    let f = m.frame(inside);
    println!("Work 1: {} active room lights, light 0 dir {:?} colour {:?}", f.active.len(), f.dir[0], f.dir_col[0]);
    // Ranking for a stage object at the area's centre.
    let slots = light::select_lights(&f, &light::LightObject { category: 3, group: -1, center: inside, radius: 5.0 });
    println!("slots {slots:?}");
}

/// `m_noiseParam` / `m_noiseCol` (the final pass's noise, `0x00A20B10`).
#[test]
#[ignore = "needs the retail game install"]
fn r00_noise_params() {
    let m = r00();
    for w in &m.works {
        println!("work {}: noiseParam {:?} noiseCol {:?}", w.work.no, w.work.noise_param, w.work.noise_col);
    }
    assert!(m.works.iter().all(|w| w.work.noise_col.w.is_finite()));
}
