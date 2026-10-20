//! Hit / attack volume helpers (`docs/combat.md`, batch 10): the 0x50-byte
//! hit info, the effect request, and the per-target table pick.
#![allow(dead_code)]

/// The 0x50-byte hit info.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitInfo {
    /// dwords 0..0x13; dword 9 holds a u16 in its low half.
    pub words: [u32; 0x14],
}

impl Default for HitInfo {
    fn default() -> Self {
        let mut h = Self { words: [0; 0x14] };
        h.reset();
        h
    }
}

impl HitInfo {
    /// Zero everything except the u16 at dword 9 (0xFFFF) and dword 0x11 (-1).
    /// The upper half of dword 9 is not written.
    ///
    /// Original: 0x009DBCF0
    pub fn reset(&mut self) {
        for i in (0..=8).chain(10..=0x10).chain(0x12..=0x13) {
            self.words[i] = 0;
        }
        self.words[9] = (self.words[9] & 0xFFFF_0000) | 0xFFFF;
        self.words[0x11] = u32::MAX;
    }

    /// Copy the target's id (`+0x4BC`) and `+0x4F0` when there is a target.
    ///
    /// Original: 0x009DBD40
    pub fn set_target(&mut self, target: Option<(u32, u32)>) {
        if let Some((id, w)) = target {
            self.words[0x11] = id;
            self.words[8] = w;
        }
    }

    /// Dword 0x11.
    pub fn target_id(&self) -> u32 {
        self.words[0x11]
    }
}

/// The effect request block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectRequest {
    /// dwords 0..0xF: a 4x4 matrix.
    pub matrix: [[f32; 4]; 4],
    /// dwords 0x10..0x13.
    pub words_10: [u32; 4],
    /// u16 at dword 0x14.
    pub id: u16,
    /// dword 0x15.
    pub word_15: u32,
    /// dword 0x16.
    pub word_16: u32,
    /// dwords 0x17..0x19.
    pub words_17: [u32; 3],
}

impl Default for EffectRequest {
    /// Original: 0x009DBF90
    fn default() -> Self {
        let mut matrix = [[0.0; 4]; 4];
        for (i, row) in matrix.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        Self { matrix, words_10: [0; 4], id: 0xFFFF, word_15: 0xFFF, word_16: 0xFFFF, words_17: [0; 3] }
    }
}

/// The id-class predicates the table pick calls.
pub trait IdClass {
    /// `0x009D1E40`.
    fn class_9d1e40(&self, id: u32) -> bool;
    /// `0x009F9500`.
    fn class_9f9500(&self, id: u32) -> bool;
    /// `0x009F9350`.
    fn class_9f9350(&self, id: u32) -> bool;
    /// `0x009F93B0`.
    fn class_9f93b0(&self, id: u32) -> bool;
    /// `0x009F9400`.
    fn class_9f9400(&self, id: u32) -> bool;
}

/// The exe's id-class predicates.
pub struct ExeIds;

/// The ids `0x009D1E40` accepts (class 0xD0000 / 0xE0000 objects).
pub const IDS_9D1E40: [u32; 20] = [
    0xD000F, 0xD0080, 0xD0084, 0xD0085, 0xD00CD, 0xD00ED, 0xD0171, 0xD017B, 0xD01F1, 0xD01F2, 0xD0226, 0xD0315, 0xD0316, 0xD0504, 0xD00E6, 0xD00E7, 0xD00EE, 0xE0084,
    0xE0085, 0xE0086,
];

impl IdClass for ExeIds {
    /// Original: 0x009D1E40
    fn class_9d1e40(&self, id: u32) -> bool {
        IDS_9D1E40.contains(&id)
    }
    /// Original: 0x009F9500 (a DLC id: high byte set, not −1)
    fn class_9f9500(&self, id: u32) -> bool {
        id != u32::MAX && id & 0xFF00_0000 != 0
    }
    /// Original: 0x009F9350 (class 0x10000, `pl`)
    fn class_9f9350(&self, id: u32) -> bool {
        id & 0xF_0000 == 0x1_0000
    }
    /// Original: 0x009F93B0 (class 0x20000, `em`)
    fn class_9f93b0(&self, id: u32) -> bool {
        id & 0xF_0000 == 0x2_0000
    }
    /// Original: 0x009F9400 (class 0x30000, `wp`)
    fn class_9f9400(&self, id: u32) -> bool {
        id & 0xF_0000 == 0x3_0000
    }
}

/// Pick one of eight table pointers (0 = none) for a target id; slot 0 is
/// the fallback.
///
/// Original: 0x009DC560
pub fn pick_table<P: IdClass>(p: &P, t: &[u32; 8], id: u32) -> u32 {
    if p.class_9d1e40(id) && t[5] != 0 {
        return t[5];
    }
    let m = id & 0xF_0000;
    if m == 0xF_0000 && t[6] != 0 {
        return t[6];
    }
    let r = if p.class_9f9500(id) || matches!(m, 0x9_0000 | 0xD_0000 | 0xE_0000 | 0xF_0000) || id == 0x70_0000 {
        t[3]
    } else if p.class_9f9350(id) {
        t[1]
    } else if p.class_9f93b0(id) {
        t[2]
    } else if p.class_9f9400(id) {
        t[4]
    } else {
        0
    };
    if r == 0 {
        t[0]
    } else {
        r
    }
}

/// Outcome of the override lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverridePick {
    /// Index of the override entry whose key (`+0x10`) equals the id.
    Override(usize),
    /// No override: the table pick result.
    Table(u32),
}

/// Look the target id up in the override list (stride 0x18, key at
/// `+0x10`), else fall back to [`pick_table`].
///
/// Original: 0x009E5E80
// DEVIATION: the exe function is void (its result stays in a register); the port returns it.
pub fn override_or_pick<P: IdClass>(p: &P, override_keys: &[u32], tables: &[u32; 8], id: u32) -> OverridePick {
    match override_keys.iter().position(|&k| k == id) {
        Some(i) => OverridePick::Override(i),
        None => OverridePick::Table(pick_table(p, tables, id)),
    }
}

/// Bit 30 of the looked-up entry's `+8` word (`0x009E5FD0`); false when
/// there is no entry.
///
/// Original: 0x009EC6B0
pub fn entry_flag30(entry_word8: Option<u32>) -> bool {
    entry_word8.is_some_and(|w| (w >> 30) & 1 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct P(u32);
    impl IdClass for P {
        fn class_9d1e40(&self, _: u32) -> bool {
            self.0 == 1
        }
        fn class_9f9500(&self, _: u32) -> bool {
            self.0 == 2
        }
        fn class_9f9350(&self, _: u32) -> bool {
            self.0 == 3
        }
        fn class_9f93b0(&self, _: u32) -> bool {
            self.0 == 4
        }
        fn class_9f9400(&self, _: u32) -> bool {
            self.0 == 5
        }
    }

    #[test]
    fn hit_info_reset_and_target() {
        let mut h = HitInfo { words: [0x0007_0000; 0x14] };
        h.reset();
        assert_eq!(h.words[9], 0x0007_FFFF);
        assert_eq!(h.words[0x11], u32::MAX);
        assert_eq!(h.words[0], 0);
        h.set_target(None);
        assert_eq!(h.target_id(), u32::MAX);
        h.set_target(Some((0x20600, 5)));
        assert_eq!((h.words[0x11], h.words[8]), (0x20600, 5));
        let e = EffectRequest::default();
        assert_eq!((e.matrix[2][2], e.matrix[0][1], e.id, e.word_15), (1.0, 0.0, 0xFFFF, 0xFFF));
    }

    #[test]
    fn table_pick() {
        let t = [10, 11, 12, 13, 14, 15, 16, 17];
        assert_eq!(pick_table(&P(1), &t, 0), 15);
        assert_eq!(pick_table(&P(0), &t, 0xF_0000), 16);
        assert_eq!(pick_table(&P(0), &t, 0x9_0000), 13);
        assert_eq!(pick_table(&P(0), &t, 0x70_0000), 13);
        assert_eq!(pick_table(&P(3), &t, 0), 11);
        assert_eq!(pick_table(&P(4), &t, 0), 12);
        assert_eq!(pick_table(&P(5), &t, 0), 14);
        assert_eq!(pick_table(&P(0), &t, 0), 10);
        let z = [9, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(pick_table(&P(1), &z, 0xF_0000), 9);
        assert_eq!(override_or_pick(&P(0), &[4, 8], &t, 8), OverridePick::Override(1));
        assert_eq!(override_or_pick(&P(0), &[4], &t, 8), OverridePick::Table(10));
        assert!(entry_flag30(Some(0x4000_0000)) && !entry_flag30(None) && !entry_flag30(Some(1)));
    }
}
