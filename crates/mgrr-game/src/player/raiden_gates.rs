//! Game-mode predicates, entity-list gates and the pick-up mesh flag passes
//! (`0x00C11xxx`, `0x00C157xx`, `0x00C177xx`, `0x00C19xxx`).

/// Original: 0x00C17700
///
/// `DAT_01BE9F9C` (the game mode) is neither 0 nor 1.
pub fn mode_active(game_mode: i32) -> bool {
    game_mode != 0 && game_mode != 1
}

/// Original: 0x00C17720
///
/// `mode` is `DAT_01BE9F9C`, `g060` / `g084` the flag words `DAT_01BEA060` /
/// `DAT_01BEA084`, `g124` is `DAT_01BEA124`, `g17c` is `DAT_01BEA17C`.
pub fn mode_flag(mode: i32, g060: u32, g084: u32, g124: u32, g17c: u32) -> bool {
    if mode == 0 || mode == 1 {
        return false;
    }
    let mut r = !(((g060 & 0x1000) == 0 && (g060 as u8 as i8) >= 0) || (g084 & 0x1000) == 0);
    if mode == 9 && g124.wrapping_sub(3) < 5 {
        r = true;
    }
    if g17c == 0 {
        return r;
    }
    false
}

/// Original: 0x00C15850 (`cooldown` is `+0x44`), 0x00C158C0 (`+0x48`)
///
/// The shared attack cooldowns may be used: none of the `DAT_01BEA060` bits
/// `0x400`, `0x4000_0000`, `0x0800_0000`, `0x2000_0000` and the timer spent.
pub fn may_act(g060: u32, cooldown: f32) -> bool {
    g060 & (0x400 | 0x4000_0000 | 0x0800_0000 | 0x2000_0000) == 0 && cooldown <= 0.0
}

/// Original: 0x00C152B0
///
/// Bit 4 of the flag byte at `+8`.
pub fn flag_bit4(byte: u8) -> bool {
    (byte >> 4) & 1 != 0
}

/// Original: 0x00C12740
///
/// The byte offset of entity-list group `i` (`0..=4`; anything else is the
/// base).
pub fn group_offset(i: i32) -> usize {
    match i {
        1 => 0x960,
        2 => 0xCC0,
        3 => 0x1020,
        4 => 0x1380,
        _ => 0,
    }
}

/// Original: 0x00C19C00, 0x00C19CC0, 0x00C1A4B0, 0x00C1A530 (the index gate)
///
/// The 32 entity lists start at `+0x20`, `0x7170` bytes apart; an index of 32
/// or more is rejected. Returns the list's byte offset.
pub fn entity_list_offset(index: u32) -> Option<usize> {
    if index < 32 {
        Some(0x20 + index as usize * 0x7170)
    } else {
        None
    }
}

/// Original: 0x00C19640
///
/// The sum of the 32 lists' per-list counts.
pub fn total_count(counts: &[i32; 32]) -> i32 {
    counts.iter().sum()
}

/// A pick-up mesh part: the flag word (`+0x38` of a `0x70`-byte part entry,
/// bit 0) and which of the three mesh name sets (`DAT_016A2D1C`,
/// `DAT_016A2D18`, `DAT_016A2D14`) its mesh is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshPart {
    pub flags: u32,
    pub in_set_1c: bool,
    pub in_set_18: bool,
    pub in_set_14: bool,
}

/// The three passes in order: a part in set `1C`, then `18`, then `14` gets
/// bit 0 set (`true`) or cleared (`false`) per `ops`.
fn apply(parts: &mut [MeshPart], ops: [bool; 3]) {
    for (pass, set) in ops.into_iter().enumerate() {
        for p in parts.iter_mut() {
            let member = [p.in_set_1c, p.in_set_18, p.in_set_14][pass];
            if member {
                if set {
                    p.flags |= 1;
                } else {
                    p.flags &= !1;
                }
            }
        }
    }
}

/// Original: 0x00C11AC0 (the part flag passes only; the `+0x930` reset call
/// through `+0x880` is not ported)
///
/// Set `1C` cleared, set `18` set, set `14` cleared.
pub fn mesh_pass_c11ac0(parts: &mut [MeshPart]) {
    apply(parts, [false, true, false]);
}

/// Original: 0x00C11BE0 (the part flag passes only)
///
/// Set `1C` cleared, sets `18` and `14` set.
pub fn mesh_pass_c11be0(parts: &mut [MeshPart]) {
    apply(parts, [false, true, true]);
}

/// Original: 0x00C11FD0 (the part flag passes only)
///
/// Set `1C` set, sets `18` and `14` cleared.
pub fn mesh_pass_c11fd0(parts: &mut [MeshPart]) {
    apply(parts, [true, false, false]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        assert!(!mode_active(0) && !mode_active(1) && mode_active(2));
        assert!(!mode_flag(1, 0x1000, 0x1000, 0, 0));
        assert!(mode_flag(2, 0x1000, 0x1000, 0, 0));
        assert!(!mode_flag(2, 0x1000, 0x1000, 0, 1));
        assert!(!mode_flag(2, 0, 0x1000, 0, 0));
        assert!(mode_flag(9, 0, 0, 5, 0));
        assert!(!mode_flag(9, 0, 0, 8, 0));
        // bit 7 of the low byte also counts as set
        assert!(mode_flag(2, 0x80, 0x1000, 0, 0));
    }

    #[test]
    fn cooldown_gate() {
        assert!(may_act(0, 0.0) && !may_act(0x400, 0.0) && !may_act(0, 0.1));
    }

    #[test]
    fn offsets_and_gates() {
        assert_eq!(group_offset(3), 0x1020);
        assert_eq!(group_offset(9), 0);
        assert_eq!(entity_list_offset(31), Some(0x20 + 31 * 0x7170));
        assert_eq!(entity_list_offset(32), None);
        assert_eq!(total_count(&[1; 32]), 32);
        assert!(flag_bit4(0x10) && !flag_bit4(0xEF));
    }

    #[test]
    fn mesh_passes() {
        let mut p = [MeshPart { flags: 1, in_set_1c: true, in_set_18: true, ..Default::default() }];
        mesh_pass_c11ac0(&mut p);
        assert_eq!(p[0].flags & 1, 1);
        let mut p = [MeshPart { flags: 1, in_set_1c: true, ..Default::default() }];
        mesh_pass_c11ac0(&mut p);
        assert_eq!(p[0].flags & 1, 0);
        mesh_pass_c11fd0(&mut p);
        assert_eq!(p[0].flags & 1, 1);
    }
}
