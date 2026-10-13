//! Minimal DirectDraw Surface (`.dds`) header reader.
//!
//! MGR:R stores every texture as a complete DDS file inside WTP/WTB blobs.
//! The renderer uploads block-compressed data directly, so this module only
//! reports dimensions / mip count / pixel format and hands out the payload.
//! A small CPU decoder for the top mip of BC1/BC2/BC3 and 32-bit RGB(A) is
//! included for tools and as a fallback.
//!
//! ```text
//! 0x00 "DDS "
//! 0x04 u32 header size (124)      0x08 u32 flags
//! 0x0C u32 height                 0x10 u32 width
//! 0x14 u32 pitch/linear size      0x18 u32 depth
//! 0x1C u32 mip map count          0x20 u32[11] reserved
//! 0x4C pixel format: size, flags, fourCC, rgbBitCount, R/G/B/A masks
//! 0x6C u32 caps, 0x70 u32 caps2 (0x200 = cubemap), caps3, caps4, reserved
//! 0x80 payload (or 0x94 after a DX10 extension header)
//! ```

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdsFormat {
    /// BC1
    Dxt1,
    /// BC2
    Dxt3,
    /// BC3
    Dxt5,
    /// BC4 (`ATI1`/`BC4U`)
    Bc4,
    /// BC5 (`ATI2`/`BC5U`)
    Bc5,
    /// 32-bit, bytes in memory B,G,R,A
    Bgra8,
    /// 32-bit, bytes in memory R,G,B,A
    Rgba8,
    /// 32-bit B,G,R,X (no alpha)
    Bgrx8,
    /// 24-bit B,G,R (D3DFMT_R8G8B8; `pre_texture.wtb`'s noise texture)
    Bgr8,
    /// 8-bit luminance
    L8,
    /// 8-bit alpha
    A8,
    /// 16-bit A4R4G4B4
    Argb4,
    /// 16-bit A1R5G5B5
    Argb1555,
    /// 16-bit R5G6B5
    Rgb565,
    /// Anything else: fourCC or (flags, bitcount) for diagnostics.
    Other(u32, u32),
}

impl DdsFormat {
    /// Bytes per 4x4 block for block-compressed formats.
    pub fn block_bytes(self) -> Option<usize> {
        match self {
            DdsFormat::Dxt1 | DdsFormat::Bc4 => Some(8),
            DdsFormat::Dxt3 | DdsFormat::Dxt5 | DdsFormat::Bc5 => Some(16),
            _ => None,
        }
    }

    /// Bytes per pixel for uncompressed formats.
    pub fn pixel_bytes(self) -> Option<usize> {
        match self {
            DdsFormat::Bgra8 | DdsFormat::Rgba8 | DdsFormat::Bgrx8 => Some(4),
            DdsFormat::Bgr8 => Some(3),
            DdsFormat::L8 | DdsFormat::A8 => Some(1),
            DdsFormat::Argb4 | DdsFormat::Argb1555 | DdsFormat::Rgb565 => Some(2),
            _ => None,
        }
    }

    /// Size in bytes of one level of `w`x`h` texels.
    pub fn level_size(self, w: u32, h: u32) -> Option<usize> {
        let (w, h) = (w.max(1) as usize, h.max(1) as usize);
        if let Some(b) = self.block_bytes() {
            Some(w.div_ceil(4) * h.div_ceil(4) * b)
        } else {
            self.pixel_bytes().map(|p| w * h * p)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Dds<'a> {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    /// Always >= 1.
    pub mip_count: u32,
    pub format: DdsFormat,
    pub cubemap: bool,
    /// Pixel data after the header(s): all mips (and faces) back to back.
    pub payload: &'a [u8],
}

const DDPF_ALPHAPIXELS: u32 = 0x1;
const DDPF_ALPHA: u32 = 0x2;
const DDPF_FOURCC: u32 = 0x4;
const DDPF_RGB: u32 = 0x40;
const DDPF_LUMINANCE: u32 = 0x20000;

impl<'a> Dds<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        check_magic(data, b"DDS ", "DDS")?;
        let h = slice(data, 0, 0x80)?;
        let height = LE::read_u32(&h[0x0C..]);
        let width = LE::read_u32(&h[0x10..]);
        let depth = LE::read_u32(&h[0x18..]);
        let mip_count = LE::read_u32(&h[0x1C..]).max(1);
        let pf_flags = LE::read_u32(&h[0x50..]);
        let fourcc = LE::read_u32(&h[0x54..]);
        let bits = LE::read_u32(&h[0x58..]);
        let rmask = LE::read_u32(&h[0x5C..]);
        let amask = LE::read_u32(&h[0x68..]);
        let caps2 = LE::read_u32(&h[0x70..]);
        let mut header_len = 0x80;
        let format = if pf_flags & DDPF_FOURCC != 0 {
            match &h[0x54..0x58] {
                b"DXT1" => DdsFormat::Dxt1,
                b"DXT2" | b"DXT3" => DdsFormat::Dxt3,
                b"DXT4" | b"DXT5" => DdsFormat::Dxt5,
                b"ATI1" | b"BC4U" => DdsFormat::Bc4,
                b"ATI2" | b"BC5U" => DdsFormat::Bc5,
                b"DX10" => {
                    header_len = 0x94;
                    let dxgi = LE::read_u32(slice(data, 0x80, 4)?);
                    match dxgi {
                        71 | 72 => DdsFormat::Dxt1,
                        74 | 75 => DdsFormat::Dxt3,
                        77 | 78 => DdsFormat::Dxt5,
                        80 => DdsFormat::Bc4,
                        83 => DdsFormat::Bc5,
                        28 | 29 => DdsFormat::Rgba8,
                        87 | 91 => DdsFormat::Bgra8,
                        _ => DdsFormat::Other(fourcc, dxgi),
                    }
                }
                // D3DFMT_A8R8G8B8 written as a numeric fourCC
                [21, 0, 0, 0] => DdsFormat::Bgra8,
                _ => DdsFormat::Other(fourcc, 0),
            }
        } else if pf_flags & DDPF_RGB != 0 && bits == 32 {
            let has_alpha = pf_flags & DDPF_ALPHAPIXELS != 0 && amask != 0;
            match (rmask, has_alpha) {
                (0x00FF_0000, true) => DdsFormat::Bgra8,
                (0x00FF_0000, false) => DdsFormat::Bgrx8,
                (0x0000_00FF, _) => DdsFormat::Rgba8,
                _ => DdsFormat::Other(pf_flags, bits),
            }
        } else if pf_flags & DDPF_RGB != 0 && bits == 24 && rmask == 0x00FF_0000 {
            DdsFormat::Bgr8
        } else if pf_flags & DDPF_RGB != 0 && bits == 16 {
            match rmask {
                0x0F00 => DdsFormat::Argb4,
                0x7C00 => DdsFormat::Argb1555,
                0xF800 => DdsFormat::Rgb565,
                _ => DdsFormat::Other(pf_flags, bits),
            }
        } else if pf_flags & DDPF_LUMINANCE != 0 && bits == 8 {
            DdsFormat::L8
        } else if pf_flags & DDPF_ALPHA != 0 && bits == 8 {
            DdsFormat::A8
        } else {
            DdsFormat::Other(pf_flags, bits)
        };
        let payload = data.get(header_len..).ok_or(Error::Eof(header_len))?;
        Ok(Dds { width, height, depth, mip_count, format, cubemap: caps2 & 0x200 != 0, payload })
    }

    /// Byte range of mip `level` of the first face inside `payload`.
    pub fn level(&self, level: u32) -> Option<&'a [u8]> {
        let mut off = 0usize;
        for l in 0..self.mip_count {
            let sz = self.format.level_size(self.width >> l, self.height >> l)?;
            if l == level {
                return self.payload.get(off..off + sz);
            }
            off += sz;
        }
        None
    }

    /// Decodes the top mip to tightly packed RGBA8. Supports BC1/2/3 and the
    /// 32-bit / 8-bit uncompressed formats; returns `None` otherwise.
    pub fn decode_rgba8(&self) -> Option<Vec<u8>> {
        let (w, h) = (self.width as usize, self.height as usize);
        let src = self.level(0)?;
        let mut out = vec![0u8; w * h * 4];
        match self.format {
            DdsFormat::Dxt1 | DdsFormat::Dxt3 | DdsFormat::Dxt5 => {
                let bb = self.format.block_bytes()?;
                let bw = w.div_ceil(4);
                for (bi, blk) in src.chunks_exact(bb).enumerate() {
                    let (bx, by) = (bi % bw * 4, bi / bw * 4);
                    let mut px = [[0u8; 4]; 16];
                    match self.format {
                        DdsFormat::Dxt1 => decode_bc1_color(blk, &mut px, true),
                        DdsFormat::Dxt3 => {
                            decode_bc1_color(&blk[8..], &mut px, false);
                            for (i, p) in px.iter_mut().enumerate() {
                                let a = (blk[i / 2] >> ((i & 1) * 4)) & 0xF;
                                p[3] = a * 17;
                            }
                        }
                        _ => {
                            decode_bc1_color(&blk[8..], &mut px, false);
                            decode_bc3_alpha(&blk[..8], &mut px);
                        }
                    }
                    for (i, p) in px.iter().enumerate() {
                        let (x, y) = (bx + i % 4, by + i / 4);
                        if x < w && y < h {
                            out[(y * w + x) * 4..][..4].copy_from_slice(p);
                        }
                    }
                }
            }
            DdsFormat::Bgra8 | DdsFormat::Bgrx8 | DdsFormat::Rgba8 => {
                for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                    match self.format {
                        DdsFormat::Rgba8 => o.copy_from_slice(s),
                        _ => {
                            let a = if self.format == DdsFormat::Bgrx8 { 255 } else { s[3] };
                            o.copy_from_slice(&[s[2], s[1], s[0], a]);
                        }
                    }
                }
            }
            DdsFormat::Bgr8 => {
                for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<3>().0) {
                    o.copy_from_slice(&[s[2], s[1], s[0], 255]);
                }
            }
            DdsFormat::L8 | DdsFormat::A8 => {
                for (o, &s) in out.as_chunks_mut::<4>().0.iter_mut().zip(src) {
                    let v = if self.format == DdsFormat::L8 { [s, s, s, 255] } else { [255, 255, 255, s] };
                    o.copy_from_slice(&v);
                }
            }
            DdsFormat::Argb4 | DdsFormat::Argb1555 | DdsFormat::Rgb565 => {
                for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<2>().0) {
                    let c = u16::from_le_bytes(*s);
                    let n = |v: u16, bits: u32| ((v as u32 * 255 + ((1 << bits) - 1) / 2) / ((1 << bits) - 1)) as u8;
                    *o = match self.format {
                        DdsFormat::Argb4 => [n((c >> 8) & 0xF, 4), n((c >> 4) & 0xF, 4), n(c & 0xF, 4), n(c >> 12, 4)],
                        DdsFormat::Argb1555 => [n((c >> 10) & 0x1F, 5), n((c >> 5) & 0x1F, 5), n(c & 0x1F, 5), if c & 0x8000 != 0 { 255 } else { 0 }],
                        _ => rgb565(c),
                    };
                }
            }
            _ => return None,
        }
        Some(out)
    }
}

fn rgb565(c: u16) -> [u8; 4] {
    let r = ((c >> 11) & 0x1F) as u32;
    let g = ((c >> 5) & 0x3F) as u32;
    let b = (c & 0x1F) as u32;
    [((r * 255 + 15) / 31) as u8, ((g * 255 + 31) / 63) as u8, ((b * 255 + 15) / 31) as u8, 255]
}

fn mix(a: [u8; 4], b: [u8; 4], wa: u32, wb: u32) -> [u8; 4] {
    let d = wa + wb;
    let f = |i: usize| ((a[i] as u32 * wa + b[i] as u32 * wb) / d) as u8;
    [f(0), f(1), f(2), 255]
}

/// 8-byte BC1 color block. `allow_punch`: BC1 3-color mode with transparent black.
fn decode_bc1_color(b: &[u8], px: &mut [[u8; 4]; 16], allow_punch: bool) {
    let c0 = LE::read_u16(b);
    let c1 = LE::read_u16(&b[2..]);
    let (p0, p1) = (rgb565(c0), rgb565(c1));
    let pal = if c0 > c1 || !allow_punch {
        [p0, p1, mix(p0, p1, 2, 1), mix(p0, p1, 1, 2)]
    } else {
        [p0, p1, mix(p0, p1, 1, 1), [0, 0, 0, 0]]
    };
    let idx = LE::read_u32(&b[4..]);
    for (i, p) in px.iter_mut().enumerate() {
        *p = pal[((idx >> (i * 2)) & 3) as usize];
    }
}

fn decode_bc3_alpha(b: &[u8], px: &mut [[u8; 4]; 16]) {
    let (a0, a1) = (b[0] as u32, b[1] as u32);
    let mut pal = [0u8; 8];
    pal[0] = a0 as u8;
    pal[1] = a1 as u8;
    if a0 > a1 {
        for i in 1..7 {
            pal[i + 1] = (((7 - i) as u32 * a0 + i as u32 * a1) / 7) as u8;
        }
    } else {
        for i in 1..5 {
            pal[i + 1] = (((5 - i) as u32 * a0 + i as u32 * a1) / 5) as u8;
        }
        pal[6] = 0;
        pal[7] = 255;
    }
    let mut bits = 0u64;
    for (i, &v) in b[2..8].iter().enumerate() {
        bits |= (v as u64) << (8 * i);
    }
    for (i, p) in px.iter_mut().enumerate() {
        p[3] = pal[((bits >> (i * 3)) & 7) as usize];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(w: u32, h: u32, fourcc: &[u8; 4], mips: u32) -> Vec<u8> {
        let mut d = vec![0u8; 0x80];
        d[..4].copy_from_slice(b"DDS ");
        LE::write_u32(&mut d[4..], 124);
        LE::write_u32(&mut d[0x0C..], h);
        LE::write_u32(&mut d[0x10..], w);
        LE::write_u32(&mut d[0x1C..], mips);
        LE::write_u32(&mut d[0x4C..], 32);
        LE::write_u32(&mut d[0x50..], DDPF_FOURCC);
        d[0x54..0x58].copy_from_slice(fourcc);
        d
    }

    #[test]
    fn bc1_solid_block() {
        let mut d = header(4, 4, b"DXT1", 1);
        // c0 = pure red (0xF800), c1 = black, all indices 0
        d.extend_from_slice(&[0x00, 0xF8, 0, 0, 0, 0, 0, 0]);
        let dds = Dds::parse(&d).unwrap();
        assert_eq!(dds.format, DdsFormat::Dxt1);
        let rgba = dds.decode_rgba8().unwrap();
        assert_eq!(&rgba[..4], &[255, 0, 0, 255]);
        assert_eq!(rgba.len(), 64);
    }

    #[test]
    fn level_offsets() {
        let mut d = header(8, 8, b"DXT5", 4);
        d.resize(0x80 + 64 + 16 + 16 + 16, 0);
        let dds = Dds::parse(&d).unwrap();
        assert_eq!(dds.level(0).unwrap().len(), 64);
        assert_eq!(dds.level(3).unwrap().len(), 16);
        assert!(dds.level(4).is_none());
    }
}
