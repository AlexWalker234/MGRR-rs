//! The territory loader (`_territory.bxm`): the area shapes of a phase's
//! enemy territories (`soFlag0..3`, see `enemy/em0010/ledge.rs`), read from
//! the `PRIM` children of the binary XML into one buffer of shape records.

use crate::area_shape::{record_size, AreaShape};
use crate::cloth_bxm::Bxm;

/// The 32-byte descriptor handed to the registry at `this+0x20` (vt+8)
/// for each shape, before the shape itself is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerritoryDesc {
    /// Word 0: only bit 31 is set by the loader (`|= 0x80000000`); the
    /// other bits are whatever was on the stack.
    // DEVIATION: the uninitialised low 31 bits of word 0 (stack contents,
    // kept across children) are not modelled; words 1..6 are 0.
    pub flag: bool,
    /// Word 7: the shape record's byte offset in the buffer (the exe stores
    /// the record pointer).
    pub record: u32,
}

/// One loaded shape record.
#[derive(Debug, Clone, PartialEq)]
pub struct TerritoryRecord {
    /// Byte offset in the buffer.
    pub offset: u32,
    pub kind: u8,
    pub shape: AreaShape,
}

/// The loaded buffer (`this+0x24`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TerritoryBuffer {
    /// Total size: the sum of [`record_size`] over every child.
    pub bytes: u32,
    pub records: Vec<TerritoryRecord>,
}

/// The log line when the buffer cannot be allocated (`0x016A6A6C`).
pub const ALLOC_FAILED: &str = "ナワバリ当たり登録用バッファの確保ができませんでした";

/// Load the territory shapes:
/// 1. under the root's `PRIM` node, sum the record size (`0x00D90360`) of
///    each child's `Type` byte (`0x00E067B0`, 0xFF when absent → size 0);
/// 2. allocate that many bytes (`0x00DD29B0(size, 0x20, 0, 0)`); on failure
///    log [`ALLOC_FAILED`] and return `None` (`this+0x24` = 0);
/// 3. for each child again: read `Type`, `register` the descriptor
///    (`this+0x20` vt+8), read the shape into the record (`0x00D95780(ptr,
///    kind, xml, node)`, here `read_shape`) and advance by its record size.
///
/// `read_u8` is `0x00E067B0` (leaves the value untouched when the node is
/// missing); `alloc_ok` stands in for the allocator's result.
///
/// Original: 0x00C49A40
pub fn load_territory<B: Bxm>(
    xml: &B,
    read_u8: &mut dyn FnMut(i32, &mut u8),
    alloc_ok: &mut dyn FnMut(u32) -> bool,
    register: &mut dyn FnMut(TerritoryDesc),
    read_shape: &mut dyn FnMut(u8, i32) -> AreaShape,
    log: &mut dyn FnMut(&str),
) -> Option<TerritoryBuffer> {
    let prim = xml.find(xml.root(), "PRIM");
    let mut kind_of = |child: i32| {
        let mut k = 0xFF;
        read_u8(xml.find(child, "Type"), &mut k);
        k
    };
    let mut bytes = 0;
    let mut i = 0;
    while i < xml.child_count(prim) {
        bytes += record_size(kind_of(xml.child_at(prim, i)));
        i += 1;
    }
    if !alloc_ok(bytes) {
        log(ALLOC_FAILED);
        return None;
    }
    let mut buf = TerritoryBuffer { bytes, records: Vec::new() };
    let mut offset = 0;
    let mut i = 0;
    while i < xml.child_count(prim) {
        let child = xml.child_at(prim, i);
        let kind = kind_of(child);
        register(TerritoryDesc { flag: true, record: offset });
        let shape = read_shape(kind, child);
        buf.records.push(TerritoryRecord { offset, kind, shape });
        offset += record_size(kind);
        i += 1;
    }
    Some(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Root 0 → PRIM 1 → children 10.. with a `Type` node 100 + child.
    struct Xml(Vec<Option<u8>>);
    impl Bxm for Xml {
        fn root(&self) -> i32 {
            0
        }
        fn find(&self, node: i32, name: &str) -> i32 {
            match (node, name) {
                (0, "PRIM") => 1,
                (n, "Type") if n >= 10 && self.0[(n - 10) as usize].is_some() => 100 + n,
                _ => -1,
            }
        }
        fn child_count(&self, node: i32) -> u32 {
            if node == 1 { self.0.len() as u32 } else { 0 }
        }
        fn child_at(&self, _: i32, i: u32) -> i32 {
            10 + i as i32
        }
        fn read_u32(&self, _: i32) -> u32 {
            0
        }
        fn read_f32(&self, _: i32) -> f32 {
            0.0
        }
        fn read_vec3(&self, _: i32) -> [f32; 3] {
            [0.0; 3]
        }
    }

    #[test]
    fn loads_records_in_order() {
        let xml = Xml(vec![Some(0), Some(3), None, Some(5)]);
        let mut read_u8 = |n: i32, out: &mut u8| {
            if n >= 110 {
                *out = xml.0[(n - 110) as usize].unwrap();
            }
        };
        let mut sizes = Vec::new();
        let mut descs = Vec::new();
        let mut reads = Vec::new();
        let buf = load_territory(
            &xml,
            &mut read_u8,
            &mut |n| {
                sizes.push(n);
                true
            },
            &mut |d| descs.push(d),
            &mut |k, n| {
                reads.push((k, n));
                AreaShape { kind: k, ..Default::default() }
            },
            &mut |_| panic!("no log"),
        )
        .unwrap();
        assert_eq!(sizes, vec![0x60 + 0x460 + 0xC0]);
        assert_eq!(buf.bytes, 0x60 + 0x460 + 0xC0);
        let offs: Vec<u32> = buf.records.iter().map(|r| r.offset).collect();
        assert_eq!(offs, vec![0, 0x60, 0x4C0, 0x4C0]);
        assert_eq!(descs.iter().map(|d| d.record).collect::<Vec<_>>(), offs);
        assert_eq!(reads, vec![(0, 10), (3, 11), (0xFF, 12), (5, 13)]);
    }

    #[test]
    fn alloc_failure_logs() {
        let xml = Xml(vec![Some(1)]);
        let mut logged = Vec::new();
        let r = load_territory(&xml, &mut |_, o| *o = 1, &mut |_| false, &mut |_| panic!(), &mut |_, _| panic!(), &mut |s| logged.push(s.to_string()));
        assert!(r.is_none());
        assert_eq!(logged, vec![ALLOC_FAILED.to_string()]);
    }
}
