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
//! * `<id>_param.bxm` (`0x00A12B20`, `0x00AA94C0`): [`ObjParam`];
//! * the WMB's cut data (`mgrr_cut::wmb::CutData`): an object is cuttable
//!   when it has a cut control (`0x009FD240`, called first by every stage
//!   object's init `0x00AA94C0`): cut data, with or without a `DRInfo` (the
//!   0.1 radius test applies only to cut pieces). Its cut boxes decide whether a cut
//!   request reaches it (`mgrr_cut::cutter`).
//!
//! Inferred (not traced): which piece stays anchored (tall objects keep the
//! piece holding their base).

use crate::render::material::D3dMaterial;
use crate::stage::StageInfo;
use bevy::prelude::*;
use mgrr_cut::{CapStyle, CutMesh};
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use std::collections::HashMap;
use std::sync::Arc;

pub use super::damage_rigid::{BodyHit, DamageEvent, DamageInfo, DamageLevel, DamageWork, LevelEffect};

/// A cuttable model: the uncut mesh (object space) and how it draws.
#[derive(Default)]
pub struct CutModel {
    pub id: String,
    pub mesh: CutMesh,
    pub materials: Vec<Handle<D3dMaterial>>,
    /// The `css` cut-surface material index, if the model has one.
    pub css: Option<usize>,
    /// Empty when the object has no `DRInfo` (cuttable all the same).
    pub damage: DamageInfo,
    pub param: ObjParam,
    /// The cut control's boxes (`mgrr_cut::wmb::CutData`), object space.
    pub boxes: Vec<mgrr_cut::wmb::CutBox>,
    /// The cut data's cut-surface views for the caps
    /// (`mgrr_cut::wmb::CutData::cap_views`; empty: the inferred box atlas).
    pub css_views: Vec<mgrr_cut::wmb::CssView>,
    /// The cut data's cap groups (`mgrr_cut::wmb::CutData::cap_groups`;
    /// `None` without clusters): the mesh's triangles are tagged with
    /// their clusters and each group is capped on its own (`0x009814C0`).
    pub cap_groups: Option<Arc<mgrr_cut::wmb::CapGroups>>,
    /// Bone bind positions (model space) for boxes on a bone.
    pub bone_positions: Vec<Vec3>,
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
        let est = match l.effect {
            Some(LevelEffect::Own(n)) => n,
            _ => 1,
        };
        Some((est, se.to_string()))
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

impl CutModel {
    /// The cut boxes as world boxes under the object's matrix `m`
    /// (`0x00973570`; bones at their bind positions: stage objects are not
    /// posed).
    pub fn world_boxes(&self, m: Mat4) -> Vec<mgrr_cut::cutter::Obb> {
        self.boxes
            .iter()
            .map(|b| {
                let bone = usize::try_from(b.bone).ok().and_then(|i| self.bone_positions.get(i)).copied().unwrap_or(Vec3::ZERO);
                mgrr_cut::cutter::Obb::from_box(b.centre, b.axes, b.half, m * Mat4::from_translation(bone))
            })
            .collect()
    }
}

/// `<id>_param.bxm` as the stage object's init reads it (`0x00AA94C0`; a
/// flag is set when its node exists, whatever its value).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjParam {
    /// `Carry` (`+0x658`): the object can be carried.
    pub carry: bool,
    /// `CutZanMode` (`+0x8AC`): cut only by forced requests
    /// (`0x00A8F780`: the request's force word `+0xEC`; Blade Mode's
    /// cutter sets it, sword swings do not, *inferred*).
    pub cut_zan_mode: bool,
    /// `NeedlessApplyRigidBody` (`+0x88C`).
    pub needless_rigid_body: bool,
    /// `InstallationKeyframed` (`+0x890`): bodies keyframed.
    pub keyframed: bool,
    /// `InstallationFixed` (the model's flag 0x2000000, `0x00A12B20`).
    pub fixed: bool,
    /// `ZanTargetDisp` with `ZanTargetRad` (10), `ZanTargetEnableRange`
    /// (3.0), `ZanTargetHomingRange` (1.0): a Zandatsu target marker on
    /// the object (`0x00405140` / `0x00C5ABE0`, lock-on `0x00C151F0`).
    pub zan_target: Option<ZanTarget>,
    /// `EnemyNoBreak` (`+0x9F8`): set, never read (no reader of `+0x9F8`
    /// in the code, 0x00400000..0x01000000).
    pub enemy_no_break: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZanTarget {
    pub radius: f32,
    pub enable_range: f32,
    pub homing_range: f32,
}

impl ObjParam {
    pub fn parse(bytes: &[u8]) -> ObjParam {
        let Ok(bxm) = Bxm::parse(bytes) else { return ObjParam::default() };
        let r = &bxm.root;
        let has = |n: &str| r.find(n).is_some();
        let num = |n: &str, d: f32| r.find(n).and_then(|x| x.text().trim().parse().ok()).unwrap_or(d);
        ObjParam {
            carry: has("Carry"),
            cut_zan_mode: has("CutZanMode"),
            needless_rigid_body: has("NeedlessApplyRigidBody"),
            keyframed: has("InstallationKeyframed"),
            fixed: has("InstallationFixed"),
            zan_target: has("ZanTargetDisp").then(|| ZanTarget { radius: num("ZanTargetRad", 10.0), enable_range: num("ZanTargetEnableRange", 3.0), homing_range: num("ZanTargetHomingRange", 1.0) }),
            enemy_no_break: has("EnemyNoBreak"),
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
    /// The cut boxes in the world.
    pub boxes: Vec<mgrr_cut::cutter::Obb>,
    pub cut: bool,
    /// The cut control's gate words (`+0x370` words 0..2, `mgrr_cut::permit`):
    /// as `0x009FD240` leaves them; `DRInfo` `CUTOFF` sets the cut-off word.
    pub permit: mgrr_cut::permit::CutPermit,
    /// The object's `+0x364` bit 0x400000 (the cuttable draw pass the mesh
    /// pass selection `0x00A18040` reads): set at the cut control's creation
    /// unless `+0x4A0` bit 3 (`CutPermit::created_draw_flag`), cleared by
    /// `CUTOFF`. Not read by this renderer: `0x00A18040` reads it only for
    /// a blend batch (draw entry word 1 = 2) at full camera alpha (`+0x45C`
    /// ≥ 1) while bit 0x2C of the flag set `DAT_01BEA080` (`0x009CD310`)
    /// is on, moving it from the sorted pass 0x51 to 0x40 (0x1B with mesh
    /// `+0x460`) unless mesh `+0x51C` bit 0x80000; our renderer picks one
    /// pipeline per material kind (`render::model`, no D3D9 pass table),
    /// and the 0x2C bit's writers (`0x00A28830`, `0x00A49D40`,
    /// `0x00D50BD0`, `0x00D57030`, `0x00DBD4B0`) are not traced.
    pub draw_flag: bool,
    /// The `DRInfo` damage state (`0x0092B680` / `0x0092BCD0`).
    pub work: DamageWork,
    /// Per `DRInfo` level, the draws (children of `entity`) of its
    /// `MeshList` (`0x00928FF0` / `0x00929100` show and hide them).
    pub level_draws: Vec<Vec<usize>>,
}

impl CuttableInstance {
    /// May a cut request reach this object at all: stage objects are cut
    /// through their vtable cut handler (`0x00A8F780` → `0x00A8E5D0` with
    /// force 0), so the permission `0x00A1B020` is never forced here and the
    /// cut-off word (`DRInfo` `CUTOFF`) refuses every later cut. The owner /
    /// cut-job / cutter-id parts are not modelled (*inferred* idle; one cut
    /// per object is `cut`). `blade_mode`: the request selector (attack
    /// record `+0xEC`, the field `CutZanMode` reads) is *inferred* set for
    /// Blade Mode's cutter only.
    ///
    /// Original: 0x00A1B020 (via 0x00A1C430)
    pub fn permits_cut(&self, blade_mode: bool) -> bool {
        use mgrr_cut::permit::{PermitContext, Selector};
        let sel = if blade_mode { Selector::B } else { Selector::A };
        !self.cut && self.permit.permits(&PermitContext::IDLE, sel, -1, false)
    }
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

/// Builds the cut models of the stage's objects that get a cut control
/// (`0x009FD240`: WMB cut data; stage models have cut depth 0, so no radius test) and hides their later
/// damage levels' meshes on the stage.
pub fn load_cuttables(vfs: &mgrr_vfs::Vfs, stage: &StageInfo, hide: &mut Vec<(Entity, usize)>) -> Cuttables {
    let mut models: HashMap<String, Option<(Arc<CutModel>, f32)>> = HashMap::new();
    let mut out = Cuttables::default();
    for (index, inst) in stage.object_instances.iter().enumerate() {
        let model = models
            .entry(inst.id.clone())
            .or_insert_with(|| {
                let om = stage.object_models.get(&inst.id)?;
                let prefix = &inst.id[..2.min(inst.id.len())];
                let bytes = vfs.read(&format!("{prefix}/{}.dat", inst.id)).ok()?;
                let dat = Dat::parse(&bytes).ok()?;
                let wmb_bytes = dat.get(&format!("{}.wmb", inst.id))?;
                let cut = mgrr_cut::wmb::CutData::parse(wmb_bytes)?;
                let radius = mgrr_cut::wmb::model_radius(wmb_bytes, Vec3::ONE)?;
                let damage = dat.get(&format!("{}_DRInfo.bxm", inst.id)).and_then(DamageInfo::parse).unwrap_or_default();
                let param = dat.get(&format!("{}_param.bxm", inst.id)).map(ObjParam::parse).unwrap_or_default();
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
                    mesh.add_wmb_batch_clusters(wmb, d.batch, d.material as u32, &cut.clusters);
                }
                if mesh.is_empty() {
                    return None;
                }
                let css = mgrr_cut::wmb::cut_surface_material(wmb);
                info!(
                    "cuttable {}: {} triangles, {} cut boxes, radius {radius:.2}, cut surface {:?}, levels {:?}, {param:?}",
                    inst.id,
                    mesh.triangle_count(),
                    cut.boxes.len(),
                    css.map(|i| wmb.materials[i].shader_name.clone()),
                    damage.levels.iter().map(|l| (l.command.as_str(), l.hp)).collect::<Vec<_>>()
                );
                let bone_positions = wmb.bones.iter().map(|b| Vec3::from(b.world_position)).collect();
                Some((Arc::new(CutModel { id: inst.id.clone(), mesh, materials: om.model.materials.clone(), css, damage, param, css_views: cut.cap_views(), cap_groups: (!cut.clusters.is_empty()).then(|| Arc::new(cut.cap_groups())), boxes: cut.boxes, bone_positions }), radius))
            })
            .clone();
        let Some((model, _radius)) = model else { continue };
        // Hide the destroyed variants drawn on the stage.
        let mut level_draws = vec![Vec::new(); model.damage.levels.len()];
        if let Some(om) = stage.object_models.get(&inst.id) {
            for (di, d) in om.model.draws.iter().enumerate() {
                let name = om.model.mesh_names.get(d.mesh_index).map(String::as_str).unwrap_or("");
                for (l, draws) in model.damage.levels.iter().zip(level_draws.iter_mut()) {
                    if d.visible && l.meshes.iter().any(|m| m == name) {
                        draws.push(di);
                    }
                }
            }
            let later: Vec<&str> = model.damage.later_meshes().collect();
            for (di, d) in om.model.draws.iter().enumerate() {
                let name = om.model.mesh_names.get(d.mesh_index).map(String::as_str).unwrap_or("");
                if d.visible && later.contains(&name) {
                    hide.push((inst.entity, di));
                }
            }
        }
        let bounds = model.mesh.bounds().map(|b| world_bounds(b, inst.transform)).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        let boxes = model.world_boxes(inst.transform);
        let work = DamageWork::new(&model.damage);
        out.instances.push(CuttableInstance { model, index: index as u32, entity: inst.entity, transform: inst.transform, bounds, boxes, cut: false, permit: mgrr_cut::permit::CutPermit::CREATED,
            // inferred: stage objects' `+0x4A0` (the creation descriptor's
            // word, 0x00A005F0) has bit 3 clear; its value is not traced.
            draw_flag: mgrr_cut::permit::CutPermit::created_draw_flag(0),
            work,
            level_draws,
        });
    }
    info!("cuttable objects: {} of {} placed", out.instances.len(), stage.object_instances.len());
    out
}

/// Cap style of a model in a space whose bounds are `bounds`.
pub fn cap_style(model: &CutModel, bounds: (Vec3, Vec3)) -> CapStyle {
    match model.css {
        // The exe's views (0x0097C5A0 / 0x0097CAD0) when the cut data has them.
        Some(m) if !model.css_views.is_empty() => CapStyle { material: Some(m as u32), uv: mgrr_cut::CapUv::Views(model.css_views.clone()), groups: model.cap_groups.clone() },
        Some(m) => CapStyle {
            material: Some(m as u32),
            uv: mgrr_cut::CapUv::BoxAtlas { min: bounds.0, max: bounds.1, views: mgrr_cut::wmb::CSS_ATLAS_VIEWS },
            groups: model.cap_groups.clone(),
        },
        None => CapStyle { material: None, uv: mgrr_cut::CapUv::Boundary, groups: None },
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
        assert_eq!(d.levels[0].hp, 1.0);
        assert_eq!(d.levels[0].sound.as_deref(), Some("core_se_brk_tree_m"));
        assert_eq!(d.levels[1].command, "CUTOFF");
        assert_eq!(d.later_meshes().collect::<Vec<_>>(), vec!["miki_02"]);
    }

    /// Which palm `DRInfo` levels carry `CUTOFF` (the cut permission gate,
    /// `0x0092AEB0`): level 1 of both bm00b3 and bm00bb (5 levels each).
    #[test]
    #[ignore]
    fn palm_drinfo_cutoff_levels() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        for id in ["bm00b3", "bm00bb"] {
            let bytes = vfs.read(&format!("bm/{id}.dat")).unwrap();
            let dat = Dat::parse(&bytes).unwrap();
            let Some(raw) = dat.get(&format!("{id}_DRInfo.bxm")) else {
                println!("{id}: no DRInfo");
                continue;
            };
            let d = DamageInfo::parse(raw).unwrap();
            let cut: Vec<usize> = d.levels.iter().enumerate().filter(|(_, l)| l.command.contains("CUTOFF")).map(|(i, _)| i).collect();
            println!("{id}: {} levels, commands {:?}, CUTOFF at {:?}", d.levels.len(), d.levels.iter().map(|l| l.command.as_str()).collect::<Vec<_>>(), cut);
            assert_eq!(cut, vec![1]);
        }
    }
}
