//! The game work set slots (`0x00C9E380`..`0x00CA36D0`): 16 slots of
//! `0x660` bytes each, every slot with 16 entries of `0x40` bytes at
//! `+0x70`, plus 16 records of `0x24` bytes at `+0x6640`.
//!
//! Offsets below are from the owner plus `i * 0x660` for slot `i` (and
//! `j * 0x40` for entry `j`). The entity lookups (`0x00A81330`,
//! `0x00A7C8A0`) are the caller's: the partial ports take them as closures.

/// Slots and entries per slot.
pub const SLOTS: usize = 16;

/// One entry (`+0x70 + j * 0x40`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotEntry {
    /// `+0x74`: the id the entry answers to.
    pub id: i32,
    /// `+0x78`: the entity handle, cleared by [`SetSlots::release`].
    pub handle: u32,
    /// `+0xA4`: set by [`SetSlots::mark_done`].
    pub done: u32,
}

/// One slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetSlot {
    /// Byte `+0x40`.
    pub active: bool,
    /// `+0x50`.
    pub total: i32,
    /// `+0x58`.
    pub used: i32,
    /// `+0x64`.
    pub base: i32,
    pub entries: [SlotEntry; SLOTS],
    /// `+0x660`: the slot state (1 is spawned).
    pub state: i32,
    /// `+0x674` / `+0x678`.
    pub count: i32,
    pub limit: i32,
}

/// A `0x24`-byte record at `+0x6640` (byte 0 is the in-use flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotRecord {
    pub in_use: bool,
    pub words: [u32; 8],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetSlots {
    pub slots: [SetSlot; SLOTS],
    pub records: [SlotRecord; SLOTS],
}

fn idx(i: i32) -> Option<usize> {
    (0..SLOTS as i32).contains(&i).then_some(i as usize)
}

impl SetSlots {
    /// `+0x50` of slot `i` when it is active, else 0.
    ///
    /// Original: 0x00C9E380
    pub fn total(&self, i: u32) -> i32 {
        match self.slots.get(i as usize) {
            Some(s) if s.active => s.total,
            _ => 0,
        }
    }

    /// The sum over the slots of `+0x64`, plus `+0x50 - +0x58` for active
    /// slots whose count has reached the limit.
    ///
    /// Original: 0x00C9E690
    pub fn remaining(&self) -> i32 {
        self.slots.iter().fold(0i32, |acc, s| {
            let v = if s.count < s.limit || !s.active {
                s.base
            } else {
                s.total.wrapping_sub(s.used).wrapping_add(s.base)
            };
            acc.wrapping_add(v)
        })
    }

    /// The entity of entry `j` of slot `i` (0 when either is out of range).
    ///
    /// Original: 0x00C9E8B0 (the entity lookup is the caller's)
    pub fn entity<E>(&self, i: u32, j: u32, lookup: impl FnOnce(u32, u32) -> Option<E>) -> Option<E> {
        if (i as usize) < SLOTS && (j as usize) < SLOTS {
            lookup(i, j)
        } else {
            None
        }
    }

    /// The entity of slot `i` when its state is 1.
    ///
    /// Original: 0x00C9EA70 (the entity lookup is the caller's)
    pub fn spawned<E>(&self, i: i32, lookup: impl FnOnce(usize) -> Option<E>) -> Option<E> {
        let i = idx(i)?;
        (self.slots[i].state == 1).then(|| lookup(i)).flatten()
    }

    /// Releases entry `j` of slot `i` from `ent`: the caller detaches the
    /// entity (`0x00A7C7F0` / `0x00A7C960`) when this returns true, and the
    /// entry handle is cleared.
    ///
    /// Original: 0x00C9EAB0 (the detach is the caller's)
    pub fn release(&mut self, i: i32, j: i32, ent: u32) -> bool {
        let (Some(i), Some(j)) = (idx(i), idx(j)) else { return false };
        if ent == 0 {
            return false;
        }
        self.slots[i].entries[j].handle = 0;
        true
    }

    /// Record `i` when it is in use.
    ///
    /// Original: 0x00C9EB80
    pub fn record(&self, i: u32) -> Option<&SlotRecord> {
        self.records.get(i as usize).filter(|r| r.in_use)
    }

    /// `+0xA4` of entry `j` of slot `i` when its id is `id`, else 0.
    ///
    /// Original: 0x00C9EFC0
    pub fn done(&self, i: i32, j: i32, id: i32) -> u32 {
        match (idx(i), idx(j)) {
            (Some(i), Some(j)) if self.slots[i].entries[j].id == id => self.slots[i].entries[j].done,
            _ => 0,
        }
    }

    /// Sets `+0xA4` of entry `j` of slot `i` when its id is `id` (logs
    /// `0x016B1C0C` when it was already set).
    ///
    /// Original: 0x00C9F000
    pub fn mark_done(&mut self, i: i32, j: i32, id: i32) {
        let (Some(i), Some(j)) = (idx(i), idx(j)) else { return };
        let e = &mut self.slots[i].entries[j];
        if e.id == id {
            if e.done != 0 {
                bevy::log::debug!("set slots: entry {} / {} already done", i, j);
            }
            e.done = 1;
        }
    }
}

/// The `k`-th of 16 lookups for slot `i` whose entity info `+0x4B0` is
/// `id`: `lookup(u)` gives the entity and its info `+0x4B0` (`None` for the
/// info when `0x00A7C8A0` finds none). Only `u == k` can match.
///
/// Original: 0x00CA12C0 (the entity lookups are the caller's)
pub fn find_by_info<E>(i: u32, id: i32, k: u32, mut lookup: impl FnMut(u32) -> Option<(E, Option<i32>)>) -> Option<E> {
    if i as usize >= SLOTS {
        return None;
    }
    for u in 0..SLOTS as u32 {
        if let Some((e, info)) = lookup(u) {
            if info == Some(id) && k == u {
                return Some(e);
            }
        }
    }
    None
}

/// A visitor `0x00CA36D0` walks (`[1]` / `[2]` are its flag and cleared word).
pub struct SlotVisitor<'a, E> {
    pub flag: u32,
    pub cleared: u32,
    /// The vtable `+8` callback.
    pub visit: &'a mut dyn FnMut(&E),
}

/// Visits each slot's entity and each of its 16 entries' entities, and
/// counts the entries visited. `None` visitor: 0.
///
/// Original: 0x00CA36D0 (the entity lookups are the caller's)
pub fn visit_all<E>(
    v: Option<&mut SlotVisitor<'_, E>>,
    mut slot: impl FnMut(usize) -> Option<E>,
    mut entry: impl FnMut(usize, usize) -> Option<E>,
) -> u32 {
    let Some(v) = v else { return 0 };
    if v.flag != 0 {
        v.cleared = 0;
    }
    let mut n = 0;
    for i in 0..SLOTS {
        if let Some(e) = slot(i) {
            (v.visit)(&e);
        }
        for j in 0..SLOTS {
            if let Some(e) = entry(i, j) {
                (v.visit)(&e);
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_and_remaining() {
        let mut s = SetSlots::default();
        s.slots[0] = SetSlot { active: true, total: 10, used: 3, base: 2, count: 5, limit: 5, ..Default::default() };
        s.slots[1] = SetSlot { active: true, total: 10, used: 3, base: 1, count: 4, limit: 5, ..Default::default() };
        assert_eq!(s.total(0), 10);
        assert_eq!(s.total(16), 0);
        assert_eq!(s.remaining(), 7 + 2 + 1);
    }

    #[test]
    fn entries() {
        let mut s = SetSlots::default();
        s.slots[2].entries[3] = SlotEntry { id: 7, handle: 9, done: 0 };
        s.mark_done(2, 3, 8);
        assert_eq!(s.done(2, 3, 7), 0);
        s.mark_done(2, 3, 7);
        assert_eq!(s.done(2, 3, 7), 1);
        assert_eq!(s.done(2, 3, 8), 0);
        assert!(!s.release(2, 3, 0));
        assert!(s.release(2, 3, 1));
        assert_eq!(s.slots[2].entries[3].handle, 0);
        assert!(s.record(1).is_none());
        s.records[1].in_use = true;
        assert!(s.record(1).is_some());
        s.slots[4].state = 1;
        assert_eq!(s.spawned(4, |i| Some(i)), Some(4));
        assert_eq!(s.spawned(5, |i| Some(i)), None);
    }

    #[test]
    fn lookups() {
        assert_eq!(find_by_info(0, 5, 3, |u| Some((u, Some(5)))), Some(3));
        assert_eq!(find_by_info(0, 5, 3, |u| Some((u, Some(4)))), None);
        assert_eq!(find_by_info(16, 5, 3, |u| Some((u, Some(5)))), None);
        let mut seen = 0;
        let mut f = |_: &u32| seen += 1;
        let mut v = SlotVisitor { flag: 1, cleared: 5, visit: &mut f };
        let n = visit_all(Some(&mut v), |i| (i == 0).then_some(0), |i, j| (i == j).then_some(1));
        assert_eq!(n, 16);
        assert_eq!(v.cleared, 0);
        drop(v);
        assert_eq!(seen, 17);
    }
}
