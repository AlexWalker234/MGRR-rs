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
}

/// Reads the per-bone hit bodies of a `_col.hkx`.
pub fn hit_bodies(bytes: &[u8]) -> Result<Vec<HitBody>> {
    let scene = PhysicsScene::parse(bytes)?;
    let mut out = Vec::new();
    for b in &scene.bodies {
        // `em0142_COL._00f`, `em0142_COL._000_01`.
        let Some(tail) = b.name.split("._").nth(1) else { continue };
        let Ok(bone) = i16::from_str_radix(tail.split('_').next().unwrap_or(""), 16) else { continue };
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        b.shape.visit_leaves(mgrr_formats::hkx::physics::IDENTITY, &mut |s, m| {
            if let mgrr_formats::hkx::physics::Shape::ConvexVertices { vertices, .. } = s {
                for v in vertices {
                    let p = Vec3::new(v[0] + m[12], v[1] + m[13], v[2] + m[14]);
                    min = min.min(p);
                    max = max.max(p);
                }
            }
        });
        if min.x <= max.x {
            out.push(HitBody { bone, min, max });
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
    pub fn load(vfs: &mgrr_vfs::Vfs, id: u32) -> Result<WeaponAsset> {
        let name = super::set::object_name(id);
        let files = ObjectFiles::load(vfs, &format!("wp/{name}.dat")).with_context(|| format!("weapon {name}"))?;
        let (wmb, _) = files.model()?;
        let skeleton = Skeleton::from_wmb(&wmb);
        let dat = Dat::parse(&files.dat)?;
        let sheathed = weapon_pose(&dat, &format!("{name}_0000"), &skeleton);
        let drawn = weapon_pose(&dat, &format!("{name}_0001"), &skeleton);
        drop(dat);
        Ok(WeaponAsset { id, name, wmb, files, sheathed, drawn })
    }
}

/// The soldier family's shared data (`em0012` + `em014f`).
pub struct SoldierClass {
    /// Motions, sequences, animation map (`Em0010_*`).
    pub lib_bytes: (Vec<u8>, Vec<u8>),
    pub params: BattleParams,
}

/// One soldier body model (`em0142`).
pub struct SoldierBody {
    pub id: u32,
    pub name: String,
    pub files: ObjectFiles,
    pub wmb: Arc<Wmb>,
    pub hit_bodies: Vec<HitBody>,
}

impl SoldierBody {
    pub fn load(vfs: &mgrr_vfs::Vfs, id: u32) -> Result<SoldierBody> {
        let name = super::set::object_name(id);
        let files = ObjectFiles::load(vfs, &format!("em/{name}.dat")).with_context(|| format!("enemy body {name}"))?;
        let (wmb, _) = files.model()?;
        let dat = Dat::parse(&files.dat)?;
        let hit = dat.get(&format!("{name}_col.hkx")).map(hit_bodies).transpose()?.unwrap_or_default();
        drop(dat);
        info!("{name}: {} bones, {} meshes, {} hit bodies", wmb.bones.len(), wmb.meshes.len(), hit.len());
        Ok(SoldierBody { id, name, files, wmb: Arc::new(wmb), hit_bodies: hit })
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

pub fn param_float(p: &BattleParams, id: u32) -> f32 {
    p.get(id).map_or(0.0, |r| r.floats[0])
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
