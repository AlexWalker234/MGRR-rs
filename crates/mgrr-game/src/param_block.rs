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

/// Object members written by 0x009FEB00 (calls into unported code included).
pub trait ParamTarget {
    /// cObj word 0x13B = v, then 0x00A18BE0.
    fn set_13b(&mut self, v: u32);
    /// cObj word 99 = 0.
    fn clear_99(&mut self);
    /// Byte +0x44C.
    fn set_44c(&mut self, v: u8);
    /// Byte +0x4C9.
    fn set_4c9(&mut self, v: u8);
    /// i16 cObj word 0xC9.
    fn mesh_count(&self) -> i16;
    /// Mesh `i` (0x70 stride): +0x10/+0x14/+0x18 = v, +0x1C = 1.0.
    fn set_mesh_scale(&mut self, i: usize, v: f32);
    /// cObj word 0xCE.
    fn set_ce(&mut self, v: u32);
    /// 0x00A0BA60(bit).
    fn a0ba60(&mut self, bit: u32);
    /// 0x00A13340(bit).
    fn a13340(&mut self, bit: u32);
    /// Virtual function at +0x20.
    fn vcall20(&mut self);
    /// Unknown tag warning (no cursor moves).
    fn warn(&mut self, tag: u8);
}

/// Original: 0x009FEB00 (apply a parameter block to an object). Same cursors
/// as the readers, without the byte 3 check.
pub fn apply(block: &[u8], o: &mut impl ParamTarget) {
    if block.len() < 4 {
        return;
    }
    let count = block[0] as usize;
    let tags_len = (((count + 3) >> 2) as u8).wrapping_mul(4) as usize;
    let base = 4 + tags_len;
    let (mut word, mut half, mut byte) = (base, base, base);
    let mut bits: i8 = 8;
    let at = |i: usize| block.get(i).copied().unwrap_or(0);
    for i in 0..count {
        let t = at(4 + i);
        match t {
            1 => {
                o.set_13b(u32::from_le_bytes([at(word), at(word + 1), at(word + 2), at(word + 3)]));
                word += 4;
            }
            3 => word += 4,
            2 => {
                word += 4;
                o.clear_99();
            }
            0x20..=0x23 => half += 2,
            0x40 => {
                o.set_44c(at(byte));
                byte += 1;
            }
            0x41 | 0x44 => byte += 1,
            0x42 => {
                o.set_4c9(at(byte));
                byte += 1;
            }
            0x43 => {
                let v = at(byte) as f32 * 0.01;
                byte += 1;
                for m in 0..o.mesh_count().max(0) as usize {
                    o.set_mesh_scale(m, v);
                }
            }
            0x80 => {
                bits = bits.wrapping_sub(4);
                o.set_ce(shifted(at(byte), bits.wrapping_add(4), 4) as u32);
            }
            0xA0 => bits = bits.wrapping_sub(2),
            0xC0 | 0xC1 => {
                bits = bits.wrapping_sub(1);
                if o.mesh_count() != 0 {
                    let b = shifted(at(byte), bits.wrapping_add(1), 1) as u32;
                    if t == 0xC0 {
                        o.a0ba60(b);
                    } else {
                        o.a13340(b);
                    }
                }
            }
            0xC2 => {
                bits = bits.wrapping_sub(1);
                o.vcall20();
            }
            0xC3 | 0xC4 => bits = bits.wrapping_sub(1),
            _ => o.warn(t),
        }
        half = half.max(word);
        byte = byte.max(half);
        if bits == 0 {
            byte += 1;
            bits = 8;
        }
    }
}

/// Original: 0x009FEDD0 (the 0xC3 flag; `None` leaves the caller's output
/// untouched).
pub fn flag_c3(block: &[u8]) -> Option<u8> {
    get_bit1(block, 0xC3)
}

#[cfg(test)]
#[derive(Default)]
struct TestObj {
    log: Vec<String>,
    meshes: i16,
}

#[cfg(test)]
impl ParamTarget for TestObj {
    fn set_13b(&mut self, v: u32) {
        self.log.push(format!("13b={v}"));
    }
    fn clear_99(&mut self) {
        self.log.push("99".into());
    }
    fn set_44c(&mut self, v: u8) {
        self.log.push(format!("44c={v}"));
    }
    fn set_4c9(&mut self, v: u8) {
        self.log.push(format!("4c9={v}"));
    }
    fn mesh_count(&self) -> i16 {
        self.meshes
    }
    fn set_mesh_scale(&mut self, i: usize, v: f32) {
        self.log.push(format!("m{i}={v}"));
    }
    fn set_ce(&mut self, v: u32) {
        self.log.push(format!("ce={v}"));
    }
    fn a0ba60(&mut self, b: u32) {
        self.log.push(format!("ba60={b}"));
    }
    fn a13340(&mut self, b: u32) {
        self.log.push(format!("3340={b}"));
    }
    fn vcall20(&mut self) {
        self.log.push("v20".into());
    }
    fn warn(&mut self, t: u8) {
        self.log.push(format!("warn{t:x}"));
    }
}

#[cfg(test)]
#[test]
fn apply_block() {
    // Tags: word 1, byte 0x43, 4-bit 0x80, 1-bit 0xC1, 1-bit 0xC2, unknown 0x77.
    let mut b = vec![6, 0, 0, 0, 0x01, 0x43, 0x80, 0xC1, 0xC2, 0x77, 0, 0];
    b.extend_from_slice(&7u32.to_le_bytes());
    b.push(50);
    b.push(0b1010_1000);
    let mut o = TestObj { meshes: 1, ..Default::default() };
    apply(&b, &mut o);
    assert_eq!(o.log, ["13b=7", "m0=0.5", "ce=10", "3340=1", "v20", "warn77"]);
    assert_eq!(flag_c3(&b), None);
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
