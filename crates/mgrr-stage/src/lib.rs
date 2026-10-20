//! Stage loading: which rooms make up a phase, their map pieces (`.scr`),
//! placed objects (`.ly2` → `bm`/`ba`/`bh` DATs), textures and lighting.
//!
//! How a stage is assembled (details in `docs/stages.md`):
//!
//! * A **stage** is a folder `st<c>/` (`c` = 1..7, a..f) of room DATs
//!   `r<c><nn>.dat` + `.dtt`. Room `r<c>00` is the stage's **common room**:
//!   sky dome / far scenery `.scr`, lighting + fog (`r<c>00_00.gad`), effects,
//!   sound banks, and the shared texture bank `r<c>00cmn.wtb` in its `.dtt`.
//! * A **phase** `ph<c>/p<c><nn>.dat` is one playable section. Its
//!   `p<c><nn>_sub.bxm` lists sub-phases, each with the rooms to load
//!   (`RoomNo`) and the player start (`PlayerPos` x y z yaw°).
//! * A **room** DAT holds `r<c><nn>.scr` (map pieces with placements, WMB4
//!   embedded), `.ly2` (instances of separate object DATs), collision
//!   (`*_col.hkx`) and `ShaderArea.bxm`; its `.dtt` holds `r<c><nn>scr.wtb`.

pub mod costume;
pub mod gpu;
pub mod gad;
pub mod light;
pub mod light_pool;
pub mod lighting;
pub mod shadow;
pub mod tone;

use anyhow::{anyhow, bail, Context, Result};
use glam::{Mat4, Quat, Vec3};
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_formats::ly2::Ly2;
use mgrr_formats::scr::Scr;
use mgrr_formats::wmb::Wmb;
use mgrr_vfs::object::ObjectFiles;
use mgrr_vfs::Vfs;
use std::collections::HashMap;

pub use lighting::StageLighting;

/// Player start from a sub-phase (`PlayerPos`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerStart {
    pub position: Vec3,
    /// Heading in degrees around +Y (0 = facing +Z, the model's front).
    pub yaw_degrees: f32,
}

impl PlayerStart {
    /// Model → world transform for a character standing here.
    pub fn transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw_degrees.to_radians()), self.position)
    }
}

/// What to load, resolved from a stage id.
#[derive(Debug, Clone, Default)]
pub struct StageDesc {
    /// The id as given (`pa10`, `pa10:road_start`, `ra01`, `ra01,ra03`).
    pub id: String,
    /// Stage folder, e.g. `sta`.
    pub stage_dir: String,
    /// `r<c>00` when it exists (always loaded first).
    pub common_room: Option<String>,
    /// Rooms in load order (without the common room).
    pub rooms: Vec<String>,
    pub phase: Option<String>,
    pub subphase: Option<String>,
    /// All sub-phase names of the phase.
    pub subphases: Vec<String>,
    pub player: Option<PlayerStart>,
    /// Player start of every sub-phase that has one (name, start): the
    /// warp of a later sub-phase loaded with `+` (`pa15:btl_ray01+btl_ray02_1_start`).
    pub subphase_starts: Vec<(String, PlayerStart)>,
    /// Sub-phases marked `isRestartPoint YES` (checkpoints, `0x00D5E5E0`).
    pub restart_points: Vec<String>,
    /// `RoomNo` of every sub-phase (name, rooms): the rooms the game shows
    /// while that sub-phase runs.
    pub subphase_rooms: Vec<(String, Vec<String>)>,
}

impl StageDesc {
    /// The rooms shown while sub-phase `sub` runs (its `RoomNo`), or every
    /// loaded room when `sub` is unknown or lists none.
    pub fn rooms_of(&self, sub: &str) -> Vec<String> {
        match self.subphase_rooms.iter().find(|(n, _)| n.eq_ignore_ascii_case(sub)) {
            Some((_, r)) if !r.is_empty() => r.clone(),
            _ => self.rooms.clone(),
        }
    }
}

fn stage_dir_of(room: &str) -> Result<String> {
    let c = room.chars().nth(1).ok_or_else(|| anyhow!("bad room id {room}"))?;
    Ok(format!("st{c}"))
}

fn room_path(room: &str) -> Result<String> {
    Ok(format!("{}/{room}.dat", stage_dir_of(room)?))
}

/// Resolves `id`: a phase (`pa10`, optionally `:subphase`, several joined
/// by `+` load the union of their rooms and start in the first), or one or
/// more rooms (`ra01` / `ra01,ra03`).
pub fn resolve(vfs: &Vfs, id: &str) -> Result<StageDesc> {
    let id_l = id.to_ascii_lowercase();
    let mut desc = StageDesc { id: id.to_string(), ..Default::default() };
    if id_l.starts_with('p') {
        let (phase, sub) = match id.split_once(':') {
            Some((p, s)) => (p.to_ascii_lowercase(), Some(s.to_string())),
            None => (id_l.clone(), None),
        };
        let c = phase.chars().nth(1).ok_or_else(|| anyhow!("bad phase id {phase}"))?;
        let path = format!("ph{c}/{phase}.dat");
        let bytes = vfs.read(&path).with_context(|| format!("loading phase {path}"))?;
        let dat = Dat::parse(&bytes)?;
        let sub_name = format!("{phase}_sub.bxm");
        let sub_bytes = dat.get(&sub_name).ok_or_else(|| anyhow!("{sub_name} not in {path}"))?;
        let bxm = Bxm::parse(sub_bytes)?;
        let list = bxm.root.find("InfoList").ok_or_else(|| anyhow!("{sub_name}: no InfoList"))?;
        let subs: Vec<_> = list.children_named("SubPhase").collect();
        desc.subphases = subs.iter().filter_map(|s| s.attr("name").map(str::to_string)).collect();
        desc.restart_points = subs
            .iter()
            .filter(|s| s.child_text("isRestartPoint").is_some_and(|v| v.trim().eq_ignore_ascii_case("YES")))
            .filter_map(|s| s.attr("name").map(str::to_string))
            .collect();
        let find = |s: &str| {
            subs.iter()
                .find(|n| n.attr("name").is_some_and(|a| a.eq_ignore_ascii_case(s)))
                .ok_or_else(|| anyhow!("sub-phase {s} not in {phase} (have {:?})", desc.subphases))
        };
        let chosen: Vec<_> = match &sub {
            Some(s) => s.split('+').map(|p| find(p.trim())).collect::<Result<_>>()?,
            None => vec![subs.first().ok_or_else(|| anyhow!("{sub_name}: no SubPhase"))?],
        };
        desc.subphase = chosen[0].attr("name").map(str::to_string);
        // DEVIATION: the game streams rooms in by each sub-phase's `RoomNo`
        // as the phase advances; the rewrite loads the rooms of every later
        // sub-phase up to `end` at once (pa15: the waterway and roof rooms
        // ra1d/ra1e) and shows only the running sub-phase's `RoomNo`
        // (`subphase_rooms`, mgrr-game `stage::room_visibility`). Entries
        // after `end` (test00, E3_*) are unused and stay out.
        let mut load = chosen.clone();
        if chosen.len() == 1 {
            let start = subs.iter().position(|n| std::ptr::eq(*n, *chosen[0])).unwrap_or(0);
            if let Some(end) = subs.iter().position(|n| n.attr("name").is_some_and(|a| a.eq_ignore_ascii_case("end"))) {
                if end > start {
                    load.extend(subs[start + 1..=end].iter());
                }
            }
        }
        for c in &load {
            for r in c.child_text("RoomNo").unwrap_or("").split_whitespace().map(str::to_ascii_lowercase) {
                if !desc.rooms.contains(&r) {
                    desc.rooms.push(r);
                }
            }
        }
        // Some sub-phases have a zero position (no warp); fall back to the
        // first non-zero one.
        let pos_of = |n: &mgrr_formats::bxm::Node| {
            let f = n.child("PlayerPos")?.floats();
            (f.len() >= 4 && f[..3].iter().any(|v| *v != 0.0))
                .then(|| PlayerStart { position: Vec3::new(f[0], f[1], f[2]), yaw_degrees: f[3] })
        };
        desc.player = pos_of(chosen[0]).or_else(|| subs.iter().find_map(|n| pos_of(n)));
        let rooms_of = |n: &mgrr_formats::bxm::Node| -> Vec<String> {
            n.child_text("RoomNo").unwrap_or("").split_whitespace().map(str::to_ascii_lowercase).collect()
        };
        desc.subphase_rooms = subs.iter().filter_map(|n| Some((n.attr("name")?.to_string(), rooms_of(n)))).collect();
        desc.subphase_starts = subs.iter().filter_map(|n| Some((n.attr("name")?.to_string(), pos_of(n)?))).collect();
        desc.phase = Some(phase);
    } else {
        desc.rooms = id_l.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    }
    let first = desc.rooms.first().ok_or_else(|| anyhow!("{id}: no rooms"))?.clone();
    desc.stage_dir = stage_dir_of(&first)?;
    let common = format!("r{}00", &first[1..2]);
    if vfs.exists(&room_path(&common)?) {
        desc.rooms.retain(|r| *r != common);
        desc.common_room = Some(common);
    }
    for r in &desc.rooms {
        if !vfs.exists(&room_path(r)?) {
            bail!("room {r} not found ({})", room_path(r)?);
        }
    }
    Ok(desc)
}

/// Owned texture bank bytes (the parsed `TextureSet`s borrow from these).
pub enum TextureBlob {
    /// A standalone `.wtb` (room `scr.wtb`, stage `cmn.wtb`).
    Wtb { name: String, data: Vec<u8> },
    /// An object's `.wta` (in its .dat) + `.wtp` (in its .dtt).
    WtaWtp { name: String, wta: Vec<u8>, wtp: Vec<u8> },
}

impl TextureBlob {
    pub fn name(&self) -> &str {
        match self {
            TextureBlob::Wtb { name, .. } | TextureBlob::WtaWtp { name, .. } => name,
        }
    }

    pub fn texture_set(&self) -> Result<mgrr_formats::wta::TextureSet<'_>> {
        Ok(match self {
            TextureBlob::Wtb { data, .. } => mgrr_formats::wta::TextureSet::from_wtb(data)?,
            TextureBlob::WtaWtp { wta, wtp, .. } => mgrr_formats::wta::TextureSet::from_wta_wtp(wta, wtp)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    /// A `.scr` map piece.
    MapPiece,
    /// A `.ly2`-placed object DAT (`bm`/`ba`/`bh`).
    Object,
}

pub struct StageModel {
    pub name: String,
    pub kind: ModelKind,
    pub wmb: Wmb,
    /// Texture banks to search, in priority order (indices into `Stage::textures`).
    pub texture_banks: Vec<usize>,
    /// Fog parameter index: a map piece's `.scr` entry byte `+0x69`
    /// (`0x00935E60`), objects 0.
    pub fog: usize,
    /// Game object id (`bm0044` → `0xD0044`; room pieces are `0x90001`).
    pub object_id: u32,
}

/// Object id of a `bm` / `bh` / `ba` name (the exe's prefix table at
/// `0x01890198`: `bm` 0xD, `bh` 0xE, `ba` 0xF).
pub fn object_id(name: &str) -> u32 {
    let kind = match name.get(..2) {
        Some("pl") => 0x1,
        Some("em") => 0x2,
        Some("wp") => 0x3,
        Some("et") => 0x4,
        Some("ef") => 0x5,
        Some("es") => 0x6,
        Some("it") => 0x7,
        Some("sc") => 0x9,
        Some("ui") => 0xA,
        Some("bm") => 0xD,
        Some("bh") => 0xE,
        Some("ba") => 0xF,
        _ => 0,
    };
    let num = name.get(2..6).and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
    (kind << 16) | num
}

#[derive(Debug, Clone)]
pub struct StageInstance {
    pub model: usize,
    pub transform: Mat4,
    pub room: String,
}

#[derive(Debug, Clone, Default)]
pub struct LoadStats {
    pub rooms: usize,
    pub map_pieces: usize,
    pub object_instances: usize,
    pub objects_missing: Vec<String>,
    pub objects_without_model: Vec<String>,
}

pub struct Stage {
    pub desc: StageDesc,
    pub models: Vec<StageModel>,
    pub instances: Vec<StageInstance>,
    pub textures: Vec<TextureBlob>,
    pub lighting: Option<StageLighting>,
    /// The lighting .gad's Work 0 in full (shader constants, filter).
    pub gad: Option<gad::GadWork>,
    /// Every Work of every room's `.gad` (the light manager's list).
    pub works: Vec<light::WorkEntry>,
    /// Graphic areas of the rooms' `_gaa.bxm`.
    pub areas: Vec<light::GraphicArea>,
    pub stats: LoadStats,
}

/// Room id as the exe numbers rooms: `r<c><nn>` → `0x<c><nn>` (`ra00` →
/// `0xA00`, `r112` → `0x112`).
pub fn room_id(room: &str) -> i32 {
    room.get(1..).and_then(|s| i32::from_str_radix(s, 16).ok()).unwrap_or(-1)
}

/// Placement transform `T · Rz · Ry · Rx · S` (Euler X first, the same order
/// as MOT rotations; `docs/stages.md`).
pub fn placement(position: [f32; 3], rotation: [f32; 3], scale: [f32; 3]) -> Mat4 {
    Mat4::from_translation(Vec3::from(position))
        * Mat4::from_rotation_z(rotation[2])
        * Mat4::from_rotation_y(rotation[1])
        * Mat4::from_rotation_x(rotation[0])
        * Mat4::from_scale(Vec3::from(scale))
}

/// Object prefixes in `.ly2` that are drawable props.
const OBJECT_PREFIXES: [&str; 3] = ["bm", "ba", "bh"];

struct RoomFiles {
    name: String,
    dat: Vec<u8>,
    /// Index of the room's `scr.wtb` in `Stage::textures`.
    scr_bank: Option<usize>,
}

impl Stage {
    /// Loads everything `desc` names: the common room first, then the rooms.
    pub fn load(vfs: &Vfs, desc: StageDesc) -> Result<Stage> {
        let mut stage = Stage {
            desc,
            models: Vec::new(),
            instances: Vec::new(),
            textures: Vec::new(),
            lighting: None,
            gad: None,
            works: Vec::new(),
            areas: Vec::new(),
            stats: LoadStats::default(),
        };
        let mut rooms = Vec::new();
        let mut common_banks = Vec::new();
        let all_rooms: Vec<String> = stage.desc.common_room.iter().chain(&stage.desc.rooms).cloned().collect();
        for (k, room) in all_rooms.iter().enumerate() {
            let path = room_path(room)?;
            let dat = vfs.read(&path).with_context(|| format!("loading {path}"))?;
            let dtt_path = path.replace(".dat", ".dtt");
            let mut scr_bank = None;
            // Some rooms ship an empty `.dtt` (`ra43`: no textures of its own).
            let dtt = if vfs.exists(&dtt_path) { vfs.read(&dtt_path)? } else { Vec::new() };
            if !dtt.is_empty() {
                let d = Dat::parse(&dtt)?;
                for e in d.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".wtb")) {
                    let idx = stage.textures.len();
                    stage.textures.push(TextureBlob::Wtb { name: e.name.clone(), data: d.bytes(e).unwrap_or(&[]).to_vec() });
                    let is_common = k == 0 && stage.desc.common_room.is_some();
                    if e.name.ends_with("scr.wtb") {
                        scr_bank = Some(idx);
                    }
                    if is_common {
                        common_banks.push(idx);
                    }
                }
            }
            rooms.push(RoomFiles { name: room.clone(), dat, scr_bank });
        }
        // The light manager's Works (every room's `.gad`, `0x00A476E0`) and
        // graphic areas (`_gaa.bxm`, `0x00A495A0`).
        for r in &rooms {
            let dat = Dat::parse(&r.dat)?;
            let room = room_id(&r.name);
            for e in dat.entries.iter().filter(|e| e.name.ends_with(".gad")) {
                match gad::GadWork::parse_all_in(dat.bytes(e).unwrap_or(&[]), room as i32) {
                    Ok(ws) => stage.works.extend(ws.into_iter().map(|work| light::WorkEntry { room, work })),
                    Err(err) => log::warn!("{}: {err}", e.name),
                }
            }
            for e in dat.entries.iter().filter(|e| e.name.ends_with("_gaa.bxm")) {
                match light::parse_gaa(dat.bytes(e).unwrap_or(&[])) {
                    Ok(a) => stage.areas.extend(a),
                    Err(err) => log::warn!("{}: {err}", e.name),
                }
            }
        }
        // Lighting/fog: the common room's `_00.gad` (else any room's).
        for r in &rooms {
            let dat = Dat::parse(&r.dat)?;
            if let Some(e) = dat.entries.iter().find(|e| e.name.ends_with(".gad")) {
                match StageLighting::from_gad(dat.bytes(e).unwrap_or(&[])) {
                    Ok(l) => {
                        stage.lighting = Some(l);
                        match gad::GadWork::parse(dat.bytes(e).unwrap_or(&[]), 0) {
                            Ok(g) => stage.gad = Some(g),
                            Err(err) => log::warn!("{}: {err}", e.name),
                        }
                        break;
                    }
                    Err(err) => log::warn!("{}: {err}", e.name),
                }
            }
        }
        let other_scr_banks: Vec<usize> = rooms.iter().filter_map(|r| r.scr_bank).collect();
        let mut object_models: HashMap<String, Option<usize>> = HashMap::new();
        for r in &rooms {
            let dat = Dat::parse(&r.dat)?;
            // Texture search order for this room's map pieces.
            let mut banks: Vec<usize> = r.scr_bank.into_iter().collect();
            for &b in common_banks.iter().chain(&other_scr_banks) {
                if !banks.contains(&b) {
                    banks.push(b);
                }
            }
            for e in &dat.entries {
                let bytes = dat.bytes(e).unwrap_or(&[]);
                let lower = e.name.to_ascii_lowercase();
                if lower.ends_with(".scr") {
                    let scr = Scr::parse(bytes).with_context(|| format!("{}/{}", r.name, e.name))?;
                    for m in &scr.models {
                        let wmb = Wmb::parse(m.wmb).with_context(|| format!("{}/{}", r.name, m.name))?;
                        let idx = stage.models.len();
                        stage.models.push(StageModel {
                            name: m.name.clone(),
                            kind: ModelKind::MapPiece,
                            wmb,
                            texture_banks: banks.clone(),
                            // `0x00935E60`: byte +0x69 (version > 2) sets the
                            // fog index when non-zero.
                            fog: if scr.version > 2 { (m.params[0] >> 8) as usize } else { 0 },
                            object_id: 0x90001,
                        });
                        stage.instances.push(StageInstance {
                            model: idx,
                            transform: placement(m.position, m.rotation, m.scale),
                            room: r.name.clone(),
                        });
                        stage.stats.map_pieces += 1;
                    }
                } else if lower.ends_with(".ly2") {
                    let ly2 = Ly2::parse(bytes).with_context(|| format!("{}/{}", r.name, e.name))?;
                    for g in &ly2.groups {
                        if !OBJECT_PREFIXES.contains(&g.prefix.as_str()) {
                            continue;
                        }
                        let oid = g.object_id();
                        let model = match object_models.get(&oid) {
                            Some(m) => *m,
                            None => {
                                let m = stage.load_object(vfs, &g.prefix, &oid, &common_banks);
                                object_models.insert(oid.clone(), m);
                                m
                            }
                        };
                        let Some(model) = model else { continue };
                        for i in &g.instances {
                            stage.instances.push(StageInstance {
                                model,
                                transform: placement(i.position, i.rotation, i.scale),
                                room: r.name.clone(),
                            });
                            stage.stats.object_instances += 1;
                        }
                    }
                }
            }
        }
        stage.stats.rooms = rooms.len();
        Ok(stage)
    }

    /// Loads `<prefix>/<oid>.dat` (+ .dtt) as a model; `None` (logged in
    /// stats) when the DAT is missing or has no WMB.
    fn load_object(&mut self, vfs: &Vfs, prefix: &str, oid: &str, common_banks: &[usize]) -> Option<usize> {
        let path = format!("{prefix}/{oid}.dat");
        if !vfs.exists(&path) {
            self.stats.objects_missing.push(oid.to_string());
            return None;
        }
        let files = match ObjectFiles::load(vfs, &path) {
            Ok(f) => f,
            Err(e) => {
                log::warn!("{path}: {e}");
                self.stats.objects_missing.push(oid.to_string());
                return None;
            }
        };
        let dat = Dat::parse(&files.dat).ok()?;
        let Some(wmb_e) = dat.find_ext("wmb") else {
            self.stats.objects_without_model.push(oid.to_string());
            return None;
        };
        let wmb = match Wmb::parse(dat.bytes(wmb_e).unwrap_or(&[])) {
            Ok(w) => w,
            Err(e) => {
                log::warn!("{path}: {e}");
                self.stats.objects_without_model.push(oid.to_string());
                return None;
            }
        };
        let mut banks = Vec::new();
        if let Some(wta_e) = dat.find_ext("wta") {
            let wtp_name = wta_e.name.replace(".wta", ".wtp");
            let dtt = Dat::parse(&files.dtt).ok();
            let wtp = dtt.as_ref().and_then(|d| d.get(&wtp_name)).or_else(|| dat.get(&wtp_name)).unwrap_or(&[]);
            banks.push(self.textures.len());
            self.textures.push(TextureBlob::WtaWtp {
                name: wta_e.name.clone(),
                wta: dat.bytes(wta_e).unwrap_or(&[]).to_vec(),
                wtp: wtp.to_vec(),
            });
        }
        banks.extend_from_slice(common_banks);
        let idx = self.models.len();
        self.models.push(StageModel { name: oid.to_string(), kind: ModelKind::Object, wmb, texture_banks: banks, fog: 0, object_id: object_id(oid) });
        Some(idx)
    }

    /// World-space AABB (min, max) over all instances (bind-pose vertices).
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut acc: Option<(Vec3, Vec3)> = None;
        for inst in &self.instances {
            let b = self.models[inst.model].wmb.bounds;
            let (c, h) = (Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5]));
            let (wc, wh) = mgrr_render::camera::transform_aabb(&inst.transform, c - h, c + h);
            let (lo, hi) = (wc - wh, wc + wh);
            acc = Some(match acc {
                None => (lo, hi),
                Some((a, b)) => (a.min(lo), b.max(hi)),
            });
        }
        acc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_order() {
        // Scale first, then rotate (X, then Y, then Z), then translate.
        let m = placement([1.0, 2.0, 3.0], [0.0, std::f32::consts::FRAC_PI_2, 0.0], [2.0, 2.0, 2.0]);
        let p = m.transform_point3(Vec3::X);
        assert!(p.distance(Vec3::new(1.0, 2.0, 1.0)) < 1e-5, "{p}");
    }
}
