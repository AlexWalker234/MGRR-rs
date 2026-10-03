//! PlatinumGames `DAT` containers (`.dat`, `.dtt`, `.eff`, `.evn`...).
//!
//! ```text
//! 0x00 "DAT\0"   0x04 u32 file count
//! 0x08 u32 offsets table      (u32 per file)
//! 0x0C u32 extensions table   (4 bytes per file, NUL padded)
//! 0x10 u32 names table        (u32 stride, then stride-sized names)
//! 0x14 u32 sizes table        (u32 per file)
//! 0x18 u32 hash map (lookup acceleration; not needed to read)
//! ```
//! All little-endian on PC.

use crate::error::{check_magic, slice, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

#[derive(Debug, Clone)]
pub struct DatEntry {
    pub name: String,
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug)]
pub struct Dat<'a> {
    pub data: &'a [u8],
    pub entries: Vec<DatEntry>,
}

impl<'a> Dat<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        check_magic(data, b"DAT\0", "DAT")?;
        let h = slice(data, 0, 0x1C)?;
        let count = LE::read_u32(&h[4..]) as usize;
        let offs = LE::read_u32(&h[8..]) as usize;
        let names = LE::read_u32(&h[0x10..]) as usize;
        let sizes = LE::read_u32(&h[0x14..]) as usize;
        let stride = if count > 0 { LE::read_u32(slice(data, names, 4)?) as usize } else { 0 };
        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let raw = slice(data, names + 4 + i * stride, stride)?;
            let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            entries.push(DatEntry {
                name: String::from_utf8_lossy(&raw[..end]).into_owned(),
                offset: LE::read_u32(slice(data, offs + i * 4, 4)?),
                size: LE::read_u32(slice(data, sizes + i * 4, 4)?),
            });
        }
        Ok(Dat { data, entries })
    }

    pub fn get(&self, name: &str) -> Option<&'a [u8]> {
        let e = self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name))?;
        self.bytes(e)
    }

    pub fn bytes(&self, e: &DatEntry) -> Option<&'a [u8]> {
        self.data.get(e.offset as usize..(e.offset + e.size) as usize)
    }

    /// First entry with the given extension (without the dot).
    pub fn find_ext(&self, ext: &str) -> Option<&DatEntry> {
        self.entries.iter().find(|e| e.name.rsplit('.').next().is_some_and(|x| x.eq_ignore_ascii_case(ext)))
    }
}
