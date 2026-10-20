//! Small engine lookups from the loader passes: the interned string pool
//! (`0x008D93A0`) and the `(kind, id)` record index of the text tables
//! (`0x00E86520`).

use std::collections::BTreeMap;

/// One pooled string (`+0x10` key, `+0x14` text, `+0x18` references).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PooledString {
    pub text: String,
    pub refs: u32,
}

/// The interned string pool: a tree keyed by the caller's hash, under a
/// critical section in the exe (`&mut self` here).
#[derive(Debug, Default)]
pub struct StringPool {
    pub entries: BTreeMap<u32, PooledString>,
}

impl StringPool {
    /// Original: 0x008D93A0 (find by hash key and take a reference, or add a
    /// copy of `text` with one reference). The key alone identifies a string:
    /// a second text with the same key shares the first one's entry.
    pub fn intern(&mut self, key: u32, text: &str) -> &PooledString {
        let e = self.entries.entry(key).and_modify(|e| e.refs += 1).or_insert_with(|| PooledString { text: text.to_owned(), refs: 1 });
        e
    }
}

/// One `(kind, id)` record of a text table (100-byte records at `+0x50`,
/// count `+0x58` of the table header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindId {
    pub kind: i32,
    pub id: u32,
}

/// Kind whose id is its own index.
pub const KIND_DIRECT: i32 = 0x7F0000;

/// Original: 0x00E86520 (index of a `(kind, id)` record, low 16 bits; kind
/// `0x7F0000` returns the id's low 16 bits; not found → −1).
pub fn kind_id_index(records: &[KindId], kind: i32, id: u32) -> u32 {
    if kind == KIND_DIRECT {
        return id & 0xFFFF;
    }
    records.iter().position(|r| r.kind == kind && r.id == id).map_or(0xFFFF_FFFF, |i| i as u32 & 0xFFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_and_index() {
        let mut p = StringPool::default();
        assert_eq!(p.intern(7, "a").refs, 1);
        assert_eq!(p.intern(7, "b"), &PooledString { text: "a".into(), refs: 2 });
        let r = [KindId { kind: 1, id: 5 }, KindId { kind: 2, id: 5 }];
        assert_eq!(kind_id_index(&r, 2, 5), 1);
        assert_eq!(kind_id_index(&r, 3, 5), 0xFFFF_FFFF);
        assert_eq!(kind_id_index(&r, KIND_DIRECT, 0x12345), 0x2345);
    }
}
