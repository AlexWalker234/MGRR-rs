//! Game control flags and the control-request work (`0x009360C0`..
//! `0x009398E0`, "Blade engine: Game control flags"): the player-control
//! lock sets written into the global flag words `DAT_01BEA090` /
//! `DAT_01BEA094` (and bit 18 of `DAT_01BEA060`), the 16-entry request list,
//! the six record tables and the end of a request.
//!
//! The owners of the request work (the game over `0x00C29A50`, `0x00593860`,
//! `0x009AF8A0`, `0x009B4730`) are not in the port; [`GameFlags`] holds the
//! three words so the callers can share them once they are.

/// The global flag words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameFlags {
    /// `DAT_01BEA060`.
    pub g060: u32,
    /// `DAT_01BEA090`.
    pub g090: u32,
    /// `DAT_01BEA094`.
    pub g094: u32,
}

/// `DAT_01BEA094` bit 30, taken by lock sets A, C and E.
pub const LOCK_094: u32 = 0x4000_0000;
/// `DAT_01BEA094` bit 20 (`0x00937A90`).
pub const BIT20_094: u32 = 0x0010_0000;
/// `DAT_01BEA060` bit 18, cleared at the end of every request but kinds 4 / 5.
pub const BIT18_060: u32 = 0x0004_0000;

/// A lock set: `DAT_01BEA090` bits and whether it takes [`LOCK_094`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockSet {
    pub g090: u32,
    pub g094: bool,
}

/// Original: 0x009378B0 (lock set A).
pub const LOCK_A: LockSet = LockSet { g090: 0x4080_C400, g094: true };
/// Original: 0x00937920 (lock set B).
pub const LOCK_B: LockSet = LockSet { g090: 0x4180_C400, g094: false };
/// Original: 0x00937980 (lock set C).
pub const LOCK_C: LockSet = LockSet { g090: 0x4080_4400, g094: true };
/// Original: 0x009379E0 (lock set D).
pub const LOCK_D: LockSet = LockSet { g090: 0x0180_C400, g094: false };
/// Original: 0x00937A30 (lock set E).
pub const LOCK_E: LockSet = LockSet { g090: 0x0080_C400, g094: true };

impl GameFlags {
    /// Original: 0x009378B0 / 0x00937920 / 0x00937980 / 0x009379E0 /
    /// 0x00937A30 (a lock set on or off).
    pub fn lock(&mut self, set: LockSet, on: bool) {
        if on {
            self.g090 |= set.g090;
            if set.g094 {
                self.g094 |= LOCK_094;
            }
        } else {
            self.g090 &= !set.g090;
            if set.g094 {
                self.g094 &= !LOCK_094;
            }
        }
    }

    /// Original: 0x00937A90: bit 20 off for `on` = false; on unless the
    /// current request's records list one of kind 5.
    pub fn set_bit20(&mut self, on: bool, record_kinds: &[u32]) {
        if !on {
            self.g094 &= !BIT20_094;
        } else if !record_kinds.contains(&5) {
            self.g094 |= BIT20_094;
        }
    }

    /// Original: 0x009398E0 (end of the current request, flag part): clears
    /// what the request's `kind` took.
    pub fn end_request(&mut self, kind: u32) {
        if kind != 4 && kind != 5 {
            self.g060 &= !BIT18_060;
        }
        let bit20 = |f: &mut GameFlags| f.g094 &= !BIT20_094;
        match kind {
            10 | 0x32 | 0x14 | 0x3C => self.lock(LOCK_A, false),
            11 | 0x33 | 0x15 | 0x3D => self.lock(LOCK_B, false),
            12 | 0x34 | 0x16 | 0x3E => self.lock(LOCK_C, false),
            0x17 | 0x3F => self.lock(LOCK_D, false),
            0x18 => {
                self.g094 &= !LOCK_094;
                self.g090 &= !LOCK_D.g090;
            }
            2 => bit20(self),
            0x1E | 0x46 => {
                bit20(self);
                self.lock(LOCK_A, false);
            }
            0x1F | 0x47 => {
                bit20(self);
                self.lock(LOCK_B, false);
            }
            0x20 | 0x48 => {
                bit20(self);
                self.lock(LOCK_C, false);
            }
            0x21 => {
                bit20(self);
                self.lock(LOCK_D, false);
            }
            0x22 => {
                self.lock(LOCK_E, false);
                self.lock(LOCK_D, false);
            }
            5 => self.lock(LOCK_E, false),
            _ => {}
        }
    }
}

/// One entry of the request list (object id `+0x10`, three words).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ControlRequest {
    pub object: u32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

/// The 16-entry request list (`+0x00`..`+0xFF`, count `+0x100`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestList(pub Vec<ControlRequest>);

/// `+0x100` limit.
pub const REQUESTS_MAX: usize = 16;

impl RequestList {
    /// Original: 0x00936BC0 (is the request listed; objects compared by id).
    pub fn contains(&self, r: &ControlRequest) -> bool {
        self.0.contains(r)
    }

    /// Original: 0x00937770 (add, max 16, no duplicates).
    pub fn add(&mut self, r: ControlRequest) -> bool {
        if self.0.len() >= REQUESTS_MAX || self.contains(&r) {
            return false;
        }
        self.0.push(r);
        true
    }
}

/// One 0x24-byte record (`+0x04` kind, `+0x10` id).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ControlRecord {
    pub kind: u32,
    pub id: u32,
}

/// The six record tables (`+0x00` header, `+0x18` table, `+0x30` data).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordTables(pub [Option<Vec<ControlRecord>>; 6]);

impl RecordTables {
    /// Original: 0x00937370 (find a record by id over the six tables):
    /// (table, index).
    pub fn find(&self, id: u32) -> Option<(usize, usize)> {
        self.0.iter().enumerate().find_map(|(t, recs)| {
            recs.as_ref().and_then(|r| r.iter().position(|x| x.id == id)).map(|i| (t, i))
        })
    }

    /// Original: 0x009373D0 (a record of table `table`, or of the table
    /// holding record `by` when `+0x48` is 0).
    pub fn record(&self, table: usize, index: usize) -> Option<&ControlRecord> {
        self.0.get(table)?.as_ref()?.get(index)
    }
}

/// Original: 0x009360C0 (append to a fixed array; the first slot when full).
pub fn fixed_push<T: Copy>(buf: &mut Vec<T>, cap: usize, v: T) -> usize {
    if buf.len() >= cap {
        return 0;
    }
    buf.push(v);
    buf.len() - 1
}

/// Original: 0x00938050 (is `id` in the list `+4` / count `+8`, else the
/// owner's query, vfunc +8).
pub fn id_listed(ids: &[u32], id: u32, ask: impl FnOnce(u32) -> bool) -> bool {
    ids.contains(&id) || ask(id)
}

/// The request work's own state (`0x00937530` reset, `0x00936750`,
/// `0x009367E0`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlWork {
    /// `+0x40`, mirrored into `DAT_0188DD78` (`DAT_0188DD7C` for the second
    /// instance, `+0x14` set).
    pub mode: u8,
    pub second: bool,
    /// `+0x3BC`: set by the game over.
    pub game_over: bool,
    /// `+0x48` / `+0x4C`: the ended request's record id and kind.
    pub last_id: u32,
    pub last_kind: u32,
    /// `+0x39C`: 1.0 after a reset.
    pub scale: f32,
    pub requests: RequestList,
}

impl ControlWork {
    /// Original: 0x00936750 (`+0x40` and its global mirror).
    pub fn set_mode(&mut self, m: u8, mirror: &mut [u32; 2]) {
        self.mode = m;
        mirror[self.second as usize] = m as u32;
    }

    /// Original: 0x009367E0 (`+0x3BC` = 1, the game over).
    pub fn mark_game_over(&mut self) {
        self.game_over = true;
    }

    /// Original: 0x00937530 (work reset, the fields; the loop sound `+0x3C`
    /// stop, `0x00CAE000` / `0x00CAE0A0` and `0x009846C0` / `0x00984A00` are
    /// the caller's).
    pub fn reset(&mut self, mirror: &mut [u32; 2]) {
        self.mode = 0;
        mirror[self.second as usize] = 0;
        self.scale = 1.0;
    }

    /// Original: 0x009398E0 (end of the current request `rec`): flags, the
    /// record kept in `+0x48` / `+0x4C`, the reset and the list cleared.
    pub fn end_request(&mut self, rec: Option<ControlRecord>, flags: &mut GameFlags, mirror: &mut [u32; 2]) {
        if let Some(r) = rec {
            flags.end_request(r.kind);
            self.last_id = r.id;
            self.last_kind = r.kind;
        }
        self.reset(mirror);
        self.requests.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_sets_round_trip() {
        let mut f = GameFlags::default();
        f.lock(LOCK_A, true);
        assert_eq!((f.g090, f.g094), (0x4080_C400, LOCK_094));
        f.lock(LOCK_A, false);
        assert_eq!(f, GameFlags::default());
        f.g060 = BIT18_060;
        f.lock(LOCK_B, true);
        f.g094 |= BIT20_094;
        f.end_request(0x1F);
        assert_eq!(f, GameFlags::default());
        f.g060 = BIT18_060;
        f.end_request(5);
        assert_eq!(f.g060, BIT18_060);
    }

    #[test]
    fn requests_and_records() {
        let mut l = RequestList::default();
        let r = ControlRequest { object: 1, a: 2, b: 3, c: 4 };
        assert!(l.add(r) && !l.add(r));
        for i in 0..20 {
            l.add(ControlRequest { object: 10 + i, ..r });
        }
        assert_eq!(l.0.len(), REQUESTS_MAX);
        let mut t = RecordTables::default();
        t.0[2] = Some(vec![ControlRecord { kind: 5, id: 7 }]);
        assert_eq!(t.find(7), Some((2, 0)));
        let mut f = GameFlags::default();
        f.set_bit20(true, &[5]);
        assert_eq!(f.g094, 0);
        let mut v = vec![];
        assert_eq!(fixed_push(&mut v, 1, 3), 0);
        assert_eq!(fixed_push(&mut v, 1, 4), 0);
    }
}
