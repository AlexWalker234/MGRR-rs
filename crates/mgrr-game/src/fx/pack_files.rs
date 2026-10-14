//! Effect pack sub-file name building and file-range test (`0x00EC7630`,
//! `0x00EC77E0`, `0x00EC78F0`, `0x00EC7A30`). The pack's `header.bxm` lookups
//! (element by index, then an attribute) stay with the XML reader; these are the
//! name formats and the slot each file is requested from.

/// Which of the pack's two file slots a name is looked up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackSlot {
    First,
    Second,
}

/// One file request: slot and file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFileRequest {
    pub slot: PackSlot,
    pub name: String,
}

/// Original: 0x00EC7630 (is a pack file's data pointer inside `[start, start+len)`)
///
/// `files` holds the pack's two data pointers (0 = not loaded). True when
/// either is non-zero, `>= start` and `< start + len` (unsigned compares).
pub fn pack_file_in_range(files: [u32; 2], start: u32, len: u32) -> bool {
    let end = start.wrapping_add(len);
    files.iter().any(|&p| !(p == 0 || p < start || end <= p))
}

/// `NNN` from the `DAT_016CACF0` table (stride 4, entries "000", "001", ...).
fn three_digits(index: u32) -> String {
    format!("{:03}", index)
}

/// Original: 0x00EC77E0 (texture `NNN.wtb`, looked up in file slot 1)
pub fn texture_wtb_request(index: u32) -> PackFileRequest {
    PackFileRequest { slot: PackSlot::Second, name: format!("{}.wtb", three_digits(index)) }
}

/// Original: 0x00EC78F0 (texture pair `NNN.wta` in slot 0 and `NNN.wtp` in slot 1)
pub fn texture_pair_requests(index: u32) -> [PackFileRequest; 2] {
    let n = three_digits(index);
    [
        PackFileRequest { slot: PackSlot::First, name: format!("{n}.wta") },
        PackFileRequest { slot: PackSlot::Second, name: format!("{n}.wtp") },
    ]
}

/// Original: 0x00EC7A30 (model pair: low 16 bits as four lowercase hex digits,
/// `.dat` in slot 0 and `.dtt` in slot 1)
pub fn model_pair_requests(id: u32) -> [PackFileRequest; 2] {
    let h = format!("{:04x}", id & 0xFFFF);
    [
        PackFileRequest { slot: PackSlot::First, name: format!("{h}.dat") },
        PackFileRequest { slot: PackSlot::Second, name: format!("{h}.dtt") },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_test() {
        assert!(pack_file_in_range([0, 0x1500], 0x1000, 0x1000));
        assert!(!pack_file_in_range([0, 0x2000], 0x1000, 0x1000));
        assert!(!pack_file_in_range([0, 0], 0, 0x1000));
        assert!(pack_file_in_range([0x1000, 0], 0x1000, 1));
    }

    #[test]
    fn names() {
        assert_eq!(texture_wtb_request(7).name, "007.wtb");
        assert_eq!(texture_pair_requests(42)[1].name, "042.wtp");
        let m = model_pair_requests(0x1A2B);
        assert_eq!((m[0].name.as_str(), m[1].name.as_str()), ("1a2b.dat", "1a2b.dtt"));
        assert_eq!(m[1].slot, PackSlot::Second);
    }
}
