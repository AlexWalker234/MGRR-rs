//! Raiden (`Pl0000`) small helpers in `0x00B7C060..0x00B7FD70`: pure
//! predicates, lookup tables and mesh-part visibility rules. Engine-handle
//! thunks in the same range are replaced by Rust ownership.

/// Costume ids the part rules test (`DAT_01bea024`).
pub const COSTUME_ARMOR: i32 = 0xd;
pub const COSTUME_PONCHO: i32 = 6;

/// One mesh-part visibility edit: the part-name and whether it ends hidden
/// (`+0x38` bit 0 set means hidden).
pub type PartEdit = (&'static str, bool);

/// `0x00B7C060`: per-phase part visibility for the armour costume (0xd).
/// `blood_side` is the `0x00A4A2D0` result used by phase 1. Empty for other
/// costumes or phases. The first phase-0 name is the string at
/// `DAT_01640b88` (not resolved), reported as `"<DAT_01640b88>"`.
/// Original: 0x00B7C060 (FUN_00b7c060)
pub fn armor_parts_c060(costume: i32, phase: i32, blood_side: bool) -> Vec<PartEdit> {
    if costume != COSTUME_ARMOR {
        return Vec::new();
    }
    match phase {
        0 => vec![
            ("<DAT_01640b88>", true),
            ("saya_arm", true),
            ("armor_no", true),
            ("armor_dam", false),
            ("blood_R", false),
            ("blood_W", false),
            ("back_guard", true),
        ],
        1 if !blood_side => vec![("blood_R", true), ("blood_W", false)],
        1 => vec![("blood_R", false), ("blood_W", true)],
        2 => vec![("armor_no", false), ("armor_dam", true)],
        _ => Vec::new(),
    }
}

/// `0x00B7FA30` poncho costume (6): the reset (phase 0) hides `poncyo`; any
/// other phase shows it again only when the sub-weapon kind is 9. Returns
/// `Some(hidden)` when an edit happens.
/// Original: 0x00B7FA30 (FUN_00b7fa30)
pub fn poncho_part_fa30(costume: i32, phase: i32, sub_kind: i32) -> Option<bool> {
    if costume != COSTUME_PONCHO {
        return None;
    }
    if phase == 0 {
        Some(true)
    } else if sub_kind == 9 {
        Some(false)
    } else {
        None
    }
}

/// `0x00B7FA30` phase != 0 constants written to both attached nodes
/// (`+0x34`, `+0x38`) with command `0x701`: `(1.31579, 0.10119)`, or
/// `(0.32768, 0.27948)` for sub-weapon kind 8.
/// Original: 0x00B7FA30 (FUN_00b7fa30)
pub fn poncho_node_offsets_fa30(sub_kind: i32) -> (f32, f32) {
    if sub_kind == 8 {
        (0.32768, 0.27948)
    } else {
        (1.31579, 0.10119)
    }
}

/// `0x00B7C730`: a handle is held and the second query is false.
/// Original: 0x00B7C730 (FUN_00b7c730)
pub fn held_and_not(handle_set: bool, query: bool) -> bool {
    handle_set && !query
}

/// `0x00B7C750` / `0x00B7C780`: the field value unless the virtual `+0x1fc`
/// query or `0x00C3CA80` is true.
/// Original: 0x00B7C750 (FUN_00b7c750), also 0x00B7C780 (FUN_00b7c780) with the other field
pub fn gated_field(vfunc_1fc: bool, c3ca80: bool, field: i32) -> i32 {
    if vfunc_1fc || c3ca80 {
        0
    } else {
        field
    }
}

/// `0x00B7C7B0`: the manager hash looked up for selector 1 / 2.
/// Original: 0x00B7C7B0 (FUN_00b7c7b0)
pub fn manager_hash_c7b0(sel: i32) -> Option<u32> {
    match sel {
        1 => Some(0x23a6_f56d),
        2 => Some(0x0d92_bb0f),
        _ => None,
    }
}

/// `0x00B7D710`: the ids that resolve a handle (0x11013, 0x11014, 0x10106,
/// 0x11017).
/// Original: 0x00B7D710 (FUN_00b7d710)
pub fn id_resolves_d710(id: u32) -> bool {
    matches!(id, 0x11013 | 0x11014 | 0x10106 | 0x11017)
}

/// `0x00B7D840` switch on the mode: returns `(set_2dd, call_388)`;
/// mode 3 does nothing; `None` means no call.
/// Original: 0x00B7D840 (FUN_00b7d840)
pub fn mode_switch_d840(mode: i32) -> Option<(Option<bool>, bool)> {
    match mode {
        1 => Some((Some(false), true)),
        2 => Some((Some(true), true)),
        3 => None,
        _ => Some((None, true)),
    }
}

/// `0x00B7E5C0`: player flag bit 30.
/// Original: 0x00B7E5C0 (FUN_00b7e5c0)
pub fn player_flag_bit30(flags: u32) -> bool {
    (flags >> 30) & 1 != 0
}

/// `0x00B7E6F0`: whether the current action id `cur` (and its stage) differs
/// from the one the selector expects. Selector 9 needs action 0x72 with
/// stage < 4 to return false.
/// Original: 0x00B7E6F0 (FUN_00b7e6f0)
pub fn action_mismatch_e6f0(sel: i32, cur: i32, stage: i32) -> bool {
    match sel {
        0 => cur != 0x54,
        3 => cur != 0x56,
        4 => cur != 0x57,
        9 => !(cur == 0x72 && stage < 4),
        _ => false,
    }
}

/// `0x00B7F550`: bit `i` of a big-endian-ordered bitset (bit 0 = MSB of
/// word 0).
/// Original: 0x00B7F550 (FUN_00b7f550)
pub fn bitset_test_f550(words: &[u32], i: u32) -> bool {
    words
        .get((i >> 5) as usize)
        .map_or(false, |w| (0x8000_0000u32 >> (i & 31)) & w != 0)
}

/// `0x00B7F840`: sub-weapon kind to its resource hash.
/// Original: 0x00B7F840 (FUN_00b7f840)
pub fn sub_weapon_hash_f840(kind: i32) -> u32 {
    match kind {
        1 => 0x4b20_f7ae,
        2 => 0x20ce_b102,
        3 => 0x126f_fcbb,
        4 => 0x70dc_e4d0,
        5 => 0x3800_cb76,
        6 => 0x7089_ed6c,
        7 => 0x2250_063d,
        _ => 0x6553_e9ef,
    }
}

/// `0x00B7F940` front test: costume/unlock slot `DAT_01bea010 % 4 == 1`
/// (C remainder, so negative values never match).
pub fn costume_slot_is_1(v: u32) -> bool {
    let m = v & 0x8000_0003;
    let r = if (m as i32) < 0 { ((m - 1) | 0xffff_fffc).wrapping_add(1) } else { m };
    r == 1
}

/// `0x00B7F940`: true for slot 1, else the looked-up object's `+0x44` result
/// being zero (false when the object is missing).
/// Original: 0x00B7F940 (FUN_00b7f940)
pub fn sub_weapon_ready_f940(v: u32, obj: Option<i32>) -> bool {
    costume_slot_is_1(v) || obj.map_or(false, |r| r == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_and_tables() {
        assert_eq!(armor_parts_c060(0xd, 2, false), vec![("armor_no", false), ("armor_dam", true)]);
        assert!(armor_parts_c060(1, 0, false).is_empty());
        assert_eq!(armor_parts_c060(0xd, 1, true)[0], ("blood_R", false));
        assert_eq!(poncho_part_fa30(6, 0, 0), Some(true));
        assert_eq!(poncho_part_fa30(6, 1, 9), Some(false));
        assert_eq!(poncho_part_fa30(6, 1, 3), None);
        assert_eq!(poncho_node_offsets_fa30(8), (0.32768, 0.27948));
        assert_eq!(sub_weapon_hash_f840(7), 0x2250_063d);
        assert_eq!(sub_weapon_hash_f840(0), 0x6553_e9ef);
    }

    #[test]
    fn predicates() {
        assert!(bitset_test_f550(&[0x8000_0000, 1], 0));
        assert!(bitset_test_f550(&[0, 1], 63));
        assert!(!bitset_test_f550(&[0], 99));
        assert!(action_mismatch_e6f0(9, 0x72, 4));
        assert!(!action_mismatch_e6f0(9, 0x72, 3));
        assert!(player_flag_bit30(1 << 30));
        assert!(costume_slot_is_1(5));
        assert!(!costume_slot_is_1(0x8000_0001));
        assert_eq!(gated_field(false, true, 7), 0);
        assert_eq!(manager_hash_c7b0(3), None);
        assert!(id_resolves_d710(0x11017));
        assert_eq!(mode_switch_d840(3), None);
    }
}
