//! Room object layouts (`.ly2`): placed instances of separate object DATs
//! (`bm` map props, `ba` background art, `bh` breakables/hit objects, plus a
//! few `et`/`em`).
//!
//! ```text
//! 0x00 "LY2\0"   0x04 u32 flags (always 4)   0x08 u32 group count
//! 0x0C u32 extra table offset   0x10 u32 extra entry count (12 bytes each)
//! 0x14 groups, 0x14 bytes each:
//!   +0x00 u32 unknown a   +0x04 u32 unknown b
//!   +0x08 char[2] prefix ("bm")   +0x0A u16 object number (→ "bm" + "%04x")
//!   +0x0C u32 instance array offset   +0x10 u32 instance count
//! instance (0x28 bytes):
//!   +0x00 f32[3] position   +0x0C f32[3] scale
//!   +0x18 u64 packed rotation: three signed 20-bit angles, X in bits 0-19,
//!         Y in 20-39, Z in 40-59; 2^20 = one full turn
//!   +0x20 u32 instance hash / id
//!   +0x24 i32 byte offset into the extra table, -1 = none
//! extra entry: u32 (0x101), u32 (1), u32 hash
//! ```
//! See `docs/formats/ly2.md` for how the rotation encoding was confirmed.

use crate::error::{check_magic, slice, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ly2Instance {
    pub position: [f32; 3],
    pub scale: [f32; 3],
    /// Euler angles in radians (X, Y, Z), decoded from `rotation_raw`.
    pub rotation: [f32; 3],
    pub rotation_raw: u64,
    pub id: u32,
    /// Byte offset into the extra table, or -1.
    pub link: i32,
}

#[derive(Debug, Clone)]
pub struct Ly2Group {
    pub unknown: [u32; 2],
    /// Two-letter object prefix (`bm`, `ba`, `bh`, `et`, `em`).
    pub prefix: String,
    pub number: u16,
    pub instances: Vec<Ly2Instance>,
}

impl Ly2Group {
    /// Object id, e.g. `bm0044`; the DAT is `<prefix>/<id>.dat`.
    pub fn object_id(&self) -> String {
        format!("{}{:04x}", self.prefix, self.number)
    }
}

#[derive(Debug, Clone)]
pub struct Ly2 {
    pub flags: u32,
    pub groups: Vec<Ly2Group>,
    pub extra: Vec<[u32; 3]>,
}

/// Decodes one signed 20-bit angle (2^20 units per turn) to radians.
pub fn angle20(v: u64) -> f32 {
    let v = (v & 0xF_FFFF) as i32;
    let s = if v >= 0x8_0000 { v - 0x10_0000 } else { v };
    s as f32 * (std::f32::consts::TAU / (1 << 20) as f32)
}

impl Ly2 {
    pub fn parse(data: &[u8]) -> Result<Self> {
        check_magic(data, b"LY2\0", "LY2")?;
        let h = slice(data, 0, 0x14)?;
        let flags = LE::read_u32(&h[4..]);
        let count = LE::read_u32(&h[8..]) as usize;
        let extra_off = LE::read_u32(&h[0xC..]) as usize;
        let extra_count = LE::read_u32(&h[0x10..]) as usize;
        let table = slice(data, 0x14, count * 0x14)?;
        let mut groups = Vec::with_capacity(count);
        for g in table.as_chunks::<0x14>().0 {
            let off = LE::read_u32(&g[0xC..]) as usize;
            let n = LE::read_u32(&g[0x10..]) as usize;
            let raw = slice(data, off, n * 0x28)?;
            let instances = raw
                .as_chunks::<0x28>().0.iter()
                .map(|r| {
                    let f = |o: usize| LE::read_f32(&r[o..]);
                    let rot = LE::read_u64(&r[0x18..]);
                    Ly2Instance {
                        position: [f(0), f(4), f(8)],
                        scale: [f(0xC), f(0x10), f(0x14)],
                        rotation: [angle20(rot), angle20(rot >> 20), angle20(rot >> 40)],
                        rotation_raw: rot,
                        id: LE::read_u32(&r[0x20..]),
                        link: LE::read_i32(&r[0x24..]),
                    }
                })
                .collect();
            groups.push(Ly2Group {
                unknown: [LE::read_u32(g), LE::read_u32(&g[4..])],
                prefix: String::from_utf8_lossy(&g[8..10]).into_owned(),
                number: LE::read_u16(&g[0xA..]),
                instances,
            });
        }
        let extra = if extra_count == 0 {
            Vec::new()
        } else {
            slice(data, extra_off, extra_count * 12)?
                .as_chunks::<12>().0.iter()
                .map(|e| [LE::read_u32(e), LE::read_u32(&e[4..]), LE::read_u32(&e[8..])])
                .collect()
        };
        Ok(Ly2 { flags, groups, extra })
    }

    pub fn instance_count(&self) -> usize {
        self.groups.iter().map(|g| g.instances.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles() {
        // 10 degrees = 2^20 / 36 units; the game stores 0x71C7 (rounded).
        assert!((angle20(0x71C7).to_degrees() - 10.0).abs() < 1e-3);
        assert!((angle20(0xF8E39).to_degrees() + 10.0).abs() < 1e-3);
        assert_eq!(angle20(0), 0.0);
    }

    #[test]
    fn one_instance() {
        let mut d = vec![0u8; 0x14 + 0x14 + 0x28];
        d[..4].copy_from_slice(b"LY2\0");
        LE::write_u32(&mut d[4..], 4);
        LE::write_u32(&mut d[8..], 1);
        d[0x1C..0x1E].copy_from_slice(b"bm");
        LE::write_u16(&mut d[0x1E..], 0x0044);
        LE::write_u32(&mut d[0x20..], 0x28);
        LE::write_u32(&mut d[0x24..], 1);
        LE::write_f32(&mut d[0x28..], 5.0);
        LE::write_f32(&mut d[0x34..], 1.0);
        LE::write_u64(&mut d[0x40..], 0x71C7 << 20);
        LE::write_i32(&mut d[0x4C..], -1);
        let l = Ly2::parse(&d).unwrap();
        assert_eq!(l.groups[0].object_id(), "bm0044");
        let i = l.groups[0].instances[0];
        assert_eq!(i.position[0], 5.0);
        assert!((i.rotation[1].to_degrees() - 10.0).abs() < 1e-3);
        assert_eq!(i.link, -1);
    }
}
