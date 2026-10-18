//! EffectResourceManager resources (0x00F4C130-0x00F90060).
//!
//! Pure ports of `SetEffectResource`, the queued-release wrapper, the
//! texture / model resource chains (per-pack list and per-index table),
//! the EST table relocation, the effect-data block free and the two-value
//! render-settings store.  Engine work the exe does through callees that
//! are not ported here (the pack loader 0xF4B9A0, the record pool
//! 0xF4A970 / 0xF4CF80, the heap free 0xDD3D90) comes in through the
//! [`ResourceEngine`] hooks or closures.  The lock (0xEAABC0 / 0xEAAC50)
//! and the critical section are `&mut`.

use super::pack_manager::{AcquireFixed, PackManager, PackRecord, ReleaseOutcome, PACK_IGNORED};

// ---------------------------------------------------------------------------
// SetEffectResource
// ---------------------------------------------------------------------------

/// Why 0xF4C130 returned 0 (each logs through 0xDD5650 except the silent
/// ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetResourceFail {
    /// Manager not alive (`DAT_01EE6550 == 0`): silent.
    NotAlive,
    /// The id remapped to 0xFFE: silent.
    Ignored,
    /// Fixed pack path: 0xF4BE20 rejected the id (logs the id's name).
    FixedInvalid,
    /// Fixed pack path: the loader 0xF4B9A0 failed.
    FixedLoadFailed,
    /// Already loaded with a different data pointer (`named`: the warning
    /// carries the name).
    DataMismatch { named: bool },
    /// Already loaded with a different size.
    SizeMismatch { named: bool },
    /// The record pool (0xF4A970) was empty.
    PoolEmpty,
    /// The loader 0xF4B9A0 failed; the record went back to the pool.
    LoadFailed,
}

/// Engine calls 0xF4C130 makes that are not ported in this module.
pub trait ResourceEngine {
    /// 0xF4A970: take a 0x58-byte record from the pool.
    fn take_record(&mut self) -> bool;
    /// 0xF4CF80: give the record back to the pool.
    fn return_record(&mut self);
    /// 0xF4B9A0 (`ECX` = the record): attach the data (0xEC4720 writes
    /// `+0` data, `+4` size, `+8` id), copy the name, load textures /
    /// models / EST tables and set references to 1.
    fn load(&mut self, rec: &mut PackRecord, id: i32, name: &str, data: u32, size: u32) -> bool;
    /// 0xDD5650 assert `pData != NULL` (logged, execution continues).
    fn assert_null_data(&mut self) {}
}

/// Original: 0x00F4C130 (`EffectResourceManager::SetEffectResource`).
/// `name` is `None` for a null name pointer.  `capacity` is the sorted
/// table's capacity (`+0x30` of `0x18D7280`): when it is full, 0xF4E5E0
/// returns the end slot and 0xF4E660 stores nothing, but 0xF4C130 still
/// returns 1.
pub fn set_effect_resource(
    mgr: &mut PackManager,
    eng: &mut impl ResourceEngine,
    id: i32,
    name: Option<&str>,
    data: u32,
    size: u32,
    capacity: usize,
) -> Result<(), SetResourceFail> {
    if data == 0 {
        eng.assert_null_data();
    }
    if !mgr.alive {
        return Err(SetResourceFail::NotAlive);
    }
    let id = remap(mgr, id);
    if id == PACK_IGNORED {
        return Err(SetResourceFail::Ignored);
    }
    let nm = name.unwrap_or("");
    if id < 4 {
        // 0xF4BE20 under the lock: invalid -> 0, refs < 1 -> loader
        // result, else +1 and 1.
        return match mgr.acquire_fixed(id) {
            AcquireFixed::Invalid => Err(SetResourceFail::FixedInvalid),
            AcquireFixed::Incremented => Ok(()),
            AcquireFixed::Load => {
                if eng.load(&mut mgr.fixed[id as usize], id, nm, data, size) {
                    Ok(())
                } else {
                    Err(SetResourceFail::FixedLoadFailed)
                }
            }
        };
    }
    if let Some(i) = mgr.loaded.iter().position(|r| r.id == id as u32) {
        let rec = &mut mgr.loaded[i];
        if rec.data != data {
            return Err(SetResourceFail::DataMismatch { named: name.is_some() });
        }
        if rec.size != size {
            return Err(SetResourceFail::SizeMismatch { named: name.is_some() });
        }
        rec.refs += 1;
        return Ok(());
    }
    if !eng.take_record() {
        return Err(SetResourceFail::PoolEmpty);
    }
    // Cleared fields: +0x44, +0x3C, +0x40, +0x48, name[0], +0x4C, +0x50.
    let mut rec = PackRecord::default();
    if !eng.load(&mut rec, id, nm, data, size) {
        eng.return_record();
        return Err(SetResourceFail::LoadFailed);
    }
    // DEVIATION: the exe's table holds (id, record) pairs keyed by the
    // argument id; here the key is the record's own id, so it is set to
    // the argument (0xEC4720 writes the same value to `+8`).
    rec.id = id as u32;
    match mgr.loaded.binary_search_by(|r| r.id.cmp(&rec.id)) {
        // 0xF4E660 writes the record into the slot found for the key.
        Ok(i) => mgr.loaded[i] = rec,
        Err(i) => {
            if mgr.loaded.len() < capacity {
                mgr.loaded.insert(i, rec);
            }
        }
    }
    Ok(())
}

/// The alias walk of 0xF4C130 (`DAT_01885E50`, first match wins).
fn remap(mgr: &PackManager, id: i32) -> i32 {
    mgr.aliases.iter().find(|&&(from, _)| from == id).map_or(id, |&(_, to)| to)
}

/// Original: 0x00F4C3A0 (release the queued packs, 0xF4BED0, inside the
/// manager's critical section `DAT_01EE6558` when `DAT_01EE6570` is set).
/// The critical section is the `&mut` borrow here, so both branches are
/// the same call.
pub fn release_queued(mgr: &mut PackManager, pending: &mut Vec<i32>) -> (Vec<ReleaseOutcome>, bool) {
    mgr.release_pending(pending)
}

// ---------------------------------------------------------------------------
// Texture / model resource chains
// ---------------------------------------------------------------------------

/// Arena handle of a resource node; 0 is the null pointer.
pub type ResHandle = u32;

/// The link words of a texture (0x3C) or model (0xB8) resource.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResNode {
    /// `+0x00` owning pack id
    pub pack: u32,
    /// `+0x04` resource index
    pub index: i32,
    /// pack list prev / next (texture `+0x24/+0x28`, model `+0xA0/+0xA4`)
    pub pack_prev: ResHandle,
    pub pack_next: ResHandle,
    /// per-index chain prev / next (texture `+0x2C/+0x30`, model `+0xA8/+0xAC`)
    pub idx_prev: ResHandle,
    pub idx_next: ResHandle,
}

/// Normal slot count of the texture table (`index < 1000`).
pub const TEXTURE_SLOTS: i32 = 1000;
/// Normal slot count of the model table (`index < 0x1000`).
pub const MODEL_SLOTS: i32 = 0x1000;
/// The shared special index range; its 32 slots sit right after the
/// normal slots in both tables (texture `-0x3B038 + idx*4` = `+0x28 +
/// 1000*4 + (idx-0xF000)*4`, model `-0x37FD8` likewise after 0x1000).
pub const SPECIAL_FIRST: i32 = 0xF000;
pub const SPECIAL_LAST: i32 = 0xF01F;

/// Warnings the chain functions log through 0xDD5650.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainWarn {
    /// Index past the table (`(index, limit)` logged); nothing changed.
    OutOfRange { index: i32, limit: i32 },
    /// Unlink of a lone node whose slot was already empty (index logged);
    /// the slot is still cleared.
    EmptySlot { index: i32 },
    /// DEVIATION: a negative index indexes before the slot array in the
    /// exe (no check); refused here.
    Negative { index: i32 },
}

/// A resource table (texture table or model table) plus the node arena
/// standing in for the pooled resources.
#[derive(Debug, Clone)]
pub struct ResourceTable {
    /// `limit` normal slots then the 32 special slots (`+0x28...`).
    pub slots: Vec<ResHandle>,
    pub limit: i32,
    /// `nodes[0]` is the null node.
    pub nodes: Vec<ResNode>,
}

impl ResourceTable {
    pub fn new(limit: i32) -> Self {
        let n = limit as usize + (SPECIAL_LAST - SPECIAL_FIRST + 1) as usize;
        Self { slots: vec![0; n], limit, nodes: vec![ResNode::default()] }
    }

    pub fn textures() -> Self {
        Self::new(TEXTURE_SLOTS)
    }

    pub fn models() -> Self {
        Self::new(MODEL_SLOTS)
    }

    /// Stand-in for the pool pop (0xF4CB30 / 0xF4CC20) plus the `+0`/`+4`
    /// stores of 0xF4AA90 / 0xF4AC40; links are left as the pool gave
    /// them (zero here).
    pub fn alloc(&mut self, pack: u32, index: i32) -> ResHandle {
        self.nodes.push(ResNode { pack, index, ..Default::default() });
        (self.nodes.len() - 1) as ResHandle
    }

    fn slot_of(&self, index: i32) -> Result<usize, ChainWarn> {
        if (SPECIAL_FIRST..=SPECIAL_LAST).contains(&index) {
            return Ok((self.limit + index - SPECIAL_FIRST) as usize);
        }
        if index >= self.limit {
            return Err(ChainWarn::OutOfRange { index, limit: self.limit });
        }
        if index < 0 {
            return Err(ChainWarn::Negative { index });
        }
        Ok(index as usize)
    }

    /// Body of 0xF4C4A0 / 0xF4C520: walk the pack list from `head` to its
    /// tail and append `new` (`new.prev = tail`, `new.next = 0`).
    fn pack_append(&mut self, head: ResHandle, new: ResHandle) {
        let mut tail = head;
        while self.nodes[tail as usize].pack_next != 0 {
            tail = self.nodes[tail as usize].pack_next;
        }
        self.nodes[tail as usize].pack_next = new;
        let n = &mut self.nodes[new as usize];
        n.pack_prev = tail;
        n.pack_next = 0;
    }

    /// Body of 0xF4CFD0 / 0xF4D0D0: append to the chain of the node's
    /// index slot, or start it (`prev = next = 0`).
    fn index_link(&mut self, h: ResHandle) -> Result<(), ChainWarn> {
        let s = self.slot_of(self.nodes[h as usize].index)?;
        let mut tail = self.slots[s];
        if tail != 0 {
            while self.nodes[tail as usize].idx_next != 0 {
                tail = self.nodes[tail as usize].idx_next;
            }
            self.nodes[tail as usize].idx_next = h;
            let n = &mut self.nodes[h as usize];
            n.idx_prev = tail;
            n.idx_next = 0;
        } else {
            self.slots[s] = h;
            let n = &mut self.nodes[h as usize];
            n.idx_prev = 0;
            n.idx_next = 0;
        }
        Ok(())
    }

    /// Body of 0xF4D040 / 0xF4D130.  The node's own links are left as they
    /// were (the exe does not clear them).  A lone node (prev = next = 0)
    /// clears the slot whatever it holds.
    fn index_unlink(&mut self, h: ResHandle) -> Result<(), ChainWarn> {
        let n = self.nodes[h as usize];
        let s = self.slot_of(n.index)?;
        if n.idx_prev == 0 && n.idx_next == 0 {
            let was_empty = self.slots[s] == 0;
            self.slots[s] = 0;
            return if was_empty { Err(ChainWarn::EmptySlot { index: n.index }) } else { Ok(()) };
        }
        if n.idx_prev != 0 {
            self.nodes[n.idx_prev as usize].idx_next = n.idx_next;
        }
        if n.idx_next != 0 {
            self.nodes[n.idx_next as usize].idx_prev = n.idx_prev;
        }
        if n.idx_prev == 0 {
            self.slots[s] = n.idx_next;
        }
        Ok(())
    }

    /// Indices of the per-index chain at `index`'s slot, head first.
    pub fn chain(&self, index: i32) -> Vec<ResHandle> {
        let mut out = Vec::new();
        if let Ok(s) = self.slot_of(index) {
            let mut h = self.slots[s];
            while h != 0 {
                out.push(h);
                h = self.nodes[h as usize].idx_next;
            }
        }
        out
    }
}

/// Original: 0x00F4C4A0 (append a texture resource to a pack's list;
/// `head` = the pack's `+0x4C`, non-null — the callers set the head
/// themselves when it is empty).
pub fn texture_pack_append(t: &mut ResourceTable, head: ResHandle, new: ResHandle) {
    t.pack_append(head, new);
}

/// Original: 0x00F4C520 (append a model resource to a pack's list; `head`
/// = the pack's `+0x50`).
pub fn model_pack_append(t: &mut ResourceTable, head: ResHandle, new: ResHandle) {
    t.pack_append(head, new);
}

/// Original: 0x00F4CFD0 (link a texture into its index chain).
pub fn texture_link(t: &mut ResourceTable, h: ResHandle) -> Result<(), ChainWarn> {
    t.index_link(h)
}

/// Original: 0x00F4D040 (unlink a texture from its index chain).
pub fn texture_unlink(t: &mut ResourceTable, h: ResHandle) -> Result<(), ChainWarn> {
    t.index_unlink(h)
}

/// Original: 0x00F4D0D0 (link a model into its index chain).
pub fn model_link(t: &mut ResourceTable, h: ResHandle) -> Result<(), ChainWarn> {
    t.index_link(h)
}

/// Original: 0x00F4D130 (unlink a model from its index chain).
pub fn model_unlink(t: &mut ResourceTable, h: ResHandle) -> Result<(), ChainWarn> {
    t.index_unlink(h)
}

// ---------------------------------------------------------------------------
// EST relocation
// ---------------------------------------------------------------------------

fn rd(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn wr(b: &mut [u8], at: usize, v: u32) -> Option<()> {
    b.get_mut(at..at.checked_add(4)?)?.copy_from_slice(&v.to_le_bytes());
    Some(())
}

/// Original: 0x00F5A480 (relocate one record's block entries).  The view
/// is `{base, entries, count}`; each 16-byte entry is `{ptr, tag, size,
/// offset}`: a zero tag logs a warning and fails; `size > 0` stores
/// `ptr = base + offset`.
///
/// DEVIATION: `base` / `entries` are file offsets (`None` = the exe's null
/// pointer) and the stored `ptr` is a file offset, not an address; an
/// entry past the end of `buf` fails instead of reading out of bounds.
pub fn relocate_record(buf: &mut [u8], base: Option<u32>, entries: Option<usize>, count: u32) -> bool {
    let (Some(base), Some(entries)) = (base, entries) else {
        return false;
    };
    for i in 0..count as usize {
        let e = entries + i * 16;
        let (Some(tag), Some(size), Some(off)) = (rd(buf, e + 4), rd(buf, e + 8), rd(buf, e + 12)) else {
            return false;
        };
        if tag == 0 {
            return false; // 0xDD5650 warning
        }
        if (size as i32) > 0 && wr(buf, e, off.wrapping_add(base)).is_none() {
            return false;
        }
    }
    true
}

/// Original: 0x00F5A5C0 (relocate a whole EST / SST file).  Per record
/// `i < +0x04`: base = the `i`th entry of the offset table at `+0x08`
/// (null when `+0x10` or `+0x08` is 0), entries = `+0x0C + +0x18 * +0x14
/// * i` (null when `+0x0C` is 0), count = `+0x18`; any null or a failed
/// 0xF5A480 fails.  The count is re-read every iteration.
pub fn relocate_est(buf: &mut [u8]) -> bool {
    let mut i: u32 = 0;
    loop {
        let Some(count) = rd(buf, 4) else { return false };
        if i >= count {
            return true;
        }
        let (Some(tbl), Some(blocks), Some(end)) = (rd(buf, 8), rd(buf, 0xC), rd(buf, 0x10)) else {
            return false;
        };
        let (Some(esz), Some(types)) = (rd(buf, 0x14), rd(buf, 0x18)) else { return false };
        let base = if end == 0 || tbl == 0 {
            None
        } else {
            match rd(buf, tbl.wrapping_add(i.wrapping_mul(4)) as usize) {
                Some(v) => Some(v),
                None => return false,
            }
        };
        let entries = if blocks == 0 {
            None
        } else {
            Some(blocks.wrapping_add(types.wrapping_mul(esz).wrapping_mul(i)) as usize)
        };
        if base.is_none() || entries.is_none() {
            return false;
        }
        if !relocate_record(buf, base, entries, types) {
            return false;
        }
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Effect data block, render settings
// ---------------------------------------------------------------------------

/// Original: 0x00F5B4B0 (free the effect data block `{ptr, size}`: a
/// non-null `ptr` goes to 0xDD3D90 on the allocator `0x1B7F3F0` with flag
/// 0 — the owning heap from `ptr[-4]` frees it — and the pair becomes
/// `{0, 0}`; a null `ptr` leaves the pair alone).
pub fn free_data_block(block: &mut (u32, u32), free: impl FnOnce(u32)) {
    if block.0 != 0 {
        free(block.0);
        *block = (0, 0);
    }
}

/// The two render settings stored by 0xF90060 (`DAT_01EEE948`,
/// `DAT_01EEE94C`), set from graphics start-up (0xA30E20).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderPair {
    pub a: u32,
    pub b: u32,
}

/// Original: 0x00F90060 (store the two render settings).
pub fn set_render_pair(dst: &mut RenderPair, a: u32, b: u32) {
    dst.a = a;
    dst.b = b;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Eng {
        pool: u32,
        returned: u32,
        loads: u32,
        load_ok: bool,
        asserts: u32,
    }

    impl ResourceEngine for Eng {
        fn take_record(&mut self) -> bool {
            if self.pool == 0 {
                return false;
            }
            self.pool -= 1;
            true
        }
        fn return_record(&mut self) {
            self.returned += 1;
        }
        fn load(&mut self, rec: &mut PackRecord, id: i32, name: &str, data: u32, size: u32) -> bool {
            self.loads += 1;
            if !self.load_ok {
                return false;
            }
            rec.data = data;
            rec.size = size;
            rec.id = id as u32;
            rec.name = name.to_string();
            rec.refs = 1;
            true
        }
        fn assert_null_data(&mut self) {
            self.asserts += 1;
        }
    }

    fn mgr() -> PackManager {
        PackManager { alive: true, ..Default::default() }
    }

    #[test]
    fn set_resource_new_then_same_then_mismatch() {
        let mut m = mgr();
        let mut e = Eng { pool: 4, load_ok: true, ..Default::default() };
        assert_eq!(set_effect_resource(&mut m, &mut e, 0x30, Some("a"), 0x1000, 0x80, 8), Ok(()));
        assert_eq!(set_effect_resource(&mut m, &mut e, 0x10, Some("b"), 0x2000, 0x80, 8), Ok(()));
        assert_eq!(m.loaded.iter().map(|r| r.id).collect::<Vec<_>>(), vec![0x10, 0x30]);
        assert_eq!(set_effect_resource(&mut m, &mut e, 0x30, None, 0x1000, 0x80, 8), Ok(()));
        assert_eq!(m.loaded[1].refs, 2);
        assert_eq!(
            set_effect_resource(&mut m, &mut e, 0x30, Some("a"), 0x1004, 0x80, 8),
            Err(SetResourceFail::DataMismatch { named: true })
        );
        assert_eq!(
            set_effect_resource(&mut m, &mut e, 0x30, None, 0x1000, 0x84, 8),
            Err(SetResourceFail::SizeMismatch { named: false })
        );
        assert_eq!(m.loaded[1].refs, 2);
        assert_eq!(e.loads, 2);
    }

    #[test]
    fn set_resource_pool_and_load_failures() {
        let mut m = mgr();
        let mut e = Eng { pool: 0, load_ok: true, ..Default::default() };
        assert_eq!(set_effect_resource(&mut m, &mut e, 9, None, 1, 1, 8), Err(SetResourceFail::PoolEmpty));
        e.pool = 1;
        e.load_ok = false;
        assert_eq!(set_effect_resource(&mut m, &mut e, 9, None, 1, 1, 8), Err(SetResourceFail::LoadFailed));
        assert_eq!(e.returned, 1);
        assert!(m.loaded.is_empty());
    }

    #[test]
    fn set_resource_full_table_still_succeeds() {
        let mut m = mgr();
        let mut e = Eng { pool: 4, load_ok: true, ..Default::default() };
        assert_eq!(set_effect_resource(&mut m, &mut e, 9, None, 1, 1, 0), Ok(()));
        assert!(m.loaded.is_empty());
    }

    #[test]
    fn set_resource_gates_aliases_and_fixed() {
        let mut m = PackManager::default();
        let mut e = Eng { pool: 4, load_ok: true, ..Default::default() };
        assert_eq!(set_effect_resource(&mut m, &mut e, 9, None, 0, 1, 8), Err(SetResourceFail::NotAlive));
        assert_eq!(e.asserts, 1);
        m.alive = true;
        m.aliases = vec![(0x50, PACK_IGNORED), (0x51, 2)];
        assert_eq!(set_effect_resource(&mut m, &mut e, 0x50, None, 1, 1, 8), Err(SetResourceFail::Ignored));
        // 0x51 -> fixed pack 2: first load, then +1.
        assert_eq!(set_effect_resource(&mut m, &mut e, 0x51, Some("core"), 7, 8, 8), Ok(()));
        assert_eq!((m.fixed[2].refs, m.fixed[2].data), (1, 7));
        assert_eq!(set_effect_resource(&mut m, &mut e, 2, None, 99, 99, 8), Ok(()));
        assert_eq!(m.fixed[2].refs, 2);
        assert_eq!(set_effect_resource(&mut m, &mut e, -1, None, 1, 1, 8), Err(SetResourceFail::FixedInvalid));
        e.load_ok = false;
        assert_eq!(set_effect_resource(&mut m, &mut e, 0, None, 1, 1, 8), Err(SetResourceFail::FixedLoadFailed));
    }

    #[test]
    fn release_queued_matches_release_pending() {
        let mut m = mgr();
        let mut e = Eng { pool: 4, load_ok: true, ..Default::default() };
        set_effect_resource(&mut m, &mut e, 0x1005, None, 1, 1, 8).unwrap();
        let mut q = vec![0x1005];
        let (outs, room) = release_queued(&mut m, &mut q);
        assert!(room && q.is_empty() && outs.len() == 1 && outs[0].wiped);
        assert!(m.loaded.is_empty());
    }

    #[test]
    fn pack_append_walks_to_tail() {
        let mut t = ResourceTable::textures();
        let a = t.alloc(5, 1);
        let b = t.alloc(5, 2);
        let c = t.alloc(5, 3);
        texture_pack_append(&mut t, a, b);
        texture_pack_append(&mut t, a, c);
        assert_eq!((t.nodes[a as usize].pack_next, t.nodes[b as usize].pack_next), (b, c));
        assert_eq!((t.nodes[c as usize].pack_prev, t.nodes[c as usize].pack_next), (b, 0));
        let mut m = ResourceTable::models();
        let x = m.alloc(5, 1);
        let y = m.alloc(5, 1);
        model_pack_append(&mut m, x, y);
        assert_eq!(m.nodes[y as usize].pack_prev, x);
    }

    #[test]
    fn index_link_unlink_and_slots() {
        let mut t = ResourceTable::textures();
        let a = t.alloc(1, 7);
        let b = t.alloc(2, 7);
        let c = t.alloc(3, 7);
        for h in [a, b, c] {
            texture_link(&mut t, h).unwrap();
        }
        assert_eq!(t.chain(7), vec![a, b, c]);
        // Middle, then head, then the lone tail.
        texture_unlink(&mut t, b).unwrap();
        assert_eq!(t.chain(7), vec![a, c]);
        texture_unlink(&mut t, a).unwrap();
        assert_eq!(t.chain(7), vec![c]);
        // c still has prev = a (the exe never cleared a's links / c's prev
        // was patched to a's prev = 0).
        assert_eq!(t.nodes[c as usize].idx_prev, 0);
        texture_unlink(&mut t, c).unwrap();
        assert!(t.chain(7).is_empty());
        assert_eq!(texture_unlink(&mut t, c), Err(ChainWarn::EmptySlot { index: 7 }));
        // Removed nodes keep their own links.
        assert_eq!(t.nodes[b as usize].idx_prev, a);
    }

    #[test]
    fn index_ranges() {
        let mut t = ResourceTable::textures();
        let s = t.alloc(0, 0xF01F);
        texture_link(&mut t, s).unwrap();
        assert_eq!(t.slots[1000 + 31], s);
        let bad = t.alloc(0, 1000);
        assert_eq!(texture_link(&mut t, bad), Err(ChainWarn::OutOfRange { index: 1000, limit: 1000 }));
        assert_eq!(texture_unlink(&mut t, bad), Err(ChainWarn::OutOfRange { index: 1000, limit: 1000 }));
        let neg = t.alloc(0, -1);
        assert_eq!(texture_link(&mut t, neg), Err(ChainWarn::Negative { index: -1 }));

        let mut m = ResourceTable::models();
        let ok = m.alloc(0, 0xFFF);
        let sp = m.alloc(0, 0xF000);
        let bad = m.alloc(0, 0x1000);
        model_link(&mut m, ok).unwrap();
        model_link(&mut m, sp).unwrap();
        assert_eq!((m.slots[0xFFF], m.slots[0x1000]), (ok, sp));
        assert_eq!(model_link(&mut m, bad), Err(ChainWarn::OutOfRange { index: 0x1000, limit: 0x1000 }));
        model_unlink(&mut m, sp).unwrap();
        assert_eq!(m.slots[0x1000], 0);
    }

    /// Two records of two block types each, entry size 16.
    fn est_file() -> Vec<u8> {
        let mut b = vec![0u8; 0x100];
        let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut b, 0, u32::from_le_bytes(*b"EFF\0"));
        put(&mut b, 4, 2);
        put(&mut b, 8, 0x20); // offset table
        put(&mut b, 0xC, 0x40); // block table
        put(&mut b, 0x10, 0x80);
        put(&mut b, 0x14, 16);
        put(&mut b, 0x18, 2);
        put(&mut b, 0x20, 0x80); // record 0 base
        put(&mut b, 0x24, 0xC0); // record 1 base
        for (e, tag, size, off) in [
            (0x40, 1, 0x10, 0x00),
            (0x50, 2, 0, 0x10),
            (0x60, 1, 0x08, 0x04),
            (0x70, 2, 0x20, 0x10),
        ] {
            put(&mut b, e + 4, tag);
            put(&mut b, e + 8, size);
            put(&mut b, e + 12, off);
        }
        b
    }

    #[test]
    fn est_relocation_resolves_present_blocks() {
        let mut b = est_file();
        assert!(relocate_est(&mut b));
        assert_eq!(rd(&b, 0x40), Some(0x80));
        assert_eq!(rd(&b, 0x50), Some(0)); // size 0: untouched
        assert_eq!(rd(&b, 0x60), Some(0xC4));
        assert_eq!(rd(&b, 0x70), Some(0xD0));
    }

    #[test]
    fn est_relocation_failures() {
        let mut b = est_file();
        b[0x74..0x78].copy_from_slice(&0u32.to_le_bytes()); // zero tag
        assert!(!relocate_est(&mut b));
        let mut b = est_file();
        b[0x10..0x14].copy_from_slice(&0u32.to_le_bytes()); // no end -> null base
        assert!(!relocate_est(&mut b));
        let mut b = est_file();
        b[4..8].copy_from_slice(&0u32.to_le_bytes()); // no records
        assert!(relocate_est(&mut b));
        assert!(!relocate_record(&mut b, None, Some(0x40), 1));
        assert!(relocate_record(&mut b, Some(0), Some(0x40), 0));
    }

    #[test]
    fn data_block_and_render_pair() {
        let mut blk = (0x1234, 0x40);
        let mut freed = None;
        free_data_block(&mut blk, |p| freed = Some(p));
        assert_eq!((blk, freed), ((0, 0), Some(0x1234)));
        let mut blk = (0, 0x40);
        free_data_block(&mut blk, |_| panic!("no free for a null block"));
        assert_eq!(blk, (0, 0x40));
        let mut rp = RenderPair::default();
        set_render_pair(&mut rp, 3, 4);
        assert_eq!(rp, RenderPair { a: 3, b: 4 });
    }
}
