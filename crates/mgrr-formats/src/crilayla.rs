//! CRILAYLA, the LZ-style compression CRI uses for files inside CPKs.
//!
//! Layout: `"CRILAYLA"`, u32 LE uncompressed size (excluding the 0x100-byte
//! prefix), u32 LE offset of the stored prefix (relative to 0x10), then the
//! compressed stream, then the 0x100 bytes stored raw. The stream is read
//! bit-by-bit from its end backwards, and output is produced from the end
//! of the buffer backwards.

use crate::error::{check_magic, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

pub fn is_compressed(data: &[u8]) -> bool {
    data.len() >= 0x10 && &data[..8] == b"CRILAYLA"
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: isize,
    pool: u8,
    left: u32,
}

impl BitReader<'_> {
    fn bits(&mut self, n: u32) -> Result<u32> {
        let mut out = 0u32;
        let mut produced = 0;
        while produced < n {
            if self.left == 0 {
                if self.pos < 0 {
                    return Err(Error::Invalid("CRILAYLA stream underrun".into()));
                }
                self.pool = self.data[self.pos as usize];
                self.left = 8;
                self.pos -= 1;
            }
            let take = self.left.min(n - produced);
            out <<= take;
            out |= ((self.pool as u32) >> (self.left - take)) & ((1 << take) - 1);
            self.left -= take;
            produced += take;
        }
        Ok(out)
    }
}

pub fn decompress(input: &[u8]) -> Result<Vec<u8>> {
    check_magic(input, b"CRILAYLA", "CRILAYLA")?;
    let usize_ = LE::read_u32(&input[8..]) as usize;
    let hdr_off = LE::read_u32(&input[12..]) as usize;
    let prefix = input
        .get(0x10 + hdr_off..0x10 + hdr_off + 0x100)
        .ok_or(Error::Eof(0x10 + hdr_off))?;

    let mut out = vec![0u8; usize_ + 0x100];
    out[..0x100].copy_from_slice(prefix);

    let mut br = BitReader { data: input, pos: input.len() as isize - 0x100 - 1, pool: 0, left: 0 };
    let output_end = 0x100 + usize_ - 1;
    let mut written = 0usize;
    const VLE: [u32; 4] = [2, 3, 5, 8];

    while written < usize_ {
        if br.bits(1)? != 0 {
            let mut src = output_end - written + br.bits(13)? as usize + 3;
            let mut len = 3usize;
            let mut level = 0;
            while level < VLE.len() {
                let v = br.bits(VLE[level])?;
                len += v as usize;
                if v != (1 << VLE[level]) - 1 {
                    break;
                }
                level += 1;
            }
            if level == VLE.len() {
                loop {
                    let v = br.bits(8)?;
                    len += v as usize;
                    if v != 0xff {
                        break;
                    }
                }
            }
            for _ in 0..len {
                if written >= usize_ {
                    break;
                }
                out[output_end - written] = out[src];
                src -= 1;
                written += 1;
            }
        } else {
            out[output_end - written] = br.bits(8)? as u8;
            written += 1;
        }
    }
    Ok(out)
}
