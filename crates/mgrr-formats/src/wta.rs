//! Texture tables: `.wta` (+ `.wtp` data) and standalone `.wtb`.
//!
//! All three share one header ("WTB\0"); a WTA only describes textures whose
//! bytes live in the companion WTP (stored in the object's `.dtt`), while a
//! WTB carries the DDS data itself. Offsets in the table are relative to the
//! start of the WTP for WTA, and to the start of the file for WTB.
//!
//! ```text
//! 0x00 "WTB\0"        0x04 u32 version (1)     0x08 u32 texture count
//! 0x0C u32 -> u32[count] data offsets
//! 0x10 u32 -> u32[count] data sizes
//! 0x14 u32 -> u32[count] flags (0x20000000 alpha, 0x10000000 1-bit alpha,
//!                              0x80000000 cubemap, low bits 0x3 dummy)
//! 0x18 u32 -> u32[count] texture ids (hashes referenced by WMB materials)
//! 0x1C u32 -> per-texture info (0 on PC)
//! ```
//! See `docs/formats/wta-wtp.md`.

use crate::dds::Dds;
use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// One row of the texture table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WtaEntry {
    pub offset: u32,
    pub size: u32,
    pub flags: u32,
    /// Texture id hash (0 when the file has no id table).
    pub id: u32,
}

#[derive(Debug, Clone)]
pub struct Wta {
    pub version: u32,
    pub entries: Vec<WtaEntry>,
}

impl Wta {
    pub fn parse(data: &[u8]) -> Result<Self> {
        check_magic(data, b"WTB\0", "WTB")?;
        let h = slice(data, 0, 0x20)?;
        let version = LE::read_u32(&h[4..]);
        let count = LE::read_u32(&h[8..]) as usize;
        if count > 0x10000 {
            return Err(Error::Invalid(format!("WTA: implausible texture count {count}")));
        }
        let table = |field: usize| -> Result<Option<&[u8]>> {
            let off = LE::read_u32(&h[field..]) as usize;
            if off == 0 {
                Ok(None)
            } else {
                slice(data, off, count * 4).map(Some)
            }
        };
        let offs = table(0x0C)?;
        let sizes = table(0x10)?;
        let flags = table(0x14)?;
        let ids = table(0x18)?;
        let get = |t: Option<&[u8]>, i: usize| t.map_or(0, |t| LE::read_u32(&t[i * 4..]));
        let entries = (0..count)
            .map(|i| WtaEntry { offset: get(offs, i), size: get(sizes, i), flags: get(flags, i), id: get(ids, i) })
            .collect();
        Ok(Wta { version, entries })
    }

    pub fn find(&self, id: u32) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }
}

/// A texture: id/flags from the table and a complete DDS file.
#[derive(Debug, Clone)]
pub struct Texture<'a> {
    pub id: u32,
    pub flags: u32,
    pub dds: &'a [u8],
}

impl<'a> Texture<'a> {
    pub fn parse_dds(&self) -> Result<Dds<'a>> {
        Dds::parse(self.dds)
    }
}

#[derive(Debug, Clone, Default)]
pub struct TextureSet<'a> {
    pub textures: Vec<Texture<'a>>,
}

impl<'a> TextureSet<'a> {
    /// WTA table + WTP data blob (offsets relative to the WTP).
    pub fn from_wta_wtp(wta: &[u8], wtp: &'a [u8]) -> Result<Self> {
        Self::build(&Wta::parse(wta)?, wtp)
    }

    /// Standalone WTB (offsets relative to the file itself).
    pub fn from_wtb(wtb: &'a [u8]) -> Result<Self> {
        Self::build(&Wta::parse(wtb)?, wtb)
    }

    fn build(wta: &Wta, data: &'a [u8]) -> Result<Self> {
        let textures = wta
            .entries
            .iter()
            .map(|e| {
                Ok(Texture { id: e.id, flags: e.flags, dds: slice(data, e.offset as usize, e.size as usize)? })
            })
            .collect::<Result<_>>()?;
        Ok(TextureSet { textures })
    }

    pub fn get(&self, id: u32) -> Option<&Texture<'a>> {
        self.textures.iter().find(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wtb_roundtrip() {
        let mut d = vec![0u8; 0x40];
        d[..4].copy_from_slice(b"WTB\0");
        LE::write_u32(&mut d[4..], 1);
        LE::write_u32(&mut d[8..], 1);
        LE::write_u32(&mut d[0x0C..], 0x20);
        LE::write_u32(&mut d[0x10..], 0x24);
        LE::write_u32(&mut d[0x14..], 0x28);
        LE::write_u32(&mut d[0x18..], 0x2C);
        LE::write_u32(&mut d[0x20..], 0x30); // offset
        LE::write_u32(&mut d[0x24..], 4); // size
        LE::write_u32(&mut d[0x28..], 0x2000_0020);
        LE::write_u32(&mut d[0x2C..], 0xDEAD_BEEF);
        d[0x30..0x34].copy_from_slice(b"DDS ");
        let set = TextureSet::from_wtb(&d).unwrap();
        assert_eq!(set.textures.len(), 1);
        assert_eq!(set.get(0xDEAD_BEEF).unwrap().dds, b"DDS ");
    }
}
