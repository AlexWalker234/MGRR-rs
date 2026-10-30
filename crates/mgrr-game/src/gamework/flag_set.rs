//! The game work flag sets (`0x00C81B30`..`0x00C82AD0`): a bit array
//! behind a lock. `+8` the words, `+0xC` the word count, `+0x10` the
//! critical section, `+0x28` the lock is set up. Bits are MSB first: bit
//! `n` is word `n >> 5`, mask `0x80000000 >> (n & 31)`.
//!
//! The phase flags (`radio::trigger::PhaseFlags`, `0x018ABF30`) use the
//! same bit order but are kept as a set there.

/// Words a save copy may hold (`0x00C81FB0` needs fewer than 10).
pub const SAVE_WORDS_MAX: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlagSet {
    pub words: Vec<u32>,
    /// `+0x28`: the lock is set up. The setters do nothing without it.
    pub ready: bool,
}

fn mask(bit: u32) -> u32 {
    0x8000_0000u32 >> (bit & 31)
}

impl FlagSet {
    pub fn new(words: usize) -> Self {
        Self { words: vec![0; words], ready: true }
    }

    /// Sets bit `bit` (only once the lock is set up).
    ///
    /// Original: 0x00C81B30 (also 0x00C81E40, 0x00C82240, 0x00C82550, 0x00C82950: the same body)
    pub fn set(&mut self, bit: u32) {
        if self.ready {
            self.words[(bit >> 5) as usize] |= mask(bit);
        }
    }

    /// Bit `bit`.
    ///
    /// Original: 0x00C81C60 (also 0x00C81DD0: the same body)
    pub fn get(&self, bit: u32) -> bool {
        self.words[(bit >> 5) as usize] & mask(bit) != 0
    }

    /// Loads the words from the save: `read` is `0x009C44E0(1, buf)` on a
    /// zeroed 12-word buffer. Result 1 copies the words and returns 1; any
    /// other non-zero result is returned as is without a copy; 0 (and 10 or
    /// more words, before any read) logs `0x016AC2D4` and gives 0.
    ///
    /// Original: 0x00C81FB0 (the save read is the caller's)
    pub fn load(&mut self, read: impl FnOnce(&mut [u32; 12]) -> u32) -> u32 {
        let n = self.words.len();
        if n >= SAVE_WORDS_MAX {
            bevy::log::debug!("flag set: {} words is too many to load", n);
            return 0;
        }
        let mut buf = [0u32; 12];
        let r = read(&mut buf);
        if r == 1 {
            self.words.copy_from_slice(&buf[..n]);
            return 1;
        }
        if r == 0 {
            bevy::log::debug!("flag set: save read failed");
        }
        r
    }

    /// Restores the words from the four-word copy at `0x01B77DE4`. Needs
    /// fewer than 10 words, else logs `0x016AC390` and fails.
    ///
    /// Original: 0x00C826D0
    pub fn restore_a(&mut self, saved: &[u32; 4]) -> bool {
        let n = self.words.len();
        if n >= SAVE_WORDS_MAX {
            bevy::log::debug!("flag set: {} words is too many to restore", n);
            return false;
        }
        // DEVIATION: with 5..9 words the exe copies past its four-word
        // buffer; the port copies only the four saved words.
        for (w, s) in self.words.iter_mut().zip(saved) {
            *w = *s;
        }
        true
    }

    /// Restores the words from the four-word copy at `0x01B77DF4`. Needs
    /// fewer than 4 words, else logs `0x016AC404` and fails.
    ///
    /// Original: 0x00C82AD0
    pub fn restore_b(&mut self, saved: &[u32; 4]) -> bool {
        let n = self.words.len();
        if n >= 4 {
            bevy::log::debug!("flag set: {} words is too many to restore", n);
            return false;
        }
        self.words.copy_from_slice(&saved[..n]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msb_first_and_gate() {
        let mut f = FlagSet::new(2);
        f.set(0);
        f.set(33);
        assert_eq!(f.words, vec![0x8000_0000, 0x4000_0000]);
        assert!(f.get(33) && !f.get(32));
        f.ready = false;
        f.set(1);
        assert!(!f.get(1));
    }

    #[test]
    fn load_and_restore() {
        let mut f = FlagSet::new(3);
        let buf = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        assert_eq!(f.load(|b| {
            *b = buf;
            1
        }), 1);
        assert_eq!(f.words, vec![1, 2, 3]);
        assert_eq!(f.load(|_| 0), 0);
        // Another result comes back unchanged, nothing copied.
        assert_eq!(f.load(|b| {
            b[0] = 99;
            2
        }), 2);
        assert_eq!(f.words, vec![1, 2, 3]);
        assert!(f.restore_b(&[7, 8, 9, 10]));
        assert_eq!(f.words, vec![7, 8, 9]);
        let mut g = FlagSet::new(6);
        assert!(g.restore_a(&[1, 2, 3, 4]));
        assert_eq!(g.words, vec![1, 2, 3, 4, 0, 0]);
        assert!(!g.restore_b(&[0; 4]));
        assert!(!FlagSet::new(10).restore_a(&[0; 4]));
    }
}
