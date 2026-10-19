//! Item helpers from batch 10 (`Engine: Items and possessions`).
#![allow(dead_code)]

/// Name hash for an item kind; unknown kinds share one hash.
///
/// Original: 0x008A23D0
pub fn kind_hash(kind: u32) -> u32 {
    match kind {
        1 => 0x4B20_F7AE,
        2 => 0x20CE_B102,
        3 => 0x126F_FCBB,
        4 => 0x70DC_E4D0,
        7 => 0x2250_063D,
        10 => 0x154B_4AAB,
        _ => 0x6554_4DEF,
    }
}

/// The item is usable: it exists, and either its vfunc `+0x44` is false or
/// its vfunc `+0x3C` is true. `item` is `(vfunc_44, vfunc_3c)`.
///
/// Original: 0x008A6450
pub fn item_usable(item: Option<(bool, bool)>) -> bool {
    matches!(item, Some((v44, v3c)) if !v44 || v3c)
}

/// Enemy-way file name (loaded through `0x00DE4550`).
///
/// Original: 0x00D46690
pub fn enemy_way_file(index: u32) -> String {
    format!("_EnemyWay{index:02x}.bxm")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items() {
        assert_eq!(kind_hash(3), 0x126FFCBB);
        assert_eq!(kind_hash(99), 0x65544DEF);
        assert!(item_usable(Some((false, false))) && item_usable(Some((true, true))));
        assert!(!item_usable(Some((true, false))) && !item_usable(None));
        assert_eq!(enemy_way_file(0x1a), "_EnemyWay1a.bxm");
    }
}
