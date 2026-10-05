//! Simulation smoke test over real effect packs (`--include-ignored`).

use glam::Mat4;
use mgrr_fx::trail::TrailStyle;
use mgrr_fx::{EffectInstance, EffectLibrary};
use mgrr_vfs::Vfs;

#[test]
#[ignore = "needs the retail game install"]
fn simulate_core_and_raiden_effects() {
    let vfs = Vfs::open_default().expect("install");
    let mut lib = EffectLibrary::load_core(&vfs).unwrap();
    let pl = lib.add_dat(&vfs, "pl/pl000f.dat").unwrap().unwrap();
    let ra = lib.add_dat(&vfs, "sta/ra00.dat").unwrap().unwrap();
    let mut simulated = 0;
    let mut max_particles = 0;
    for pack in [0, pl, ra] {
        let ids: Vec<u32> = lib.packs[pack].effects.iter().map(|e| e.id).collect();
        for id in ids {
            let Some(mut fx) = EffectInstance::new(&lib, pack, id, Mat4::IDENTITY, 1) else { continue };
            if fx.is_empty() {
                continue;
            }
            let mut sprites = Vec::new();
            let mut ribbons = Vec::new();
            for _ in 0..120 {
                fx.step(&lib, 1.0, None);
            }
            fx.sprites(&lib, &mut sprites);
            fx.ribbons(&lib, glam::Vec3::new(0.0, 2.0, -10.0), &mut ribbons);
            for s in &sprites {
                assert!(s.position.is_finite() && s.size.is_finite() && s.color.is_finite(), "{pack}:{id}");
            }
            for r in &ribbons {
                assert!(r.vertices.iter().all(|v| v.position.is_finite()), "{pack}:{id}");
            }
            max_particles = max_particles.max(fx.particle_count());
            simulated += 1;
        }
    }
    eprintln!("simulated {simulated} effects for 2 s, max {max_particles} particles");
    assert!(simulated > 200);
    let style = TrailStyle::from_effect(&lib, pl, 0, 0x0200_0000).expect("Raiden trail");
    assert_eq!(style.layers.len(), 3);
}
