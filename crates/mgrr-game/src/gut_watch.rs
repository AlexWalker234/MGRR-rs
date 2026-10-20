//! The object watch lists and record table of the `0x0095C6A0`..`0x0095F380`
//! range ("Blade engine: Other functions in these ranges"): two lists of
//! (handle, timer, flag) entries at `+0x1B4` / `+0x1C0` that watch the gut
//! objects (ids 0x40501, 0x40520), the 0x40-byte (two keys, two vectors)
//! table at `+0x864` the listeners of kind 0x13 keep, and the count of a few
//! object ids into `+0x34`. The owning manager (`DAT_01B37560`) is not in
//! the port; callers hold a [`WatchLists`] and pass the world's handles.

use bevy::math::Vec4;

/// The gut objects watched by `0x0095F140` / `0x0095F260`.
pub const GUT_IDS: [u32; 2] = [0x40501, 0x40520];
/// `0x0095F380`: the ids counted into `+0x34`.
pub const COUNTED_IDS: [u32; 4] = [0x2C300, 0x2C330, 0x21010, 0x2C310];
/// `0x0095E530`: frames after which a watched object trips the list.
pub const WATCH_LIMIT: f32 = 1500.0;
/// `0x0095EA40`: listener kind that keeps the record table.
pub const LISTENER_KIND: u32 = 0x13;

/// One 12-byte entry (`+0` handle, `+4` timer, `+8` flag).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WatchEntry {
    pub handle: u64,
    pub timer: f32,
    pub hold: bool,
}

/// A watch list with its fixed capacity.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchList {
    pub entries: Vec<WatchEntry>,
    pub cap: usize,
}

impl WatchList {
    pub fn new(cap: usize) -> Self {
        WatchList { entries: Vec::new(), cap }
    }

    /// Original: 0x0095E440 / 0x0095E690 (add a handle unless listed; the
    /// timer starts at 0 — Ghidra shows −1 overwritten by 0 before the
    /// store).
    pub fn add(&mut self, handle: u64) {
        if self.entries.iter().any(|e| e.handle == handle) || self.entries.len() >= self.cap {
            return;
        }
        self.entries.push(WatchEntry { handle, timer: 0.0, hold: false });
    }

    /// Original: 0x0095DF90 / 0x0095E0D0 (erase entry `i`, the rest moved
    /// down); returns the index of the next entry.
    pub fn erase(&mut self, i: usize) -> usize {
        if i < self.entries.len() {
            self.entries.remove(i);
        }
        i
    }

    /// Original: 0x0095E530 / 0x0095E780 (step): dead handles dropped, each
    /// live entry without its flag counts up by `world_rate`; false once one
    /// reached [`WATCH_LIMIT`] frames.
    pub fn step(&mut self, world_rate: f32, alive: impl Fn(u64) -> bool) -> bool {
        let mut ok = true;
        let mut i = 0;
        while i < self.entries.len() {
            if !alive(self.entries[i].handle) {
                i = self.erase(i);
                continue;
            }
            let e = &mut self.entries[i];
            if !e.hold {
                e.timer += world_rate;
                if WATCH_LIMIT <= e.timer {
                    ok = false;
                }
            }
            i += 1;
        }
        ok
    }

    /// Original: 0x0095F140 / 0x0095F260 (watch every gut object): `objects`
    /// lists (handle, id) of the world; true when any gut object exists.
    pub fn watch_guts(&mut self, objects: &[(u64, u32)]) -> bool {
        let mut any = false;
        for id in GUT_IDS {
            for &(h, _) in objects.iter().filter(|o| o.1 == id) {
                self.add(h);
                any = true;
            }
        }
        any
    }
}

/// One 0x40-byte record (two keys, two vectors).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KeyedRecord {
    pub a: u32,
    pub b: u32,
    pub p: Vec4,
    pub q: Vec4,
}

/// Original: 0x0095E1B0 (append a record to a fixed array; false when full).
pub fn push_record(table: &mut Vec<KeyedRecord>, cap: usize, r: KeyedRecord) -> bool {
    if table.len() >= cap {
        return false;
    }
    table.push(r);
    true
}

/// Original: 0x0095E950 (store a record, replacing the one with the same
/// (a, b)). Always 1 in the exe.
pub fn store_record(table: &mut Vec<KeyedRecord>, cap: usize, r: KeyedRecord) -> bool {
    if let Some(e) = table.iter_mut().find(|e| e.a == r.a && e.b == r.b) {
        *e = r;
    } else {
        push_record(table, cap, r);
    }
    true
}

/// Original: 0x0095EA40 / 0x0095F000 (forward a record to the three
/// listeners of kind 0x13, the latter only while the manager is active).
pub fn forward_record(active: bool, listeners: &mut [(u32, Vec<KeyedRecord>); 3], cap: usize, r: KeyedRecord) -> bool {
    if !active {
        return false;
    }
    let mut ok = true;
    for (kind, t) in listeners.iter_mut() {
        if *kind == LISTENER_KIND {
            ok &= store_record(t, cap, r);
        }
    }
    ok
}

/// Original: 0x0095F380 (the count of [`COUNTED_IDS`] among the first 128
/// entities, `0x00C50000`).
pub fn count_ids(ids: &[u32]) -> u32 {
    ids.iter().take(128).filter(|i| COUNTED_IDS.contains(i)).count() as u32
}

/// Whether the player's energy is empty: the current player
/// (`0x00C13920` vfunc `+0x28(-1)`, resolved by `0x00A7C8A0`) cast to
/// `DAT_01BE9DB8` (Raiden), then `Pl0000_energyEmpty` (`0x00BDA140`). No
/// player, an unresolved handle or another class give `false`. The two
/// addresses are identical copies.
/// Original: 0x0095CAC0 / 0x0095CC20
pub fn player_energy_empty(raiden: Option<&crate::player::blade::Energy>) -> bool {
    raiden.is_some_and(|e| e.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch() {
        let mut w = WatchList::new(4);
        assert!(w.watch_guts(&[(1, 0x40501), (2, 0x40520), (3, 7)]));
        w.add(1);
        assert_eq!(w.entries.len(), 2);
        assert!(w.step(1000.0, |_| true));
        assert!(!w.step(500.0, |h| h == 1));
        assert_eq!(w.entries.len(), 1);
        assert_eq!(count_ids(&[0x2C300, 0x21010, 5]), 2);
    }

    #[test]
    fn energy_empty() {
        let e = crate::player::blade::Energy::new(false, &Default::default(), 0);
        assert!(!player_energy_empty(None));
        assert_eq!(player_energy_empty(Some(&e)), e.is_empty());
    }

    #[test]
    fn records() {
        let mut t = vec![];
        let r = KeyedRecord { a: 1, b: 2, ..Default::default() };
        store_record(&mut t, 2, r);
        store_record(&mut t, 2, KeyedRecord { p: Vec4::ONE, ..r });
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].p, Vec4::ONE);
        let mut ls = [(0x13, vec![]), (0, vec![]), (0x13, vec![])];
        assert!(forward_record(true, &mut ls, 4, r));
        assert_eq!((ls[0].1.len(), ls[1].1.len()), (1, 0));
    }
}
