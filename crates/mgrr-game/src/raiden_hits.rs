//! Raiden's hit records *(exe)*: `Pl0000`'s attack builder (vtable +0x130,
//! `0x00BE6E90`, called by the attack collision with the `AttackTrack`
//! `No`) fills a `CollisionAttackData` from his battle parameters looked up
//! **by the attack number** (the record's `+0x2C` word,
//! `BattleParams::by_key`): the damage (`0x00B7ED30`: int 0, or the
//! difficulty's float if above 0; × param `0x19D` in the prologue), the hit
//! stop byte `+0x10` (int 3), the level `+0x11` and the `+0x8C` bits from
//! int 4, the `+0x90` reaction bit from int 5, and the record type (`+0x00`,
//! "kind") from the number. The enemies' damage handlers read them
//! (`Em0010_onHit` `0x00B4DDD0`).
//!
//! Not ported: the game modes of `0x00C13920` `+0x58` (Ripper Mode / VR
//! rules: the doubled hit stop, the random cut flags `0x801` / `2`, the
//! `+0x90` `0x12000` / `0x1000`), `0x0085C0E0` = 2's scale `0x18F`, the
//! energy test of int 4 bit 0 (`0x00BDA020` / `0x00BC32B0`, taken as
//! passing), the `+0x84` type words.

use mgrr_formats::battle_param::BattleParams;

/// `+0x8C` bits.
pub mod f8c {
    /// Int 4 bit 0 (with energy or in the prologue).
    pub const CUT: u32 = 0x10000;
    /// Default; cleared by int 4 bits 2 / 3.
    pub const NORMAL: u32 = 0x4000_0000;
    pub const TYPE3: u32 = 0x2000_0000;
    pub const TYPE2: u32 = 0x80_0000;
    /// Int 4 bit 7, and attack `0x84`.
    pub const STRONG: u32 = 8;
    /// Set by some attack numbers.
    pub const B25: u32 = 0x200_0000;
}

/// `+0x90` reaction bits by int 5 (1..10); `0x800` always.
pub const F90_BY_KIND: [u32; 11] = [0, 0x1000_0000, 0x800_0000, 0x400_0000, 0x200_0000, 0x100_0000, 0x80_0000, 0x8000_0000, 0x4000_0000, 0x2000_0000, 0x8_0000];

/// One of Raiden's hit records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RaidenHit {
    /// Record type `+0x00` (the enemies' handlers test it).
    pub kind: u32,
    pub damage: i32,
    /// `+0x10`: hit stop frames.
    pub stop: u8,
    /// `+0x11`: hit level (default 5, `0x004105D0`).
    pub level: u8,
    pub f8c: u32,
    pub f90: u32,
}

/// The record type by attack number (`0x00BE6E90`'s switch); numbers
/// outside it keep their own value.
pub fn kind_of(no: u32) -> u32 {
    match no {
        4 => 5,
        5 => 6,
        6 => 8,
        7 => 9,
        8 => 10,
        9 | 10 => 0xB,
        0xB => 0xD,
        0xC => 0xE,
        0xD => 0xF,
        0xE => 0x10,
        0xF => 0x12,
        0x10..=0x19 => no + 3,
        0x1A => 0x20,
        0x1B => 0x21,
        0x1C => 7,
        0x1E => 0x22,
        0x20 => 0x23,
        0x22 | 0x23 => 0x24,
        0x24 => 0x27,
        0x26 => 0x28,
        0x28 => 0x29,
        0x2A => 0x25,
        0x2C => 0x26,
        0x2E => 0x2A,
        0x2F => 0x2B,
        0x30 => 0x2C,
        0x31 => 0x2D,
        0x32 => 0x2E,
        0x34 => 0x2F,
        0x36 => 0x32,
        0x38 => 0x33,
        0x3A => 0x34,
        0x3C => 0x35,
        0x3E | 0x72 => 0x36,
        0x40 | 0x74 => 0x37,
        0x42 | 0x76 => 0x39,
        0x43 => 0x3A,
        0x44 => 0x38,
        0x46 => 0x3B,
        0x47 | 0x7C => 0x3C,
        0x48 => 0x3D,
        0x4A => 0x3E,
        0x4B | 0x7E => 0x3F,
        0x4C => 0x40,
        0x4E | 0x7A => 0x41,
        0x50 | 0x78 => 0x42,
        0x51 | 0x79 => 0x43,
        0x52 => 0x47,
        0x53 => 0x48,
        0x54 => 0x49,
        0x56 => 0x4A,
        0x58 => 0x4B,
        0x59 => 0x4C,
        0x5A => 0x30,
        0x5B => 0x31,
        0x5C => 0x44,
        0x5D => 0x45,
        0x5E | 0x80 => 0x46,
        0x60 => 0x4E,
        0x62 => 0x4F,
        0x64 => 0x4D,
        0x66 => 0x50,
        0x68 => 0x11,
        0x6A => 0x1D,
        0x6C => 0x1E,
        0x6E => 0x1F,
        0x70 => 0x51,
        0x82 => 0x52,
        0x84 => 0x53,
        0x86 => 0x5B,
        0x88 => 0x5C,
        0x8A => 0x5D,
        0x8C => 0x5E,
        0x8E => 0x60,
        0x90 => 0x61,
        0x91 => 0x62,
        0x92 | 0x95 => 0x63,
        0x93 => 0x64,
        0x94 => 0x65,
        0x96 | 0x97 => 0x66,
        0x98 => 0x67,
        0x9A => 0x68,
        0x9C => 0x8E,
        0x9E => 0x8F,
        0xA0 => 0x90,
        0xA2 => 0x91,
        0xA4 => 0x92,
        0xA6 => 0x69,
        0xA8 => 0x6A,
        0xAA => 0x6B,
        0xAC => 0x6C,
        0xAE => 0x6D,
        0xB0 => 0x71,
        0xB2 => 0x72,
        0xB4 => 0x73,
        0xB6 => 0x74,
        0xB8 => 0x75,
        0xBA => 0x76,
        0xBC => 0x77,
        0xBE => 0x78,
        0xC0 => 0x7E,
        0xC2 => 0x7F,
        0xC4..=0xDA if no % 2 == 0 => 0x82 + (no - 0xC4) / 2,
        0xDC => 0x80,
        0xDE => 0x81,
        0xE0 => 0x6E,
        0xE2 => 0x6F,
        0xE4 => 0x70,
        0xE6 => 0x79,
        0xE8 => 0x7A,
        0xEA => 0x7B,
        0xEC => 0x7C,
        0xEE => 0x7D,
        0xF0 => 0x93,
        0xF2 => 0x94,
        _ => no,
    }
}

/// `+0x8C` bits a number adds (the switch's extras).
fn extra_8c(no: u32) -> u32 {
    match no {
        0x30 | 0x31 | 0x3C | 0x47 | 0x7C | 0x60 => f8c::B25,
        0x54 => 0x2000,
        0x62 => 0x800 | 0x8000,
        0x82 | 0x9C | 0x9E | 0xA0 => 0x800,
        0x8E | 0xB2 | 0xB6 | 0xBA | 0xBE | 0xE6 => 0x400,
        _ => 0,
    }
}

/// The hit record of Raiden's attack `no` at `difficulty` (0..4);
/// `prologue` = `DAT_01BEA090` bit 31.
pub fn raiden_hit(p: &BattleParams, no: u32, difficulty: u32, prologue: bool) -> RaidenHit {
    let Some(r) = p.by_key(no) else { return RaidenHit { kind: kind_of(no), level: 5, f8c: f8c::NORMAL, f90: 0x800, ..Default::default() } };
    // `0x00B7ED30`: int 0 unless the difficulty's float is above 0.
    let by_diff = match difficulty {
        0 => Some(r.by_difficulty[0]),
        2 => Some(r.by_difficulty[1]),
        3 => Some(r.by_difficulty[2]),
        4 => Some(r.by_difficulty[3]),
        _ => None,
    };
    let mut damage = match by_diff {
        Some(v) if v.round() as i32 > 0 => v.round() as i32,
        _ => r.ints[0],
    };
    if prologue {
        let k = p.float_for_difficulty(0x19D, difficulty).unwrap_or(1.0);
        damage = (damage as f32 * k).round() as i32;
    }
    let bits = r.ints[4] as u32;
    let mut f8c = f8c::NORMAL;
    if bits & 1 != 0 {
        f8c |= f8c::CUT;
    }
    if bits & 4 != 0 {
        f8c = (f8c & !f8c::NORMAL) | f8c::TYPE3;
    }
    if bits & 8 != 0 {
        f8c = (f8c & !f8c::NORMAL) | f8c::TYPE2;
    }
    let mut level = 5;
    if bits & 0x10 != 0 {
        level = 3;
    }
    if bits & 0x20 != 0 {
        level = 7;
    }
    if bits & 0x40 != 0 {
        level = 10;
    }
    if bits & 0x80 != 0 || no == 0x84 {
        f8c |= f8c::STRONG;
    }
    f8c |= extra_8c(no);
    let kind_bits = r.ints[5];
    let mut f90 = 0x800;
    if (1..=10).contains(&kind_bits) {
        f90 |= F90_BY_KIND[kind_bits as usize];
    }
    if no == 0xF2 {
        f90 |= 0x2000;
    }
    RaidenHit { kind: kind_of(no), damage, stop: r.ints[3] as u8, level, f8c, f90 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(kind_of(0x10), 0x13);
        assert_eq!(kind_of(0x19), 0x1C);
        assert_eq!(kind_of(0xC4), 0x82);
        assert_eq!(kind_of(0xDA), 0x8D);
        assert_eq!(kind_of(0x99), 0x99);
    }
}
