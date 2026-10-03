//! Effect packs: `.eff` (inside an object/room DAT) + `.eft` (inside the
//! matching `.dtt`).
//!
//! Both are ordinary `DAT\0` containers. The `.eff` holds `header.bxm`
//! (lists of `est`, `tex` and `model` ids), the emitter tables
//! `<id>.est` / `<id>.sst` (`est.rs`), texture tables `<id>.wta` and effect
//! models `<id>.dat` (a small DAT with `ef<id>.wmb`/`.wta`); the `.eft`
//! holds the texture data `<id>.wtp` and model `<id>.dtt`. EST/texture ids
//! are three decimal digits, model ids four hex digits. Effects that use
//! no own textures fall back to the shared pack `core/coreeff.dat`
//! (`core.eff` + `core.eft`, 286 ESTs, 79 texture files).
//! See `docs/formats/eff.md`.

use crate::bxm::Bxm;
use crate::dat::Dat;
use crate::error::Result;

/// One emitter table member.
#[derive(Debug, Clone)]
pub struct EffEst<'a> {
    pub id: u32,
    /// `.sst` instead of `.est` (same layout; listed with `sst="1"`).
    pub sst: bool,
    pub data: &'a [u8],
}

/// A texture file: WTA table from the `.eff`, WTP data from the `.eft`.
#[derive(Debug, Clone)]
pub struct EffTexture<'a> {
    pub id: u32,
    pub wta: &'a [u8],
    pub wtp: Option<&'a [u8]>,
}

/// An effect model: nested DAT from the `.eff`, DTT from the `.eft`.
#[derive(Debug, Clone)]
pub struct EffModel<'a> {
    pub id: u32,
    pub dat: &'a [u8],
    pub dtt: Option<&'a [u8]>,
}

#[derive(Debug, Clone, Default)]
pub struct EffPack<'a> {
    pub ests: Vec<EffEst<'a>>,
    pub textures: Vec<EffTexture<'a>>,
    pub models: Vec<EffModel<'a>>,
    /// Ids listed in `header.bxm` (est, tex, model), for cross-checking.
    pub header_counts: (usize, usize, usize),
}

impl<'a> EffPack<'a> {
    /// `eff` = the `.eff` member, `eft` = the `.eft` member (if any). An
    /// empty `.eff` (some objects ship zero-byte ones) gives an empty pack.
    pub fn parse(eff: &'a [u8], eft: Option<&'a [u8]>) -> Result<Self> {
        let mut pack = EffPack::default();
        if eff.is_empty() {
            return Ok(pack);
        }
        let dat = Dat::parse(eff)?;
        let eft = match eft.filter(|d| !d.is_empty()) {
            Some(d) => Some(Dat::parse(d)?),
            None => None,
        };
        let from_eft = |name: &str| eft.as_ref().and_then(|d| d.get(name));
        for e in &dat.entries {
            let Some(bytes) = dat.bytes(e) else { continue };
            let Some((stem, ext)) = e.name.rsplit_once('.') else { continue };
            match ext.to_ascii_lowercase().as_str() {
                "est" | "sst" => {
                    if let Ok(id) = stem.parse::<u32>() {
                        pack.ests.push(EffEst { id, sst: ext.eq_ignore_ascii_case("sst"), data: bytes });
                    }
                }
                "wta" => {
                    if let Ok(id) = stem.parse::<u32>() {
                        pack.textures.push(EffTexture { id, wta: bytes, wtp: from_eft(&format!("{stem}.wtp")) });
                    }
                }
                "dat" => {
                    if let Ok(id) = u32::from_str_radix(stem, 16) {
                        pack.models.push(EffModel { id, dat: bytes, dtt: from_eft(&format!("{stem}.dtt")) });
                    }
                }
                "bxm" => {
                    if let Ok(b) = Bxm::parse(bytes) {
                        let n = |k: &str| b.root.find(k).map_or(0, |n| n.children.len());
                        pack.header_counts = (n("est"), n("tex"), n("model"));
                    }
                }
                _ => {}
            }
        }
        Ok(pack)
    }

    /// The `.est` (not `.sst`) table with this id.
    pub fn est(&self, id: u32) -> Option<&EffEst<'a>> {
        self.ests.iter().find(|e| e.id == id && !e.sst)
    }

    pub fn texture(&self, id: u32) -> Option<&EffTexture<'a>> {
        self.textures.iter().find(|t| t.id == id)
    }
}
