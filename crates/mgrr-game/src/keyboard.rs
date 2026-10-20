//! The engine keyboard block (`0x00DD9400`, `0x00DDA500`, `0x00DDB010`)
//! and the Area 10 key switch that reads it (`0x00A70E20`).
//!
//! The block is 0x7C bytes of `u32` words: `cur[0..6]`, `pressed[6..12]`,
//! `released[12..18]`, `repeat[18..24]`, `prev[24..30]`, `counter[30]`.
//! Key bit `b` lives in word `b >> 5` as `0x8000_0000 >> (b & 31)`.  Key
//! bits are ASCII-like codes (`'A'` = 0x41, Enter = 0x0A, Tab = 0x09,
//! 0x80.. for function / navigation keys); the DirectInput scan code of
//! each comes from the table at `0x018CD838`.
//!
//! DEVIATION: the original polls the DirectInput key-state array
//! (`DAT_01DD06F8`, 256 bytes, bit 0x80 = down); callers here hand in the
//! same 256-byte array (or `None` when no keyboard device is present,
//! `DAT_01DD06EC == 0`).  Our live input path is `input.rs` (Bevy).

/// Words per bit set (6 × 32 = 192 key bits).
pub const WORDS: usize = 6;

/// Original: 0x018CD830 (auto-repeat delay, in updates).
pub const REPEAT_DELAY: u32 = 10;
/// Original: 0x018CD834 (auto-repeat period, in updates).
pub const REPEAT_PERIOD: u32 = 3;

/// Original: 0x018CD838 (91 entries of two `(key bit, DIK scan code)`
/// pairs, 0x5B0 bytes).  Only the 108 non-zero pairs are listed: the
/// other 74 pairs are `(0, 0)`, which clears key bit 0 from scan code 0
/// (never down) after the block was zeroed, so leaving them out changes
/// nothing.
pub const KEY_MAP: [(u8, u8); 108] = [
    (0x20, 0x39), (0x41, 0x1E), (0x42, 0x30), (0x43, 0x2E), (0x44, 0x20), (0x45, 0x12),
    (0x46, 0x21), (0x47, 0x22), (0x48, 0x23), (0x49, 0x17), (0x4A, 0x24), (0x4B, 0x25),
    (0x4C, 0x26), (0x4D, 0x32), (0x4E, 0x31), (0x4F, 0x18), (0x50, 0x19), (0x51, 0x10),
    (0x52, 0x13), (0x53, 0x1F), (0x54, 0x14), (0x55, 0x16), (0x56, 0x2F), (0x57, 0x11),
    (0x58, 0x2D), (0x59, 0x15), (0x5A, 0x2C), (0x30, 0x0B), (0x31, 0x02), (0x32, 0x03),
    (0x33, 0x04), (0x34, 0x05), (0x35, 0x06), (0x36, 0x07), (0x37, 0x08), (0x38, 0x09),
    (0x39, 0x0A), (0x2D, 0x0C), (0x3D, 0x0D), (0x5B, 0x1A), (0x5D, 0x1B), (0x2E, 0x34),
    (0x27, 0x28), (0x2F, 0x35), (0x2C, 0x33), (0x3B, 0x27), (0x60, 0x29), (0x3A, 0x92),
    (0x40, 0x91), (0x5C, 0x7D), (0x5E, 0x90), (0x0A, 0x1C), (0x09, 0x0F), (0x08, 0x0E),
    (0x80, 0x3B), (0x81, 0x3C), (0x82, 0x3D), (0x83, 0x3E), (0x84, 0x3F), (0x85, 0x40),
    (0x86, 0x41), (0x87, 0x42), (0x88, 0x43), (0x89, 0x44), (0x8A, 0x57), (0x8B, 0x58),
    (0x8C, 0xD0), (0x8D, 0xCB), (0x8E, 0xCD), (0x8F, 0xC8), (0x90, 0x3A), (0x91, 0x01),
    (0x92, 0xD2), (0x93, 0xD3), (0x94, 0xC7), (0x95, 0xCF), (0x96, 0xC9), (0x97, 0xD1),
    (0x98, 0xB7), (0x99, 0x46), (0x9A, 0xC5), (0x9B, 0x1D), (0x9C, 0x9D), (0x9D, 0x38),
    (0x9E, 0xB8), (0x9F, 0x2A), (0xA0, 0x36), (0xA1, 0xDB), (0xA2, 0xDC), (0xA3, 0xDD),
    (0xA4, 0x2B), (0xA5, 0x45), (0xA6, 0x52), (0xA7, 0x4F), (0xA8, 0x50), (0xA9, 0x51),
    (0xAA, 0x4B), (0xAB, 0x4C), (0xAC, 0x4D), (0xAD, 0x47), (0xAE, 0x48), (0xAF, 0x49),
    (0xB0, 0x4E), (0xB1, 0x4A), (0xB2, 0x53), (0xB3, 0xB5), (0xB4, 0x37), (0xB5, 0x9C),
];

/// Key bit of Tab (scan code 0x0F).
pub const KEY_TAB: u32 = 0x09;
/// Key bit of Enter (scan code 0x1C).
pub const KEY_ENTER: u32 = 0x0A;

/// The 0x7C-byte keyboard block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keyboard {
    pub cur: [u32; WORDS],
    pub pressed: [u32; WORDS],
    pub released: [u32; WORDS],
    pub repeat: [u32; WORDS],
    pub prev: [u32; WORDS],
    pub counter: u32,
}

fn bit(key: u32) -> (usize, u32) {
    ((key >> 5) as usize, 0x8000_0000u32 >> (key & 31))
}

impl Keyboard {
    /// Original: 0x00DD9400 (test a key in the pressed words `+0x18`).
    pub fn pressed(&self, key: u32) -> bool {
        let (w, m) = bit(key);
        self.pressed[w] & m != 0
    }

    /// Original: 0x00DDA500 (edges and auto-repeat).
    pub fn update_edges(&mut self) {
        for i in 0..WORDS {
            let changed = self.cur[i] ^ self.prev[i];
            self.pressed[i] = changed & self.cur[i];
            self.released[i] = changed & self.prev[i];
            self.repeat[i] = self.pressed[i];
        }
        if self.cur == self.prev {
            self.counter = self.counter.wrapping_add(1);
            let fire = if self.counter == REPEAT_DELAY {
                true
            } else if self.counter >= REPEAT_DELAY + REPEAT_PERIOD {
                self.counter -= REPEAT_PERIOD;
                true
            } else {
                false
            };
            if fire {
                for i in 0..WORDS {
                    self.repeat[i] |= self.cur[i];
                }
            }
        } else {
            self.counter = 0;
        }
    }

    /// Original: 0x00DDA710, 0x00DDB010 (thunk): one keyboard update; the
    /// disabled branch is also 0x00DDAFF0 (clear the 0x7C-byte record).
    /// `enabled` is `DAT_018CDDE8`; `dik` is the DirectInput state array
    /// (`None` = no device).  Returns whether a device is present.
    pub fn update(&mut self, enabled: bool, dik: Option<&[u8; 256]>) -> bool {
        if !enabled {
            *self = Keyboard::default();
            return false;
        }
        self.prev = self.cur;
        self.cur = [0; WORDS];
        if let Some(keys) = dik {
            for &(key, code) in KEY_MAP.iter() {
                let (w, m) = bit(key as u32);
                if keys[code as usize] & 0x80 != 0 {
                    self.cur[w] |= m;
                } else {
                    self.cur[w] &= !m;
                }
            }
        }
        self.update_edges();
        dik.is_some()
    }
}

/// What 0x00A70E20 asks for this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area10Switch {
    /// `+0x80 != 0`: 0x00A5E860 is called with 1/60.
    pub advance: Option<f32>,
    /// 0x00D81E90(`*(this + 8)`, 10, value): Enter → 1, Tab → 0 (Enter
    /// wins and returns early).
    pub set_flag_10: Option<u32>,
}

/// Original: 0x00A70E20 (Area 10 key switch update).  `active` is
/// `+0x80 != 0`.
pub fn area10_key_switch(active: bool, kb: &Keyboard) -> Area10Switch {
    let advance = if active { Some(1.0 / 60.0) } else { None };
    let set_flag_10 = if kb.pressed(KEY_ENTER) {
        Some(1)
    } else if kb.pressed(KEY_TAB) {
        Some(0)
    } else {
        None
    };
    Area10Switch { advance, set_flag_10 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dik_with(codes: &[u8]) -> [u8; 256] {
        let mut k = [0u8; 256];
        for &c in codes {
            k[c as usize] = 0x80;
        }
        k
    }

    #[test]
    fn enter_press_edge_and_switch() {
        let mut kb = Keyboard::default();
        assert!(kb.update(true, Some(&dik_with(&[0x1C]))));
        assert!(kb.pressed(KEY_ENTER));
        assert_eq!(area10_key_switch(false, &kb).set_flag_10, Some(1));
        kb.update(true, Some(&dik_with(&[0x1C])));
        assert!(!kb.pressed(KEY_ENTER));
        kb.update(true, Some(&dik_with(&[0x0F])));
        assert_eq!(
            area10_key_switch(true, &kb),
            Area10Switch { advance: Some(1.0 / 60.0), set_flag_10: Some(0) }
        );
        assert_ne!(kb.released[0] & (0x8000_0000 >> KEY_ENTER), 0);
    }

    #[test]
    fn auto_repeat_timing() {
        let mut kb = Keyboard::default();
        let a = dik_with(&[0x1E]);
        let mut fired = vec![];
        for t in 0..20 {
            kb.update(true, Some(&a));
            if kb.repeat[2] & (0x8000_0000 >> (0x41 & 31)) != 0 {
                fired.push(t);
            }
        }
        // Update 0 is the press; the counter reaches 10 at update 10, then
        // fires every 3 updates.
        assert_eq!(fired, vec![0, 10, 13, 16, 19]);
    }

    #[test]
    fn disabled_clears_block() {
        let mut kb = Keyboard::default();
        kb.update(true, Some(&dik_with(&[0x1E])));
        assert!(!kb.update(false, None));
        assert_eq!(kb, Keyboard::default());
    }
}
