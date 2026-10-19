//! Collectible bit sets, the pick-up display slots, the drop-table roll, the
//! drop-set entry flags and the item colour table.
//!
//! The exe keeps the collected bits in globals (`DAT_01B6F3A0..B8`,
//! `DAT_01B758A8`, and per phase group `DAT_01B73818..3C` / `DAT_01B7597C..88`).
//! Here they are one [`Collectibles`] value. Every setter returns whether the
//! save-notify `0x009C8C00` runs; the caller does that.
//! Not ported: the critical section `DAT_01B37380` around `0x0094EA90` (one
//! thread here) and the unlock call `0x0093B4A0` itself (the names are returned).

use crate::phase_order::{in_group_c, in_group_d};

pub const H_DOG_TAG: u32 = 0x15E9_01D6;
pub const H_LEFT_ARM: u32 = 0x6F23_96E8;
pub const H_75D75FE5: u32 = 0x75D7_5FE5;
pub const H_MIB: u32 = 0xDEAD_BEEF;
pub const H_3855170F: u32 = 0x3855_170F;
pub const H_263B6DAE: u32 = 0x263B_6DAE;
pub const H_513C5D38: u32 = 0x513C_5D38;
pub const H_4CBFDA41: u32 = 0x4CBF_DA41;

/// The collected-bit words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Collectibles {
    /// `DAT_01B6F3A0` (0x15E901D6, 20 bits).
    pub a0: u32,
    /// `DAT_01B6F3B0` (0x75D75FE5, 20 bits).
    pub b0: u32,
    /// `DAT_01B6F3B4` (0x6F2396E8, 30 bits).
    pub b4: u32,
    /// `DAT_01B6F3B8` (0xDEADBEEF, 5 bits).
    pub b8: u32,
    /// `DAT_01B758A8` (0x3855170F, 32 bits).
    pub w758a8: u32,
    /// `DAT_01B73818` (0x263B6DAE).
    pub g3818: u32,
    /// `DAT_01B73824` / `DAT_01B7383C` (0x15E901D6, group C / D).
    pub g3824: u32,
    pub g383c: u32,
    /// `DAT_01B73830` (0x513C5D38).
    pub g3830: u32,
    /// `DAT_01B7597C` / `DAT_01B75984` (0x3855170F, group C / D).
    pub g597c: u32,
    pub g5984: u32,
    /// `DAT_01B75980` / `DAT_01B75988` (0x4CBFDA41, group C / D).
    pub g5980: u32,
    pub g5988: u32,
}

fn low_bits(w: u32, n: u32) -> u32 {
    if n >= 32 {
        w.count_ones()
    } else {
        (w & ((1 << n) - 1)).count_ones()
    }
}

impl Collectibles {
    fn word(&mut self, hash: u32) -> Option<(&mut u32, u32)> {
        Some(match hash {
            H_DOG_TAG => (&mut self.a0, 20),
            H_LEFT_ARM => (&mut self.b4, 30),
            H_75D75FE5 => (&mut self.b0, 20),
            H_MIB => (&mut self.b8, 5),
            H_3855170F => (&mut self.w758a8, 32),
            _ => return None,
        })
    }

    /// Is item `n` (1-based) of `hash` collected.
    /// Original: 0x0094BBD0 0x0094EA60
    pub fn has(&self, hash: u32, n: i32) -> bool {
        let mut c = *self;
        match c.word(hash) {
            Some((w, _)) => *w >> ((n.wrapping_sub(1) as u32) & 31) & 1 != 0,
            None => false,
        }
    }

    /// How many of `hash` are collected.
    /// Original: 0x0094BC80 0x0094EA80
    pub fn count(&self, hash: u32) -> u32 {
        let mut c = *self;
        match c.word(hash) {
            Some((w, bits)) => low_bits(*w, bits),
            None => 0,
        }
    }

    /// Mark item `n` collected; returns whether the save notify runs.
    /// Original: 0x0094EC70
    pub fn set(&mut self, hash: u32, n: i32) -> bool {
        let b = n.wrapping_sub(1) as u32;
        if b >= 32 {
            return false;
        }
        match self.word(hash) {
            Some((w, _)) => {
                *w |= 1 << b;
                true
            }
            None => false,
        }
    }

    /// Count the phase-group set of `hash` for `phase`.
    /// Original: 0x0094C150
    pub fn count2(&self, hash: u32, phase: u32) -> u32 {
        let (c, d) = (in_group_c(phase), in_group_d(phase));
        let pick = |wc: u32, wd: u32| if c { wc } else if d { wd } else { 0 };
        match hash {
            H_DOG_TAG => low_bits(pick(self.g3824, self.g383c), 5),
            H_263B6DAE => low_bits(self.g3818, 5),
            H_513C5D38 => low_bits(self.g3830, 5),
            H_3855170F => low_bits(pick(self.g597c, self.g5984), 10),
            H_4CBFDA41 => low_bits(pick(self.g5980, self.g5988), 5),
            _ => 0,
        }
    }

    /// Mark item `n` of the phase-group set; returns whether the save notify
    /// runs (a known hash, even when the phase is in neither group).
    /// Original: 0x0094F460
    pub fn set2(&mut self, hash: u32, n: i32, phase: u32) -> bool {
        let b = n.wrapping_sub(1) as u32;
        if b >= 32 {
            return false;
        }
        let (c, d) = (in_group_c(phase), in_group_d(phase));
        let bit = 1u32 << b;
        let grouped = |wc: &mut u32, wd: &mut u32| {
            if c {
                *wc |= bit;
            } else if d {
                *wd |= bit;
            }
        };
        match hash {
            H_DOG_TAG => grouped(&mut self.g3824, &mut self.g383c),
            H_263B6DAE => self.g3818 |= bit,
            H_513C5D38 => self.g3830 |= bit,
            H_3855170F => grouped(&mut self.g597c, &mut self.g5984),
            H_4CBFDA41 => grouped(&mut self.g5980, &mut self.g5988),
            _ => return false,
        }
        true
    }

    /// The count and its unlock message.
    /// Original: 0x0094EA90
    pub fn count_and_unlock(&self, hash: u32) -> (u32, Option<&'static str>) {
        let n = self.count(hash);
        (n, unlock_message(hash, n))
    }
}

/// The unlock passed to `0x0093B4A0(name, 0, 0)` when `hash` reaches `n`.
/// Original: 0x0094BDE0
pub fn unlock_message(hash: u32, n: u32) -> Option<&'static str> {
    match (hash, n) {
        (H_MIB, 1) => Some("MIB_01"),
        (H_MIB, 3) => Some("MIB_03"),
        (H_MIB, 5) => Some("MIB_05"),
        (H_LEFT_ARM, 1) => Some("LEFT_ARM_01"),
        (H_LEFT_ARM, 2) => Some("LEFT_ARM_02"),
        (H_LEFT_ARM, 3) => Some("LEFT_ARM_03"),
        (H_LEFT_ARM, 10) => Some("LEFT_ARM_10"),
        (H_LEFT_ARM, 20) => Some("LEFT_ARM_20"),
        (H_LEFT_ARM, 30) => Some("LEFT_ARM_30"),
        _ => None,
    }
}

/// The 16 pick-up display slots: (item id, seconds left).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShowSlots(pub [(u32, f32); 16]);

impl ShowSlots {
    /// The slot holding `key`; the last match wins.
    /// Original: 0x0094BFE0
    pub fn find(&mut self, key: u32) -> Option<&mut (u32, f32)> {
        self.0.iter_mut().rev().find(|s| s.0 == key)
    }

    /// Show `id` for 30 s: refresh its slot, or take a free one (key 0).
    /// Original: 0x0094F090
    pub fn show(&mut self, id: u32) {
        if let Some(s) = self.find(id) {
            s.1 = 30.0;
            return;
        }
        if let Some(s) = self.find(0) {
            *s = (id, 30.0);
        }
    }
}

/// One row of a drop table (8 bytes from entry `+0x14`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollRow {
    pub id: u16,
    pub weight: u16,
    /// `+4`: the low half is the collectible number tested with `0x0094BBD0`.
    pub extra: u32,
}

/// A drop-table entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollTable {
    /// `+4` (−1 = none).
    pub kind: i32,
    /// `+8`.
    pub group: i32,
    /// `+0x10`: the argument of the gate `0x00A00F80(x, 0)`.
    pub gate: u32,
    pub rows: Vec<RollRow>,
}

/// Roll a drop. `group` 0 matches by `kind`; else by group. The first match
/// decides: its gate must pass, `r` (`0x00DDE2A0(0, 100)`) picks the row, and
/// the result is `None` when that collectible (`hash_of(id)`, row number) is
/// already had. Returns the item id and the row (the exe's out pair).
/// Original: 0x0094E140
pub fn roll(
    tables: &[RollTable],
    kind: i32,
    group: i32,
    gate: impl Fn(u32) -> bool,
    r: u32,
    hash_of: impl Fn(u16) -> u32,
    has: impl Fn(u32, i32) -> bool,
) -> Option<(u16, RollRow)> {
    let t = tables.iter().find(|t| if group == 0 { t.kind != -1 && t.kind == kind } else { t.group == group })?;
    if !gate(t.gate) {
        return None;
    }
    let mut acc = 0u32;
    let row = t.rows.iter().find(|row| {
        let hit = acc <= r && r < acc + row.weight as u32;
        acc += row.weight as u32;
        hit
    })?;
    if has(hash_of(row.id), (row.extra & 0xFFFF) as u16 as i32) {
        return None;
    }
    Some((row.id, *row))
}

/// The drop-set entry words that the item code touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetEntry {
    /// `[0]`.
    pub key: i32,
    /// `[0x13]`.
    pub flags: u32,
    /// `[0x1C]`, `[0x1D]`, `[0x1F]`.
    pub w1c: u32,
    pub w1d: u32,
    pub w1f: u32,
}

/// Mark the entry `key` taken (`[0x13] |= 1`); when its `0x80000000` flag is
/// set, store the key in the first −1 slot of `DAT_01B7592C[16]`. Returns false
/// when no slot was free (the exe asserts, `0x00DD5650`).
/// Original: 0x0094E3E0
pub fn mark_taken(entries: &mut [SetEntry], key: i32, slots: &mut [i32; 16]) -> bool {
    let Some(e) = entries.iter_mut().find(|e| e.key == key) else { return true };
    e.flags |= 1;
    if e.flags & 0x8000_0000 == 0 {
        return true;
    }
    match slots.iter_mut().find(|s| **s == -1) {
        Some(s) => {
            *s = key;
            true
        }
        None => false,
    }
}

/// Clear the entry `key`: `[0x1F]` = `[0x1C]` = 0; a set `[0x1D]` is cleared,
/// else the entry gets flag `0x10`.
/// Original: 0x0094E550
pub fn clear_entry(entries: &mut [SetEntry], key: i32) {
    if let Some(e) = entries.iter_mut().find(|e| e.key == key) {
        e.w1f = 0;
        e.w1c = 0;
        if e.w1d != 0 {
            e.w1d = 0;
        } else {
            e.flags |= 0x10;
        }
    }
}

/// The first item whose `+0x10` key matches.
/// Original: 0x0094E5E0
pub fn find_by_key<T>(items: &[T], key: u32, key_of: impl Fn(&T) -> u32) -> Option<&T> {
    items.iter().find(|i| key_of(i) == key)
}

/// Vector erase: remove index `i`; a bad index removes nothing. Returns the
/// index now at `i` (or the end).
/// Original: 0x0094FB10 0x0094FC20
pub fn erase<T>(v: &mut Vec<T>, i: usize) -> usize {
    if i < v.len() {
        v.remove(i);
        i
    } else {
        v.len()
    }
}

/// Item kind → ARGB colour (`DAT_01645190`, 23 entries).
pub fn kind_colour(kind: u32) -> Option<u32> {
    Some(match kind {
        1 | 2 => 0xFFFF_0000,
        3..=6 => 0xFF59_00FF,
        7..=9 => 0xFFFF_FF00,
        10..=13 => 0xFF00_7F7F,
        14..=17 => 0xFFBF_4C00,
        18 => 0xFF19_7F00,
        19 | 20 => 0xFF00_00FF,
        21..=23 => 0xFF00_0000,
        _ => return None,
    })
}

/// The mesh tint of a collectible: `[+0x80, +0x84, +0x88, +0x8C]` = R, G, B, A
/// in 0..1. Only for object `0x70200` whose short at `+0x324` is above 1
/// with a valid mesh; the caller checks that.
/// Original: 0x005E9780
pub fn kind_tint(kind: u32) -> Option<[f32; 4]> {
    let c = kind_colour(kind)?;
    let ch = |s: u32| ((c >> s) & 0xFF) as f32 / 255.0;
    Some([ch(16), ch(8), ch(0), ch(24)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_and_counts() {
        let mut c = Collectibles::default();
        assert!(c.set(H_MIB, 1));
        assert!(c.set(H_MIB, 6));
        assert!(!c.set(H_MIB, 0));
        assert!(!c.set(1, 1));
        assert!(c.has(H_MIB, 1) && c.has(H_MIB, 6));
        assert_eq!(c.count(H_MIB), 1); // only 5 bits count
        assert_eq!(c.count_and_unlock(H_MIB), (1, Some("MIB_01")));
        c.w758a8 = u32::MAX;
        assert_eq!(c.count(H_3855170F), 32);
    }

    #[test]
    fn group_sets_without_group_still_notify() {
        let mut c = Collectibles::default();
        assert!(c.set2(H_DOG_TAG, 1, 0));
        assert_eq!(c, Collectibles::default());
        assert!(c.set2(H_263B6DAE, 2, 0));
        assert_eq!(c.count2(H_263B6DAE, 0), 1);
        assert!(!c.set2(5, 1, 0));
    }

    #[test]
    fn show_slots() {
        let mut s = ShowSlots::default();
        s.show(7);
        assert_eq!(s.0[15], (7, 30.0));
        s.0[15].1 = 3.0;
        s.show(7);
        assert_eq!(s.0[15], (7, 30.0));
        s.show(8);
        assert_eq!(s.0[14], (8, 30.0));
    }

    #[test]
    fn roll_picks_by_weight() {
        let t = vec![RollTable {
            kind: 3,
            group: 0,
            gate: 0,
            rows: vec![RollRow { id: 1, weight: 40, extra: 1 }, RollRow { id: 2, weight: 60, extra: 2 }],
        }];
        let r = |r| roll(&t, 3, 0, |_| true, r, |id| id as u32, |_, _| false);
        assert_eq!(r(39).unwrap().0, 1);
        assert_eq!(r(40).unwrap().0, 2);
        assert_eq!(r(100), None);
        assert_eq!(roll(&t, 3, 0, |_| true, 0, |id| id as u32, |_, _| true), None);
        assert_eq!(roll(&t, 3, 0, |_| false, 0, |id| id as u32, |_, _| false), None);
    }

    #[test]
    fn set_entries() {
        let mut e = [SetEntry { key: 4, flags: 0x8000_0000, ..Default::default() }];
        let mut slots = [-1; 16];
        assert!(mark_taken(&mut e, 4, &mut slots));
        assert_eq!((e[0].flags, slots[0]), (0x8000_0001, 4));
        clear_entry(&mut e, 4);
        assert_eq!(e[0].flags & 0x10, 0x10);
    }

    #[test]
    fn tint() {
        assert_eq!(kind_tint(18), Some([0x19 as f32 / 255.0, 0x7F as f32 / 255.0, 0.0, 1.0]));
        assert_eq!(kind_tint(24), None);
    }
}
