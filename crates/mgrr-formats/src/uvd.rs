//! UI texture atlases (`.uvd`): named rectangles inside the UI DAT's WTB
//! textures, referenced by id from UID image / grid nodes.
//!
//! ```text
//! 0x00 u32 texture count   0x04 u32 entry count
//! 0x08 u32 → entries (0x60 each)   0x0C u32 → textures (0x24 each)
//! entry:   char[64] name   u32 id   u32 texture id
//!          f32 x, y, w, h (texels)   f32 1/texture width, 1/texture height
//! texture: char[32] name   u32 id (= the WTB texture id)
//! ```
//! Ids are `crc32(lowercase name) & 0x7FFFFFFF` (`crate::mcd::label_hash`).
//! See `docs/formats/uid.md`.

use crate::error::{slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

#[derive(Debug, Clone, PartialEq)]
pub struct UvdEntry {
    pub name: String,
    pub id: u32,
    pub texture: u32,
    /// x, y, w, h in texels.
    pub rect: [f32; 4],
    /// Texture size in texels (from the stored reciprocals).
    pub texture_size: [f32; 2],
}

impl UvdEntry {
    /// Normalised (u0, v0, u1, v1).
    pub fn uv(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        let [tw, th] = self.texture_size;
        [x / tw, y / th, (x + w) / tw, (y + h) / th]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UvdTexture {
    pub name: String,
    pub id: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Uvd {
    pub textures: Vec<UvdTexture>,
    pub entries: Vec<UvdEntry>,
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

impl Uvd {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let h = slice(data, 0, 0x10)?;
        let tex_count = LE::read_u32(h) as usize;
        let count = LE::read_u32(&h[4..]) as usize;
        if tex_count > 0x400 || count > 0x10000 {
            return Err(Error::Invalid(format!("UVD: implausible counts {tex_count}/{count}")));
        }
        let entries = slice(data, LE::read_u32(&h[8..]) as usize, count * 0x60)?
            .as_chunks::<0x60>()
            .0
            .iter()
            .map(|e| {
                let f = |o: usize| LE::read_f32(&e[o..]);
                let inv = |v: f32| if v > 0.0 { (1.0 / v).round() } else { 1.0 };
                UvdEntry {
                    name: cstr(&e[..0x40]),
                    id: LE::read_u32(&e[0x40..]),
                    texture: LE::read_u32(&e[0x44..]),
                    rect: [f(0x48), f(0x4C), f(0x50), f(0x54)],
                    texture_size: [inv(f(0x58)), inv(f(0x5C))],
                }
            })
            .collect();
        let textures = slice(data, LE::read_u32(&h[0xC..]) as usize, tex_count * 0x24)?
            .as_chunks::<0x24>()
            .0
            .iter()
            .map(|t| UvdTexture { name: cstr(&t[..0x20]), id: LE::read_u32(&t[0x20..]) })
            .collect();
        Ok(Uvd { textures, entries })
    }

    pub fn entry(&self, id: u32) -> Option<&UvdEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn entry_named(&self, name: &str) -> Option<&UvdEntry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_entry() {
        let mut d = vec![0u8; 0x10 + 0x60 + 0x24];
        LE::write_u32(&mut d[0..], 1);
        LE::write_u32(&mut d[4..], 1);
        LE::write_u32(&mut d[8..], 0x10);
        LE::write_u32(&mut d[0xC..], 0x70);
        d[0x10..0x15].copy_from_slice(b"logo1");
        LE::write_u32(&mut d[0x50..], 7);
        LE::write_u32(&mut d[0x54..], 9);
        for (i, v) in [64.0f32, 32.0, 128.0, 16.0, 1.0 / 512.0, 1.0 / 256.0].iter().enumerate() {
            LE::write_f32(&mut d[0x58 + 4 * i..], *v);
        }
        d[0x70..0x74].copy_from_slice(b"main");
        LE::write_u32(&mut d[0x90..], 9);
        let u = Uvd::parse(&d).unwrap();
        let e = u.entry(7).unwrap();
        assert_eq!(e.name, "logo1");
        assert_eq!(e.texture_size, [512.0, 256.0]);
        assert_eq!(e.uv(), [0.125, 0.125, 0.375, 0.1875]);
        assert_eq!(u.textures[0].name, "main");
        assert_eq!(u.textures[0].id, 9);
    }
}
