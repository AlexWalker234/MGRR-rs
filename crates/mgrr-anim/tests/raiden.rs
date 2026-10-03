//! Raiden (pl0100 body + pl0010 motions) against the retail install.
//! `cargo test -p mgrr-anim -- --include-ignored`.

use mgrr_anim::{Motion, Pose, Skeleton};
use mgrr_formats::dat::Dat;
use mgrr_formats::mot::Mot;
use mgrr_formats::wmb::Wmb;
use mgrr_vfs::Vfs;

fn load() -> (Skeleton, Vfs) {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let body = vfs.read("pl/pl0100.dat").unwrap();
    let wmb = Wmb::parse(Dat::parse(&body).unwrap().get("pl0100.wmb").unwrap()).unwrap();
    (Skeleton::from_wmb(&wmb), vfs)
}

fn motion(vfs: &Vfs, skel: &Skeleton, name: &str) -> Motion {
    let d = vfs.read("pl/pl0010.dat").unwrap();
    let dat = Dat::parse(&d).unwrap();
    let mot = Mot::parse(dat.get(name).unwrap()).unwrap();
    Motion::bind(&mot, skel)
}

/// Feet stay on the ground (y ~ 0) through the idle loop and every bone
/// stays within a person-sized box: a wrong euler order or composition
/// lifts / sinks the feet or throws limbs out.
#[test]
#[ignore = "needs the retail game install"]
fn idle_feet_on_ground() {
    let (skel, vfs) = load();
    let idle = motion(&vfs, &skel, "pl0010_0000.mot");
    assert_eq!(idle.unresolved, 0);
    // 0x702/0x703 sit at the feet in bind pose but are motion-driven helper
    // bones (not skinned), so the ankles (0x012/0x016) are checked.
    let ankles = [skel.index_of(0x012).unwrap(), skel.index_of(0x016).unwrap()];
    let head = skel.index_of(0x005).unwrap();
    let mut pose = Pose::default();
    let mut world = Vec::new();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let mut first = None;
    let mut slide: f32 = 0.0;
    for f in 0..idle.frame_count {
        idle.sample(&skel, f as f32, &mut pose);
        skel.world_matrices(&pose, &mut world);
        let at = ankles.map(|a| world[a].w_axis.truncate());
        let first = *first.get_or_insert(at);
        for (p, q) in at.iter().zip(&first) {
            lo = lo.min(p.y);
            hi = hi.max(p.y);
            slide = slide.max((*p - *q).length());
        }
        let hy = world[head].w_axis.y;
        assert!((1.4..1.9).contains(&hy), "frame {f}: head y {hy}");
        for m in &world {
            assert!(m.w_axis.truncate().length() < 2.5);
        }
    }
    // Bind-pose ankle height is 0.035 (foot flat on y = 0).
    // Planted feet: with X-then-Y-then-Z eulers the ankles move < 1 cm over
    // the loop (the reverse order slides them by several cm).
    eprintln!("idle ankle height range {lo:.3} .. {hi:.3}, max ankle movement {slide:.4}");
    assert!(lo > 0.0 && hi < 0.15, "ankles {lo} .. {hi}");
    assert!(slide < 0.01, "ankles slide {slide}");
}
