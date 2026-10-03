//! Stage loading against the retail install (`#[ignore]`d; run with
//! `cargo test -- --include-ignored`).

use mgrr_stage::{resolve, Stage};
use mgrr_vfs::Vfs;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// R-00's first phase: common room ra00 + ra01/ra03, player start, lighting.
#[test]
#[ignore = "needs the retail game install"]
fn pa10_loads() {
    let vfs = vfs();
    let desc = resolve(&vfs, "pa10").unwrap();
    assert_eq!(desc.stage_dir, "sta");
    assert_eq!(desc.common_room.as_deref(), Some("ra00"));
    assert_eq!(desc.rooms, ["ra01", "ra03"]);
    let p = desc.player.unwrap();
    assert!((p.position.x - 37.7).abs() < 1e-3 && (p.yaw_degrees - 129.0).abs() < 1e-3);
    let stage = Stage::load(&vfs, desc).unwrap();
    assert_eq!(stage.stats.rooms, 3);
    assert_eq!(stage.stats.map_pieces, 7 + 15 + 25);
    assert_eq!(stage.stats.object_instances, 2 + 43);
    assert!(stage.stats.objects_missing.is_empty());
    let l = stage.lighting.unwrap();
    assert_eq!(l.key_angles, [61.0, 259.0]);
    assert!(l.fog_far > l.fog_near);
    // Every placed piece ends up near the play area, not at a bogus origin.
    let (lo, hi) = stage.bounds().unwrap();
    eprintln!("bounds {lo} .. {hi}");
    assert!(hi.x - lo.x > 500.0);
}

#[test]
#[ignore = "needs the retail game install"]
fn subphase_and_rooms() {
    let vfs = vfs();
    let d = resolve(&vfs, "pa10:road_start").unwrap();
    assert_eq!(d.subphase.as_deref(), Some("road_start"));
    assert!((d.player.unwrap().yaw_degrees - 90.0).abs() < 1e-3);
    let d = resolve(&vfs, "ra01,ra03").unwrap();
    assert_eq!(d.common_room.as_deref(), Some("ra00"));
    assert!(d.player.is_none());
    assert!(resolve(&vfs, "pa10:nope").is_err());
}
