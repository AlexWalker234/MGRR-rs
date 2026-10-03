//! Stage scene containers (`.scr`): the map pieces of one room.
//!
//! A room DAT (`st1/r112.dat`, ...) holds one `rXXX.scr` with every static map
//! model of that room as an embedded WMB4, each with its own placement. The
//! textures they reference live in `rXXXscr.wtb` inside the room's `.dtt`
//! (shared ones in the stage's common `rX00cmn.wtb`).
//!
//! ```text
//! 0x00 "SCR\0"
//! 0x04 u16 version (6; 5 in 12 older rooms, same layout)
//! 0x06 u16 model count
//! 0x08 u32 -> u32[count] model entry offsets
//! 0x0C u32 0
//! model entry (0x88 bytes, followed by padding and usually its WMB):
//!   +0x00 u32 WMB4 offset (from the start of the .scr)
//!   +0x04 char[64] name (e.g. "r112_residenceC01_residenceC01_01")
//!   +0x44 f32[3] position   +0x50 f32[3] rotation (radians)   +0x5C f32[3] scale
//!   +0x68 u16[8] parameters (only the first two are ever non-zero; draw
//!                distance / flags, meaning unknown)
//!   +0x78 u32[4] unknown (mostly 0)
//! ```
//! Offsets are absolute within the `.scr`. Confirmed on all 244 `.scr` files
//! (2,570 models) in the install. See `docs/formats/scr.md`.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// One placed map model.
#[derive(Debug, Clone)]
pub struct ScrModel<'a> {
    pub name: String,
    /// The embedded WMB4 (from its offset up to the next entry/model or EOF).
    pub wmb: &'a [u8],
    pub wmb_offset: u32,
    pub position: [f32; 3],
    /// Euler angles in radians.
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub params: [u16; 8],
    pub unknown: [u32; 4],
}

#[derive(Debug, Clone)]
pub struct Scr<'a> {
    pub version: u16,
    pub models: Vec<ScrModel<'a>>,
}

const ENTRY_SIZE: usize = 0x88;

impl<'a> Scr<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        check_magic(data, b"SCR\0", "SCR")?;
        let h = slice(data, 0, 0x10)?;
        let version = LE::read_u16(&h[4..]);
        let count = LE::read_u16(&h[6..]) as usize;
        let table = LE::read_u32(&h[8..]) as usize;
        let offs = slice(data, table, count * 4)?;
        let entry_offs: Vec<usize> = (0..count).map(|i| LE::read_u32(&offs[i * 4..]) as usize).collect();
        let mut wmb_offs = Vec::with_capacity(count);
        for &eo in &entry_offs {
            wmb_offs.push(LE::read_u32(slice(data, eo, 4)?) as usize);
        }
        // Every start offset, to find where each embedded WMB ends.
        let mut starts: Vec<usize> = entry_offs.iter().chain(&wmb_offs).copied().collect();
        starts.sort_unstable();
        let mut models = Vec::with_capacity(count);
        for (&eo, &wo) in entry_offs.iter().zip(&wmb_offs) {
            let e = slice(data, eo, ENTRY_SIZE)?;
            let raw_name = &e[4..0x44];
            let end = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
            let f3 = |o: usize| [LE::read_f32(&e[o..]), LE::read_f32(&e[o + 4..]), LE::read_f32(&e[o + 8..])];
            if wo >= data.len() {
                return Err(Error::Eof(wo));
            }
            let wmb_end = starts.iter().copied().find(|&s| s > wo).unwrap_or(data.len()).min(data.len());
            let wmb = &data[wo..wmb_end];
            check_magic(wmb, b"WMB4", "WMB4 inside SCR")?;
            let mut params = [0u16; 8];
            for (k, p) in params.iter_mut().enumerate() {
                *p = LE::read_u16(&e[0x68 + k * 2..]);
            }
            let mut unknown = [0u32; 4];
            for (k, u) in unknown.iter_mut().enumerate() {
                *u = LE::read_u32(&e[0x78 + k * 4..]);
            }
            models.push(ScrModel {
                name: String::from_utf8_lossy(&raw_name[..end]).into_owned(),
                wmb,
                wmb_offset: wo as u32,
                position: f3(0x44),
                rotation: f3(0x50),
                scale: f3(0x5C),
                params,
                unknown,
            });
        }
        Ok(Scr { version, models })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_model() {
        let mut d = vec![0u8; 0x110];
        d[..4].copy_from_slice(b"SCR\0");
        LE::write_u16(&mut d[4..], 6);
        LE::write_u16(&mut d[6..], 1);
        LE::write_u32(&mut d[8..], 0x10);
        LE::write_u32(&mut d[0x10..], 0x20);
        LE::write_u32(&mut d[0x20..], 0x100);
        d[0x24..0x28].copy_from_slice(b"sky\0");
        LE::write_f32(&mut d[0x20 + 0x48..], 2.0);
        LE::write_f32(&mut d[0x20 + 0x5C..], 1.5);
        d[0x100..0x104].copy_from_slice(b"WMB4");
        let s = Scr::parse(&d).unwrap();
        assert_eq!(s.models.len(), 1);
        let m = &s.models[0];
        assert_eq!(m.name, "sky");
        assert_eq!(m.position, [0.0, 2.0, 0.0]);
        assert_eq!(m.scale[0], 1.5);
        assert_eq!(m.wmb.len(), 0x10);
    }
}
