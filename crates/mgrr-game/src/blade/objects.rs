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

/// One damage level of `DRInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageLevel {
    pub command: String,
    /// Hit points (`0x009287C0`: a float, 500 when absent).
    pub hp: f32,
    pub collisions: Vec<String>,
    pub meshes: Vec<String>,
    pub effect: Option<u32>,
    pub sound: Option<String>,
    /// `EffKt` (`0x00928830`): frames of the object's effect timer (`+8`,
    /// the max of the levels passed).
    pub eff_kt: f32,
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
                hp: l.child_text("Hp").and_then(|s| s.trim().parse().ok()).unwrap_or(500.0),
                collisions: names("ColList", "Col"),
                meshes: names("MeshList", "Mesh"),
                effect: l.child_text("EffId").and_then(|s| s.trim().parse().ok()),
                sound: l.child_text("SeId").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                eff_kt: l.child_text("EffKt").and_then(|s| s.trim().parse().ok()).unwrap_or(0.0),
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
    /// The `DRInfo` damage state (`0x0092B680` / `0x0092BCD0`).
    pub work: DamageWork,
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
        let boxes = model.world_boxes(inst.transform);
        let work = DamageWork::new(&model.damage);
        out.instances.push(CuttableInstance { model, index: index as u32, entity: inst.entity, transform: inst.transform, bounds, boxes, cut: false, work });
    }
    info!("cuttable objects: {} of {} placed", out.instances.len(), stage.object_instances.len());
    out
}

/// Frames a hit locks a `DRInfo` entry (`0x0092B680`: bit 29, counted
/// down at the world rate).
pub const DAMAGE_LOCK: f32 = 20.0;

/// What a `DRInfo` step asks of the object.
#[derive(Debug, Clone, PartialEq)]
pub enum DamageEvent {
    /// Level `level` ran out of hit points: its effect (`EffId`, an EST of
    /// the object's own pack, `0x0092A0A0`) and sound (`SeId`, `0x009291C0`).
    Broke { level: usize, effect: Option<u32>, sound: Option<String> },
    /// Every level off (`MDEL`, or the `DEL` timer ran out): hidden.
    Hidden,
    /// The object is deleted (`DEL` / `DELAL` ended, `0x0092BCD0`).
    Deleted,
}

/// The `DRInfo` work of one object (its single `DamageRigid` entry; R-00's
/// objects have one): the level, each level's remaining hit points, the
/// hit lock and the command timers (`0x0092AEB0`, `0x0092B680`,
/// `0x0092BCD0`). Not ported: the levels' collision bodies (`ColList`),
/// the `CommandList` and the `RECONST` / `HITDYNA` body commands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageWork {
    /// `None`: the entry ended (level 0xFF) or there is no `DRInfo`.
    pub level: Option<usize>,
    pub hp: Vec<f32>,
    pub levels: Vec<DamageLevel>,
    pub lock: f32,
    /// `DEL` + 2 hex digits: frames until the object is hidden and deleted
    /// (`+4`, bit 31).
    pub del: Option<f32>,
    /// `TIME` (n × 60) / `RTIME` (rand 0..n) frames until the next level
    /// as a hit would (`+0x14`, bit 28).
    pub timer: Option<f32>,
    /// `DELAL` + hex seconds: fade rate a frame (bit 30).
    pub fade: Option<f32>,
    pub alpha: f32,
    /// The effect timer `+8` (`EffKt`, the max of the levels passed).
    pub effect_timer: f32,
    /// `CUTOFF`: the owner's shadow off.
    pub shadow_off: bool,
    pub hidden: bool,
    pub deleted: bool,
    /// The entry's flags `+0x24` (1: only attack ids 0x56 / 0x57 damage,
    /// 2: every hit is 99999, 4: hits count but do no damage unless the id
    /// is 0x18E, 8: hits with flag 0x400000 are 99999). No `DRInfo` load
    /// function (`0x00929840`, `0x009287C0`, `0x00929D00`, `0x00929E60`,
    /// `0x00928FF0`) writes it: source not found in the exe, so 0.
    pub entry_flags: u32,
    /// `BULLET` (bit 25): attack id 0x146 damages the entry.
    pub bullet: bool,
    /// Set by a flag-8 entry hit with 0x400000 (the object's bit 0x4000000).
    pub forced_break: bool,
}

/// `0x0092B680`'s attack ids and hit flags.
pub const HIT_IGNORE: u32 = 0x4000_0000;
pub const HIT_FORCE: u32 = 0x40_0000;
const ID_IGNORED: u32 = 0x1B0;
const ID_BULLET: u32 = 0x146;
const MAX_DAMAGE: f32 = 99999.0;

/// The hex number after a command word's prefix (none = 0).
fn hex_arg(word: &str, prefix: &str) -> Option<u32> {
    let rest = &word[prefix.len()..];
    if rest.is_empty() {
        return Some(0);
    }
    u32::from_str_radix(rest, 16).ok()
}

impl DamageWork {
    /// Every entry starts at level 0 with level 0's commands (`0x0092B4E0`).
    pub fn new(info: &DamageInfo) -> DamageWork {
        let mut w = DamageWork { level: (!info.levels.is_empty()).then_some(0), hp: info.levels.iter().map(|l| l.hp).collect(), levels: info.levels.clone(), alpha: 1.0, ..Default::default() };
        let mut ev = Vec::new();
        w.commands(0, 0, &mut ev);
        w
    }

    /// `0x0092AEB0`: level `n`'s command words (`MDEL`, `DELAL`, `DEL`,
    /// `RTIME`, `TIME`, `CUTOFF`).
    fn commands(&mut self, n: usize, rand: u32, events: &mut Vec<DamageEvent>) {
        let Some(l) = self.levels.get(n) else { return };
        let words: Vec<String> = l.command.split_whitespace().map(|w| w.to_ascii_uppercase()).collect();
        for w in words {
            if w == "MDEL" {
                self.hidden = true;
                events.push(DamageEvent::Hidden);
            } else if w.starts_with("DELAL") {
                if let Some(s) = hex_arg(&w, "DELAL") {
                    self.fade = Some(1.0 / (s as f32 * 60.0).max(1.0));
                    self.shadow_off = true;
                }
            } else if w.starts_with("DEL") {
                if let Some(f) = hex_arg(&w, "DEL") {
                    self.del = Some(f as f32);
                }
            } else if w.starts_with("RTIME") {
                if let Some(t) = hex_arg(&w, "RTIME") {
                    self.timer = Some((rand % (t + 1)) as f32);
                }
            } else if w.starts_with("TIME") {
                if let Some(t) = hex_arg(&w, "TIME") {
                    self.timer = Some(t as f32 * 60.0);
                }
            } else if w == "CUTOFF" {
                self.shadow_off = true;
            } else if w == "BULLET" {
                self.bullet = true;
            }
        }
    }

    /// The current level ran out: effect / sound, `EffKt`, the next
    /// level's commands, then the next level if it has meshes or bodies,
    /// else the entry ends.
    fn break_level(&mut self, rand: u32, events: &mut Vec<DamageEvent>) {
        let Some(n) = self.level else { return };
        let l = &self.levels[n];
        events.push(DamageEvent::Broke { level: n, effect: l.effect, sound: l.sound.clone() });
        self.effect_timer = self.effect_timer.max(l.eff_kt);
        self.commands(n + 1, rand, events);
        let next = self.levels.get(n + 1).filter(|l| !l.meshes.is_empty() || !l.collisions.is_empty());
        self.level = next.map(|_| n + 1);
    }

    /// `0x0092B680`: a hit of `damage` by attack `id` with hit flags
    /// `flags` (carried over the levels). Returns whether the entry took it.
    pub fn damage(&mut self, mut damage: f32, id: u32, flags: u32, rand: u32, events: &mut Vec<DamageEvent>) -> bool {
        if self.level.is_none() || self.lock > 0.0 || self.del.is_some() || self.fade.is_some() || self.timer.is_some() {
            return false;
        }
        if flags & HIT_IGNORE != 0 || id == ID_IGNORED || damage == 0.0 {
            return false;
        }
        self.lock = DAMAGE_LOCK;
        let e = self.entry_flags;
        let forced = e & 8 != 0 && flags & HIT_FORCE != 0;
        if forced {
            self.forced_break = true;
            damage = MAX_DAMAGE;
        }
        if id == ID_BULLET && !self.bullet && e & 8 == 0 && flags & HIT_FORCE == 0 {
            damage = 0.0;
        }
        if e & 2 != 0 {
            damage = MAX_DAMAGE;
        }
        if e & 1 != 0 && id != 0x56 && id != 0x57 {
            damage = 0.0;
        }
        if (e & 4 != 0 && id != 0x18E) || damage <= 0.0 {
            return true;
        }
        while let Some(n) = self.level {
            let take = damage.min(self.hp[n]);
            self.hp[n] -= take;
            damage -= take;
            if self.hp[n] > 0.0 {
                break;
            }
            self.break_level(rand, events);
            if damage <= 0.0 {
                break;
            }
        }
        true
    }

    /// `0x0092BCD0`, one frame at the world rate `rate`.
    pub fn update(&mut self, rate: f32, rand: u32, events: &mut Vec<DamageEvent>) {
        if self.deleted {
            return;
        }
        self.lock = (self.lock - rate).max(0.0);
        self.effect_timer = (self.effect_timer - rate).max(0.0);
        if let Some(t) = self.del.as_mut() {
            *t -= rate;
            if *t <= 0.0 && !self.hidden {
                self.hidden = true;
                events.push(DamageEvent::Hidden);
            }
            if *t <= 0.0 && self.effect_timer <= 0.0 {
                self.deleted = true;
                events.push(DamageEvent::Deleted);
            }
        }
        if let Some(t) = self.timer.as_mut() {
            *t -= rate;
            if *t <= 0.0 {
                self.timer = None;
                self.break_level(rand, events);
            }
        }
        if let Some(r) = self.fade {
            self.alpha = (self.alpha - r * rate).max(0.0);
            if self.alpha <= 0.0 {
                self.deleted = true;
                events.push(DamageEvent::Deleted);
            }
        }
    }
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

    fn level(hp: f32, command: &str, sound: &str) -> DamageLevel {
        DamageLevel { command: command.into(), hp, effect: Some(1), sound: Some(sound.into()), ..Default::default() }
    }

    /// The car's `DRInfo` (`bm0080`): 5 hit points to the first explosion,
    /// 15 more to the second, then `DEL00` (deleted once the effect timer
    /// ran out); damage carries over levels; a hit locks for 20 frames.
    #[test]
    fn car_damage_levels() {
        let mut lv = vec![level(5.0, "", "core_se_exp_car"), level(15.0, "", "core_se_exp_car_2nd"), level(500.0, "DEL00", "")];
        lv[0].eff_kt = 120.0;
        // The levels need meshes to be entered.
        lv[1].meshes.push("m".into());
        lv[2].meshes.push("m".into());
        let mut w = DamageWork::new(&DamageInfo { levels: lv });
        let mut ev = Vec::new();
        assert!(w.damage(3.0, 0, 0, 0, &mut ev));
        assert!(ev.is_empty() && w.hp[0] == 2.0);
        assert!(!w.damage(3.0, 0, 0, 0, &mut ev), "locked");
        for _ in 0..20 {
            w.update(1.0, 0, &mut ev);
        }
        // 2 + 15 at once: both levels break, level 2's DEL00 runs.
        assert!(w.damage(17.0, 0, 0, 0, &mut ev));
        assert_eq!(ev.iter().filter(|e| matches!(e, DamageEvent::Broke { .. })).count(), 2);
        assert_eq!(w.del, Some(0.0));
        w.update(1.0, 0, &mut ev);
        assert!(w.hidden && !w.deleted, "waits for the effect timer");
        for _ in 0..120 {
            w.update(1.0, 0, &mut ev);
        }
        assert!(w.deleted);
    }

    /// R-00's pipes (`bm0020`): level 0 breaks, level 1 has no meshes or
    /// bodies so the entry ends, but its `DEL` still runs.
    #[test]
    fn pipe_breaks_and_is_deleted() {
        let mut w = DamageWork::new(&DamageInfo { levels: vec![level(2.0, "", "core_se_brk_mthl_pipe_s"), level(500.0, "DEL", "")] });
        let mut ev = Vec::new();
        assert!(w.damage(2.0, 0, 0, 0, &mut ev));
        assert_eq!(w.level, None);
        assert_eq!(w.del, Some(0.0));
        w.update(1.0, 0, &mut ev);
        assert!(w.deleted);
    }

    #[test]
    fn attack_id_and_entry_flag_filter() {
        let info = DamageInfo { levels: vec![level(5.0, "", ""), level(500.0, "DEL", "")] };
        let mut ev = Vec::new();
        let mut w = DamageWork::new(&info);
        assert!(!w.damage(3.0, ID_IGNORED, 0, 0, &mut ev));
        assert!(!w.damage(3.0, 1, HIT_IGNORE, 0, &mut ev));
        assert!(w.damage(3.0, ID_BULLET, 0, 0, &mut ev), "taken, no damage");
        assert_eq!(w.hp[0], 5.0);
        let mut w = DamageWork::new(&DamageInfo { levels: vec![level(5.0, "BULLET", ""), level(500.0, "DEL", "")] });
        assert!(w.bullet);
        w.damage(3.0, ID_BULLET, 0, 0, &mut ev);
        assert_eq!(w.hp[0], 2.0);
        let mut w = DamageWork::new(&info);
        w.entry_flags = 2;
        w.damage(1.0, 7, 0, 0, &mut ev);
        assert_eq!(w.level, None, "99999 breaks every level");
        let mut w = DamageWork::new(&info);
        w.entry_flags = 1;
        w.damage(3.0, 7, 0, 0, &mut ev);
        assert_eq!(w.hp[0], 5.0);
        w.lock = 0.0;
        w.damage(3.0, 0x57, 0, 0, &mut ev);
        assert_eq!(w.hp[0], 2.0);
        let mut w = DamageWork::new(&info);
        w.entry_flags = 8;
        w.damage(1.0, 7, HIT_FORCE, 0, &mut ev);
        assert!(w.forced_break && w.level.is_none());
    }
}
