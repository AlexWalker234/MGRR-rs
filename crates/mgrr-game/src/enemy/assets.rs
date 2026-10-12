//! What an enemy type loads, as the exe's startup asks for it.
//!
//! The cyborg soldier class `Em0010` (`0x00B53390`, `docs/enemies.md`) is
//! several objects:
//!
//! | Object | Holds |
//! |---|---|
//! | `em0142` (or `em0010` / `em0140` / `em0144`…) | the body: WMB, textures, `_col.hkx` hit bodies per bone, `CutInfo.bxm`, `.sop` |
//! | `em0012` (`0x20012`, loaded first) | the class: `Em0010_*.mot` + seqs, `Em0010_animationMap.bxm`, `Em0010_battleParameter.bin`, `em0012.bnk`, `em0010.eff` |
//! | `em014f` (`0x2014F`) | extra motions (paired `9400`.., `d0xx` small-blade set) |
//! | `eme012_us` | English voice bank (`em0010_vo_line_*`) |
//! | `wp0030` / `wp0040` / `wp1003` | HF machete / assault rifle / RPG (`0x00B4D020` / `0x00B4D140` / `0x00B3A660`) |

use crate::player::motion::MotionLib;
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_anim::Skeleton;
use mgrr_formats::battle_param::BattleParams;
use mgrr_formats::dat::Dat;
use mgrr_formats::hkx::physics::PhysicsScene;
use mgrr_formats::wmb::Wmb;
use mgrr_vfs::object::ObjectFiles;
use std::sync::Arc;

/// A hit body of `<id>_col.hkx`: a convex hull keyframed to a bone
/// (`<id>_COL._<bone id hex>`), its vertices in the bone's bind frame.
#[derive(Debug, Clone)]
pub struct HitBody {
    pub bone: i16,
    /// Bounds of the hull in the bone's frame (bind pose has no rotation).
    pub min: Vec3,
    pub max: Vec3,
    /// The name's part suffix (`em0200_COL._043_rfoot` → `rfoot`; empty for
    /// the soldiers' `_000_01`-style names).
    pub part: String,
    /// A capsule body (RAY's): segment end points and radius in the bone's
    /// frame; `min` / `max` bound it.
    pub capsule: Option<(Vec3, Vec3, f32)>,
}

/// Reads the per-bone hit bodies of a `_col.hkx`: convex hulls (soldiers,
/// Gekko) and capsules (RAY: `em0200_COL._<bone>_<part>`).
pub fn hit_bodies(bytes: &[u8]) -> Result<Vec<HitBody>> {
    use mgrr_formats::hkx::physics::Shape;
    let scene = PhysicsScene::parse(bytes)?;
    let mut out = Vec::new();
    for b in &scene.bodies {
        // `em0142_COL._00f`, `em0142_COL._000_01`, `em0200_COL._043_rfoot`.
        let Some(tail) = b.name.split("._").nth(1) else { continue };
        let mut fields = tail.splitn(2, '_');
        let Ok(bone) = i16::from_str_radix(fields.next().unwrap_or(""), 16) else { continue };
        let part = fields.next().filter(|p| p.chars().any(|c| c.is_ascii_alphabetic())).unwrap_or("").to_string();
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let mut capsule = None;
        b.shape.visit_leaves(mgrr_formats::hkx::physics::IDENTITY, &mut |s, m| {
            // The leaf's `hkTransform` (column-major).
            let at = |v: [f32; 3]| Vec3::from(mgrr_formats::hkx::physics::transform_point(&m, v));
            match s {
                Shape::ConvexVertices { vertices, .. } => {
                    for v in vertices {
                        let p = at(*v);
                        min = min.min(p);
                        max = max.max(p);
                    }
                }
                Shape::Capsule { a, b, radius } => {
                    let (pa, pb) = (at(*a), at(*b));
                    min = min.min(pa.min(pb) - Vec3::splat(*radius));
                    max = max.max(pa.max(pb) + Vec3::splat(*radius));
                    capsule = Some((pa, pb, *radius));
                }
                _ => {}
            }
        });
        if min.x <= max.x {
            out.push(HitBody { bone, min, max, part, capsule });
        }
    }
    Ok(out)
}

/// One weapon model with its motions (`<wp>_0000` sheathed, `_0001` drawn).
pub struct WeaponAsset {
    pub id: u32,
    pub name: String,
    pub wmb: Wmb,
    pub files: ObjectFiles,
    /// Bone-0 pose of `<wp>_0000` / `<wp>_0001` frame 0.
    pub sheathed: Mat4,
    pub drawn: Mat4,
}

/// Frame 0 of `<name>.mot` for bone 0 of a one-bone weapon.
fn weapon_pose(dat: &Dat, name: &str, skeleton: &Skeleton) -> Mat4 {
    let Some(m) = dat.get(&format!("{name}.mot")).and_then(|b| mgrr_formats::mot::Mot::parse(b).ok()) else { return Mat4::IDENTITY };
    let motion = mgrr_anim::Motion::bind(&m, skeleton);
    let mut pose = skeleton.bind_pose();
    motion.sample(skeleton, 0.0, &mut pose);
    let mut world = Vec::new();
    skeleton.world_matrices(&pose, &mut world);
    world.first().copied().unwrap_or(Mat4::IDENTITY)
}

impl WeaponAsset {
    /// The model from `wp/<name>.dat`; its `_0000` / `_0001` motions from
    /// there or from the weapon's class DAT (`wp0040` → `wp004f.dat`).
    pub fn load(vfs: &mgrr_vfs::Vfs, id: u32) -> Result<WeaponAsset> {
        let name = super::set::object_name(id);
        let files = ObjectFiles::load(vfs, &format!("wp/{name}.dat")).with_context(|| format!("weapon {name}"))?;
        let (wmb, _) = files.model()?;
        let skeleton = Skeleton::from_wmb(&wmb);
        let class_dat = format!("wp/{}f.dat", &name[..5]);
        let class_bytes = vfs.read(&class_dat).ok();
        let own = Dat::parse(&files.dat)?;
        let class = class_bytes.as_deref().and_then(|b| Dat::parse(b).ok());
        let pick = |motion: &str| {
            let key = format!("{motion}.mot");
            if own.get(&key).is_some() {
                weapon_pose(&own, motion, &skeleton)
            } else if let Some(c) = class.as_ref().filter(|c| c.get(&key).is_some()) {
                weapon_pose(c, motion, &skeleton)
            } else {
                Mat4::IDENTITY
            }
        };
        let sheathed = pick(&format!("{name}_0000"));
        let drawn = pick(&format!("{name}_0001"));
        Ok(WeaponAsset { id, name, wmb, files, sheathed, drawn })
    }
}

/// The soldier family's shared data (`em0012` + `em014f`).
pub struct SoldierClass {
    /// Motions, sequences, animation map (`Em0010_*`).
    pub lib_bytes: (Vec<u8>, Vec<u8>),
    pub params: BattleParams,
}

/// One enemy body model (`em0142`, `em0030`): WMB, textures, hit bodies.
pub struct EnemyBody {
    pub id: u32,
    pub name: String,
    pub files: ObjectFiles,
    pub wmb: Arc<Wmb>,
    pub hit_bodies: Vec<HitBody>,
    /// `CutInfo.bxm` (soldiers' bodies).
    pub cut_info: Option<Arc<super::cutinfo::CutInfo>>,
}

pub type SoldierBody = EnemyBody;

impl EnemyBody {
    pub fn load(vfs: &mgrr_vfs::Vfs, id: u32) -> Result<EnemyBody> {
        let name = super::set::object_name(id);
        let files = ObjectFiles::load(vfs, &format!("em/{name}.dat")).with_context(|| format!("enemy body {name}"))?;
        let (wmb, _) = files.model()?;
        let dat = Dat::parse(&files.dat)?;
        let hit = dat.get(&format!("{name}_col.hkx")).map(hit_bodies).transpose()?.unwrap_or_default();
        // The cut regions (`0x00A105C0`; `enemy::cutinfo`).
        let cut_info = dat.get("CutInfo.bxm").and_then(|d| super::cutinfo::CutInfo::parse(d).ok()).map(Arc::new);
        drop(dat);
        info!("{name}: {} bones, {} meshes, {} hit bodies", wmb.bones.len(), wmb.meshes.len(), hit.len());
        Ok(EnemyBody { id, name, files, wmb: Arc::new(wmb), hit_bodies: hit, cut_info })
    }
}

impl SoldierClass {
    /// `em0012` (motions, map, battle parameters) and `em014f` (extra
    /// motions), as `Em0010_startup` requests them (`0x20012`, `0x2014F`).
    pub fn load(vfs: &mgrr_vfs::Vfs) -> Result<SoldierClass> {
        let main = vfs.read("em/em0012.dat").context("em/em0012.dat")?;
        let extra = vfs.read("em/em014f.dat").unwrap_or_default();
        let params = {
            let dat = Dat::parse(&main)?;
            BattleParams::parse(dat.get("Em0010_battleParameter.bin").context("Em0010_battleParameter.bin")?)?
        };
        Ok(SoldierClass { lib_bytes: (main, extra), params })
    }

    /// A motion library bound to a body's skeleton.
    pub fn motion_lib(&self, skeleton: Skeleton) -> Result<MotionLib> {
        let mut lib = MotionLib::load(self.lib_bytes.0.clone(), "Em0010", skeleton)?;
        if !self.lib_bytes.1.is_empty() {
            lib.add_dat(self.lib_bytes.1.clone())?;
        }
        Ok(lib)
    }
}

/// Battle parameter lookups as the enemy code makes them (`0x00AC8660` int /
/// `0x00AC85C0` float through `BattleParameterImplement`): the record's base
/// column is Normal, `by_difficulty` the others (Easy, Hard, Very Hard,
/// Revengeance) — *inferred* from the values (attack 4: 60 on Normal, 30 /
/// 90 / 180 / 600).
pub fn param_int(p: &BattleParams, id: u32, col: usize) -> i32 {
    p.get(id).map_or(0, |r| r.ints[col])
}

/// A hit-point style parameter (int column 4 on Normal) on a difficulty
/// (0 Easy, 1 Normal, 2 Hard, 3 Very Hard, 4 Revengeance: the record's
/// four per-difficulty floats are Easy, Hard, Very Hard, Revengeance —
/// `0x14` of the Gekko: 250 / 187.5 / 375 / 625 / 625; *inferred* order).
pub fn param_hp(p: &BattleParams, id: u32, difficulty: u32) -> i32 {
    let Some(r) = p.get(id) else { return 0 };
    let v = match difficulty {
        1 => return r.ints[4],
        0 => r.by_difficulty[0],
        2 => r.by_difficulty[1],
        3 => r.by_difficulty[2],
        _ => r.by_difficulty[3],
    };
    if v > 0.0 {
        v.round() as i32
    } else {
        r.ints[4]
    }
}

/// An attack's power as the enemy code reads it (`0x00AC8520` →
/// `BattleParameterImplement` slot +8 `0x00D75420`): the record whose
/// `+0x2C` word is `key` (the `AttackTrack` `No`, or the id the caller
/// passes), the first record when none matches; `ints[0]` on Normal, else
/// the difficulty's float when above 0 (`0x00AC4820`). The plain parameter
/// getters (`0x00AC8660`, `param_hp`) look records up by their id instead.
pub fn param_attack(p: &BattleParams, key: u32, difficulty: u32) -> Option<i32> {
    let r = p.by_key(key)?;
    let v = match difficulty {
        1 => return Some(r.ints[0]),
        0 => r.by_difficulty[0],
        2 => r.by_difficulty[1],
        3 => r.by_difficulty[2],
        _ => r.by_difficulty[3],
    };
    Some(if v > 0.0 { v.round() as i32 } else { r.ints[0] })
}

/// An attack's damage on a difficulty (`ints[0]` on Normal, the
/// per-difficulty floats otherwise — the soldier's slash 40: 20 / 60 / 120 /
/// 400).
pub fn param_damage(p: &BattleParams, id: u32, difficulty: u32) -> Option<i32> {
    let r = p.get(id)?;
    let v = match difficulty {
        1 => return Some(r.ints[0]),
        0 => r.by_difficulty[0],
        2 => r.by_difficulty[1],
        3 => r.by_difficulty[2],
        _ => r.by_difficulty[3],
    };
    Some(if v > 0.0 { v.round() as i32 } else { r.ints[0] })
}

/// The Gekko's class data (`em003f`: `em0030_*` motions + seqs,
/// `em0030_animationMap.bxm`, `em0030_battleParameter.bin`, `em0030.eff`,
/// `em003f.bnk`; requested as `0x2003F` by `0x00B722B0`).
pub struct GekkoClass {
    pub lib_bytes: Vec<u8>,
    pub params: BattleParams,
}

impl GekkoClass {
    pub fn load(vfs: &mgrr_vfs::Vfs) -> Result<GekkoClass> {
        let bytes = vfs.read("em/em003f.dat").context("em/em003f.dat")?;
        let params = {
            let dat = Dat::parse(&bytes)?;
            BattleParams::parse(dat.get("em0030_battleParameter.bin").context("em0030_battleParameter.bin")?)?
        };
        Ok(GekkoClass { lib_bytes: bytes, params })
    }

    pub fn motion_lib(&self, skeleton: Skeleton) -> Result<MotionLib> {
        MotionLib::load(self.lib_bytes.clone(), "em0030", skeleton)
    }
}

/// RAY's data: the body DAT carries everything (`em0200.dat`: model,
/// `em0200_animationMap.bxm`, `em0200_*.mot` + the partner's `Pl0010_90xx`,
/// `em0200_battleParameter.bin`, `em0200.eff`, `em0200.bnk`); the roof body
/// `em020a.dat` has its own map naming `Em0200_*` motions.
pub struct RayClass {
    pub id: u32,
    pub lib_bytes: Vec<u8>,
    pub params: BattleParams,
}

impl RayClass {
    pub fn load(vfs: &mgrr_vfs::Vfs, id: u32) -> Result<RayClass> {
        let name = super::set::object_name(id);
        let path = format!("em/{name}.dat");
        let bytes = vfs.read(&path).with_context(|| path.clone())?;
        let params = {
            let dat = Dat::parse(&bytes)?;
            BattleParams::parse(dat.get("em0200_battleParameter.bin").context("em0200_battleParameter.bin")?)?
        };
        Ok(RayClass { id, lib_bytes: bytes, params })
    }

    pub fn motion_lib(&self, skeleton: Skeleton) -> Result<MotionLib> {
        let name = super::set::object_name(self.id);
        MotionLib::load_named(self.lib_bytes.clone(), &name, "em0200", skeleton)
    }
}

/// Sam's data: everything is in `em0020.dat` (model, `em0020_animationMap.bxm`,
/// `em0020_*.mot`, `em0020_battleParameter.bin`, `em0020.eff`, `em0020.bnk`).
pub struct SamClass {
    pub lib_bytes: Vec<u8>,
    pub params: BattleParams,
}

impl SamClass {
    pub fn load(vfs: &mgrr_vfs::Vfs) -> Result<SamClass> {
        let bytes = vfs.read("em/em0020.dat").context("em/em0020.dat")?;
        let params = {
            let dat = Dat::parse(&bytes)?;
            BattleParams::parse(dat.get("em0020_battleParameter.bin").context("em0020_battleParameter.bin")?)?
        };
        Ok(SamClass { lib_bytes: bytes, params })
    }

    pub fn motion_lib(&self, skeleton: Skeleton) -> Result<MotionLib> {
        MotionLib::load(self.lib_bytes.clone(), "em0020", skeleton)
    }
}

/// The Gekko's guns by `SetType` (`0x00B722B0`: 0 / 6 → `wp0300` + `wp0301`
/// heavy machine guns, 1 → `wp0302` + `wp0303` launchers), each on its
/// mount bone (`0x010` left, `0x020` right of the head unit).
pub fn gekko_weapons(set_type: i32) -> [(u32, i16); 2] {
    match set_type {
        1 => [(0x30302, 0x010), (0x30303, 0x020)],
        _ => [(0x30300, 0x010), (0x30301, 0x020)],
    }
}

pub fn param_float(p: &BattleParams, id: u32) -> f32 {
    p.get(id).map_or(0.0, |r| r.floats[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attack_power_uses_attack_key_and_difficulty_not_record_id() {
        use mgrr_formats::battle_param::BattleParam;
        let p = BattleParams { records: vec![
            BattleParam { id: 4, unknown: 99, ints: [60, 0, 0, 0, 250, 0], floats: [0.0; 4], by_difficulty: [0.0; 4], tail: [0; 3] },
            BattleParam { id: 7, unknown: 4, ints: [40, 0, 0, 0, 0, 0], floats: [0.0; 4], by_difficulty: [20.0, 60.0, 120.0, 400.0], tail: [0; 3] },
        ] };
        for (difficulty, damage) in [20, 40, 60, 120, 400].into_iter().enumerate() {
            assert_eq!(param_attack(&p, 4, difficulty as u32), Some(damage));
        }
        // Ordinary parameters still use the record id. A missing attack
        // key uses the first record, including its nonpositive overrides.
        assert_eq!(param_hp(&p, 4, 1), 250);
        assert_eq!(param_attack(&p, 123, 2), Some(60));
        assert_eq!(param_attack(&BattleParams::default(), 4, 1), None);
    }

    #[test]
    #[ignore]
    fn soldier_assets() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let body = SoldierBody::load(&vfs, 0x20142).unwrap();
        assert_eq!(body.wmb.bones.len(), 33);
        assert_eq!(body.hit_bodies.len(), 13);
        assert!(body.hit_bodies.iter().any(|h| h.bone == 0x003));
        let class = SoldierClass::load(&vfs).unwrap();
        // Attack 4 (the machete swing): 60 on Normal.
        assert_eq!(param_int(&class.params, 4, 0), 60);
        let lib = class.motion_lib(Skeleton::from_wmb(&body.wmb)).unwrap();
        assert!(lib.map.get(0x1e9).is_some_and(|u| u.motion == "Em0010_2101"));
        let w = WeaponAsset::load(&vfs, 0x30030).unwrap();
        assert_eq!(w.name, "wp0030");
        // The stun reaction `0xA0005`: down (`0x1A7`) then the loop (`0x1A8`).
        assert!(lib.map.get(0x1A7).is_some_and(|u| u.motion == "Em0010_5143"));
        assert!(lib.map.get(0x1A8).is_some_and(|u| u.motion == "Em0010_5144"));
    }

    /// The Gekko: body, hit points on Normal, the legless motions (named
    /// `Em0030_35xx` beside `em0030_*`: matched without case).
    #[test]
    #[ignore]
    fn gekko_assets() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let body = EnemyBody::load(&vfs, 0x20030).unwrap();
        assert_eq!(body.wmb.bones.len(), 53);
        assert_eq!(body.hit_bodies.len(), 13);
        let class = GekkoClass::load(&vfs).unwrap();
        assert_eq!(param_hp(&class.params, 0x14, 1), 250);
        let mut lib = class.motion_lib(Skeleton::from_wmb(&body.wmb)).unwrap();
        let fall = lib.map.get(0xF8).expect("map 0xF8").motion.clone();
        assert!(lib.motion(&fall).is_some(), "{fall}");
        // The guns on the head unit by SetType.
        assert_eq!(gekko_weapons(1)[0].0, 0x30302);
    }
}
