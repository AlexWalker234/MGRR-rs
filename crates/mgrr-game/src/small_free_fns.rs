//! Tiny free functions from the "Small functions: free functions" area that
//! have no better home: one-word constructors, a setter and a getter.
//!
//! The exe works on raw objects; these take the object as its dwords
//! (`words[i]` is offset `4·i`).
#![allow(dead_code)]

/// Original: 0x00C765B0, 0x00C76620, 0x00D82640
///
/// Byte-identical one-word constructors (called from 0x009F5840 and the
/// 0x00AC5xxx / 0x00ACFE20 / 0x00AD2980 constructors): clears the first dword.
pub fn clear_first_word(words: &mut [u32]) {
    words[0] = 0;
}

/// Original: 0x00C9DA60
///
/// Stores `v` at `+0x4` (called from 0x00A8D6C0 / 0x00A8D6F0 and
/// 0x005D07B0 / 0x005D0AD0).
pub fn set_word_4(words: &mut [u32], v: u32) {
    words[1] = v;
}

/// Original: 0x00D77200
///
/// Increments the counter at `+0x350`.
pub fn incr_350(words: &mut [u32]) {
    words[0x350 / 4] = words[0x350 / 4].wrapping_add(1);
}

/// Original: 0x00CACFB0
///
/// Returns the dword at `+0xCC8`.
pub fn word_cc8(words: &[u32]) -> u32 {
    words[0xCC8 / 4]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        let mut w = vec![7u32; 0xCC8 / 4 + 1];
        clear_first_word(&mut w);
        set_word_4(&mut w, 9);
        w[0xCC8 / 4] = 5;
        assert_eq!((w[0], w[1], word_cc8(&w)), (0, 9, 5));
        incr_350(&mut w);
        assert_eq!(w[0x350 / 4], 8);
    }
}
