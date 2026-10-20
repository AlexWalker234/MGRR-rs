//! The engine's DAT member lookups (`Engine: Loaders and resources`,
//! `0x00DE3550`–`0x00DE46D0`). An object's loaded data is a *pair* of DAT
//! archives (slot 0 = the `.dat`, slot 1 = the `.dtt`). A member is named by a
//! packed index: the archive slot in the top 4 bits, the member number in the
//! low 28 bits; `-1` (`NONE`) = not found.
//!
//! Header words used (offsets from the archive start): `+4` count, `+8`
//! offsets, `+0xC` 4-byte extensions, `+0x10` names (`u32` stride, then the
//! names), `+0x14` sizes, `+0x18` hash table (`u32` shift, then the offsets of
//! the bucket table (`u16` per `hash >> shift`, `0xFFFF` empty), the sorted
//! hashes and the `u16` member numbers, all relative to the hash table).

/// "Not found" packed index.
pub const NONE: u32 = 0xFFFF_FFFF;

fn rd(a: &[u8], off: usize) -> Option<u32> {
    a.get(off..off + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn rd16(a: &[u8], off: usize) -> Option<u16> {
    a.get(off..off + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

/// C string at `off` (up to the first NUL, at most `max` bytes).
fn cstr(a: &[u8], off: usize, max: usize) -> &[u8] {
    let s = a.get(off..).unwrap_or(&[]);
    let s = &s[..s.len().min(max)];
    &s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]
}

/// `strstr(hay, needle) != NULL` (`0x00FDBBD0`; an empty needle matches).
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// A loaded object's data: the `.dat` and `.dtt` archives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DatPair<'a> {
    pub slots: [Option<&'a [u8]>; 2],
}

impl<'a> DatPair<'a> {
    pub fn new(dat: Option<&'a [u8]>, dtt: Option<&'a [u8]>) -> Self {
        Self { slots: [dat, dtt] }
    }

    /// Original: 0x00DE3550 (the second word of the pair).
    pub fn second(&self) -> Option<&'a [u8]> {
        self.slots[1]
    }

    /// Original: 0x00DE3570 (set slot `n`).
    pub fn set_slot(&mut self, n: usize, data: Option<&'a [u8]>) {
        self.slots[n] = data;
    }

    /// Original: 0x00DE3580 (slot `n`).
    pub fn slot(&self, n: usize) -> Option<&'a [u8]> {
        self.slots[n]
    }

    /// Original: 0x00DE3590 (file count of the first archive; 0 without one).
    pub fn file_count(&self) -> u32 {
        self.slots[0].and_then(|a| rd(a, 4)).unwrap_or(0)
    }

    fn arch(&self, k: u32) -> Option<&'a [u8]> {
        self.slots.get(k as usize).copied().flatten()
    }

    /// Unpack an index into (archive, member number) when it is in range.
    fn member(&self, idx: u32) -> Option<(&'a [u8], usize)> {
        if idx == NONE {
            return None;
        }
        let a = self.arch(idx >> 28)?;
        let i = idx & 0x0FFF_FFFF;
        (i < rd(a, 4)?).then_some((a, i as usize))
    }

    /// Original: 0x00DE3670 (member size by packed index; 0 when the archive
    /// has no size table). The exe does not check the first archive.
    pub fn member_size_raw(&self, idx: u32) -> u32 {
        self.member(idx)
            .and_then(|(a, i)| {
                let t = rd(a, 0x14)? as usize;
                if t == 0 {
                    return None;
                }
                rd(a, t + i * 4)
            })
            .unwrap_or(0)
    }

    /// Original: 0x00DE3EE0 (member size by packed index; like `0x00DE3670`
    /// but 0 when the first archive is missing).
    pub fn member_size(&self, idx: u32) -> u32 {
        if self.slots[0].is_none() {
            return 0;
        }
        self.member_size_raw(idx)
    }

    /// Original: 0x00DE36A0 (packed index of the `n`-th member of archive `k`
    /// whose 4-byte extension equals `ext`, case-sensitive).
    pub fn ext_index(&self, k: u32, ext: &str, n: u32) -> u32 {
        let Some(a) = self.arch(k) else { return NONE };
        match ext_scan(a, ext.as_bytes(), n) {
            Some(i) => (k << 28).wrapping_add(i),
            None => NONE,
        }
    }

    /// Original: 0x00DE3730 (packed index of a member of archive `k` by name,
    /// case-insensitive).
    pub fn name_index(&self, k: u32, name: &str) -> u32 {
        let Some(a) = self.arch(k) else { return NONE };
        match name_scan(a, |s| s.eq_ignore_ascii_case(name.as_bytes()), 0) {
            Some(i) => (k << 28).wrapping_add(i),
            None => NONE,
        }
    }

    /// Original: 0x00DE37A0 (packed index of a member of archive `k` by name
    /// hash through the archive's hash table).
    pub fn hash_index(&self, k: u32, hash: u32) -> u32 {
        let Some(a) = self.arch(k) else { return NONE };
        match hash_scan(a, hash) {
            Some(i) => (k << 28).wrapping_add(i),
            None => NONE,
        }
    }

    /// Original: 0x00DE3850 (packed index of the `n`-th member of archive `k`
    /// whose name contains `pat`, `strstr`).
    pub fn pattern_index(&self, k: u32, pat: &str, n: u32) -> u32 {
        let Some(a) = self.arch(k) else { return NONE };
        match name_scan(a, |s| contains(s, pat.as_bytes()), n) {
            Some(i) => (k << 28).wrapping_add(i),
            None => NONE,
        }
    }

    /// Original: 0x00DE38D0 (member name by packed index).
    pub fn member_name(&self, idx: u32) -> Option<&'a [u8]> {
        let (a, i) = self.member(idx)?;
        let t = rd(a, 0x10)? as usize;
        if t == 0 {
            return None;
        }
        let stride = rd(a, t)? as usize;
        Some(cstr(a, t + 4 + stride * i, stride))
    }

    /// Original: 0x00DE3C20 (extension of member `n` of the first archive,
    /// copied as at most 4 bytes; `None` without an extension table).
    pub fn ext_of(&self, n: u32) -> Option<&'a [u8]> {
        let a = self.slots[0]?;
        let t = rd(a, 0xC)? as usize;
        if t == 0 || n >= rd(a, 4)? {
            return None;
        }
        Some(cstr(a, t + n as usize * 4, 4))
    }

    /// Original: 0x00DE3CF0 (member data by packed index). The slice runs to
    /// the member's size (or the archive's end without a size table).
    pub fn member_data(&self, idx: u32) -> Option<&'a [u8]> {
        self.slots[0]?;
        let (a, i) = self.member(idx)?;
        let off = rd(a, rd(a, 8)? as usize + i * 4)? as usize;
        if off == 0 {
            return None;
        }
        let rest = a.get(off..)?;
        let size = self.member_size_raw(idx) as usize;
        Some(if size > 0 && size <= rest.len() { &rest[..size] } else { rest })
    }

    /// Original: 0x00DE3D30 (data of the `n`-th member with extension `ext` in
    /// archive `k`).
    pub fn ext_data(&self, k: u32, ext: &str, n: u32) -> Option<&'a [u8]> {
        self.slots[0]?;
        self.member_data(self.ext_index(k, ext, n))
    }

    /// Original: 0x00DE3D80 (data of a member of archive `k` by name; an empty
    /// name gives the first archive itself).
    pub fn name_data(&self, k: u32, name: &str) -> Option<&'a [u8]> {
        let first = self.slots[0]?;
        if name.is_empty() {
            return Some(first);
        }
        self.member_data(self.name_index(k, name))
    }

    /// Original: 0x00DE3DD0 (data of the `n`-th pattern match in archive `k`;
    /// an empty pattern gives the first archive).
    pub fn pattern_data(&self, k: u32, pat: &str, n: u32) -> Option<&'a [u8]> {
        let first = self.slots[0]?;
        if pat.is_empty() {
            return Some(first);
        }
        self.member_data(self.pattern_index(k, pat, n))
    }

    /// Original: 0x00DE3E90 (data of a member of archive `k` by hash).
    pub fn hash_data(&self, k: u32, hash: u32) -> Option<&'a [u8]> {
        self.slots[0]?;
        self.member_data(self.hash_index(k, hash))
    }

    /// Search both archives in order; the first archive with a hit wins.
    fn any(&self, mut f: impl FnMut(&'a [u8]) -> Option<u32>) -> u32 {
        for k in 0..2u32 {
            if let Some(i) = self.arch(k).and_then(&mut f) {
                let idx = (k << 28).wrapping_add(i);
                if idx != NONE {
                    return idx;
                }
            }
        }
        NONE
    }

    /// Original: 0x00DE3F20 (the `n`-th member with extension `ext`, searched
    /// in the `.dat` and then the `.dtt`; `n` counts within one archive).
    pub fn ext_index_any(&self, ext: &str, n: u32) -> u32 {
        self.any(|a| ext_scan(a, ext.as_bytes(), n))
    }

    /// Original: 0x00DE3FD0 (member by name over both archives).
    pub fn name_index_any(&self, name: &str) -> u32 {
        self.any(|a| name_scan(a, |s| s.eq_ignore_ascii_case(name.as_bytes()), 0))
    }

    /// Original: 0x00DE4130 (the `n`-th pattern match over both archives).
    pub fn pattern_index_any(&self, pat: &str, n: u32) -> u32 {
        self.any(|a| name_scan(a, |s| contains(s, pat.as_bytes()), n))
    }

    /// Original: 0x00DE44B0 (data of the `n`-th member with an extension).
    pub fn ext_data_any(&self, ext: &str, n: u32) -> Option<&'a [u8]> {
        self.slots[0]?;
        self.member_data(self.ext_index_any(ext, n))
    }

    /// Original: 0x00DE4500 (data of a member by name; empty name → the
    /// first archive).
    pub fn name_data_any(&self, name: &str) -> Option<&'a [u8]> {
        let first = self.slots[0]?;
        if name.is_empty() {
            return Some(first);
        }
        self.member_data(self.name_index_any(name))
    }

    /// Original: 0x00DE4550 (data of the `n`-th member whose name contains
    /// `pat`, e.g. `_col.hkx`; empty pattern → the first archive).
    pub fn pattern_data_any(&self, pat: &str, n: u32) -> Option<&'a [u8]> {
        let first = self.slots[0]?;
        if pat.is_empty() {
            return Some(first);
        }
        self.member_data(self.pattern_index_any(pat, n))
    }

    /// Original: 0x00DE46D0 (size of the `n`-th pattern match; 0 for an empty
    /// pattern or a missing first archive).
    pub fn pattern_size_any(&self, pat: &str, n: u32) -> u32 {
        if self.slots[0].is_none() || pat.is_empty() {
            return 0;
        }
        match self.pattern_index_any(pat, n) {
            NONE => 0,
            idx => self.member_size_raw(idx),
        }
    }
}

/// Member number of the `n`-th extension match (`strcmp` against the 4-byte
/// slot) in one archive.
fn ext_scan(a: &[u8], ext: &[u8], n: u32) -> Option<u32> {
    let t = rd(a, 0xC)? as usize;
    if t == 0 {
        return None;
    }
    let count = rd(a, 4)?;
    let mut seen = 0;
    for i in 0..count {
        if cstr(a, t + i as usize * 4, 4) == ext {
            if n <= seen {
                return Some(i);
            }
            seen += 1;
        }
    }
    None
}

/// Member number of the `n`-th name accepted by `f` in one archive.
fn name_scan(a: &[u8], mut f: impl FnMut(&[u8]) -> bool, n: u32) -> Option<u32> {
    let t = rd(a, 0x10)? as usize;
    if t == 0 {
        return None;
    }
    let stride = rd(a, t)? as usize;
    let count = rd(a, 4)?;
    let mut seen = 0;
    for i in 0..count {
        if f(cstr(a, t + 4 + i as usize * stride, stride)) {
            if n <= seen {
                return Some(i);
            }
            seen += 1;
        }
    }
    None
}

/// Member number for `hash` through the archive's hash table (`+0x18`).
fn hash_scan(a: &[u8], hash: u32) -> Option<u32> {
    let h = rd(a, 0x18)? as usize;
    if h == 0 {
        return None;
    }
    let shift = (rd(a, h)? & 0x1F) as u32;
    let buckets = h + rd(a, h + 4)? as usize;
    let hashes = h + rd(a, h + 8)? as usize;
    let indices = h + rd(a, h + 0xC)? as usize;
    let start = rd16(a, buckets + (hash >> shift) as usize * 2)?;
    if start == 0xFFFF {
        return None;
    }
    let count = rd(a, 4)?;
    let first = rd(a, hashes + start as usize * 4)? >> shift;
    let mut i = start as u32;
    while i <= count.wrapping_sub(1) {
        let v = rd(a, hashes + i as usize * 4)?;
        if v >> shift != first {
            break;
        }
        if v == hash {
            return rd16(a, indices + i as usize * 2).map(u32::from);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DAT with members (name, ext, bytes) and a one-bucket-per-hash table.
    pub(crate) fn build(members: &[(&str, &str, &[u8])], hashes: &[u32]) -> Vec<u8> {
        let n = members.len();
        let stride = 16usize;
        let offs_t = 0x20;
        let ext_t = offs_t + n * 4;
        let names_t = ext_t + n * 4;
        let sizes_t = names_t + 4 + n * stride;
        let hash_t = sizes_t + n * 4;
        // hash table: shift 31 (two buckets), bucket table, hashes, indices
        let mut ht = vec![];
        ht.extend(31u32.to_le_bytes());
        ht.extend(16u32.to_le_bytes());
        ht.extend(20u32.to_le_bytes());
        ht.extend((20 + 4 * n as u32).to_le_bytes());
        let mut sorted: Vec<(u32, u16)> = hashes.iter().enumerate().map(|(i, &h)| (h, i as u16)).collect();
        sorted.sort();
        let b0 = sorted.iter().position(|(h, _)| h >> 31 == 0).map_or(0xFFFF, |p| p as u16);
        let b1 = sorted.iter().position(|(h, _)| h >> 31 == 1).map_or(0xFFFF, |p| p as u16);
        ht.extend(b0.to_le_bytes());
        ht.extend(b1.to_le_bytes());
        for (h, _) in &sorted {
            ht.extend(h.to_le_bytes());
        }
        for (_, i) in &sorted {
            ht.extend(i.to_le_bytes());
        }
        let mut data_off = hash_t + ht.len();
        let mut d = vec![0u8; data_off];
        d[..4].copy_from_slice(b"DAT\0");
        let w = |d: &mut Vec<u8>, o: usize, v: u32| d[o..o + 4].copy_from_slice(&v.to_le_bytes());
        w(&mut d, 4, n as u32);
        w(&mut d, 8, offs_t as u32);
        w(&mut d, 0xC, ext_t as u32);
        w(&mut d, 0x10, names_t as u32);
        w(&mut d, 0x14, sizes_t as u32);
        w(&mut d, 0x18, if hashes.is_empty() { 0 } else { hash_t as u32 });
        w(&mut d, names_t, stride as u32);
        d[hash_t..hash_t + ht.len()].copy_from_slice(&ht);
        for (i, (name, ext, bytes)) in members.iter().enumerate() {
            w(&mut d, offs_t + i * 4, data_off as u32);
            d[ext_t + i * 4..ext_t + i * 4 + ext.len()].copy_from_slice(ext.as_bytes());
            let no = names_t + 4 + i * stride;
            d[no..no + name.len()].copy_from_slice(name.as_bytes());
            w(&mut d, sizes_t + i * 4, bytes.len() as u32);
            d.extend_from_slice(bytes);
            data_off += bytes.len();
        }
        d
    }

    #[test]
    fn lookups() {
        let dat = build(
            &[("a_col.hkx", "hkx", b"AA"), ("b.wmb", "wmb", b"BBB"), ("c_col.hkx", "hkx", b"C")],
            &[0x8000_0001, 0x0000_0010, 0x8000_0002],
        );
        let dtt = build(&[("t.wtp", "wtp", b"TT")], &[]);
        let p = DatPair::new(Some(&dat), Some(&dtt));
        assert_eq!(p.file_count(), 3);
        assert_eq!(p.ext_index(0, "hkx", 1), 2);
        assert_eq!(p.name_index(0, "B.WMB"), 1);
        assert_eq!(p.pattern_index(0, "_col", 1), 2);
        assert_eq!(p.member_name(2), Some(&b"c_col.hkx"[..]));
        assert_eq!(p.ext_of(1), Some(&b"wmb"[..]));
        assert_eq!(p.member_data(1), Some(&b"BBB"[..]));
        assert_eq!(p.hash_index(0, 0x8000_0002), 2);
        assert_eq!(p.hash_index(0, 0x0000_0010), 1);
        assert_eq!(p.hash_index(0, 0x0000_0011), NONE);
        assert_eq!(p.hash_data(0, 0x8000_0001), Some(&b"AA"[..]));
        assert_eq!(p.name_index_any("t.wtp"), 0x1000_0000);
        assert_eq!(p.ext_data_any("wtp", 0), Some(&b"TT"[..]));
        assert_eq!(p.pattern_data_any("_col.hkx", 1), Some(&b"C"[..]));
        assert_eq!(p.pattern_size_any("_col.hkx", 0), 2);
        assert_eq!(p.name_data_any(""), Some(&dat[..]));
        assert_eq!(p.member_size(0x1000_0000), 2);
        assert_eq!(DatPair::default().name_data_any("b.wmb"), None);
    }
}
