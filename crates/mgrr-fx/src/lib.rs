//! Particle effects for MGR:R.
//!
//! * `EffectLibrary`: effect packs (`.eff` + `.eft`, `mgrr_formats::eff`)
//!   loaded from the install, always including the shared
//!   `core/coreeff.dat` pack that most effects take their textures from.
//! * `sim`: effect instances → record emitters → objects of the record's
//!   PART type at the game's 60 Hz step (scaled by the world time scale):
//!   start delays, groups and spawners, billboards, trail particles,
//!   multi-particle bursts, screen-space flares, lights and sounds, the
//!   game's blend table and flipbook rules (addresses in `sim.rs` and
//!   `docs/fx.md`).
//! * `trail`: the two-point strip (`cEspStrip2p`, PART types 5/6/21/34)
//!   used for Raiden's sword trail.
//! * `stage`: which room effects the stage plays (`EffectArea` + `Sst`).
//! * `gpu`: turns the simulation output into `mgrr_render::fx` draws (viewer).
//!
//! Not simulated yet: effect models (12 / 60), distortion (frame-buffer
//! textures, shimmer shaders), camera shake / vibration / post-filter types
//! (9, 20, 104, 114, ...); see `docs/fx.md`.

pub mod esp;
pub mod esp_attr;
pub mod esp_beam;
pub mod esp_debris;
pub mod esp_enable;
pub mod esp_flare;
pub mod esp_light;
pub mod esp_model;
pub mod esp_multi;
pub mod esp_screen;
pub mod esp_shake;
pub mod esp_strip;
pub mod esp_tile;
pub mod esp_trail;
pub mod gpu;
pub mod rng;
pub mod sim;
pub mod stage;
pub mod trail;

use anyhow::{anyhow, Context, Result};
use mgrr_formats::dat::Dat;
use mgrr_formats::eff::EffPack;
use mgrr_formats::est::{Emitter, Est, FreeWork, Move, Part, TexInfo};
use mgrr_formats::wta::Wta;
use mgrr_vfs::Vfs;
use std::sync::Arc;

pub use esp_model::{ModelDraw, ModelTexture};
pub use sim::{Blend, EffectInstance, KindClass, Light, MaskMode, ModelOut, MultiOut, SoundCue, Space, Sprite, TexKey, ViewInfo};
pub use trail::{Ribbon, RibbonVertex, Trail};

/// The game's logic rate; effects advance one step per 1/60 s.
pub const STEP_HZ: f32 = 60.0;

/// One emitter record of an EST, decoded to owned values.
#[derive(Debug, Clone)]
pub struct RecordDef {
    pub part: Part,
    pub movement: Move,
    pub emitter: Emitter,
    pub texture: TexInfo,
    /// `EMMV`: the emitter's own placement (stage effects store their world
    /// position here).
    pub emitter_movement: Option<Move>,
    pub free_work: Option<FreeWork>,
    pub free_vec: Option<[f32; 20]>,
    /// Effect model records (PART types 12 / 60): `MJSG+0x14` low 16 bits =
    /// the model id (`<id hex>.dat` of the pack, else core), `MJCM+0` = the
    /// texture file it is drawn with (*inferred* reading of the blocks).
    pub model: Option<(u32, u16)>,
    /// `PSSA` / `RTSA` sine animations (`Est` `sine_anim`): the camera
    /// shake's axis variant reads them.
    pub pos_sine: Option<[[f32; 7]; 3]>,
    pub rot_sine: Option<[[f32; 7]; 3]>,
    /// Frames (WTA entries) of the record's texture file, resolved when the
    /// pack is added to a library (own pack, then core); 1 if missing.
    pub frames: usize,
    /// The record's blocks as stored (by slot; empty = absent): the `esp`
    /// translation reads the engine's fields by offset.
    pub raw: Arc<RawRecord>,
}

/// The raw blocks of an EST record, indexed by slot (`BLOCK_TYPES`).
#[derive(Debug, Clone, Default)]
pub struct RawRecord {
    pub blocks: Vec<Vec<u8>>,
}

impl RawRecord {
    /// Block `slot` (`PART` = 0, `MOVE` = 1, `EMIF` = 2, `TEX` = 3, ...), or
    /// `None` when the record has none.
    pub fn block(&self, slot: usize) -> Option<&[u8]> {
        self.blocks.get(slot).map(|b| b.as_slice()).filter(|b| !b.is_empty())
    }
}

/// One `.est` table: an effect made of several emitters.
#[derive(Debug, Clone)]
pub struct EffectDef {
    pub id: u32,
    pub sst: bool,
    /// Shared with the instances playing it.
    pub records: Arc<Vec<RecordDef>>,
}

impl EffectDef {
    pub fn from_est(id: u32, sst: bool, est: &Est) -> EffectDef {
        let records = est
            .records
            .iter()
            .filter_map(|r| {
                Some(RecordDef {
                    part: r.part()?,
                    movement: r.movement()?,
                    emitter: r.emitter()?,
                    texture: r.texture()?,
                    emitter_movement: r.emitter_movement(),
                    free_work: r.free_work(),
                    free_vec: r.free_vec_work(),
                    model: r.block(15).filter(|b| b.len() >= 0x18).map(|b| {
                        let id = u32::from_le_bytes([b[0x14], b[0x15], b[0x16], b[0x17]]) & 0xFFFF;
                        let tex = r.block(16).filter(|c| c.len() >= 2).map_or(0, |c| u16::from_le_bytes([c[0], c[1]]));
                        (id, tex)
                    }),
                    pos_sine: r.sine_anim(mgrr_formats::est::slot::PSSA),
                    rot_sine: r.sine_anim(mgrr_formats::est::slot::RTSA),
                    frames: 1,
                    raw: Arc::new(RawRecord { blocks: (0..mgrr_formats::est::BLOCK_TYPES.len()).map(|s| r.block(s).map_or(Vec::new(), |b| b.to_vec())).collect() }),
                })
            })
            .collect();
        EffectDef { id, sst, records: Arc::new(records) }
    }
}

/// A texture file of a pack: WTA table + WTP data; each entry is one
/// flipbook frame.
#[derive(Debug, Clone)]
pub struct TexFile {
    pub wta: Vec<u8>,
    pub wtp: Vec<u8>,
    pub frames: usize,
}

impl TexFile {
    /// DDS bytes of frame `frame` (wrapped into range).
    pub fn frame(&self, frame: usize) -> Option<&[u8]> {
        let w = Wta::parse(&self.wta).ok()?;
        if w.entries.is_empty() {
            return None;
        }
        let e = w.entries[frame % w.entries.len()];
        self.wtp.get(e.offset as usize..(e.offset + e.size) as usize)
    }
}

/// An effect model (`ef<id>.wmb` + textures) from a pack.
#[derive(Debug, Clone)]
pub struct ModelFile {
    pub id: u32,
    pub dat: Vec<u8>,
    pub dtt: Vec<u8>,
}

/// The triangles of an effect model (`ef<id>.wmb`), every batch of batch
/// group 0, in model space.
#[derive(Debug, Clone, Default)]
pub struct ModelMesh {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// Per WMB batch: its range of `indices` (start, count), in batch order
    /// (the effect model's batch range picks from these, `0x009F6260`).
    pub batches: Vec<(u32, u32)>,
}

/// Texture file id under which a pack keeps effect model `id`'s own
/// textures (`MODEL_TEXTURE | id`; real texture files are < 0x1000).
pub const MODEL_TEXTURE: u32 = 0x4000;

impl ModelFile {
    /// The model's own textures: the DAT's `.wta` with the `.dtt`'s `.wtp`.
    pub fn textures(&self) -> Option<TexFile> {
        let dat = Dat::parse(&self.dat).ok()?;
        let wta = dat.bytes(dat.find_ext("wta")?)?.to_vec();
        let dtt = Dat::parse(&self.dtt).ok()?;
        let wtp = dtt.bytes(dtt.find_ext("wtp")?)?.to_vec();
        let frames = Wta::parse(&wta).map(|w| w.entries.len()).unwrap_or(0);
        (frames > 0).then_some(TexFile { wta, wtp, frames })
    }

    /// Parses the WMB of the model DAT.
    pub fn mesh(&self) -> Option<ModelMesh> {
        let dat = Dat::parse(&self.dat).ok()?;
        let e = dat.find_ext("wmb")?;
        let wmb = mgrr_formats::wmb::Wmb::parse(dat.bytes(e)?).ok()?;
        let mut m = ModelMesh::default();
        for b in &wmb.batches {
            let start = m.indices.len() as u32;
            if let (Some(v), Some(idx)) = (wmb.batch_vertices(b), wmb.batch_indices(b)) {
                let base = m.positions.len() as u32;
                for x in v {
                    m.positions.push(x.position);
                    m.uvs.push(x.uv);
                    m.colors.push([x.color[0] as f32 / 255.0, x.color[1] as f32 / 255.0, x.color[2] as f32 / 255.0, x.color[3] as f32 / 255.0]);
                }
                let n = v.len() as u32;
                m.indices.extend(idx.iter().filter(|&&i| i < n).map(|i| base + i));
                let whole = (m.indices.len() as u32 - start) / 3 * 3;
                m.indices.truncate((start + whole) as usize);
            }
            m.batches.push((start, m.indices.len() as u32 - start));
        }
        (!m.indices.is_empty()).then_some(m)
    }
}

/// Owned effect pack.
#[derive(Debug, Clone, Default)]
pub struct EffectPack {
    /// Where it came from, e.g. `core/coreeff.dat`.
    pub name: String,
    pub effects: Vec<EffectDef>,
    pub textures: Vec<(u32, TexFile)>,
    pub models: Vec<ModelFile>,
    /// The models' triangles (by model id), parsed at load.
    pub meshes: Vec<(u32, Arc<ModelMesh>)>,
}

impl EffectPack {
    pub fn parse(name: &str, eff: &[u8], eft: Option<&[u8]>) -> Result<EffectPack> {
        let p = EffPack::parse(eff, eft).with_context(|| format!("{name}: effect pack"))?;
        let mut pack = EffectPack { name: name.to_string(), ..Default::default() };
        for e in &p.ests {
            match Est::parse(e.data) {
                Ok(est) => pack.effects.push(EffectDef::from_est(e.id, e.sst, &est)),
                Err(err) => log::warn!("{name}/{:03}: {err}", e.id),
            }
        }
        for t in &p.textures {
            let frames = Wta::parse(t.wta).map(|w| w.entries.len()).unwrap_or(0);
            pack.textures.push((t.id, TexFile { wta: t.wta.to_vec(), wtp: t.wtp.unwrap_or(&[]).to_vec(), frames }));
        }
        for m in &p.models {
            let file = ModelFile { id: m.id, dat: m.dat.to_vec(), dtt: m.dtt.unwrap_or(&[]).to_vec() };
            if let Some(mesh) = file.mesh() {
                pack.meshes.push((m.id, Arc::new(mesh)));
            }
            // The model's own textures (its `.wta` + the `.dtt`'s `.wtp`) as
            // texture file `MODEL_TEXTURE | id` of the pack.
            if let Some(t) = file.textures() {
                pack.textures.push((MODEL_TEXTURE | m.id, t));
            }
            pack.models.push(file);
        }
        Ok(pack)
    }

    /// Effect number `id` as the exe resolves a start (`0x00F4B6D0`,
    /// `0x00EC7680`): `id / 1000` picks the extension (0 `.est`, 1 `.sst`),
    /// `id % 1000` the three-digit file number; anything else is missing
    /// (the exe warns and starts nothing). No `.est` → `.sst` fallback.
    pub fn effect(&self, id: u32) -> Option<&EffectDef> {
        let (sst, n) = match id / 1000 {
            0 => (false, id),
            1 => (true, id - 1000),
            _ => return None,
        };
        self.effects.iter().find(|e| e.id == n && e.sst == sst)
    }
}

/// Index into `EffectLibrary::packs`.
pub type PackId = usize;

/// Loaded packs; pack 0 is always `core/coreeff.dat`.
#[derive(Debug, Clone, Default)]
pub struct EffectLibrary {
    pub packs: Vec<EffectPack>,
}

pub const CORE_PACK: PackId = 0;

impl EffectLibrary {
    /// Loads the shared core pack (`core/coreeff.dat` + `.dtt`).
    pub fn load_core(vfs: &Vfs) -> Result<EffectLibrary> {
        let mut lib = EffectLibrary::default();
        lib.add_dat(vfs, "core/coreeff.dat")?.ok_or_else(|| anyhow!("core/coreeff.dat has no .eff"))?;
        Ok(lib)
    }

    /// Adds the `.eff` member of `dat_path` (with the `.eft` from the
    /// matching `.dtt`, or the base object's for `_us` variants). Returns
    /// `None` when the DAT has no (non-empty) effect pack. Loading the same
    /// DAT twice returns the existing pack.
    pub fn add_dat(&mut self, vfs: &Vfs, dat_path: &str) -> Result<Option<PackId>> {
        if let Some(i) = self.packs.iter().position(|p| p.name == dat_path) {
            return Ok(Some(i));
        }
        let bytes = vfs.read(dat_path).with_context(|| format!("loading {dat_path}"))?;
        let dat = Dat::parse(&bytes)?;
        let Some(e) = dat.find_ext("eff") else { return Ok(None) };
        let eff = dat.bytes(e).unwrap_or(&[]);
        if eff.is_empty() {
            return Ok(None);
        }
        let eft_name = e.name.replace(".eff", ".eft");
        let dtt_bytes = [dat_path.replace(".dat", ".dtt"), dat_path.replace("_us.dat", ".dtt")]
            .into_iter()
            .find(|p| vfs.exists(p))
            .map(|p| vfs.read(&p))
            .transpose()?
            .unwrap_or_default();
        let dtt = Dat::parse(&dtt_bytes).ok();
        let eft = dtt.as_ref().and_then(|d| d.get(&eft_name));
        let pack = EffectPack::parse(dat_path, eff, eft)?;
        log::info!(
            "{dat_path}: {} effects, {} texture files, {} models",
            pack.effects.len(),
            pack.textures.len(),
            pack.models.len()
        );
        self.packs.push(pack);
        let id = self.packs.len() - 1;
        self.resolve_frames(id);
        Ok(Some(id))
    }

    /// Adds an already parsed pack (tests, tools).
    pub fn add_pack(&mut self, pack: EffectPack) -> PackId {
        self.packs.push(pack);
        let id = self.packs.len() - 1;
        self.resolve_frames(id);
        id
    }

    /// Fills `RecordDef::frames` of every record of pack `id`.
    fn resolve_frames(&mut self, id: PackId) {
        let mut defs = std::mem::take(&mut self.packs[id].effects);
        for d in &mut defs {
            let mut records: Vec<RecordDef> = d.records.as_ref().clone();
            for r in &mut records {
                r.frames = self.texture(id, r.texture.texture).map_or(1, |(_, f)| f.frames.max(1));
            }
            d.records = Arc::new(records);
        }
        self.packs[id].effects = defs;
    }

    /// Resolves an effect name: `core:333`, `pl/pl000f.dat:000`,
    /// `sta/ra00.dat:002` (decimal EST id), loading the pack if needed.
    pub fn resolve(&mut self, vfs: &Vfs, spec: &str) -> Result<(PackId, u32)> {
        let (pack, id) = spec.rsplit_once(':').ok_or_else(|| anyhow!("effect spec must be <pack>:<id>, got {spec}"))?;
        let id: u32 = id.parse().with_context(|| format!("effect id in {spec}"))?;
        let pid = if pack == "core" {
            CORE_PACK
        } else {
            self.add_dat(vfs, pack)?.ok_or_else(|| anyhow!("{pack} has no effect pack"))?
        };
        if self.packs[pid].effect(id).is_none() {
            let ids: Vec<u32> = self.packs[pid].effects.iter().map(|e| e.id).collect();
            return Err(anyhow!("{spec}: no EST {id:03} (have {ids:?})"));
        }
        Ok((pid, id))
    }

    /// Effect model `id` (`MJSG+0x14` low 16 bits): the pack's own, then core.
    pub fn model(&self, pack: PackId, id: u32) -> Option<&Arc<ModelMesh>> {
        let find = |p: PackId| self.packs.get(p)?.meshes.iter().find(|(i, _)| *i == id).map(|(_, m)| m);
        find(pack).or_else(|| find(CORE_PACK))
    }

    /// The pack holding effect model `id` for an effect of `pack` (own, then
    /// core; `0x00F2CFB0`).
    pub fn model_pack(&self, pack: PackId, id: u32) -> Option<PackId> {
        let has = |p: PackId| self.packs.get(p).is_some_and(|k| k.meshes.iter().any(|(i, _)| *i == id));
        if has(pack) {
            Some(pack)
        } else if has(CORE_PACK) {
            Some(CORE_PACK)
        } else {
            None
        }
    }

    pub fn effect(&self, pack: PackId, id: u32) -> Option<&EffectDef> {
        self.packs.get(pack)?.effect(id)
    }

    /// Finds texture file `id` for an effect of `pack`: the pack itself
    /// first, then the core pack.
    pub fn texture(&self, pack: PackId, id: u16) -> Option<(PackId, &TexFile)> {
        let find = |p: PackId| self.packs.get(p)?.textures.iter().find(|(i, _)| *i == id as u32).map(|(_, t)| (p, t));
        find(pack).or_else(|| find(CORE_PACK))
    }
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    /// `0x00F4B6D0`: 0..999 is the `.est`, 1000..1999 the `.sst`, no fallback.
    #[test]
    fn est_sst_by_number() {
        let def = |id, sst| EffectDef { id, sst, records: Arc::new(Vec::new()) };
        let pack = EffectPack { effects: vec![def(5, false), def(5, true), def(7, true)], ..Default::default() };
        assert!(!pack.effect(5).unwrap().sst);
        assert!(pack.effect(1005).unwrap().sst);
        assert!(pack.effect(7).is_none());
        assert!(pack.effect(1007).is_some());
        assert!(pack.effect(2005).is_none());
    }
}
