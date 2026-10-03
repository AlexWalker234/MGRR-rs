//! `GameData/sound/SeFootstep*.bin` and `SeCollision*.bin` (`sfs\0` magic):
//! tables mapping object parts to sound attributes.
//!
//! ```text
//! 0x00 "sfs\0"   0x04 u32 0x14   0x08 u32 group count   0x0C u32 records start
//! 0x10 group count × 16 bytes { u32 n, u16 0, u16 category, u16 0, u16 0xFFFF, u32 offset }
//! records start: fixed-size records (24 bytes in SeFootstep, 32 in SeCollision)
//! ```
//! The first group's `n` is the total record count; the record size is
//! derived from it. Every record starts with a key `u16 object number,
//! u16 category` (category = the group's; e.g. key `0x00020190` = category 2
//! object 0x190, matching `em0190`), followed by part/bone indices and, at
//! the end, a Wwise id:
//! * SeFootstep: `[-1, part index, 0, 0, switch id]` — the switch is a
//!   `RigidAttrTypes` material (`conc`, `mtfc`, ...) selecting the footstep
//!   variant for the surface.
//! * SeCollision: `[-1, -1, ?, ?, kind, id, f32]` — kind 3 / 1, a Wwise id
//!   and a factor (0.3–1.1).
//!
//! The meaning of the group `offset` and of the middle words is unknown.
//! See `docs/formats/wai.md` (sound tables section).

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

#[derive(Debug, Clone, PartialEq)]
pub struct SfsGroup {
    pub count: u32,
    pub category: u16,
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SfsRecord {
    pub object: u16,
    pub category: u16,
    /// The words after the key (5 for SeFootstep, 7 for SeCollision).
    pub words: Vec<u32>,
}

impl SfsRecord {
    /// The trailing Wwise id (switch id in SeFootstep, event/switch id in SeCollision).
    pub fn wwise_id(&self) -> u32 {
        match self.words.len() {
            7 => self.words[5],
            n => self.words[n - 1],
        }
    }
    /// SeCollision's trailing factor.
    pub fn factor(&self) -> Option<f32> {
        (self.words.len() == 7).then(|| f32::from_bits(self.words[6]))
    }
    /// SeFootstep's part index.
    pub fn part(&self) -> Option<u32> {
        (self.words.len() == 5).then_some(self.words[1])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sfs {
    pub groups: Vec<SfsGroup>,
    pub record_size: usize,
    pub records: Vec<SfsRecord>,
}

impl Sfs {
    pub fn parse(d: &[u8]) -> Result<Self> {
        check_magic(d, b"sfs\0", "sfs")?;
        let h = slice(d, 0, 0x10)?;
        let ngroups = LE::read_u32(&h[8..]) as usize;
        let start = LE::read_u32(&h[0x0C..]) as usize;
        let mut groups = Vec::with_capacity(ngroups);
        for i in 0..ngroups {
            let g = slice(d, 0x10 + i * 16, 16)?;
            groups.push(SfsGroup { count: LE::read_u32(g), category: LE::read_u16(&g[6..]), offset: LE::read_u32(&g[12..]) });
        }
        let total = groups.first().map_or(0, |g| g.count as usize);
        let body = d.get(start..).ok_or(Error::Eof(start))?;
        if total == 0 || !body.len().is_multiple_of(total) || !(body.len() / total).is_multiple_of(4) || body.len() / total < 8 {
            return Err(Error::Invalid(format!("sfs: {} bytes do not hold {total} records", body.len())));
        }
        let record_size = body.len() / total;
        let records = body
            .chunks_exact(record_size)
            .map(|r| SfsRecord {
                object: LE::read_u16(r),
                category: LE::read_u16(&r[2..]),
                words: r[4..].as_chunks::<4>().0.iter().map(|w| LE::read_u32(w)).collect(),
            })
            .collect();
        Ok(Sfs { groups, record_size, records })
    }
}
