//! Packed tagged parameter block (`Engine: Object base`). Layout: byte 0 is the
//! tag count, byte 3 must be non-zero, tags follow at offset 4 and the value
//! area starts after the tags rounded up to whole words. A tag's value kind is
//! set by its range: 1..0x1F a 4-byte word, 0x20..0x3F a half-word,
//! 0x40..0x7F a byte, then packed bit fields of 4 (0x80..0x9F), 2 (0xA0..0xBF)
//! and 1 bit (0xC0..). Each kind has its own cursor; a later kind never sits
//! below an earlier one, and bit fields are taken from the byte cursor
//! high bit first.

/// Shared walk of 0x009F9F80 / 0x009FA070: returns the byte holding the
/// matched tag's bits and the remaining bit count, or `None`.
fn locate(block: &[u8], tag: u8, stop_at_one_bit: bool) -> Option<(u8, i8)> {
    if block.len() < 4 || block[3] == 0 {
        return None;
    }
    let count = block[0] as usize;
    // The exe forms the tag area size in a byte register.
    let tags_len = (((count + 3) >> 2) as u8).wrapping_mul(4) as usize;
    let base = 4 + tags_len;
    let (mut word, mut half, mut byte) = (base, base, base);
    let mut bits: i8 = 8;
    for i in 0..count {
        let t = *block.get(4 + i)?;
        if t == tag {
            return Some((*block.get(byte)?, bits));
        }
        if stop_at_one_bit && t >= 0xC0 {
            return None;
        }
        match t {
            0 => {}
            0x01..=0x1F => word += 4,
            0x20..=0x3F => half += 2,
            0x40..=0x7F => byte += 1,
            0x80..=0x9F => bits = bits.wrapping_sub(4),
            0xA0..=0xBF => bits = bits.wrapping_sub(2),
            _ => bits = bits.wrapping_sub(1),
        }
        half = half.max(word);
        byte = byte.max(half);
        if bits == 0 {
            byte += 1;
            bits = 8;
        }
    }
    None
}

fn shifted(b: u8, bits: i8, width: i8) -> u8 {
    let sh = (bits.wrapping_sub(width) as u8 & 0x1F) as u32;
    ((b as u32).checked_shr(sh).unwrap_or(0) & ((1 << width) - 1)) as u8
}

/// Original: 0x009F9F80 (read a 1-bit parameter by tag).
pub fn get_bit1(block: &[u8], tag: u8) -> Option<u8> {
    locate(block, tag, false).map(|(b, bits)| shifted(b, bits, 1))
}

/// Original: 0x009FA070 (read a 2-bit parameter by tag; the walk gives up at
/// the first unmatched 1-bit tag).
pub fn get_bit2(block: &[u8], tag: u8) -> Option<u8> {
    locate(block, tag, true).map(|(b, bits)| shifted(b, bits, 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_fields() {
        // 4 tags: a word, a 2-bit field, a 1-bit field, another 1-bit field.
        let mut b = vec![4, 0, 0, 1, 0x01, 0xA0, 0xC3, 0xC5];
        b.extend_from_slice(&[0, 0, 0, 0]); // word value
        b.push(0b1001_0000); // bits: A0 = 0b10, C3 = 0, C5 = 1
        assert_eq!(get_bit2(&b, 0xA0), Some(2));
        assert_eq!(get_bit1(&b, 0xC3), Some(0));
        assert_eq!(get_bit1(&b, 0xC5), Some(1));
        assert_eq!(get_bit2(&b, 0xC5), None);
        assert_eq!(get_bit1(&b, 0x77), None);
        b[3] = 0;
        assert_eq!(get_bit1(&b, 0xC5), None);
    }

    #[test]
    fn byte_rollover() {
        // Eight 1-bit tags fill one byte; the ninth reads the next byte.
        let mut b = vec![9, 0, 0, 1];
        b.extend((0xC0u8..0xC9).collect::<Vec<_>>());
        b.extend_from_slice(&[0, 0, 0]); // pad tags to 12 bytes
        b.extend_from_slice(&[0x00, 0x80]);
        assert_eq!(get_bit1(&b, 0xC8), Some(1));
        assert_eq!(get_bit1(&b, 0xC7), Some(0));
    }
}
