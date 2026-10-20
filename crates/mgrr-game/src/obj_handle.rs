//! Object handle table and object lists (`Blade engine: Object base`, rows
//! 0x00A18BE0..0x00A82090 and the small 0x005Fxxxx helpers).
//!
//! The exe keeps a global table of 8-byte slots `(handle, object)`
//! (`DAT_01BE9A60` capacity, `+4` count, `+8` cursor, `+0xC` generation,
//! `DAT_01BE9A70` slot array). A handle is `((generation << 16) | slot) << 8`;
//! the low byte is free for the caller. Lookups compare everything but the low
//! byte.
//!
//! DEVIATION: the exe wraps each member in a critical section when the
//! table's / list's lock word is set; here `&mut self` gives the same
//! exclusivity, so the lock is not modelled.
#![allow(dead_code)]

/// Warnings the exe prints through 0x00DD5650.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleWarn {
    /// `DAT_01663F4C`: the slot is empty.
    SlotEmpty,
    /// `DAT_01663F18`: the slot holds a different generation.
    Stale,
    /// `DAT_01663F7C` / `DAT_01663FB0`: slot index past the capacity.
    OutOfRange,
}

/// The handle table (`uint[0..4]` plus the slot array at `[4]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleTable {
    /// `[1]`: used slots.
    pub count: u32,
    /// `[2]`: next slot to probe.
    pub cursor: u32,
    /// `[3]`: generation byte (0..=0xFF).
    pub generation: u32,
    /// `[4]`: slots `(handle, object)`; the capacity `[0]` is its length.
    pub slots: Vec<(u32, u32)>,
}

impl HandleTable {
    /// Original: 0x00A80900 (create the global table): when no slot array
    /// exists yet, allocate 0x1000 zeroed slots, zero count / cursor /
    /// generation, init the lock and return 1; otherwise 0.
    pub fn init_global(&mut self) -> bool {
        if !self.slots.is_empty() {
            return false;
        }
        self.slots = vec![(0, 0); 0x1000];
        self.count = 0;
        self.cursor = 0;
        self.generation = 0;
        true
    }

    fn capacity(&self) -> u32 {
        self.slots.len() as u32
    }

    /// Original: 0x00A802E0 (allocate a handle for `obj`). Returns 0 when the
    /// table is full. Probes from the cursor for an empty slot, bumping the
    /// generation (mod 0x100) each time it wraps; a zero handle is avoided by
    /// bumping the generation again.
    pub fn alloc(&mut self, obj: u32) -> u32 {
        let cap = self.capacity();
        if self.count == cap {
            return 0;
        }
        let mut slot = self.cursor;
        let mut gen = self.generation;
        let mut probed = 0;
        while probed < cap {
            if cap <= slot {
                gen += 1;
                slot = 0;
                if gen > 0xFF {
                    gen = 0;
                }
            }
            if self.slots[slot as usize].0 == 0 {
                break;
            }
            probed += 1;
            slot += 1;
        }
        let handle = loop {
            let h = ((gen << 16) | slot).wrapping_shl(8);
            if h != 0 {
                break h;
            }
            gen += 1;
            if gen > 0xFF {
                gen = 0;
            }
        };
        self.slots[slot as usize] = (handle, obj);
        self.count += 1;
        self.cursor = slot + 1;
        self.generation = gen;
        handle
    }

    /// Original: 0x00A803A0 (release a handle). A handle whose upper 24 bits
    /// are zero is ignored. The slot is cleared only when its stored handle
    /// matches (low byte ignored); the other cases are warnings.
    pub fn release(&mut self, handle: u32) -> Result<(), HandleWarn> {
        if handle & 0xFFFF_FF00 == 0 {
            return Ok(());
        }
        let slot = ((handle as i32 >> 8) & 0xFFFF) as u32;
        if slot >= self.capacity() {
            return Err(HandleWarn::OutOfRange);
        }
        let e = &mut self.slots[slot as usize];
        if e.0 & 0xFFFF_FF00 == 0 {
            return Err(HandleWarn::SlotEmpty);
        }
        if e.0 & 0xFFFF_FF00 != handle & 0xFFFF_FF00 {
            return Err(HandleWarn::Stale);
        }
        *e = (0, 0);
        self.count -= 1;
        Ok(())
    }

    /// Original: 0x00A81330 (resolve a handle to its object): the object when
    /// the slot's handle matches (low byte ignored), 0 on a stale handle, and
    /// 0 plus the `DAT_01663FB0` warning past the capacity.
    pub fn resolve(&self, handle: u32) -> Result<u32, HandleWarn> {
        let slot = ((handle as i32 >> 8) & 0xFFFF) as u32;
        if slot >= self.capacity() {
            return Err(HandleWarn::OutOfRange);
        }
        let e = self.slots[slot as usize];
        Ok(if (e.0 ^ handle) & 0xFFFF_FF00 == 0 { e.1 } else { 0 })
    }

    /// Original: 0x005F4370, 0x00A8B590 (resolve, then hand the object to
    /// 0x00A7C8A0). 0x005F4370 returns `then`'s result, or 0 for no object;
    /// 0x00A8B590 is the same with the result dropped.
    pub fn resolve_then(&self, handle: u32, then: impl FnOnce(u32) -> u32) -> u32 {
        match self.resolve(handle) {
            Ok(obj) if obj != 0 => then(obj),
            _ => 0,
        }
    }
}

/// The object pointer list of 0x00A18BE0..0x00A18D70: enabled by `+0x58`,
/// items at `+0xAC`, capacity `+0xB0`, count `+0xB4`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjList<T> {
    pub enabled_58: bool,
    pub capacity_b0: usize,
    pub items: Vec<T>,
}

impl<T: PartialEq + Copy> ObjList<T> {
    /// Original: 0x00A18BE0 (append when enabled and not full).
    pub fn push(&mut self, item: T) {
        if self.enabled_58 && self.items.len() < self.capacity_b0 {
            self.items.push(item);
        }
    }

    /// Original: 0x00A18C30 (remove every entry equal to `item`, keeping
    /// order).
    pub fn remove_all(&mut self, item: T) {
        if self.enabled_58 {
            self.items.retain(|x| *x != item);
        }
    }

    /// Original: 0x00A18D70 (first entry whose `+0x4EC` is `a` and `+0x4B0`
    /// is `b`; returns its `+0x4F0`, or 0). `fields` reads those three words.
    pub fn find_4f0(&self, a: u32, b: u32, fields: impl Fn(T) -> (u32, u32, u32)) -> u32 {
        if !self.enabled_58 {
            return 0;
        }
        for &it in &self.items {
            let (w4ec, w4b0, w4f0) = fields(it);
            if w4ec == a && w4b0 == b {
                return w4f0;
            }
        }
        0
    }
}

/// Original: 0x00A81410 (remove the first `item` from the array at
/// `+0xFC` / count `+0x100`, keeping order). Returns whether it was found.
pub fn remove_first(items: &mut Vec<u32>, item: u32) -> bool {
    match items.iter().position(|&x| x == item) {
        Some(i) => {
            items.remove(i);
            true
        }
        None => false,
    }
}

/// Original: 0x00A814D0 (collect the list items whose `+0x24` equals `id`
/// into `out`, stopping when `out` reaches `out_cap`). The list is walked in
/// order from `+0x4C` to `+0x50`.
pub fn collect_by_24(items: &[u32], id: u32, w24: impl Fn(u32) -> u32, out: &mut Vec<u32>, out_cap: usize) {
    for &it in items {
        if w24(it) == id {
            if out.len() >= out_cap {
                break;
            }
            out.push(it);
        }
    }
}

/// Request built by 0x00A82090 for 0x00A81B80: `(a, b, b, c)` then eight
/// zero words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreateRequest {
    pub words: [u32; 4],
    pub zero: [u32; 8],
}

/// Original: 0x00A82090 (build the request and hand it to 0x00A81B80).
pub fn create_request(a: u32, b: u32, c: u32, create: impl FnOnce(&CreateRequest)) {
    let r = CreateRequest { words: [a, b, b, c], zero: [0; 8] };
    create(&r);
}

/// Original: 0x00A1F620 (class-name record of `cObject`, `PTR_s_cObject_018CF928`).
pub fn cobject_class_name() -> &'static str {
    "cObject"
}

/// Original: 0x00A1F630, 0x00A2D800 (`cObject` destructor: reset the vtable, free the
/// object when bit 0 of `flags` is set).
pub fn cobject_dtor(flags: u8, free: impl FnOnce()) {
    if flags & 1 != 0 {
        free();
    }
}

/// Original: 0x005F4730 (`+0x618` is 0x11 or 0x12).
pub fn action_is_11_or_12(action_618: u32) -> bool {
    action_618 == 0x11 || action_618 == 0x12
}

/// Original: 0x005F4750 (`+0x618` is 0xE).
pub fn action_is_e(action_618: u32) -> bool {
    action_618 == 0xE
}

/// Original: 0x005FF620 (`+0x870` = 0: hit points to zero).
pub fn zero_hp(hp_870: &mut i32) {
    *hp_870 = 0;
}

/// Original: 0x005F1330 (call vtable +0x320 with one frame, 1/60 s).
pub fn step_one_frame(call_320: impl FnOnce(f32)) {
    call_320(0.016_666_668);
}

/// Original: 0x005F5610, 0x005F5620, 0x005F5630 (empty bodies).
pub fn empty() {}

/// The global word `DAT_018B9174` value at which 0x005F5510 / 0x005F5570 load.
pub const LOAD_READY_230: u32 = 0x230;

/// `"%s_%s.mot"` (0x005F5510, 0x005F5B30).
pub fn mot_name(a: &str, b: &str) -> String {
    format!("{a}_{b}.mot")
}

/// `"%s_%s_0_seq.bxm"` (0x005F5570, 0x005F5AC0).
pub fn seq_name(a: &str, b: &str) -> String {
    format!("{a}_{b}_0_seq.bxm")
}

/// Original: 0x005F5510 (`mot`), 0x005F5570 (`seq`): when `DAT_018B9174` is
/// 0x230, load the formatted name through 0x00DE4550(name, 0); else 0.
pub fn load_if_ready(state: u32, name: String, load: impl FnOnce(&str) -> u32) -> u32 {
    if state == LOAD_READY_230 {
        load(&name)
    } else {
        0
    }
}

/// Original: 0x005F5AC0 (`seq`), 0x005F5B30 (`mot`): format then load
/// through 0x00DE4550(name, 0); both branches on `DAT_018B9174` make the
/// same call.
pub fn load_always(name: String, load: impl FnOnce(&str)) {
    load(&name);
}

/// Original: 0x005F57D0 (checked cast): 0 for no object; else vtable +4
/// fills the class record `DAT_01B35420` and 0x00DD6D80 tests it; the object
/// when the test is non-zero, else 0.
pub fn checked_cast(obj: u32, test: impl FnOnce(u32) -> bool) -> u32 {
    if obj == 0 {
        return 0;
    }
    if test(obj) {
        obj
    } else {
        0
    }
}

/// The 0x60-byte record copied by 0x005F5330 / 0x005F5800. Words 0 and 1 are
/// handles, assigned through 0x00A7C960 (5330) or 0x00A7C940 (5800); words
/// 6 and 7 (`+0x18`, `+0x1C`) are not copied.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandleRecord {
    pub handles: [u32; 2],
    pub w08_14: [u32; 4],
    pub w18_1c: [u32; 2],
    pub w20_5c: [u32; 16],
}

/// Original: 0x005F5330, 0x005F5800 (record assignment).
pub fn copy_handle_record(dst: &mut HandleRecord, src: &HandleRecord, mut assign: impl FnMut(&mut u32, u32)) {
    assign(&mut dst.handles[0], src.handles[0]);
    assign(&mut dst.handles[1], src.handles[1]);
    dst.w08_14 = src.w08_14;
    dst.w20_5c = src.w20_5c;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_release_resolve() {
        let mut t = HandleTable::default();
        assert!(t.init_global());
        assert!(!t.init_global());
        // Slot 0, generation 0 would be handle 0, so the generation bumps.
        let h0 = t.alloc(0x1234);
        assert_eq!(h0, 0x0100_0000);
        let h1 = t.alloc(0x5678);
        assert_eq!(h1, 0x0100_0100);
        assert_eq!(t.resolve(h1 | 0x7F), Ok(0x5678));
        assert_eq!(t.release(h0), Ok(()));
        assert_eq!(t.resolve(h0), Ok(0));
        assert_eq!(t.release(h0), Err(HandleWarn::SlotEmpty));
        assert_eq!(t.release(0x0200_0100), Err(HandleWarn::Stale));
        assert_eq!(t.count, 1);
        assert_eq!(t.resolve(0x1000 << 8), Err(HandleWarn::OutOfRange));
    }

    #[test]
    fn list_ops() {
        let mut l = ObjList { enabled_58: true, capacity_b0: 3, items: vec![] };
        for v in [1u32, 2, 1, 4] {
            l.push(v);
        }
        assert_eq!(l.items, vec![1, 2, 1]);
        l.remove_all(1);
        assert_eq!(l.items, vec![2]);
        assert_eq!(l.find_4f0(5, 6, |x| (x + 3, x + 4, 99)), 99);
        let mut v = vec![3, 4, 3];
        assert!(remove_first(&mut v, 3));
        assert_eq!(v, vec![4, 3]);
        let mut out = vec![];
        collect_by_24(&[1, 2, 3, 4], 0, |x| x & 1, &mut out, 1);
        assert_eq!(out, vec![2]);
    }

    #[test]
    fn names() {
        assert_eq!(mot_name("pl0010", "0001"), "pl0010_0001.mot");
        assert_eq!(seq_name("a", "b"), "a_b_0_seq.bxm");
        assert_eq!(load_if_ready(0x22F, mot_name("a", "b"), |_| 7), 0);
    }
}
