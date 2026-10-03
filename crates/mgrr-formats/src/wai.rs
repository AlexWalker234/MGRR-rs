//! `GameData/sound/WwiseInfo*.wai`: a per-event table of maximum audible
//! distances.
//!
//! ```text
//! 0x00 u32 version   0x20120925 (a date)
//! 0x04 u32 count
//! 0x08 count × { u32 event id (FNV-1 of the lowercase event name), f32 radius }
//! ```
//! Entries are sorted by event id. Radius 0 marks 2D events (voices, UI);
//! 3D events carry the max distance of their attenuation (e.g. 80, 100 m),
//! which the game uses to skip posting events that cannot be heard.
//! Confirmed by matching ids against `Debug/sound/*.txt` (e.g. 800547 =
//! `et0020_se_mov_hovering_up`, 80 m). See `docs/formats/wai.md`.

use crate::error::{slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

pub const WAI_VERSION: u32 = 0x2012_0925;

#[derive(Debug, Clone, PartialEq)]
pub struct Wai {
    pub version: u32,
    /// (event id, max radius in metres), sorted by id.
    pub entries: Vec<(u32, f32)>,
}

impl Wai {
    pub fn parse(d: &[u8]) -> Result<Self> {
        let h = slice(d, 0, 8)?;
        let version = LE::read_u32(h);
        if version != WAI_VERSION {
            return Err(Error::Invalid(format!("unknown wai version {version:#x}")));
        }
        let n = LE::read_u32(&h[4..]) as usize;
        let body = slice(d, 8, n.checked_mul(8).ok_or(Error::Eof(8))?)?;
        let entries = body.as_chunks::<8>().0.iter().map(|e| (LE::read_u32(e), LE::read_f32(&e[4..]))).collect();
        Ok(Wai { version, entries })
    }

    pub fn radius(&self, event_id: u32) -> Option<f32> {
        self.entries.binary_search_by_key(&event_id, |e| e.0).ok().map(|i| self.entries[i].1)
    }
}
