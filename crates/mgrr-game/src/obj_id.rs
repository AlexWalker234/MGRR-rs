//! Object id helpers (`Engine: Object base`). An object id carries its class in
//! bits 16..19 (`id & 0xF0000`), a serial in the low 16 bits and, for
//! downloadable content, a pack code in the top byte. These are pure functions
//! over the id; the class-to-prefix and DLC tables are the exe's own data
//! (`0x01890198`, `0x018901F8`), and the remap pairs come from `0x0189E8A0`.

use crate::enemy::item_possession::is_special_id;
use crate::player::id_tables::{
    c13980, c139a0, c139f0, c13a30, c13a70, c13a90, c13ab0, c13af0, c13b10,
};

/// The "no object" id.
pub const OBJ_INVALID: u32 = 0xFFFF_FFFF;
/// The null-object id (class 0x70000 serial 0, but special-cased by name).
pub const OBJ_NULL: u32 = 0x0070_0000;

/// Class prefix table at `0x01890198`.
pub const CLASS_PREFIXES: [(u32, &str); 12] = [
    (0x10000, "pl"),
    (0x20000, "em"),
    (0x30000, "wp"),
    (0x40000, "et"),
    (0x50000, "ef"),
    (0x60000, "es"),
    (0x70000, "it"),
    (0xA0000, "ui"),
    (0x90000, "sc"),
    (0xD0000, "bm"),
    (0xE0000, "bh"),
    (0xF0000, "ba"),
];

/// DLC pack prefix table at `0x018901F8` (matched on the top byte).
pub const DLC_PREFIXES: [(u32, &str); 2] = [(0x1100_0000, "HAKO"), (0x1200_0000, "ASSET")];

#[inline]
pub fn class_of(id: u32) -> u32 {
    id & 0xF0000
}

fn class_prefix(class: u32) -> Option<&'static str> {
    CLASS_PREFIXES.iter().find(|(c, _)| *c == class).map(|(_, p)| *p)
}

fn hex_lower(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        _ => None,
    }
}

/// Class prefix (first two characters, case-insensitive) plus four
/// lower-case hex digits; `None` on any mismatch.
fn parse_class_hex(s: &str) -> Option<u32> {
    let b = s.as_bytes();
    let pre = b.get(..2)?;
    let class = CLASS_PREFIXES.iter().find(|(_, p)| p.as_bytes().eq_ignore_ascii_case(pre))?.0;
    let mut v = 0;
    for i in 2..6 {
        v = v * 16 + hex_lower(*b.get(i)?)?;
    }
    Some(class + v)
}

/// Original: 0x009FDE60 (object name to id; -1 on failure). A name with `_`
/// whose first token is a DLC pack name (case-insensitive) is read as pack +
/// class + id from the second token; any other name is parsed whole as class
/// prefix + four lower-case hex digits.
pub fn name_to_id(name: &str) -> i32 {
    if name.contains('_') {
        let mut toks = name.split('_').filter(|t| !t.is_empty());
        let Some(first) = toks.next() else { return -1 };
        if let Some(dlc) = DLC_PREFIXES.iter().find(|(_, p)| p.eq_ignore_ascii_case(first)) {
            // The exe dereferences a missing second token; -1 here.
            return toks.next().and_then(parse_class_hex).map_or(-1, |v| dlc.0.wrapping_add(v) as i32);
        }
    }
    parse_class_hex(name).map_or(-1, |v| v as i32)
}

#[cfg(test)]
#[test]
fn name_to_id_parses() {
    assert_eq!(name_to_id("pl0010"), 0x10010);
    assert_eq!(name_to_id("EM00a0"), 0x200A0);
    assert_eq!(name_to_id("pl00A0"), -1);
    assert_eq!(name_to_id("pl01"), -1);
    assert_eq!(name_to_id("hako_wp1234"), 0x1103_1234);
    assert_eq!(name_to_id("__ASSET__bm0001"), 0x120D_0001);
    assert_eq!(name_to_id("HAKO"), -1);
    assert_eq!(name_to_id("HAKO_"), -1);
    assert_eq!(name_to_id("zz0000"), -1);
}

/// Original: 0x009F8EA0 (object id to name). Returns the name and the exe's
/// success flag (`true` only when a prefix was found). `underscore` picks `_`
/// over `\` between a DLC pack prefix and the class name. The exe's
/// "eObjInvalid" strings are unreachable: 0xFFFFFFFF has a pack byte and no
/// pack prefix, so it yields an empty name.
pub fn id_to_name(id: u32, underscore: bool) -> (String, bool) {
    if id & 0xFF00_0000 == 0 {
        // Plain ids match the prefix table on the full upper half-word.
        if let Some(p) = CLASS_PREFIXES.iter().find(|(c, _)| *c == id & 0xFFFF_0000) {
            return (format!("{}{:04x}", p.1, id & 0xFFFF), true);
        }
        let s = match id {
            OBJ_INVALID => "eObjInvalid",
            OBJ_NULL => "Null",
            _ => "Unknow",
        };
        return (s.to_string(), false);
    }
    let Some(dlc) = DLC_PREFIXES.iter().find(|(c, _)| *c == id & 0xFF00_0000) else {
        return (String::new(), false);
    };
    let sep = if underscore { '_' } else { '\\' };
    if let Some(p) = class_prefix(class_of(id)) {
        return (format!("{}{}{}{:04x}", dlc.1, sep, p, id & 0xFFFF), true);
    }
    let s = match id {
        OBJ_INVALID => "eObjInvalid",
        OBJ_NULL => "eObjNull",
        _ => "Unknow!!",
    };
    (s.to_string(), false)
}

/// Original: 0x009F92A0 (class prefix of an id).
pub fn id_class_prefix(id: u32) -> Option<&'static str> {
    class_prefix(class_of(id))
}

/// Original: 0x009F92F0 (serial of an id as four lower-case hex digits).
pub fn id_serial_hex(id: u32) -> String {
    format!("{:04x}", id & 0xFFFF)
}

/// Original: 0x009F9320 (scene or `bm` class).
pub fn is_sc_or_bm(id: u32) -> bool {
    matches!(class_of(id), 0x90000 | 0xD0000)
}
/// Original: 0x009F9350 (player class).
pub fn is_pl(id: u32) -> bool {
    class_of(id) == 0x10000
}
/// Original: 0x009F93B0 (enemy class).
pub fn is_em(id: u32) -> bool {
    class_of(id) == 0x20000
}
/// Original: 0x009F9400 (weapon class).
pub fn is_wp(id: u32) -> bool {
    class_of(id) == 0x30000
}
/// Original: 0x009F9420 (effect class).
pub fn is_ef(id: u32) -> bool {
    class_of(id) == 0x50000
}
/// Original: 0x009F9460 (`bm` class).
pub fn is_bm(id: u32) -> bool {
    class_of(id) == 0xD0000
}
/// Original: 0x009F9480 (`ba` class).
pub fn is_ba(id: u32) -> bool {
    class_of(id) == 0xF0000
}
/// Original: 0x009F94A0 (`bh` class).
pub fn is_bh(id: u32) -> bool {
    class_of(id) == 0xE0000
}
/// Original: 0x009F94C0 (item class).
pub fn is_it(id: u32) -> bool {
    class_of(id) == 0x70000
}

/// Original: 0x009F9500 (DLC id: valid and a pack byte present).
pub fn is_dlc_id(id: u32) -> bool {
    id != OBJ_INVALID && id & 0xFF00_0000 != 0
}

/// Original: 0x009F95C0. The 0x400FD / 0x44010 / 0x20122 and 0xAF000 checks
/// in the exe can never decide the result (earlier class tests catch them)
/// and are folded away here.
pub fn id_95c0(id: u32) -> bool {
    match class_of(id) {
        0x10000 | 0x20000 | 0x30000 | 0x40000 | 0x60000 | 0xF0000 => return true,
        0xA0000 => return id & 0xF000 == 0,
        _ => {}
    }
    match id {
        0x71000 | 0x71002 | 0x71004 => true,
        0x80_0001 | 0x80_0004 => true,
        _ => false,
    }
}

/// Original: 0x009F9670 (not the bare effect-class id).
pub fn not_bare_ef(id: u32) -> bool {
    id != 0x50000
}

/// Id list tested by 0x009F96E0 (three blocks of 21: base, 0xC000 and 0x8000
/// variants).
pub const LIST_96E0: [u32; 63] = [
    0x30040, 0x30041, 0x30042, 0x3004f, 0x30020, 0x30021, 0x30030, 0x30031, 0x30050, 0x30060,
    0x30070, 0x31003, 0x31004, 0x31012, 0x31013, 0x31030, 0x31040, 0x31050, 0x30090, 0x2014f,
    0x2015f, 0x3c040, 0x3c041, 0x3c042, 0x3c04f, 0x3c020, 0x3c021, 0x3c030, 0x3c031, 0x3c050,
    0x3c060, 0x3c070, 0x3d003, 0x3d004, 0x3d012, 0x3d013, 0x3d030, 0x3d040, 0x3d050, 0x3c090,
    0x2c14f, 0x2c15f, 0x38040, 0x38041, 0x38042, 0x3804f, 0x38020, 0x38021, 0x38030, 0x38031,
    0x38050, 0x38060, 0x38070, 0x39003, 0x39004, 0x39012, 0x39013, 0x39030, 0x39040, 0x39050,
    0x38090, 0x2814f, 0x2815f,
];

/// Original: 0x009F96E0 (membership in `LIST_96E0`).
pub fn in_list_96e0(id: u32) -> bool {
    LIST_96E0.contains(&id)
}

/// Id list tested by 0x009F9970.
pub const LIST_9970: [u32; 13] = [
    0x31011, 0x31031, 0x31041, 0x31051, 0x310a1, 0x31002, 0x310e1, 0x3b000, 0x40001, 0x40002,
    0x40060, 0x40501, 0x40520,
];

/// Original: 0x009F9970 (membership in `LIST_9970`).
pub fn in_list_9970(id: u32) -> bool {
    LIST_9970.contains(&id)
}

/// Player-class ids listed at `0x0165BEA0`, used by 0x009F9A00.
pub const PL_LIST_BEA0: [u32; 6] = [0x10800, 0x10801, 0x10A00, 0x10A01, 0x12040, 0x12041];

/// Original: 0x009F9A00 (object category 0..12 of an id).
pub fn id_category(id: u32) -> u32 {
    let i = id as i32;
    if c13a70(i) {
        return 4;
    }
    if c13a90(i) {
        return 5;
    }
    if c13ab0(i) {
        return 6;
    }
    if c139a0(i) {
        return 1;
    }
    if is_special_id(id) {
        return 5;
    }
    match class_of(id) {
        0x90000 | 0x70000 | 0xE0000 | 0xD0000 | 0xF0000 => 9,
        0x30000 => {
            if in_list_96e0(id) {
                10
            } else if in_list_9970(id) {
                7
            } else {
                8
            }
        }
        0x10000 => {
            if c13980(i) {
                1
            } else if c139f0(i) {
                2
            } else if c13a30(i) {
                3
            } else if c13af0(i) || PL_LIST_BEA0.contains(&id) {
                8
            } else {
                0
            }
        }
        0x20000 => match id {
            0x20312 | 0x2031B | 0x2031A => 9,
            _ if in_list_96e0(id) => 10,
            _ => 8,
        },
        0x40000 => {
            if c13b10(i) {
                1
            } else if in_list_9970(id) {
                7
            } else {
                9
            }
        }
        0xA0000 => {
            if id.wrapping_sub(0xA0000) < 0x19A {
                9
            } else if id.wrapping_sub(0xA0201) > 8 {
                11
            } else {
                12
            }
        }
        _ => 0,
    }
}

/// Remap pairs at `0x0189E8A0` (alias id to the id whose data it shares).
pub const REMAP_E8A0: [(u32, u32); 67] = [
    (0x20031, 0x20030), (0x20034, 0x20033), (0x20036, 0x20035), (0x20011, 0x20010),
    (0x20051, 0x20010), (0x20141, 0x20140), (0x20143, 0x20142), (0x20145, 0x20144),
    (0x20151, 0x20150), (0x20153, 0x20152), (0x20161, 0x20160), (0x20171, 0x20170),
    (0x2004a, 0x20040), (0x2006f, 0x20060), (0x20072, 0x20070), (0x20073, 0x20071),
    (0x2008e, 0x20080), (0x2008f, 0x20081), (0x20101, 0x20100), (0x2022f, 0x20220),
    (0x2031f, 0x20310), (0x20401, 0x20400), (0x2060f, 0x20600), (0xf00af, 0xf00a1),
    (0xf00dd, 0xf00d1), (0xf00de, 0xf00d3), (0xf00df, 0xf00d5), (0x2c031, 0x2c030),
    (0x2c034, 0x2c033), (0x2c036, 0x2c035), (0x2c141, 0x2c140), (0x2c143, 0x2c142),
    (0x2c145, 0x2c144), (0x2c151, 0x2c150), (0x2c153, 0x2c152), (0x2c161, 0x2c160),
    (0x2c171, 0x2c170), (0x2c04a, 0x2c040), (0x2c06f, 0x2c060), (0x2c072, 0x2c070),
    (0x2c073, 0x2c071), (0x2c08e, 0x2c080), (0x2c08f, 0x2c081), (0x2c101, 0x2c100),
    (0x2c22f, 0x2c220), (0x2c31f, 0x2c310), (0x28031, 0x28030), (0x28034, 0x28033),
    (0x28036, 0x28035), (0x28141, 0x28140), (0x28143, 0x28142), (0x28145, 0x28144),
    (0x28151, 0x28150), (0x28153, 0x28152), (0x28161, 0x28160), (0x28171, 0x28170),
    (0x2804a, 0x28040), (0x2806f, 0x28060), (0x28072, 0x28070), (0x28073, 0x28071),
    (0x2808e, 0x28080), (0x2808f, 0x28081), (0x2822f, 0x28220), (0x2831f, 0x28310),
    (0x20132, 0x20130), (0x20133, 0x20131), (0xFFFF_FFFF, 0xFFFF_FFFF),
];

/// Original: 0x009F9D10 (enemy / `ba` alias id to its base id).
pub fn remap_alias(id: u32) -> u32 {
    if !matches!(class_of(id), 0x20000 | 0xF0000) {
        return id;
    }
    REMAP_E8A0
        .iter()
        .take_while(|(from, _)| *from != 0xFFFF_FFFF)
        .find(|(from, _)| *from == id)
        .map_or(id, |(_, to)| *to)
}

/// Original: 0x009F9D60 (per-category table for an id). Returns the exe
/// address of the selected 0x470-byte table (`alt` picks the second bank)
/// and the flag the exe writes through its out pointer (set for categories
/// 3, 7, 8 and 10). The tables are runtime BSS; callers use the address only
/// as an identity.
pub fn category_table(id: u32, alt: bool) -> (u32, bool) {
    let cat = id_category(id);
    let flag = matches!(cat, 3 | 7 | 8 | 10);
    let addr = match (cat, alt) {
        (1, false) => 0x01B7_C790,
        (1, true) => 0x01B8_05B0,
        (2 | 3, false) => 0x01B7_CC00,
        (2 | 3, true) => 0x01B8_0A20,
        (4, false) => 0x01B7_D070,
        (4, true) => 0x01B8_0E90,
        (5, false) => 0x01B7_D4E0,
        (5, true) => 0x01B8_1300,
        (6, false) => 0x01B7_D950,
        (6, true) => 0x01B8_1770,
        (7, true) => 0x01B8_1BE0,
        (7 | 8 | 9, false) => 0x01B7_DDC0,
        (8 | 9 | 10, true) => 0x01B8_2050,
        (10, false) => 0x01B7_E230,
        (11, false) => 0x01B7_E6A0,
        (11, true) => 0x01B8_2930,
        (12, false) => 0x01B7_EB10,
        (12, true) => 0x01B8_2DA0,
        (_, false) => 0x01B7_C320,
        (_, true) => 0x01B8_0140,
    };
    (addr, flag)
}

/// Original: 0x009F9ED0 (find the entry for `(a, b)` in a table of 0xC8-byte
/// records keyed by their first two words; `-1` in the second word matches any
/// `b`, and `b == -2` never matches). The exe walks the static table at
/// `0x01890208`; here the caller passes the parsed keys and gets the index.
pub fn find_keyed_entry(keys: &[(i32, i32)], a: i32, b: i32) -> Option<usize> {
    if b == -2 {
        return None;
    }
    keys.iter()
        .take_while(|(k, _)| *k != -1)
        .position(|(k, sub)| *k == a && (*sub == -1 || *sub == b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(id_to_name(0x20010, false), ("em0010".into(), true));
        assert_eq!(id_to_name(0x70000, false), ("it0000".into(), true));
        // 0xFFFFFFFF has a pack byte, finds no pack prefix and comes back empty.
        assert_eq!(id_to_name(OBJ_INVALID, false), (String::new(), false));
        assert_eq!(id_to_name(OBJ_NULL, false), ("Null".into(), false));
        assert_eq!(id_to_name(0x1102_0abc, false), ("HAKO\\em0abc".into(), true));
        assert_eq!(id_to_name(0x1201_0001, true), ("ASSET_pl0001".into(), true));
        assert_eq!(id_to_name(0x1308_0001, true), (String::new(), false));
        assert_eq!(id_to_name(0x1108_0001, true), ("Unknow!!".into(), false));
    }

    #[test]
    fn classes_and_lists() {
        assert!(is_sc_or_bm(0x90001) && is_sc_or_bm(0xD0001) && !is_sc_or_bm(0x10000));
        assert!(is_dlc_id(0x1101_0000) && !is_dlc_id(OBJ_INVALID) && !is_dlc_id(0x10000));
        assert!(id_95c0(0x60005) && id_95c0(0xA0123) && !id_95c0(0xA1123));
        assert!(id_95c0(0x71002) && id_95c0(0x80_0004) && !id_95c0(0x80_0003));
        assert!(in_list_96e0(0x2815f) && in_list_9970(0x40520));
        assert_eq!(remap_alias(0x20051), 0x20010);
        assert_eq!(remap_alias(0xf00df), 0xf00d5);
        assert_eq!(remap_alias(0x30031), 0x30031);
    }

    #[test]
    fn categories() {
        assert_eq!(id_category(0x90000), 9);
        assert_eq!(id_category(0x30040), 10);
        assert_eq!(id_category(0x31011), 7);
        assert_eq!(id_category(0x2031A), 9);
        assert_eq!(id_category(0xA0005), 9);
        assert_eq!(id_category(0xA0201), 12);
        assert_eq!(id_category(0xA0300), 11);
        assert_eq!(category_table(0x30040, false), (0x01B7_E230, true));
        assert_eq!(category_table(0x30040, true), (0x01B8_2050, true));
    }

    #[test]
    fn keyed_entry() {
        let keys = [(0x20010, -1), (0x20020, 3), (-1, 0)];
        assert_eq!(find_keyed_entry(&keys, 0x20010, 7), Some(0));
        assert_eq!(find_keyed_entry(&keys, 0x20020, 3), Some(1));
        assert_eq!(find_keyed_entry(&keys, 0x20020, 4), None);
        assert_eq!(find_keyed_entry(&keys, 0x20010, -2), None);
    }
}
