//! `StateMachineContextPl0010` construction (`0x00BF1BA0`), its free-run info array
//! destructor (`0x00BF25D0`) and its typed read (`0x00BF2680`).

use super::context_buffer::RecordBuffer;
use super::zangeki_bbc::{typed_read, TypeIdCell};
use std::collections::BTreeMap;

/// Free-run activity infos the constructor pushes (`0x00BE6D80(0x1E)` then 30 pushes).
pub const FREE_RUN_INFOS: u32 = 30;

/// One `FreeRunActivity::Info` as the constructor builds it: the first word is 1, the
/// rest (handles, vectors) zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeRunInfo {
    pub first: u32,
}

/// A pooled list the constructor allocates (`0x00DD29B0(bytes, 0x20, 0, 0)` into
/// `data`, then the three words after it). On failure an error is logged and the three
/// words stay 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListInit {
    /// Byte offset of the data pointer.
    pub data: u32,
    /// Bytes requested.
    pub bytes: u32,
    /// The three words after the pointer on success.
    pub words: [u32; 3],
}

/// The four lists, in the exe's order.
pub const CONTEXT_LISTS: [ListInit; 4] = [
    ListInit { data: 0x348, bytes: 0x20, words: [8, 0, 1] },
    ListInit { data: 0x594, bytes: 0xE00, words: [0x20, 0, 1] },
    ListInit { data: 0x5A8, bytes: 0xE00, words: [0x20, 0, 1] },
    ListInit { data: 0x5BC, bytes: 0x380, words: [8, 0, 1] },
];

/// Objects the constructor creates (`0x00A82090(name, id, 0)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextSpawn {
    pub name: &'static str,
    pub id: u32,
    /// Byte offset the object is stored at when it is of RTTI `01B353E0` (else 0).
    pub store_at: Option<u32>,
}

/// In order. The camera dummy then gets `0x00A8CAF0(1, 0, 0, 0)`; failing to create
/// the two dummies (or to set the camera dummy's routine) logs
/// "zangekiStatePl0010::startup failed to ...".
pub const CONTEXT_SPAWNS: [ContextSpawn; 4] = [
    ContextSpawn { name: "Pl001c", id: 0x1001C, store_at: Some(0x38C) },
    ContextSpawn { name: "Pl001c", id: 0x1001C, store_at: Some(0x390) },
    ContextSpawn { name: "zangekiEffectDiskDummy", id: 0x40006, store_at: None },
    ContextSpawn { name: "zangekiCameraDummy", id: 0x4000D, store_at: None },
];

const ONE: u32 = 0x3F80_0000;

/// Non-zero scalar initial values (word index, raw 32-bit value). Floats are stored
/// as their bits: 4.0 (`+0x18C`), 180 (`+0x184`), 36 (`+0x33C`), 185 (`+0x340`), 1.6
/// (`+0x560`), 30 degrees in radians (`+0x470`, `+0x474`), 2.6 (`+0x574`), -1.0
/// (`+0x5CC`), 0.3 (`+0x5D0`) and 1.0 elsewhere; `+0x32C` / `+0x478` are the integer 1
/// and `+0x408` / `+0x40C` are -1. `+0xC` (owner) and `+0xC0` (free-run array) are set
/// by [`context_defaults`] / the caller.
const NONZERO: [(u32, u32); 29] = [
    (0x63, 0x4080_0000),
    (0x61, 0x4334_0000),
    (0xCB, 1),
    (0xCF, 0x4210_0000),
    (0xD0, 0x4339_0000),
    (0xEB, ONE),
    (0xEF, ONE),
    (0x158, 0x3FCC_CCCD),
    (0xF4, ONE),
    (0xF5, ONE),
    (0xF6, ONE),
    (0xF7, ONE),
    (0x102, 0xFFFF_FFFF),
    (0x103, 0xFFFF_FFFF),
    (0x107, ONE),
    (0x10B, ONE),
    (0x10F, ONE),
    (0x11E, 1),
    (0x11C, 0x3F06_0A92),
    (0x11D, 0x3F06_0A92),
    (0x127, ONE),
    (0x13B, ONE),
    (0x13F, ONE),
    (0x147, ONE),
    (0x15D, 0x4026_6666),
    (0x173, 0xBF80_0000),
    (0x174, 0x3E99_999A),
    (0x163, ONE),
    (0xDB, ONE),
];

/// Words the constructor zeroes (inclusive word-index ranges). They include the list
/// words of [`CONTEXT_LISTS`] and the two `Pl001c` slots, which are filled afterwards.
const ZERO_WORDS: [(u32, u32); 40] = [
    (0x4, 0x5), (0x8, 0xB), (0xD, 0xD), (0x14, 0x20), (0x23, 0x23), (0x31, 0x34),
    (0x36, 0x40), (0x44, 0x44), (0x60, 0x60), (0x62, 0x62), (0xBC, 0xBF), (0xC1, 0xC2),
    (0xC4, 0xC4), (0xC6, 0xC7), (0xCD, 0xCD), (0xD1, 0xD5), (0xD8, 0xDA), (0xDC, 0xE0),
    (0xE3, 0xE4), (0xE8, 0xEA), (0xEC, 0xEE), (0xF0, 0xF0), (0xF2, 0xF3), (0xF8, 0x100),
    (0x104, 0x106), (0x108, 0x10A), (0x10C, 0x10E), (0x11F, 0x121), (0x124, 0x126),
    (0x128, 0x128), (0x12A, 0x12E), (0x138, 0x13A), (0x13C, 0x13E), (0x140, 0x140),
    (0x144, 0x146), (0x148, 0x148), (0x14A, 0x14B), (0x160, 0x162), (0x164, 0x172),
    (0x175, 0x177),
];

/// Original: 0x00BF1BA0 (StateMachineContextPl0010 constructor)
///
/// The scalar fields after construction, as byte offset -> raw 32-bit value (the
/// tables above). `owner` goes to `+0xC`. The base constructor (`0x00D821A0`), the
/// handle/vector initialisers (`0x00A7C930`, `0x00A7C950`, `0x00EAA060`,
/// `0x00A7F290`), the list allocations ([`CONTEXT_LISTS`]), the free-run array
/// ([`free_run_infos`], stored at `+0xC0`) and the spawns ([`CONTEXT_SPAWNS`]) are
/// engine work the caller performs.
pub fn context_defaults(owner: u32) -> BTreeMap<u32, u32> {
    let mut m = BTreeMap::new();
    for (a, b) in ZERO_WORDS {
        for w in a..=b {
            m.insert(w * 4, 0);
        }
    }
    for (w, v) in NONZERO {
        m.insert(w * 4, v);
    }
    m.insert(0xC, owner);
    m
}

/// The free-run array of `0x00BF1BA0`: allocated for 30 (`0x00BE6D80`), then 30
/// infos pushed (vtable `+8`).
pub fn free_run_infos(allocator_ok: bool) -> RecordBuffer<FreeRunInfo> {
    let mut b = RecordBuffer::default();
    b.allocate(FREE_RUN_INFOS, allocator_ok);
    if let Some(d) = b.data.as_mut() {
        d.clear();
        d.extend((0..FREE_RUN_INFOS).map(|_| FreeRunInfo { first: 1 }));
        b.count = FREE_RUN_INFOS;
    }
    b
}

/// The ref-counted allocator of an `AllocatedArray` (`+0x14`): counts at `+4` / `+8`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocatorRef {
    pub uses: i32,
    pub refs: i32,
}

/// Which allocator vtable slots `0x00BF25D0` called.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocatorDrop {
    /// `vtable +4` (uses reached 0).
    pub released: bool,
    /// `vtable +8` (then refs reached 0).
    pub destroyed: bool,
}

/// Original: 0x00BF25D0 (AllocatedArray<FreeRunActivity::Info> destructor)
///
/// Releases the records (`0x00BE6CC0`), drops one use of the allocator (at 0 calls
/// its `+4`, then drops a ref; at 0 calls its `+8`), then as the base `Array`: the
/// capacity and data cleared, and the count cleared only when data was still present
/// (never after the release, so a stale count survives as in the exe).
pub fn free_run_array_drop<T: Clone + Default>(
    buf: &mut RecordBuffer<T>,
    alloc: Option<&mut AllocatorRef>,
) -> AllocatorDrop {
    buf.release();
    let mut d = AllocatorDrop::default();
    if let Some(a) = alloc {
        a.uses -= 1;
        if a.uses == 0 {
            d.released = true;
            a.refs -= 1;
            d.destroyed = a.refs == 0;
        }
    }
    let had = buf.data.take().is_some();
    buf.capacity = 0;
    if had {
        buf.count = 0;
    }
    d
}

/// Original: 0x00BF2680 (StateMachineContextPl0010 typed read)
///
/// Type id registered once from `DAT_01884314` (cell `DAT_01BE9F00`, guard bit
/// `DAT_01BE9F04 & 1`); `begin` / `end` are the stream's vtable `+0x10` / `+0x14`,
/// `body` is `0x00BC9930`. A failed begin returns false.
pub fn context_typed_read(
    cell: &mut TypeIdCell,
    counter: &mut u32,
    begin: impl FnOnce(u32) -> bool,
    body: impl FnOnce() -> bool,
    end: impl FnOnce(u32),
) -> bool {
    let id = cell.get(counter);
    typed_read(id, begin, body, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let m = context_defaults(0xABCD);
        assert_eq!(m[&0xC], 0xABCD);
        assert_eq!(f32::from_bits(m[&0x18C]), 4.0);
        assert_eq!(f32::from_bits(m[&0x184]), 180.0);
        assert_eq!(f32::from_bits(m[&0x33C]), 36.0);
        assert_eq!(f32::from_bits(m[&0x340]), 185.0);
        assert_eq!(f32::from_bits(m[&0x560]), 1.6);
        assert_eq!(f32::from_bits(m[&0x470]), 0.5235988);
        assert_eq!(f32::from_bits(m[&0x574]), 2.6);
        assert_eq!(f32::from_bits(m[&0x5CC]), -1.0);
        assert_eq!(f32::from_bits(m[&0x5D0]), 0.3);
        assert_eq!(f32::from_bits(m[&0x3D8]), 1.0);
        assert_eq!(m[&0x32C], 1);
        assert_eq!(m[&0x408], u32::MAX);
        assert_eq!(m[&0x3F8], 0);
        assert_eq!(m[&0x500], 0);
        assert!(!m.contains_key(&0x0));
    }

    #[test]
    fn lists_and_infos() {
        assert_eq!(CONTEXT_LISTS[1].bytes, 0xE00);
        assert_eq!(CONTEXT_SPAWNS[3].id, 0x4000D);
        let b = free_run_infos(true);
        assert_eq!(b.count, 30);
        assert!(b.data.as_ref().unwrap().iter().all(|i| i.first == 1));
        let b = free_run_infos(false);
        assert!(b.data.is_none() && b.count == 0);
    }

    #[test]
    fn array_drop() {
        let mut b = free_run_infos(true);
        let mut a = AllocatorRef { uses: 1, refs: 1 };
        let d = free_run_array_drop(&mut b, Some(&mut a));
        assert_eq!(d, AllocatorDrop { released: true, destroyed: true });
        assert!(b.data.is_none() && b.capacity == 0 && b.count == 0);
        let mut a = AllocatorRef { uses: 2, refs: 1 };
        assert_eq!(free_run_array_drop(&mut b, Some(&mut a)), AllocatorDrop::default());
        assert_eq!(a.uses, 1);
        let mut a = AllocatorRef { uses: 1, refs: 2 };
        let d = free_run_array_drop(&mut b, Some(&mut a));
        assert!(d.released && !d.destroyed);
        // Stale count without data survives.
        let mut s: RecordBuffer<FreeRunInfo> = RecordBuffer { data: None, count: 3, capacity: 0 };
        free_run_array_drop(&mut s, None);
        assert_eq!(s.count, 3);
    }

    #[test]
    fn typed_read_once_id() {
        let (mut cell, mut counter) = (TypeIdCell::default(), 7);
        let mut seen = 0;
        assert!(context_typed_read(&mut cell, &mut counter, |id| { seen = id; true }, || true, |_| {}));
        assert_eq!((seen, counter), (7, 8));
        assert!(!context_typed_read(&mut cell, &mut counter, |_| false, || true, |_| panic!()));
        assert_eq!(counter, 8);
    }
}
