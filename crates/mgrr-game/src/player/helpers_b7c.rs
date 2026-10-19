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

/// Fixed step the helpers pass to the ground test and the layer fades
/// (`_DAT_0163bb98` = 1/60).
pub const STEP_B7C: f32 = 1.0 / 60.0;

/// Fade the effect stop `0x00EAA6E0` gets from `0x00B7C8A0` / `0x00B7C900`
/// (`DAT_0163b618` = 10.0).
pub const EFFECT_STOP_FADE: f32 = 10.0;

/// Wraps an angle into (−π, π] the way `0x00DDBA30` does.
fn wrap_ddba30(mut a: f32) -> f32 {
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    a
}

/// Action `0x00B7C5B0` switches to when it uses an item point.
pub const ITEM_POINT_ACTION_C5B0: u32 = 0x2a;
/// Bone whose matrix places Raiden at the item point.
pub const ITEM_POINT_BONE_C5B0: u32 = 0xf01;

/// `0x00B7C5B0` front test: the use-item input (`+0xCFC & +0xE38`) or the
/// pending request `+0x25A8` lets it look for an item point.
/// Original: 0x00B7C5B0 (FUN_00b7c5b0)
#[allow(dead_code)] // tested pure port; the item-point manager (0x009452B0) is not ported
pub fn item_point_wanted_c5b0(input_cfc: u32, mask_e38: u32, pending_25a8: u32) -> bool {
    input_cfc & mask_e38 != 0 || pending_25a8 != 0
}

/// `0x00B7C5B0` placement yaw: bone `0xF01`'s yaw (`+0x94` of its matrix
/// record) plus the item point's yaw (`+4` of its rotation), wrapped.
/// Original: 0x00B7C5B0 (FUN_00b7c5b0)
#[allow(dead_code)] // tested pure port; the item-point manager (0x009452B0) is not ported
pub fn item_point_yaw_c5b0(bone_yaw: f32, point_yaw: f32) -> f32 {
    wrap_ddba30(point_yaw + bone_yaw)
}

/// What `0x00B7C8A0` / `0x00B7C900` do after stopping effects with
/// [`EFFECT_STOP_FADE`]: the `+0xAB0` value written and whether effect
/// `0xC9` is spawned on `+0xA00` (vtable `+0x3E0`); both clear `+0xB70`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateExit {
    pub ab0: u32,
    pub spawn_effect: Option<u32>,
}

/// `0x00B7C8A0`: `+0xAB0 = 1`, effect `0xC9` unless `DAT_01BEA064` bit
/// `0x1000` is set.
/// Original: 0x00B7C8A0 (FUN_00b7c8a0)
#[allow(dead_code)] // tested pure port; the +0xAB0 game-state switch (0x0085C0E0) is not ported
pub fn state_exit_c8a0(flags_01bea064: u32) -> StateExit {
    StateExit {
        ab0: 1,
        spawn_effect: (flags_01bea064 & 0x1000 == 0).then_some(0xc9),
    }
}

/// `0x00B7C900`: `+0xAB0 = 2`, no effect.
/// Original: 0x00B7C900 (FUN_00b7c900)
#[allow(dead_code)] // tested pure port; the +0xAB0 game-state switch (0x0085C0E0) is not ported
pub fn state_exit_c900() -> StateExit {
    StateExit { ab0: 2, spawn_effect: None }
}

/// `0x00B7D560` (vtable `0x394`): outside Blade Mode (vtable `+0x32C`) it
/// clears byte `+0x1078` and `+0x2BB4` and fades motion layers 1 and 2 over
/// [`STEP_B7C`] (`0x00A94BC0`). Returns the layers and the step, or `None`
/// in Blade Mode (nothing changes).
/// Original: 0x00B7D560 (FUN_00b7d560)
#[allow(dead_code)] // tested pure port; the motion layer fade (0x00A94BC0) is not ported
pub fn layer_reset_d560(blade_mode: bool) -> Option<([u32; 2], f32)> {
    (!blade_mode).then_some(([1, 2], STEP_B7C))
}

/// The two motion sound-object fields `0x00B7D760` (vtable `0x3F4`) clears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundSlots {
    pub f33c: u32,
    pub f340: u32,
}

impl SoundSlots {
    /// Original: 0x00B7D760 (FUN_00b7d760)
    #[allow(dead_code)] // tested pure port; the motion sound object (0x00A92F90) is not modelled
    pub fn clear_d760(&mut self) {
        self.f340 = 0;
        self.f33c = 0;
    }
}

/// `0x00B7D8B0`: `+0xB78` is 1 unless motion flag 0 (`0x00A8C760(0)`) is
/// set.
/// Original: 0x00B7D8B0 (FUN_00b7d8b0)
#[allow(dead_code)] // tested pure port; +0xB78 has no field in the port
pub fn b78_flag_d8b0(motion_flag0: bool) -> u32 {
    u32::from(!motion_flag0)
}

/// A Blade Mode store point: the set flag and its vec4.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StorePoint {
    pub set: bool,
    pub pos: [f32; 4],
}

/// `0x00B7DA60` / `0x00B7DAB0`: in Blade Mode (vtable `+0x32C`) store the
/// vec4 and raise the flag; otherwise leave it. DA60 uses `+0x3E40` /
/// `+0x3E50`, DAB0 `+0x3E24` / `+0x3E30`.
/// Original: 0x00B7DA60 (FUN_00b7da60), also 0x00B7DAB0 (FUN_00b7dab0)
#[allow(dead_code)] // tested pure port; the 0x00C05F10 caller is not ported
pub fn store_point_da60(slot: &mut StorePoint, blade_mode: bool, pos: [f32; 4]) {
    if blade_mode {
        slot.set = true;
        slot.pos = pos;
    }
}

/// Room flags `0x00D82980` is asked for by `0x00B7E4C0` and `0x00B7E570`.
pub const ROOM_FLAG_E4C0: u32 = 0x20;
pub const ROOM_FLAG_E570: u32 = 0x43;

/// `0x00B7E4C0` / `0x00B7E570`: false without a room (`+0x7CC`), else the
/// room's answer for the flag (`0x00D82980` is itself 0 without a room).
/// Original: 0x00B7E4C0 (FUN_00b7e4c0), also 0x00B7E570 (FUN_00b7e570)
#[allow(dead_code)] // tested pure port; the room query (0x00D827E0) is not ported
pub fn room_flag_e4c0(has_room: bool, query: impl FnOnce(u32) -> bool, flag: u32) -> bool {
    has_room && query(flag)
}

/// `0x00B7E5D0`: when vtable `+0x34C` (player flag bit 30, see
/// [`player_flag_bit30`]) is set, switch to action `0x21` and return true.
/// Original: 0x00B7E5D0 (FUN_00b7e5d0)
#[allow(dead_code)] // tested pure port; its callers are not ported
pub fn forced_action_e5d0(flags_01bea090: u32) -> Option<u32> {
    player_flag_bit30(flags_01bea090).then_some(0x21)
}

/// `0x00B7E950`: the `+0xB78` value ([`b78_flag_d8b0`]) and the step passed
/// to the ground test (vtable `+0x320`).
/// Original: 0x00B7E950 (FUN_00b7e950)
#[allow(dead_code)] // tested pure port; the 0x00C104B0 dispatcher does not model +0xB78
pub fn ground_step_e950(motion_flag0: bool) -> (u32, f32) {
    (b78_flag_d8b0(motion_flag0), STEP_B7C)
}

/// `0x00B7F530` → `0x00C3DAC0`: OR together words 2..5 of every 32-byte
/// entry whose word 0 has bit 31 set and whose word 7 passes the
/// `0x00D900C0` test.
/// Original: 0x00B7F530 (FUN_00b7f530), 0x00C3DAC0 (FUN_00c3dac0)
#[allow(dead_code)] // tested pure port; the 0x00D900C0 entry test is not ported
pub fn merge_flags_f530(entries: &[[u32; 8]], mut test: impl FnMut(u32) -> bool) -> [u32; 4] {
    let mut out = [0u32; 4];
    for e in entries {
        if e[0] & 0x8000_0000 != 0 && test(e[7]) {
            for (o, w) in out.iter_mut().zip(&e[2..6]) {
                *o |= w;
            }
        }
    }
    out
}

/// What `0x00B7F640` / `0x00B7F6F0` end with, after [`ground_step_e950`]
/// and setting `+0x26D8 = 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    /// vtable `+0x34C` set: vtable `+0x388(0)`.
    Forced,
    /// Switch to this action (`0x8E`).
    Action(u32),
    None,
}

/// `0x00B7F640` / `0x00B7F6F0` (identical): the forced event first; else
/// with an action arg (`+0x61C`) and either no held input
/// (`+0xCF8 & +0xE3C`) or `DAT_01BEA090` bit `0x1000000` / `0x800000`,
/// action `0x8E`.
/// Original: 0x00B7F640 (FUN_00b7f640), also 0x00B7F6F0 (FUN_00b7f6f0)
#[allow(dead_code)] // tested pure port; the 0x00C104B0 dispatcher has no +0x61C arg slot
pub fn run_end_f640(flags_01bea090: u32, arg_61c: u32, held_cf8: u32, mask_e3c: u32) -> RunEnd {
    if player_flag_bit30(flags_01bea090) {
        RunEnd::Forced
    } else if arg_61c != 0
        && (held_cf8 & mask_e3c == 0
            || flags_01bea090 & 0x0100_0000 != 0
            || flags_01bea090 & 0x0080_0000 != 0)
    {
        RunEnd::Action(0x8e)
    } else {
        RunEnd::None
    }
}

/// `0x00B7F980`: unless the slot is 1 ([`costume_slot_is_1`]), the item for
/// the sub-weapon hash ([`sub_weapon_hash_f840`]) is looked up
/// (`0x0094E5E0`) and unlocked (its vtable `+0x3C`). Returns the hash to
/// unlock, or `None`.
/// Original: 0x00B7F980 (FUN_00b7f980)
#[allow(dead_code)] // tested pure port; the item table (0x0094E5E0) is not ported
pub fn sub_weapon_unlock_f980(slot_01bea010: u32, sub_kind: i32) -> Option<u32> {
    (!costume_slot_is_1(slot_01bea010)).then(|| sub_weapon_hash_f840(sub_kind))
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

    #[test]
    fn b7c_ports() {
        assert!(item_point_wanted_c5b0(4, 4, 0));
        assert!(item_point_wanted_c5b0(4, 2, 1));
        assert!(!item_point_wanted_c5b0(4, 2, 0));
        assert_eq!(ITEM_POINT_ACTION_C5B0, 0x2a);
        assert_eq!(ITEM_POINT_BONE_C5B0, 0xf01);
        assert!((item_point_yaw_c5b0(3.0, 1.0) - (4.0 - std::f32::consts::TAU)).abs() < 1e-6);
        assert_eq!(item_point_yaw_c5b0(0.5, 0.25), 0.75);
        assert_eq!(state_exit_c8a0(0), StateExit { ab0: 1, spawn_effect: Some(0xc9) });
        assert_eq!(state_exit_c8a0(0x1000).spawn_effect, None);
        assert_eq!(state_exit_c900(), StateExit { ab0: 2, spawn_effect: None });
        assert_eq!(EFFECT_STOP_FADE, 10.0);
        assert_eq!(STEP_B7C, 0.016_666_668);
        assert_eq!(layer_reset_d560(true), None);
        assert_eq!(layer_reset_d560(false), Some(([1, 2], STEP_B7C)));
        let mut s = SoundSlots { f33c: 3, f340: 4 };
        s.clear_d760();
        assert_eq!(s, SoundSlots::default());
        assert_eq!(b78_flag_d8b0(false), 1);
        assert_eq!(b78_flag_d8b0(true), 0);
        let mut p = StorePoint::default();
        store_point_da60(&mut p, false, [1.0; 4]);
        assert_eq!(p, StorePoint::default());
        store_point_da60(&mut p, true, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(p, StorePoint { set: true, pos: [1.0, 2.0, 3.0, 4.0] });
        assert!(room_flag_e4c0(true, |f| f == ROOM_FLAG_E4C0, ROOM_FLAG_E4C0));
        assert!(!room_flag_e4c0(false, |_| true, ROOM_FLAG_E570));
        assert_eq!((ROOM_FLAG_E4C0, ROOM_FLAG_E570), (0x20, 0x43));
        assert_eq!(forced_action_e5d0(1 << 30), Some(0x21));
        assert_eq!(forced_action_e5d0(0), None);
        assert_eq!(ground_step_e950(true), (0, STEP_B7C));
        let entries = [
            [0x8000_0000, 0, 1, 2, 4, 8, 0, 7],
            [0x8000_0000, 0, 16, 0, 0, 0, 0, 9],
            [0, 0, 32, 0, 0, 0, 0, 7],
            [0x8000_0001, 0, 0, 0x100, 0, 0, 0, 7],
        ];
        assert_eq!(merge_flags_f530(&entries, |w| w == 7), [1, 0x102, 4, 8]);
        assert_eq!(run_end_f640(1 << 30, 1, 0, 0), RunEnd::Forced);
        assert_eq!(run_end_f640(0, 1, 1, 2), RunEnd::Action(0x8e));
        assert_eq!(run_end_f640(0, 1, 1, 1), RunEnd::None);
        assert_eq!(run_end_f640(0x0080_0000, 1, 1, 1), RunEnd::Action(0x8e));
        assert_eq!(run_end_f640(0x0100_0000, 1, 1, 1), RunEnd::Action(0x8e));
        assert_eq!(run_end_f640(0, 0, 0, 0), RunEnd::None);
        assert_eq!(sub_weapon_unlock_f980(1, 7), None);
        assert_eq!(sub_weapon_unlock_f980(2, 7), Some(0x2250_063d));
        assert_eq!(sub_weapon_unlock_f980(0x8000_0001, 0), Some(0x6553_e9ef));
    }
}
