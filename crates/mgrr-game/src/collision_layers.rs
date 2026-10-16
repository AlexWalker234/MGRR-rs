//! The Havok world's collision layers (`GroupFilterImplement`, a
//! `hkpGroupFilter`; built once by `0x008FD8F0`).
//!
//! A body's layer is the low 5 bits of its collision filter info (`+0x2C`;
//! `0x0091C6C0` sets it on every body of a list). The filter keeps a 32-entry
//! table, one bit mask per layer (`0x011323C0`: all ones; `0x01132380` with
//! `0xFFFFFFFE` / `0xFFFFFFFE` then clears layers 1..31 against each other);
//! `0x01132310(a, b)` sets bit *b* of row *a* and bit *a* of row *b*. Layer 0
//! therefore collides with everything and every other pair only if listed in
//! [`PAIRS`]. (The group / sub-system bits of the filter info are not used
//! here: all bodies in this port have a zero group.)
//!
//! Layers named elsewhere: 1 stage hit bodies (`_col.hkx` of rooms), 6 the
//! player proxy (`docs/re/functions.md`), 7 projectile proxies, `0xB` RAY's
//! broken hand (`hand_break`); the rest are not identified.

/// The layer pairs `0x008FD8F0` enables, in its call order.
/// Original: 0x008FD8F0
pub const PAIRS: [(u8, u8); 78] = [
    (4, 4), (4, 11), (4, 1), (2, 1), (2, 11), (3, 3), (3, 6), (3, 7), (3, 13), (3, 11), (3, 1), (3, 20), (6, 7), (6, 11), (6, 1), (6, 20), (7, 7), (7, 11), (7, 20), (7, 1),
    (13, 13), (13, 11), (13, 20), (13, 1), (5, 11), (5, 1), (12, 11), (12, 1), (12, 20), (25, 25), (25, 11), (25, 1), (25, 20), (25, 8), (11, 11), (11, 1), (8, 8), (8, 3),
    (8, 6), (8, 7), (8, 11), (8, 1), (8, 20), (10, 10), (10, 8), (10, 3), (10, 6), (10, 7), (10, 11), (10, 1), (10, 20), (16, 6), (29, 1), (29, 11), (27, 27), (28, 28),
    (28, 2), (17, 3), (17, 6), (17, 7), (17, 11), (23, 6), (23, 7), (23, 13), (21, 1), (30, 1), (30, 11), (19, 1), (19, 11), (18, 1), (14, 1), (14, 11), (14, 14), (15, 15),
    (9, 20), (9, 1), (9, 11), (20, 20),
];

/// The filter's table: row *l* is the mask of layers that layer *l* collides with.
/// Original: 0x008FD8F0 (with 0x011323C0, 0x01132380, 0x01132310)
pub fn table() -> [u32; 32] {
    let mut t = [0xFFFF_FFFFu32; 32];
    for row in t.iter_mut().skip(1) {
        *row = 1;
    }
    for &(a, b) in &PAIRS {
        t[a as usize] |= 1 << b;
        t[b as usize] |= 1 << a;
    }
    t
}

/// Whether bodies on layers `a` and `b` collide (`hkpGroupFilter` layer test).
/// Original: 0x008FD8F0
pub fn collides(a: u32, b: u32) -> bool {
    table()[(a & 0x1F) as usize] >> (b & 0x1F) & 1 != 0
}

/// The layers a body on `layer` collides with, as a bit mask.
pub fn mask(layer: u32) -> u32 {
    table()[(layer & 0x1F) as usize]
}

/// The layer of a stage hit body's `FlagValue` bits, or `None` when no bit
/// picks one. The checks run in the exe's order and a later match replaces an
/// earlier one.
/// Original: 0x008FD4D0
pub fn layer_for_flags(flags: u32) -> Option<u32> {
    let mut l = None;
    for (bit, layer) in [(0x20000, 0x1B), (0x40000, 0x1B), (0x4000, 0x16), (0x400000, 0x1B), (0x10, 0x14), (0x800, 0x1B), (0x200_0000, 0x1B), (0x200, 2)] {
        if flags & bit != 0 {
            l = Some(layer);
        }
    }
    l
}

/// The layer `0x008F32A0` gives a stage hit body: 1 (static bodies; `0xB` for
/// one with an inverse mass, which the stage `_col.hkx` bodies never have),
/// then the `FlagValue` layer, then `0x1F` for a name holding `buran_wall`.
/// Original: 0x008F32A0
pub fn stage_body_layer(name: &str, flags: u32) -> u32 {
    let mut l = layer_for_flags(flags).unwrap_or(1);
    if name.contains("buran_wall") {
        l = 0x1F;
    }
    l
}

/// Whether the player proxy (layer 6) is blocked by a stage body.
pub fn blocks_player(name: &str, flags: u32) -> bool {
    collides(6, stage_body_layer(name, flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_layers() {
        assert_eq!(layer_for_flags(0), None);
        assert_eq!(layer_for_flags(0x200_0000), Some(0x1B));
        assert_eq!(layer_for_flags(0x10), Some(0x14));
        assert_eq!(layer_for_flags(0x200 | 0x10), Some(2)); // later check wins
        assert_eq!(stage_body_layer("buran_wall01", 0x10), 0x1F);
        assert!(blocks_player("hit", 0) && blocks_player("hit", 0x10));
        for f in [0x20000, 0x4000, 0x200_0000, 0x200] {
            assert!(!blocks_player("hit", f), "{f:#x}");
        }
        assert!(!blocks_player("buran_wall", 0));
    }

    #[test]
    fn symmetric_and_layer_zero() {
        for a in 0..32 {
            assert!(collides(0, a) && collides(a, 0));
            for b in 0..32 {
                assert_eq!(collides(a, b), collides(b, a));
            }
        }
    }

    #[test]
    fn broken_hand_layer() {
        // Layer 0xB: the stage (1), itself, the player proxy (6) ...
        for l in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 17, 19, 25, 29, 30] {
            assert!(collides(0xB, l), "{l}");
        }
        for l in [15, 16, 18, 20, 21, 23, 27, 28] {
            assert!(!collides(0xB, l), "{l}");
        }
        assert_eq!(mask(0xB).count_ones(), 20); // 19 above + layer 0
        assert!(!collides(1, 1) && !collides(2, 2));
    }
}
