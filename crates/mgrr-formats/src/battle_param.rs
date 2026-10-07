//! `<obj>_battleParameter.bin`: a character's numeric parameter table
//! (`pl/pl0010.dat` → `pl0010_battleParameter.bin`, 305 records).
//!
//! The player reads it through a table object at `Pl0000 + 0x754`
//! (`Pl0000::startup` `0x00C02660`): getters by record id return an int
//! column (vtable `+0x24`, `+0x2C`), a float column (`+0x34`, `+0x3C`,
//! `+0x44`, `+0x4C` = f0..f3) or the per-difficulty override of f0
//! (`0x00B7EDD0`: difficulty 0 → `+0x5C`, 2 → `+0x64`, 3 → `+0x6C`,
//! 4 → `+0x74`; a value ≤ 0 or difficulty 1 falls back to f0).
//!
//! Layout (little endian): `u32 count`, then `count` records of 76 bytes:
//!
//! | Offset | Field |
//! |---|---|
//! | 0x00 | id |
//! | 0x04 | 6 × i32 (attack parameters: damage, …) |
//! | 0x1C | f0, f1, f2, f3 |
//! | 0x2C | u32 (unknown) |
//! | 0x30 | 4 × f32 per-difficulty f0 (difficulty 0, 2, 3, 4) |
//! | 0x40 | 3 × u32 (unknown, 0 in pl0010) |
//!
//! Examples (pl0010): 0xFB / 0xFC = the Blade Mode slow-motion rates
//! (player / world: 0.8 / 0.4, 0.8 / 0.04, 0.8 / 0.04), 0xFD / 0xFE = the
//! ready slow (0.3 from frame 2 to 12), 0xDC = Blade Mode energy drain per
//! frame (3.85; 2.8875 … 6.93 by difficulty), 0xEF / 0xF0 = fuel cell sizes
//! (280 / 400). See `docs/blademode.md`.

use crate::{Error, Result};

/// One record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BattleParam {
    pub id: u32,
    pub ints: [i32; 6],
    pub floats: [f32; 4],
    pub unknown: u32,
    /// f0 for difficulty 0, 2, 3, 4.
    pub by_difficulty: [f32; 4],
    pub tail: [u32; 3],
}

pub const RECORD_SIZE: usize = 76;

/// The table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleParams {
    pub records: Vec<BattleParam>,
}

impl BattleParams {
    pub fn parse(data: &[u8]) -> Result<BattleParams> {
        let u32_at = |o: usize| -> Result<u32> { Ok(u32::from_le_bytes(data.get(o..o + 4).ok_or(Error::Eof(o))?.try_into().unwrap())) };
        let count = u32_at(0)? as usize;
        if 4 + count * RECORD_SIZE > data.len() {
            return Err(Error::Invalid(format!("battleParameter: {count} records need {} bytes, have {}", 4 + count * RECORD_SIZE, data.len())));
        }
        let mut records = Vec::with_capacity(count);
        for i in 0..count {
            let o = 4 + i * RECORD_SIZE;
            let w = |k: usize| u32_at(o + k * 4);
            let f = |k: usize| -> Result<f32> { Ok(f32::from_bits(w(k)?)) };
            records.push(BattleParam {
                id: w(0)?,
                ints: [w(1)? as i32, w(2)? as i32, w(3)? as i32, w(4)? as i32, w(5)? as i32, w(6)? as i32],
                floats: [f(7)?, f(8)?, f(9)?, f(10)?],
                unknown: w(11)?,
                by_difficulty: [f(12)?, f(13)?, f(14)?, f(15)?],
                tail: [w(16)?, w(17)?, w(18)?],
            });
        }
        Ok(BattleParams { records })
    }

    pub fn get(&self, id: u32) -> Option<&BattleParam> {
        self.records.iter().find(|r| r.id == id)
    }

    /// The record whose `+0x2C` word (`unknown`) is `key`: the player's
    /// getters by attack number (`BattleParameterImplement` slots `+0x8`,
    /// `+0x10` .. `+0x30`, e.g. `0x00D75420`) look records up by it, falling
    /// back to the first record.
    pub fn by_key(&self, key: u32) -> Option<&BattleParam> {
        self.records.iter().find(|r| r.unknown == key).or(self.records.first())
    }

    /// Float column `col` (0..3) of record `id`.
    pub fn float(&self, id: u32, col: usize) -> Option<f32> {
        self.get(id).and_then(|r| r.floats.get(col).copied())
    }

    /// f0 of record `id` at `difficulty` (0..4) as `0x00B7EDD0` reads it.
    pub fn float_for_difficulty(&self, id: u32, difficulty: u32) -> Option<f32> {
        let r = self.get(id)?;
        let v = match difficulty {
            0 => r.by_difficulty[0],
            2 => r.by_difficulty[1],
            3 => r.by_difficulty[2],
            4 => r.by_difficulty[3],
            _ => 0.0,
        };
        Some(if v > 0.0 { v } else { r.floats[0] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records() {
        let mut d = 2u32.to_le_bytes().to_vec();
        for (id, f0, d0) in [(0xFBu32, 0.8f32, 0.0f32), (0xDC, 3.85, 2.8875)] {
            let mut r = vec![0u8; RECORD_SIZE];
            r[0..4].copy_from_slice(&id.to_le_bytes());
            r[0x1C..0x20].copy_from_slice(&f0.to_le_bytes());
            r[0x30..0x34].copy_from_slice(&d0.to_le_bytes());
            d.extend(r);
        }
        let p = BattleParams::parse(&d).unwrap();
        assert_eq!(p.float(0xFB, 0), Some(0.8));
        assert_eq!(p.float_for_difficulty(0xDC, 1), Some(3.85));
        assert_eq!(p.float_for_difficulty(0xDC, 0), Some(2.8875));
        assert_eq!(p.float_for_difficulty(0xFB, 0), Some(0.8));
        assert!(BattleParams::parse(&d[..50]).is_err());
    }
}
