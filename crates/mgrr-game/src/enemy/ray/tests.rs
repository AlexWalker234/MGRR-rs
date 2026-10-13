use super::*;

#[test]
fn completed_part_sequences_stop_prompting() {
    for (kind, armor, weapon, first_bit, all_bits) in [(0xE, 0xE, 0xF, 0x10, 0x30), (0x10, 0x10, 0x11, 0x40, 0xC0)] {
        assert_eq!(available_part(kind, 0), Some(armor));
        assert_eq!(available_part(kind, first_bit), Some(weapon));
        assert_eq!(available_part(kind, all_bits), None);
        assert_eq!(available_part(weapon, all_bits), None);
    }
    assert_eq!(available_part(0xC, 0), Some(0xC));
    assert_eq!(available_part(0xC, 1), Some(0x13));
    assert_eq!(available_part(0xC, 5), Some(0x12));
    assert_eq!(available_part(0xC, 7), None);
    assert_eq!(available_part(0xD, 8), None);
}

#[test]
fn part_damage_uses_original_float_parameters() {
    use mgrr_formats::battle_param::BattleParam;
    let params = BattleParams { records: (0x2E..=0x31).map(|id| BattleParam {
        id, ints: [999; 6], floats: [id as f32 + 0.75, 0.0, 0.0, 0.0],
        unknown: 0, by_difficulty: [10.0, 20.0, 30.0, 40.0], tail: [0; 3],
    }).collect() };
    for (region, expected) in [(0x12, 0x2E), (0x13, 0x31), (0x14, 0x31), (0x15, 0x30), (0x16, 0x2F), (0x17, 0x2F), (0x18, 0x2F), (0x19, 0x2F)] {
        assert_eq!(part_cut_damage(&params, region, 1), expected);
        assert_eq!(part_cut_damage(&params, region, 2), 20);
    }
    assert_eq!(part_cut_damage(&params, 0x10, 1), 0);
}

#[test]
fn difficulty_values() {
    assert_eq!(by_difficulty(1, 60.0, 30.0, 6.0), 60.0);
    assert_eq!(by_difficulty(2, 60.0, 30.0, 6.0), 30.0);
    assert_eq!(by_difficulty(4, 60.0, 30.0, 6.0), 6.0);
}

/// RAY's data: the body (145 bones, capsule hit bodies with their part
/// names), the map's partner units (`0x10E` → `Pl0010_9060`), the
/// battle parameters (3000 hit points on Normal), the turns' directions.
#[test]
#[ignore]
fn ray_assets() {
    let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let body = super::super::assets::EnemyBody::load(&vfs, RAY01).unwrap();
    assert_eq!(body.wmb.bones.len(), 145);
    eprintln!("RAY hit bodies: {:?}", body.hit_bodies.iter().map(|b| &b.part).collect::<Vec<_>>());
    assert!(body.hit_bodies.iter().any(|h| h.part == "rfoot" && h.capsule.is_some()), "{:?}", body.hit_bodies.iter().map(|h| &h.part).collect::<Vec<_>>());
    let class = super::super::assets::RayClass::load(&vfs, RAY01).unwrap();
    assert_eq!(super::super::assets::param_hp(&class.params, 0x22, 1), 3000);
    for id in 0x2A..=0x2D {
        eprintln!("RAY armor scale {id:#x}: {:?}", class.params.float_for_difficulty(id, 1));
    }
    for region in [0x12, 0x13, 0x15, 0x16] {
        let damage = part_cut_damage(&class.params, region, 1);
        assert!(damage > 0, "part {region:#x} has no completion damage");
        eprintln!("RAY part {region:#x} completion damage: {damage}");
    }
    let mut lib = class.motion_lib(mgrr_anim::Skeleton::from_wmb(&body.wmb)).unwrap();
    assert_eq!(lib.map.get(0x10E).map(|u| u.motion.as_str()), Some("Pl0010_9060"));
    assert!(lib.motion("Pl0010_9060").is_some());
    // 0051 turns right (negative yaw), 0059 left.
    for (name, sign) in [("em0200_0051", -1.0), ("em0200_0059", 1.0)] {
        let m = lib.motion(name).unwrap();
        let (_, e0) = m.sample_root(0.0);
        let (_, e1) = m.sample_root(m.loop_frames());
        assert!((e1.y - e0.y) * sign > 1.0, "{name}: {}", e1.y - e0.y);
    }
    let two = super::super::assets::RayClass::load(&vfs, RAY02).unwrap();
    let body2 = super::super::assets::EnemyBody::load(&vfs, RAY02).unwrap();
    let mut lib2 = two.motion_lib(mgrr_anim::Skeleton::from_wmb(&body2.wmb)).unwrap();
    let u = lib2.map.get(0x2A).unwrap().motion.clone();
    assert!(lib2.motion(&u).is_some(), "{u}");
}
