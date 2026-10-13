//! The phase's sub-phase order and the phase-id groups.
//!
//! The phase object holds the sub-phase table of the running phase (records of 0x2C bytes in
//! the order of `<phase>_sub.bxm`, the name hash at `+0x20`), the running sub-phase's name hash
//! (`+0x38`) and name (`+0x3C`), and the phase id (`+0x34`). Scripts ask where the running
//! sub-phase lies against a named one (`pa15.cpp` uses it to keep an effect area on only up to
//! `waterway_start`), and the camera factors restrict an entry to a range of sub-phases.
//!
//! | Address | Item |
//! |---|---|
//! | `0x00D4EF90` | [`SubPhaseTable::index_of_name`] |
//! | `0x00D45910` | [`SubPhaseTable::index_of_hash`] |
//! | `0x00D45980` | [`SubPhaseTable::index_of_exact`] |
//! | `0x00D4F0B0` / `0x00D4F120` | [`SubPhaseTable::target_before_current`] |
//! | `0x00D45A70` | [`SubPhaseTable::current_is`] |
//! | `0x00D466F0` / `0x00D46710` / `0x00D46780` / `0x00D467A0` | [`in_group_c_or_d`], [`is_sam_or_dlc`], [`in_group_c`], [`in_group_d`] |

use mgrr_formats::mcd::label_hash;

/// The running phase's sub-phases in table order, and the running one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubPhaseTable {
    names: Vec<String>,
    /// `crc32(lowercase(name)) & 0x7FFFFFFF` of each (`0x00E03EA0`), the table's `+0x20`.
    hashes: Vec<u32>,
    /// The running sub-phase's name (`+0x3C`); its hash is `+0x38`.
    pub current: String,
}

impl SubPhaseTable {
    pub fn new(names: &[String], current: &str) -> SubPhaseTable {
        SubPhaseTable { hashes: names.iter().map(|n| label_hash(n)).collect(), names: names.to_vec(), current: current.to_string() }
    }

    /// `0x00D45910` (the table part): the first record with this hash; −1 when none.
    pub fn index_of_hash(&self, hash: u32) -> i32 {
        self.hashes.iter().position(|&h| h == hash).map_or(-1, |i| i as i32)
    }

    /// `0x00D4EF90`: the record whose hash is that of `name`; −1 for no name or no record.
    pub fn index_of_name(&self, name: &str) -> i32 {
        if name.is_empty() {
            return -1;
        }
        self.index_of_hash(label_hash(name))
    }

    /// `0x00D45980`: the running sub-phase's record found by comparing the name strings (not
    /// the hashes); −1 when there is none.
    pub fn index_of_exact(&self) -> i32 {
        self.names.iter().position(|n| *n == self.current).map_or(-1, |i| i as i32)
    }

    /// `0x00D45A70`: the running sub-phase's hash is that of `name`.
    pub fn current_is(&self, name: &str) -> bool {
        label_hash(&self.current) == label_hash(name)
    }

    /// `0x00D4F0B0` (`0x00D4F120` hashes the name first): `target` is an earlier sub-phase than
    /// the running one; `at_target` when it is the running one. A name the table lacks makes
    /// the exe log it and answer false. The running index is looked up by hash
    /// ([`index_of_name`](Self::index_of_name)); a running sub-phase outside the table is −1,
    /// which no record precedes.
    pub fn target_before_current(&self, target: &str, at_target: bool) -> bool {
        let t = self.index_of_name(target);
        if t < 0 {
            return false;
        }
        let c = self.index_of_name(&self.current);
        if c == t {
            at_target
        } else {
            t < c
        }
    }
}

/// `0x00D466F0`: phase ids 0xC00..0xCFF and 0xD00..0xDFF (`id & 0xF00`).
pub fn in_group_c_or_d(phase: u32) -> bool {
    matches!(phase & 0xF00, 0xC00 | 0xD00)
}

/// `0x00D46710`: ids 0xE21..=0xE50, 0xC71..=0xC75, or 0xC00..=0xCF0. (The exe's last test,
/// `0xD71 <= id <= 0xC75`, can never hold; it is left out.)
pub fn is_sam_or_dlc(phase: u32) -> bool {
    (0xE21..=0xE50).contains(&phase) || (0xC71..=0xC75).contains(&phase) || (0xC00..=0xCF0).contains(&phase)
}

/// `0x00D46780`.
pub fn in_group_c(phase: u32) -> bool {
    phase & 0xF00 == 0xC00
}

/// `0x00D467A0`.
pub fn in_group_d(phase: u32) -> bool {
    phase & 0xF00 == 0xD00
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(cur: &str) -> SubPhaseTable {
        let names: Vec<String> = ["start", "city_start", "waterway_start", "waterway", "btl_ray02_1_start"].iter().map(|s| s.to_string()).collect();
        SubPhaseTable::new(&names, cur)
    }

    #[test]
    fn order_queries() {
        let t = table("city_start");
        assert_eq!(t.index_of_name("waterway_start"), 2);
        assert_eq!(t.index_of_name("Waterway_Start"), 2, "hash is case-insensitive");
        assert_eq!(t.index_of_name("nope"), -1);
        assert_eq!(t.index_of_name(""), -1);
        assert_eq!(t.index_of_exact(), 1);
        assert!(t.current_is("CITY_START"));
        // "start" lies before the running one; "waterway" after it.
        assert!(t.target_before_current("start", false));
        assert!(!t.target_before_current("waterway", true));
        // The running sub-phase answers with the given value; an unknown name false.
        assert!(t.target_before_current("city_start", true));
        assert!(!t.target_before_current("city_start", false));
        assert!(!t.target_before_current("nope", true));
        // A running sub-phase outside the table: nothing precedes it.
        assert!(!table("test").target_before_current("start", true));
        assert_eq!(table("test").index_of_exact(), -1);
    }

    #[test]
    fn phase_groups() {
        assert!(in_group_c_or_d(0xC05) && in_group_c_or_d(0xD71) && !in_group_c_or_d(0xA10));
        assert!(in_group_c(0xC00) && !in_group_c(0xD00) && in_group_d(0xD20));
        for p in [0xE21, 0xE50, 0xC71, 0xC75, 0xC00, 0xCF0] {
            assert!(is_sam_or_dlc(p), "{p:#x}");
        }
        for p in [0xE20, 0xE51, 0xCF1, 0xD71, 0xD75, 0xA10] {
            assert!(!is_sam_or_dlc(p), "{p:#x}");
        }
    }
}
