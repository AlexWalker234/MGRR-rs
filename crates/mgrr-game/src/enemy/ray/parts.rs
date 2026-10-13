use super::*;

/// The armour debris object of a cut region (`0x00AFB7A0`) and the meshes
/// it hides (`L_reg`) and shows (`in_L_reg`).
pub fn part_meshes(region: u32) -> (Option<u32>, &'static [&'static str], &'static [&'static str]) {
    match region {
        0x12 => (Some(0x20209), &["head_top"], &["in_head_top"]),
        0x15 => (Some(0x20202), &["back_tail", "front_tail"], &[]),
        0x16 => (Some(0x20207), &["L_reg"], &["in_L_reg"]),
        0x18 => (Some(0x20206), &["R_reg"], &["in_R_reg"]),
        _ => (None, &[], &[]),
    }
}

/// Successful part-cut damage: startup `0x00AF6E90` reads float parameters
/// through `0x00AC8570`; `0x00AFFFF0` applies the saved value via +0x30C.
pub(super) fn part_cut_damage(params: &BattleParams, region: u32, difficulty: u32) -> i32 {
    let id = match region {
        0x12 => 0x2E,
        0x15 => 0x30,
        0x16..=0x19 => 0x2F,
        0x13 | 0x14 => 0x31,
        _ => return 0,
    };
    params.float_for_difficulty(id, difficulty).unwrap_or(0.0) as i32
}

/// `0x00AEDAA0`: advance through armor and weapon windows, then stop.
pub(super) fn available_part(kind: u32, b: u16) -> Option<u32> {
        match kind {
            0xC | 0x12 | 0x13 => {
                if b & 1 == 0 {
                    Some(0xC)
                } else if b & 4 == 0 {
                    Some(0x13)
                } else if b & 2 == 0 {
                    Some(0x12)
                } else {
                    None
                }
            }
            0x10 | 0x11 => {
                if b & 0x40 == 0 {
                    Some(0x10)
                } else if b & 0x80 == 0 {
                    Some(0x11)
                } else {
                    None
                }
            }
            0xE | 0xF => {
                if b & 0x10 == 0 {
                    Some(0xE)
                } else if b & 0x20 == 0 {
                    Some(0xF)
                } else {
                    None
                }
            }
            0xD => (b & 8 == 0).then_some(0xD),
            _ => None,
        }
}
