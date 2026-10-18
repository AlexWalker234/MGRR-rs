//! EffectResourceManager pack bookkeeping (0x00F49xxx-0x00F4BExx).
//!
//! Pure ports of the pack-name builders, the event-id split, the use/unuse
//! counters and the reference-count / release state machines.  Engine calls
//! (event start/stop, release callbacks, pool frees) come back as values in
//! the returned action lists; the lock (0xEAABC0 / 0xEAAC50) is `&mut self`.

/// Id meaning "no pack" (written to `+8` when a record is released).
pub const PACK_NONE: u32 = 0xFFF;
/// Id that the release paths ignore entirely.
pub const PACK_IGNORED: i32 = 0xFFE;
/// Number of fixed packs (CORE / DEBUG / EDIT / ...), stride 0x54.
pub const FIXED_PACKS: usize = 4;

const HEX: &[u8; 16] = b"0123456789abcdef";

fn hex_digits(v: u32, n: u32) -> String {
    (0..n)
        .rev()
        .map(|i| HEX[((v >> (4 * i)) & 0xF) as usize] as char)
        .collect()
}

/// Event-id kind and numbers (the out-struct of 0xF4A3F0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventNo {
    /// `(id >> 16) & 0xF`: 0 plain, 1 room event, 2 phase event.
    pub kind: u32,
    /// `id & 0xFFFF`.
    pub no: u32,
    /// Room number (kind 1) or phase number (kind 2) from the engine;
    /// untouched (0 here) for other kinds.
    pub scope: u32,
}

/// Original: 0x00F4A3F0 (split an event id). `room` / `phase` are the
/// results of the engine calls 0x932710 / 0x932720.
pub fn split_event_id(id: u32, room: u32, phase: u32) -> Option<EventNo> {
    if id.wrapping_add(0xE000_0000) >= 0x10_0000 {
        return None;
    }
    let kind = (id >> 16) & 0xF;
    let scope = match kind {
        1 => room,
        2 => phase,
        _ => 0,
    };
    Some(EventNo { kind, no: id & 0xFFFF, scope })
}

/// Original: 0x00F49E10 (GetNameFromEventNo). `None` for kinds the exe
/// writes nothing for (3..=15).  The size asserts only log; the name is
/// still built, so `size` is not needed here.
pub fn event_name(kind: u32, no: u32, scope: u32) -> Option<String> {
    match kind {
        0 => Some(format!("EV{}", hex_digits(no, 4))),
        1 => Some(format!("R{}EV{}", hex_digits(scope, 3), hex_digits(no, 4))),
        2 => Some(format!("P{}EV{}", hex_digits(scope, 3), hex_digits(no, 4))),
        _ => None,
    }
}

/// Original: 0x00F4A7A0 (GetNameFromEffId). `size` is the destination
/// size; for a fixed pack whose name does not fit, Fw::StringCopy logs and
/// leaves the destination untouched (modelled as an empty name).  `fixed`
/// are the four names at DAT_018D7270; `fallback` is 0x9F8EA0; `room` /
/// `phase` feed the event builder.  `None` means nothing matched.
pub fn name_from_eff_id(
    id: u32,
    size: usize,
    fixed: &[&str; FIXED_PACKS],
    room: u32,
    phase: u32,
    fallback: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if id < 4 {
        let s = fixed[id as usize];
        return Some(if size <= s.len() { String::new() } else { s.to_string() });
    }
    if id.wrapping_sub(0x1000) < 0x1000 && size > 4 {
        return Some(format!("r{}", hex_digits(id & 0xFFF, 3)));
    }
    if id.wrapping_sub(0x2000) < 0x1000 && size > 4 {
        return Some(format!("p{}", hex_digits(id & 0xFFF, 3)));
    }
    if let Some(ev) = split_event_id(id, room, phase) {
        if let Some(n) = event_name(ev.kind, ev.no, ev.scope) {
            return Some(n);
        }
    }
    fallback()
}

/// File handles of one event pack (record `+8..`), as returned by the
/// engine file lookup (0 = not found).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventFiles {
    /// `+0x08` `efXXXX.wmb`
    pub wmb: u32,
    /// `+0x0C` `efXXXX.wta`
    pub wta: u32,
    /// `+0x10` `efXXXX.wtp`, else `efXXXX.wtb`
    pub wtp: u32,
    /// `+0x14` `efXXXX_param.bxm`
    pub param: u32,
    /// `+0x18..` `efXXXX_<mot>.mot`, one per motion-name table entry
    pub mot: Vec<u32>,
}

/// Original: 0x00F49AB0 (look up the files of effect pack `pack`).
/// `lookup(device, name)` is 0xDE3D80; `mot_names` is the 8-byte-stride
/// name table at DAT_018D7170 (the exe walks 32 entries).
pub fn resolve_event_files(
    pack: u32,
    mot_names: &[&str],
    mut lookup: impl FnMut(u32, &str) -> u32,
) -> EventFiles {
    let base = format!("ef{}", hex_digits(pack, 4));
    let wmb = lookup(0, &format!("{base}.wmb"));
    let wta = lookup(0, &format!("{base}.wta"));
    let mut wtp = lookup(1, &format!("{base}.wtp"));
    if wta == 0 || wtp == 0 {
        wtp = lookup(1, &format!("{base}.wtb"));
    }
    let param = lookup(0, &format!("{base}_param.bxm"));
    let mot = mot_names
        .iter()
        .map(|m| lookup(0, &format!("{base}_{m}.mot")))
        .collect();
    EventFiles { wmb, wta, wtp, param, mot }
}

/// Engine side effects requested by the counters / release paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackAction {
    /// 0xE9E9D0(id): start the event pack's event.
    EventStart(u32),
    /// 0xE9EA80(id): stop the event.
    EventStop(u32),
    /// 0x9E02A0(record): release callbacks run before the record is wiped.
    ReleaseCallbacks(u32),
    /// Free-list return of a texture resource (0x3C bytes, 0xF4ACE0).
    FreeTexture(u32),
    /// Free-list return of a model resource (0xB8 bytes, 0xF4AE70).
    FreeModel(u32),
    /// Record handed back to the 0x58-byte pool (0xF4C880).
    FreeRecord(u32),
}

/// One pack record (fixed stride 0x54 / pooled 0x58).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackRecord {
    /// `+0x00` pack data (set by 0xEC4720; checked by 0xF4C130)
    pub data: u32,
    /// `+0x04` pack data size (set by 0xEC4720; checked by 0xF4C130)
    pub size: u32,
    /// `+0x08` pack id (0xFFF = none)
    pub id: u32,
    /// `+0x2C` name, 16 bytes (empty = unloaded)
    pub name: String,
    /// `+0x3C` reference count
    pub refs: i32,
    /// `+0x40` user count
    pub users: i32,
    /// `+0x44` (cleared on release)
    pub f44: i32,
    /// `+0x48` (cleared on release)
    pub f48: u16,
    /// `+0x4C` texture resource chain
    pub textures: Vec<u32>,
    /// `+0x50` model resource chain
    pub models: Vec<u32>,
}

impl Default for PackRecord {
    fn default() -> Self {
        Self {
            data: 0,
            size: 0,
            id: PACK_NONE,
            name: String::new(),
            refs: 0,
            users: 0,
            f44: 0,
            f48: 0,
            textures: Vec::new(),
            models: Vec::new(),
        }
    }
}

fn is_event_id(id: u32) -> bool {
    id > 0xFFFF && id.wrapping_add(0xE000_0000) >= 0x10_0000 && id != 0xFFFF_FFFF
}

impl PackRecord {
    /// Original: 0x00F4A450 (add a user).  `event_alive` is 0xE9E810(id).
    /// First user of an event pack starts its event.
    pub fn use_pack(&mut self, event_alive: bool) -> Vec<PackAction> {
        let mut out = Vec::new();
        if self.users == 0 && is_event_id(self.id) && event_alive {
            out.push(PackAction::EventStart(self.id));
        }
        self.users += 1;
        out
    }

    /// Original: 0x00F4A4A0 (drop a user).  `Err(())` when the count was
    /// already 0 (the exe only logs the pack name).
    #[allow(clippy::result_unit_err)]
    pub fn unuse_pack(&mut self, event_alive: bool) -> Result<Vec<PackAction>, ()> {
        if self.users <= 0 {
            return Err(());
        }
        self.users -= 1;
        let mut out = Vec::new();
        if self.users == 0 && is_event_id(self.id) {
            out.push(PackAction::ReleaseCallbacks(self.id));
            if event_alive {
                out.push(PackAction::EventStop(self.id));
            }
        }
        Ok(out)
    }

    /// Original: 0x00F4ACE0 / 0x00F4AE70 (return both resource lists to
    /// their free lists; handles come back as actions).  The exe walks the
    /// chains and frees every node without writing the heads here; the Vec
    /// model empties them so a reload starts clean.
    pub fn free_lists(&mut self) -> Vec<PackAction> {
        let mut out: Vec<PackAction> = Vec::new();
        out.extend(self.textures.drain(..).map(PackAction::FreeTexture));
        out.extend(self.models.drain(..).map(PackAction::FreeModel));
        out
    }

    /// Common wipe of 0xF4B8F0 / 0xF4BC40 / 0xF4B4E0 / 0xF4BED0:
    /// `+0x3C/+0x40/+0x44/+0x48/+0x2C[0]` cleared, id = 0xFFF, free lists.
    /// The first action is the 0x9E02A0 release callback (the fixed-pack
    /// path 0xF4B8F0 does not run it; `release_fixed` drops it).
    pub fn wipe(&mut self) -> Vec<PackAction> {
        let mut out = vec![PackAction::ReleaseCallbacks(self.id)];
        self.refs = 0;
        self.users = 0;
        self.f44 = 0;
        self.f48 = 0;
        self.name.clear();
        self.id = PACK_NONE;
        out.extend(self.free_lists());
        out
    }
}

/// Result of a release request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReleaseOutcome {
    pub actions: Vec<PackAction>,
    /// The exe logged an error (unknown pack / bad count).
    pub error: bool,
    /// The pack was wiped (count reached zero).
    pub wiped: bool,
}

/// What 0xF4BE20 decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquireFixed {
    /// refs < 1: the caller must run the loader (0xF4B9A0).
    Load,
    /// refs incremented.
    Incremented,
    /// Not a fixed pack: the exe logs the name and returns.
    Invalid,
}

/// Pack manager state: fixed packs, sorted loaded table, alias table.
#[derive(Debug, Clone, Default)]
pub struct PackManager {
    /// DAT_01EE6550
    pub alive: bool,
    pub fixed: [PackRecord; FIXED_PACKS],
    /// Loaded packs sorted by id (DAT_018D72AC).
    pub loaded: Vec<PackRecord>,
    /// `(from, to)` pairs of DAT_01885E50 (terminator excluded).
    pub aliases: Vec<(i32, i32)>,
}

/// Which record a lookup found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackRef {
    Fixed(usize),
    Loaded(usize),
}

impl PackManager {
    fn remap(&self, id: i32) -> i32 {
        for &(from, to) in &self.aliases {
            if from == id {
                return to;
            }
        }
        id
    }

    fn loaded_index(&self, id: i32) -> Option<usize> {
        if id < 0 {
            return None;
        }
        self.loaded.binary_search_by(|r| r.id.cmp(&(id as u32))).ok()
    }

    /// Original: 0x00F4B0B0 (find a pack by id).  Ids below 4 are the
    /// fixed packs; negative ids index outside the array in the exe and
    /// are treated as not found here.
    pub fn find(&self, id: i32) -> Option<PackRef> {
        if id < 0 {
            return None;
        }
        if id < 4 {
            return Some(PackRef::Fixed(id as usize));
        }
        self.loaded_index(id).map(PackRef::Loaded)
    }

    fn rec(&mut self, r: PackRef) -> &mut PackRecord {
        match r {
            PackRef::Fixed(i) => &mut self.fixed[i],
            PackRef::Loaded(i) => &mut self.loaded[i],
        }
    }

    /// Original: 0x00F4B820 (use a pack under the lock).
    pub fn use_by_id(&mut self, id: i32, event_alive: bool) -> Vec<PackAction> {
        if !self.alive {
            return Vec::new();
        }
        match self.find(id) {
            Some(r) => self.rec(r).use_pack(event_alive),
            None => Vec::new(),
        }
    }

    /// Original: 0x00F4B860 (unuse a pack under the lock).
    pub fn unuse_by_id(&mut self, id: i32, event_alive: bool) -> Vec<PackAction> {
        if !self.alive {
            return Vec::new();
        }
        match self.find(id) {
            Some(r) => self.rec(r).unuse_pack(event_alive).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// Original: 0x00F4B8F0 (release a fixed pack, `idx < 4`).
    pub fn release_fixed(&mut self, idx: usize) -> ReleaseOutcome {
        let mut out = ReleaseOutcome::default();
        if idx >= FIXED_PACKS {
            return out;
        }
        let rec = &mut self.fixed[idx];
        if rec.refs <= 1 {
            out.error = rec.refs < 1;
            out.wiped = true;
            out.actions = rec.wipe().into_iter().skip(1).collect();
        } else {
            rec.refs -= 1;
        }
        out
    }

    /// Release body shared by 0xF4BC40 and 0xF4BED0 for an already
    /// remapped, non-0xFFE id: fixed dispatch, table removal and the pool
    /// return (0xF4C880).
    fn release_remapped(&mut self, id: i32) -> ReleaseOutcome {
        if (0..4).contains(&id) {
            return self.release_fixed(id as usize);
        }
        let mut out = ReleaseOutcome::default();
        let idx = match self.loaded_index(id) {
            Some(i) => i,
            None => {
                out.error = true; // logs the name from 0xF4A7A0
                return out;
            }
        };
        if self.loaded[idx].refs < 2 {
            let mut rec = self.loaded.remove(idx);
            let handle = rec.id;
            out.actions = rec.wipe();
            out.actions.push(PackAction::FreeRecord(handle));
            out.wiped = true;
        } else {
            self.loaded[idx].refs -= 1;
        }
        out
    }

    /// Original: 0x00F4BC40 (release a pack by id: alias remap, 0xFFE
    /// ignored, fixed / loaded dispatch).
    pub fn release(&mut self, id: i32) -> ReleaseOutcome {
        if !self.alive {
            return ReleaseOutcome::default();
        }
        let id = self.remap(id);
        if id == PACK_IGNORED {
            return ReleaseOutcome::default();
        }
        self.release_remapped(id)
    }

    /// Original: 0x00F4BE20 (acquire a fixed pack: load on first use).
    pub fn acquire_fixed(&mut self, id: i32) -> AcquireFixed {
        if !(0..4).contains(&id) {
            return AcquireFixed::Invalid;
        }
        let rec = &mut self.fixed[id as usize];
        if rec.refs < 1 {
            AcquireFixed::Load
        } else {
            rec.refs += 1;
            AcquireFixed::Incremented
        }
    }

    /// Original: 0x00F4BED0 (release every pending id of the list at
    /// DAT_01EE5530, then clear its count).  Returns the per-id outcomes
    /// and whether any raw id was a room pack (0x1000..0x1FFF).
    pub fn release_pending(&mut self, pending: &mut Vec<i32>) -> (Vec<ReleaseOutcome>, bool) {
        let mut outs = Vec::new();
        let mut room = false;
        for &raw in pending.iter() {
            if self.alive {
                let id = self.remap(raw);
                if id != PACK_IGNORED {
                    outs.push(self.release_remapped(id));
                }
            }
            if (raw as u32).wrapping_sub(0x1000) < 0x1000 {
                room = true;
            }
        }
        pending.clear();
        (outs, room)
    }

    /// Original: 0x00F4B4E0 (memory-released plan).  `owned(id)` is the
    /// engine predicate 0xEC7630 (does the released memory range hold this
    /// pack); matching fixed packs 0..2 and loaded packs with refs > 0 and
    /// a name are wiped and (loaded) removed from the table.
    pub fn release_memory(&mut self, mut owned: impl FnMut(u32) -> bool) -> Vec<PackAction> {
        let mut out = Vec::new();
        if !self.alive {
            return out;
        }
        for i in 0..3 {
            let r = &self.fixed[i];
            if r.refs > 0 && !r.name.is_empty() && owned(r.id) {
                out.extend(self.fixed[i].wipe());
            }
        }
        let mut i = 0;
        while i < self.loaded.len() {
            let r = &self.loaded[i];
            if r.refs < 1 || r.name.is_empty() || !owned(r.id) {
                i += 1;
                continue;
            }
            let mut rec = self.loaded.remove(i);
            let handle = rec.id;
            out.extend(rec.wipe());
            out.push(PackAction::FreeRecord(handle));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(event_name(0, 0x1a2, 0).unwrap(), "EV01a2");
        assert_eq!(event_name(1, 0xBEEF, 0x2c).unwrap(), "R02cEVbeef");
        assert_eq!(event_name(2, 1, 0x0a).unwrap(), "P00aEV0001");
        assert!(event_name(3, 1, 0).is_none());
        let fixed = ["CORE", "DEBUG", "EDIT", "X"];
        assert_eq!(name_from_eff_id(1, 32, &fixed, 0, 0, || None).unwrap(), "DEBUG");
        assert_eq!(name_from_eff_id(0x1abc, 32, &fixed, 0, 0, || None).unwrap(), "rabc");
        assert_eq!(name_from_eff_id(0x2005, 32, &fixed, 0, 0, || None).unwrap(), "p005");
        assert_eq!(
            name_from_eff_id(0x2001_0007, 32, &fixed, 5, 6, || None).unwrap(),
            "R005EV0007"
        );
        assert_eq!(name_from_eff_id(0x9000, 32, &fixed, 0, 0, || Some("z".into())).unwrap(), "z");
        assert!(name_from_eff_id(0x9000, 32, &fixed, 0, 0, || None).is_none());
    }

    #[test]
    fn split() {
        assert_eq!(split_event_id(0x10, 1, 2), None);
        let e = split_event_id(0x2002_0123, 7, 9).unwrap();
        assert_eq!((e.kind, e.no, e.scope), (2, 0x123, 9));
    }

    #[test]
    fn files_fallback() {
        let mut seen = Vec::new();
        let f = resolve_event_files(0xa1, &["0000"], |_d, n| {
            seen.push(n.to_string());
            if n.ends_with(".wtb") {
                9
            } else if n.ends_with(".wmb") {
                1
            } else {
                0
            }
        });
        assert_eq!((f.wmb, f.wta, f.wtp, f.param), (1, 0, 9, 0));
        assert!(seen.contains(&"ef00a1_0000.mot".to_string()));
        assert!(seen.contains(&"ef00a1_param.bxm".to_string()));
    }

    fn mgr() -> PackManager {
        let mut m = PackManager { alive: true, ..Default::default() };
        m.aliases = vec![(0x30, 0xFFE), (0x31, 0x1001)];
        for id in [0x1001u32, 0x2002] {
            m.loaded.push(PackRecord {
                id,
                name: "n".into(),
                refs: 2,
                textures: vec![id + 1],
                models: vec![id + 2],
                ..Default::default()
            });
        }
        m
    }

    #[test]
    fn use_counts() {
        let mut r = PackRecord { id: 0x0001_0007, ..Default::default() };
        assert_eq!(r.use_pack(true), vec![PackAction::EventStart(0x0001_0007)]);
        assert!(r.use_pack(true).is_empty());
        assert!(r.unuse_pack(true).unwrap().is_empty());
        let a = r.unuse_pack(true).unwrap();
        assert_eq!(
            a,
            vec![PackAction::ReleaseCallbacks(0x1_0007), PackAction::EventStop(0x1_0007)]
        );
        assert!(r.unuse_pack(true).is_err());
    }

    #[test]
    fn release_paths() {
        let mut m = mgr();
        assert_eq!(m.find(0x2002), Some(PackRef::Loaded(1)));
        assert!(m.release(0x30).actions.is_empty());
        let o = m.release(0x31); // alias -> 0x1001, refs 2 -> 1
        assert!(!o.wiped);
        let o = m.release(0x1001);
        assert!(o.wiped);
        assert!(o.actions.contains(&PackAction::FreeRecord(0x1001)));
        assert!(o.actions.contains(&PackAction::FreeTexture(0x1002)));
        assert_eq!(m.loaded.len(), 1);
        assert!(m.release(0x5555).error);
    }

    #[test]
    fn fixed_and_pending() {
        let mut m = mgr();
        assert_eq!(m.acquire_fixed(2), AcquireFixed::Load);
        m.fixed[2].refs = 1;
        assert_eq!(m.acquire_fixed(2), AcquireFixed::Incremented);
        assert_eq!(m.acquire_fixed(4), AcquireFixed::Invalid);
        let mut p = vec![0x1001, 0x1001];
        let (o, room) = m.release_pending(&mut p);
        assert!(room && p.is_empty() && o.len() == 2 && o[1].wiped);
    }

    #[test]
    fn memory_release() {
        let mut m = mgr();
        let acts = m.release_memory(|id| id == 0x2002);
        assert_eq!(m.loaded.len(), 1);
        assert!(acts.contains(&PackAction::FreeRecord(0x2002)));
    }
}
