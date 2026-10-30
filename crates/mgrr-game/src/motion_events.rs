//! Motion event-key tables and frame quantisation (batch 10, "Engine:
//! motion runtime" rows 0x00E2D7E0..0x00E2E1C0). Window tests that call
//! 0x00E25F70 / 0x00E260C0 take them as closures
//! ([`crate::motion_node_ops::frame_crossed`] / [`crate::motion_node_ops::range_crossed`],
//! the ranged lerp 0x00E263A0 is [`crate::motion_node_ops::ranged_value`]).
#![allow(dead_code)]

/// Disabled bit in an event key's flag word.
pub const KEY_DISABLED: u32 = 0x8000;
/// Too many keys: entries at index >= 64 log DAT_016CD2E8 and are skipped.
pub const MAX_KEYS: usize = 0x40;

/// One event key. The tables differ in stride but share these fields:
/// `+0` mask, `+4` start, `+8` end, `+0xC` flags, `+0x10`/`+0x14` values.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventKey {
    pub mask: u32,
    pub start: f32,
    pub end: f32,
    pub flags: u32,
    pub vals: [u32; 2],
    /// `+0xE` byte set by 0x00E2DCC0.
    pub hit: bool,
    /// `+0x18` short written by 0x00E2DAA0 / 0x00E2DBC0 (key index).
    pub index: i16,
}

/// `start <= t < end` as the exe compares it.
fn in_span(k: &EventKey, t: f32) -> bool {
    k.start <= t && t < k.end
}

/// Original: 0x00E2D7E0. Seconds to frames (x60); when the node's flag
/// word (`+0x64` of `+0x10`) has 0x100000 the result is snapped to 1/512
/// frame: floor(floor(s*60*512 + 0.5) / 512). 0x00FDDCE0 is taken as the
/// CRT `floor`.
/// Original: 0x00E2D850 (the same body as a `thiscall` on the node, read in
/// batch 15: flag `+0x64` of `+0x10`, constants 60 / 512 / 0.5 / 1/512; called
/// by 0x00E37190 / 0x00E37790, ported in `motion_owner.rs`).
pub fn seconds_to_frames(s: f32, snap: bool) -> f32 {
    if snap {
        let q = (s * 60.0 * 512.0 + 0.5).floor();
        (q * 0.001953125).floor()
    } else {
        s * 60.0
    }
}

/// Original: 0x00E2D8E0 (checked against the x87 listing in batch 14: the
/// term the decompile lost is the constant 0 the compiler kept on the stack). With `rate != 0`, quantises
/// `rate + frame` to 1/(60*512) and snaps it to 0 (rate <= 0) or to
/// `len_1c` (rate > 0) when within 0.001; returns the distance from
/// `frame` when it lies in the direction of `rate`, else `rate`.
pub fn step_to_boundary(rate: f32, frame: f32, len_1c: f32) -> f32 {
    if rate == 0.0 {
        return rate;
    }
    let q = ((rate + frame) * 30720.0 + 0.5).floor() * 0.001953125 / 60.0;
    let target = if rate <= 0.0 {
        if q.abs() > 0.001 { q } else { 0.0 }
    } else if (len_1c - q).abs() > 0.001 {
        q
    } else {
        len_1c
    };
    if (target - frame) * rate > 0.0 {
        target - frame
    } else {
        rate
    }
}

/// The event table state (`+4` keys, `+0xC` count, `+0x14` data present,
/// `+0x18..` hit list, `+0x38` hit count, `+0x3C` 64-bit hit mask).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventTable {
    pub present_14: bool,
    pub keys: Vec<EventKey>,
    pub hits_18: Vec<usize>,
    pub hit_mask_3c: u64,
    /// Cached OR of value 0 / value 1 (0x00E2DCC0 writes `+0x18`/`+0x1C`).
    pub acc_18: [u32; 2],
}

impl EventTable {
    fn bit(i: usize) -> u64 {
        // Word i/32 holds bit 31-(i%32); keep the same numbering.
        let word = (i >> 5) as u64;
        (0x8000_0000u64 >> (i & 31)) << (word * 32)
    }

    /// Original: 0x00E2DAA0. Records up to 8 keys whose start passes
    /// `window` (0x00E25F70). Returns warnings logged (index >= 64).
    pub fn gather_hits(&mut self, mask: u32, mut window: impl FnMut(f32) -> bool) -> u32 {
        self.hit_mask_3c = 0;
        self.hits_18.clear();
        if !self.present_14 {
            return 0;
        }
        let mut warns = 0;
        for i in 0..self.keys.len() {
            if i >= MAX_KEYS {
                warns += 1;
                continue;
            }
            let k = self.keys[i];
            if k.flags & KEY_DISABLED == 0 && k.mask & mask != 0 && window(k.start) {
                if self.hits_18.len() > 7 {
                    break;
                }
                self.hit_mask_3c |= Self::bit(i);
                self.keys[i].index = i as i16;
                self.hits_18.push(i);
            }
        }
        warns
    }

    /// Original: 0x00E2DBC0. Keys active at `t` (not already hit, enabled,
    /// non-empty span), then the gathered hits, up to `cap` indices.
    pub fn active_at(&mut self, t: f32, mask: u32, cap: usize) -> Vec<usize> {
        let mut out = Vec::new();
        if !self.present_14 {
            return out;
        }
        for i in 0..self.keys.len().min(MAX_KEYS) {
            let k = self.keys[i];
            if self.hit_mask_3c & Self::bit(i) == 0
                && k.flags & KEY_DISABLED == 0
                && k.mask & mask != 0
                && k.end != k.start
                && in_span(&k, t)
            {
                if out.len() >= cap {
                    break;
                }
                self.keys[i].index = i as i16;
                out.push(i);
            }
        }
        for &h in &self.hits_18 {
            if out.len() >= cap {
                break;
            }
            out.push(h);
        }
        out
    }

    /// Original: 0x00E2DCC0. ORs both values of every enabled one-shot key
    /// (flag bit 0) whose start passes `window` into `acc_18`.
    pub fn accumulate_triggers(&mut self, mask: u32, mut window: impl FnMut(f32) -> bool) {
        let mut acc = [0u32; 2];
        if self.present_14 {
            for k in self.keys.iter_mut() {
                k.hit = false;
                if k.flags & KEY_DISABLED == 0 && k.mask & mask != 0 && k.flags & 1 != 0 && window(k.start) {
                    acc[0] |= k.vals[0];
                    acc[1] |= k.vals[1];
                    k.hit = true;
                }
            }
        }
        self.acc_18 = acc;
    }

    /// Original: 0x00E2DD80. OR of value `which` over held keys (flag bit 0
    /// clear) spanning `t`, plus the cached trigger value.
    pub fn held_value(&self, which: usize, t: f32, mask: u32) -> u32 {
        if !self.present_14 {
            return 0;
        }
        let acc = self
            .keys
            .iter()
            .filter(|k| k.flags & 1 == 0 && k.mask & mask != 0 && in_span(k, t))
            .fold(0, |a, k| a | k.vals[which]);
        self.acc_18[which] | acc
    }

    /// Original: 0x00E2E0F0. Value 0 of the first key spanning `t`.
    pub fn first_value_at(&self, t: f32, mask: u32) -> Option<u32> {
        if !self.present_14 {
            return None;
        }
        self.keys.iter().find(|k| k.mask & mask != 0 && in_span(k, t)).map(|k| k.vals[0])
    }

    /// Original: 0x00E2E010. Calls `fire` (0x00932F40 with the context's
    /// first word and the key payload at `+0xC`) for every enabled key whose
    /// start passes `window`. Here `flags` is the word at `+8`.
    pub fn fire_passed(&self, mask: u32, mut window: impl FnMut(f32) -> bool, mut fire: impl FnMut(usize)) {
        if !self.present_14 {
            return;
        }
        for (i, k) in self.keys.iter().enumerate() {
            if k.flags & KEY_DISABLED == 0 && k.mask & mask != 0 && window(k.start) {
                fire(i);
            }
        }
    }

    /// Original: 0x00E2E1C0. Range keys: when `from != to`, every enabled
    /// key whose interval `[start, start + dur/60]` overlaps (0x00E260C0) is
    /// handed to `apply` (0x00E263A0) with `from`. `dur` is the short at
    /// `+0xA`, kept in `vals[1]`.
    pub fn fire_ranges(
        &self,
        mask: u32,
        from: f32,
        to: f32,
        mut overlap: impl FnMut(f32, f32, f32, f32) -> bool,
        mut apply: impl FnMut(usize, f32),
    ) {
        if !self.present_14 || to == from {
            return;
        }
        for (i, k) in self.keys.iter().enumerate() {
            let end = k.start + (k.vals[1] as i16) as f32 / 60.0;
            if k.flags & KEY_DISABLED == 0 && k.mask & mask != 0 && overlap(k.start, end, from, to) {
                apply(i, from);
            }
        }
    }
}

/// Original: 0x00E2DFA0. Four bone visibility ops: op 1 sets and op 2
/// clears bit 0 of `+0x38` on bone `idx` (table `+0x320`, stride 0x70,
/// count short `+0x324`); out-of-range bones are ignored.
pub fn apply_bone_ops(ops: &[u8; 4], bones_idx: &[i32; 4], bone_flags: &mut [u32]) {
    for (op, &idx) in ops.iter().zip(bones_idx) {
        if idx < 0 || idx as usize >= bone_flags.len() {
            continue;
        }
        match op {
            1 => bone_flags[idx as usize] |= 1,
            2 => bone_flags[idx as usize] &= !1,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(start: f32, end: f32, flags: u32, v: u32) -> EventKey {
        EventKey { mask: 1, start, end, flags, vals: [v, v << 1], ..Default::default() }
    }

    #[test]
    fn frames_plain_and_snapped() {
        assert_eq!(seconds_to_frames(0.5, false), 30.0);
        assert_eq!(seconds_to_frames(0.5, true), 30.0);
        assert_eq!(seconds_to_frames(0.51, true), 30.0);
    }

    #[test]
    fn held_and_triggers() {
        let mut t = EventTable { present_14: true, ..Default::default() };
        t.keys = vec![key(0.0, 10.0, 0, 1), key(5.0, 6.0, 1, 4), key(2.0, 3.0, KEY_DISABLED, 8)];
        t.accumulate_triggers(1, |s| s == 5.0);
        assert_eq!(t.acc_18, [4, 8]);
        assert_eq!(t.held_value(0, 1.0, 1), 5);
        assert_eq!(t.first_value_at(5.5, 1), Some(1));
        assert_eq!(t.first_value_at(11.0, 1), None);
    }

    #[test]
    fn gather_caps_at_eight() {
        let mut t = EventTable { present_14: true, ..Default::default() };
        t.keys = (0..12).map(|i| key(i as f32, i as f32 + 1.0, 0, 0)).collect();
        t.gather_hits(1, |_| true);
        assert_eq!(t.hits_18.len(), 8);
        let act = t.active_at(9.5, 1, 16);
        assert_eq!(act, vec![9, 0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn bone_ops() {
        let mut f = [0u32, 1, 0];
        apply_bone_ops(&[1, 2, 1, 0], &[0, 1, 9, 2], &mut f);
        assert_eq!(f, [1, 0, 0]);
    }
}
