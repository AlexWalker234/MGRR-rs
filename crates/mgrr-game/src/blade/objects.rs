//! What can be cut on a stage, and cutting it (`docs/blademode.md`).
//!
//! From the data:
//!
//! * `<id>_DRInfo.bxm` (`DamageRigid`, read at `0x0092B4E0` /
//!   `0x00928E90`, level commands at `0x0092AEB0`: `RECONST`, `DELAL`,
//!   `RTIME`, `CUTOFF`, `BULLET`, `DEL..`): a breakable placed object's
//!   damage levels `Lv0..Lv4`, each with hit points, the collision bodies
//!   and meshes shown at that level, a break effect / sound (`SeId`) and a
//!   command. Objects with one are breakable and cuttable; the uncut model
//!   is the `Lv0` mesh list (later levels' meshes — the burnt car
//!   `bm0080_2`, the palm stump `miki_02` — are hidden);
//! * the model's `css` material (`mgrr_cut::wmb`) draws the cut faces;
//! * `<id>_param.bxm` (`0x00A12B20`, `0x00AA94C0`) flags such as
//!   `InstallationFixed`, `CutFixed`, `EnemyNoBreak`.
//!
//! Inferred (not traced): which piece stays anchored (tall objects keep the
//! piece holding their base), the reach of a cut, the separation speed and
//! the piece limits.

use crate::render::material::D3dMaterial;
use crate::stage::StageInfo;
use bevy::prelude::*;
use mgrr_cut::{CapStyle, CutMesh};
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use std::collections::HashMap;
use std::sync::Arc;

/// One damage level of `DRInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageLevel {
    pub command: String,
    pub hp: i32,
    pub collisions: Vec<String>,
    pub meshes: Vec<String>,
    pub effect: Option<u32>,
    pub sound: Option<String>,
}

/// `<id>_DRInfo.bxm`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageInfo {
    pub levels: Vec<DamageLevel>,
}

impl DamageInfo {
    pub fn parse(bytes: &[u8]) -> Option<DamageInfo> {
        let bxm = Bxm::parse(bytes).ok()?;
        let dr = bxm.root.find("DamageRigidList")?.children_named("DamageRigid").next()?;
        let mut levels = Vec::new();
        for i in 0..5 {
            let Some(l) = dr.child(&format!("Lv{i}")) else { break };
            let names = |list: &str, item: &str| -> Vec<String> {
                l.child(list).map_or_else(Vec::new, |n| n.children_named(item).filter_map(|c| c.attr("name").map(str::to_string)).collect())
            };
            levels.push(DamageLevel {
                command: l.child_text("Command").unwrap_or("").trim().to_string(),
                hp: l.child_text("Hp").and_then(|s| s.trim().parse().ok()).unwrap_or(0),
                collisions: names("ColList", "Col"),
                meshes: names("MeshList", "Mesh"),
                effect: l.child_text("EffId").and_then(|s| s.trim().parse().ok()),
                sound: l.child_text("SeId").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            });
        }
        Some(DamageInfo { levels })
    }

    /// Meshes of levels after the first (destroyed variants).
    pub fn later_meshes(&self) -> impl Iterator<Item = &str> {
        let first: Vec<&str> = self.levels.first().map_or_else(Vec::new, |l| l.meshes.iter().map(String::as_str).collect());
        self.levels.iter().skip(1).flat_map(|l| l.meshes.iter().map(String::as_str)).filter(move |m| !first.contains(m))
    }
}

/// A cuttable model: the uncut mesh (object space) and how it draws.
pub struct CutModel {
    pub id: String,
    pub mesh: CutMesh,
    pub materials: Vec<Handle<D3dMaterial>>,
    /// The `css` cut-surface material index, if the model has one.
    pub css: Option<usize>,
    pub damage: DamageInfo,
}

impl CutModel {
    /// The break sound of the first level (`SeId`), played when the object
    /// is first cut; not the explosions of `Lv0` (`core_se_exp_*`: cars blow
    /// up from damage, not from a cut — inferred).
    pub fn break_sound(&self) -> Option<&str> {
        self.damage.levels.first().and_then(|l| l.sound.as_deref()).filter(|s| !s.contains("_exp_"))
    }

    /// The explosion of a destroyed object: `Lv0`'s `EffId` (an EST of the
    /// object's own effect pack) with its `core_se_exp_*` sound (cars:
    /// `bm0080` EST 1 + `core_se_exp_car`). Cut to pieces in Blade Mode it
    /// goes off after the debris wait (`blade::Explosions`).
    pub fn explosion(&self) -> Option<(u32, String)> {
        let l = self.damage.levels.first()?;
        let se = l.sound.as_deref().filter(|s| s.contains("_exp_"))?;
        Some((l.effect.unwrap_or(1), se.to_string()))
    }

    /// The blade's hit sound on this object's material. DEVIATION
    /// (inferred): the game picks it from the collision surface material
    /// (`SeCollision*.bin`, `RigidAttrTypes`), not traced; here from the
    /// break sound's material.
    pub fn hit_sound(&self) -> &'static str {
        let se = self.damage.levels.first().and_then(|l| l.sound.as_deref()).unwrap_or("");
        if se.contains("tree") || se.contains("wd") {
            "core_se_hit_wood_solid"
        } else if se.contains("car") {
            "core_se_hit_metal_hollow"
        } else if se.contains("pi") || se.contains("pipe") {
            "core_se_hit_metal_pipe"
        } else {
            "core_se_hit_metal_solid"
        }
    }
}

/// A placed object that can be cut.
pub struct CuttableInstance {
    pub model: Arc<CutModel>,
    /// Index into `StageInfo::objects` (collision bodies use it).
    pub index: u32,
    pub entity: Entity,
    pub transform: Mat4,
    /// World-space bounds of the uncut mesh.
    pub bounds: (Vec3, Vec3),
    pub cut: bool,
}

/// Every cuttable object of the stage.
#[derive(Resource, Default)]
pub struct Cuttables {
    pub instances: Vec<CuttableInstance>,
}

/// World AABB of local bounds under `m`.
pub fn world_bounds(local: (Vec3, Vec3), m: Mat4) -> (Vec3, Vec3) {
    let (lo, hi) = local;
    let mut out = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for i in 0..8 {
        let p = Vec3::new(if i & 1 != 0 { hi.x } else { lo.x }, if i & 2 != 0 { hi.y } else { lo.y }, if i & 4 != 0 { hi.z } else { lo.z });
        let w = m.transform_point3(p);
        out.0 = out.0.min(w);
        out.1 = out.1.max(w);
    }
    out
}

/// Builds the cut models of the stage's breakable objects (those with a
/// `DRInfo`) and hides their later damage levels' meshes on the stage.
pub fn load_cuttables(vfs: &mgrr_vfs::Vfs, stage: &StageInfo, hide: &mut Vec<(Entity, usize)>) -> Cuttables {
    let mut models: HashMap<String, Option<Arc<CutModel>>> = HashMap::new();
    let mut out = Cuttables::default();
    for (index, inst) in stage.object_instances.iter().enumerate() {
        let model = models
            .entry(inst.id.clone())
            .or_insert_with(|| {
                let om = stage.object_models.get(&inst.id)?;
                let prefix = &inst.id[..2.min(inst.id.len())];
                let bytes = vfs.read(&format!("{prefix}/{}.dat", inst.id)).ok()?;
                let dat = Dat::parse(&bytes).ok()?;
                let damage = DamageInfo::parse(dat.get(&format!("{}_DRInfo.bxm", inst.id))?)?;
                let wmb = &om.wmb;
                let lv0: Vec<&str> = damage.levels.first().map_or_else(Vec::new, |l| l.meshes.iter().map(String::as_str).collect());
                let later: Vec<&str> = damage.later_meshes().collect();
                let mut mesh = CutMesh::default();
                for d in &om.model.draws {
                    if !d.visible || d.batch_group != 0 {
                        continue;
                    }
                    let name = om.model.mesh_names.get(d.mesh_index).map(String::as_str).unwrap_or("");
                    // The uncut object: Lv0's meshes (when listed), never a
                    // later level's or a LOD.
                    if later.contains(&name) || name.contains("_LOD") || (!lv0.is_empty() && !lv0.contains(&name) && lv0.iter().any(|m| om.model.mesh_names.iter().any(|n| n == m))) {
                        continue;
                    }
                    mesh.add_wmb_batch(wmb, d.batch, d.material as u32);
                }
                if mesh.is_empty() {
                    return None;
                }
                let css = mgrr_cut::wmb::cut_surface_material(wmb);
                info!(
                    "cuttable {}: {} triangles, cut surface {:?}, levels {:?}",
                    inst.id,
                    mesh.triangle_count(),
                    css.map(|i| wmb.materials[i].shader_name.clone()),
                    damage.levels.iter().map(|l| (l.command.as_str(), l.hp)).collect::<Vec<_>>()
                );
                Some(Arc::new(CutModel { id: inst.id.clone(), mesh, materials: om.model.materials.clone(), css, damage }))
            })
            .clone();
        let Some(model) = model else { continue };
        // Hide the destroyed variants drawn on the stage.
        if let Some(om) = stage.object_models.get(&inst.id) {
            let later: Vec<&str> = model.damage.later_meshes().collect();
            for (di, d) in om.model.draws.iter().enumerate() {
                let name = om.model.mesh_names.get(d.mesh_index).map(String::as_str).unwrap_or("");
                if d.visible && later.contains(&name) {
                    hide.push((inst.entity, di));
                }
            }
        }
        let bounds = model.mesh.bounds().map(|b| world_bounds(b, inst.transform)).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        out.instances.push(CuttableInstance { model, index: index as u32, entity: inst.entity, transform: inst.transform, bounds, cut: false });
    }
    info!("cuttable objects: {} of {} placed", out.instances.len(), stage.object_instances.len());
    out
}

/// Cap style of a model in a space whose bounds are `bounds`.
pub fn cap_style(model: &CutModel, bounds: (Vec3, Vec3)) -> CapStyle {
    match model.css {
        Some(m) => CapStyle {
            material: Some(m as u32),
            uv: mgrr_cut::CapUv::BoxAtlas { min: bounds.0, max: bounds.1, views: mgrr_cut::wmb::CSS_ATLAS_VIEWS },
        },
        None => CapStyle { material: None, uv: mgrr_cut::CapUv::Boundary },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn reads_drinfo_of_the_palm() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let bytes = vfs.read("bm/bm00b3.dat").unwrap();
        let dat = Dat::parse(&bytes).unwrap();
        let d = DamageInfo::parse(dat.get("bm00b3_DRInfo.bxm").unwrap()).unwrap();
        assert_eq!(d.levels.len(), 5);
        assert_eq!(d.levels[0].hp, 1);
        assert_eq!(d.levels[0].sound.as_deref(), Some("core_se_brk_tree_m"));
        assert_eq!(d.levels[1].command, "CUTOFF");
        assert_eq!(d.later_meshes().collect::<Vec<_>>(), vec!["miki_02"]);
    }
}
