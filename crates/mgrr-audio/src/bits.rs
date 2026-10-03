//! LSB-first bit reader / writer (the Vorbis bit packing convention).

use crate::{AudioError, Result};

pub struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        BitReader { data, bit: 0 }
    }

    /// Reads `n` (≤ 32) bits, least significant first.
    pub fn read(&mut self, n: u32) -> Result<u32> {
        let mut v = 0u32;
        for i in 0..n {
            let byte = *self.data.get(self.bit >> 3).ok_or(AudioError::Corrupt("bitstream overrun"))?;
            if byte >> (self.bit & 7) & 1 != 0 {
                v |= 1 << i;
            }
            self.bit += 1;
        }
        Ok(v)
    }

    pub fn bits_read(&self) -> usize {
        self.bit
    }
}

#[derive(Default)]
pub struct BitWriter {
    pub out: Vec<u8>,
    bit: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes the low `n` (≤ 32) bits of `v`, least significant first.
    pub fn write(&mut self, v: u32, n: u32) {
        for i in 0..n {
            if self.bit & 7 == 0 {
                self.out.push(0);
            }
            if v >> i & 1 != 0 {
                *self.out.last_mut().unwrap() |= 1 << (self.bit & 7);
            }
            self.bit += 1;
        }
    }

    pub fn write_bytes(&mut self, b: &[u8]) {
        if self.bit & 7 == 0 {
            self.out.extend_from_slice(b);
            self.bit += b.len() * 8;
        } else {
            for &x in b {
                self.write(x as u32, 8);
            }
        }
    }

    pub fn finish(self) -> Vec<u8> {
        self.out
    }
}

/// Number of bits needed to store `v` (Vorbis `ilog`).
pub fn ilog(v: u32) -> u32 {
    32 - v.leading_zeros()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut w = BitWriter::new();
        w.write(5, 3);
        w.write(0x1234, 13);
        w.write(1, 1);
        w.write_bytes(&[0xAB, 0xCD]);
        let b = w.finish();
        let mut r = BitReader::new(&b);
        assert_eq!(r.read(3).unwrap(), 5);
        assert_eq!(r.read(13).unwrap(), 0x1234);
        assert_eq!(r.read(1).unwrap(), 1);
        assert_eq!(r.read(8).unwrap(), 0xAB);
        assert_eq!(r.read(8).unwrap(), 0xCD);
        assert_eq!(ilog(0), 0);
        assert_eq!(ilog(1), 1);
        assert_eq!(ilog(7), 3);
        assert_eq!(ilog(8), 4);
    }
}
