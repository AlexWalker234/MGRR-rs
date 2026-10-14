//! Repeated small Raiden state-node slots (turn params, `+0x4170`, init scale, slot-6
//! flag, entity-list bound check). Each body is shared by several state classes.

/// The actor fields these slots touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurnState {
    /// `+0x417C` current turn angle (radians).
    pub angle: f32,
    /// `+0x4180` current turn rate.
    pub rate: f32,
    /// `+0x4184`.
    pub extra: f32,
    /// `+0x4188` saved angle.
    pub saved_angle: f32,
    /// `+0x418C` saved rate.
    pub saved_rate: f32,
    /// `+0x4190` saved extra.
    pub saved_extra: f32,
    /// `+0x4170` flag.
    pub flag_4170: u32,
    /// Proxy (`+0x764`) collision flag at `+0x104`.
    pub proxy_collision: u32,
}

/// The node fields the init slot writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InitFields {
    pub f40: u32,
    pub f48: u32,
    pub f50: u32,
    pub f54: u32,
    /// Speed scale `+0x58`.
    pub scale: f32,
}

const DEG_TO_RAD: f32 = 0.017_453_292;

/// Original: 0x00B80C30 (AnyHighOverJump[2]), 0x00B80D70 (AnywayHighJump[2]),
/// 0x00B81620 (HighOverJump[2])
///
/// Base init; on success clears `+0x40/+0x48/+0x50/+0x54` and sets the scale to 0.8.
pub fn high_jump_init(base_ok: bool, n: &mut InitFields) -> bool {
    if !base_ok {
        return false;
    }
    n.f48 = 0;
    n.f40 = 0;
    n.f50 = 0;
    n.f54 = 0;
    n.scale = 0.8;
    true
}

/// Original: 0x00BA8BB0 (AnySliding[4]), 0x00BA94B0 (AvoidSliding[4])
///
/// Execute: (the stick yaw `0x00B8AF00` is done by the caller), turn params from kConst
/// `+0x20` (degrees) / `+0x24` (rate), `+0x4184` = 0, then the base execute.
pub fn sliding_execute(t: &mut TurnState, kconst_deg: f32, kconst_rate: f32) {
    t.rate = kconst_rate;
    t.angle = kconst_deg * DEG_TO_RAD;
    t.extra = 0.0;
}

pub(super) fn restore_turn(t: &mut TurnState) {
    t.rate = t.saved_rate;
    t.angle = t.saved_angle;
    t.extra = t.saved_extra;
}

/// Original: 0x00BA8C40 (AnySliding[8]), 0x00BABCA0 (Jump[8]), 0x00BB0B80 (QuickDash[8]),
/// 0x00BB1E20 (SlipLanding[8])
///
/// Base exit, then the turn params back from the saved ones.
pub fn exit_restore_turn(base_ok: bool, t: &mut TurnState) -> bool {
    if !base_ok {
        return false;
    }
    restore_turn(t);
    true
}

/// Original: 0x00BA9540 (AvoidSliding[8]), 0x00BAA620 (DownwardCliffOverJump[8])
///
/// Like [`exit_restore_turn`] plus `+0x4170` = 0.
pub fn exit_restore_turn_clear_4170(base_ok: bool, t: &mut TurnState) -> bool {
    if !base_ok {
        return false;
    }
    t.flag_4170 = 0;
    restore_turn(t);
    true
}

/// Original: 0x00BAEBE0 (NarrowScaffoldRun[8]), 0x00BAF6A0 (NarrowScaffoldWalk[8])
///
/// Base exit, the proxy's collision back (`proxy +0x104` = 0), `+0x4170` = 0.
pub fn exit_collision_back(base_ok: bool, t: &mut TurnState) -> bool {
    if !base_ok {
        return false;
    }
    if t.proxy_collision != 0 {
        t.proxy_collision = 0;
    }
    t.flag_4170 = 0;
    true
}

/// Original: 0x00B82D40 (ZangekiCut::EntryCutTargetSlot[6]),
/// 0x00B839C0 (ZangekiTate), 0x00B83B70 (ZangekiYoko)
///
/// Sets the global `DAT_01D61AC4` flag.
pub fn entry_cut_target_slot6(flag_01d61ac4: &mut bool) {
    *flag_01d61ac4 = true;
}

/// Original: 0x00C196A0, 0x00C19E40, 0x00C1A020
///
/// Entity list `n` (< 32, 0x7170 bytes each, base `+0x20`): out-of-range gives 0, else the
/// per-list function (`0x00C9E380` / `0x00C9EA70` / `0x00C9EB80`) runs on it.
pub fn entity_list_call<T>(n: u32, f: impl FnOnce(u32) -> T) -> Option<T> {
    if n < 0x20 {
        Some(f(n))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_exit() {
        let mut n = InitFields { f40: 1, ..Default::default() };
        assert!(!high_jump_init(false, &mut n));
        assert_eq!(n.f40, 1);
        assert!(high_jump_init(true, &mut n));
        assert_eq!((n.f40, n.scale), (0, 0.8));
        let mut t = TurnState { saved_angle: 1.0, saved_rate: 2.0, saved_extra: 3.0, flag_4170: 1, ..Default::default() };
        assert!(exit_restore_turn_clear_4170(true, &mut t));
        assert_eq!((t.angle, t.rate, t.extra, t.flag_4170), (1.0, 2.0, 3.0, 0));
        sliding_execute(&mut t, 180.0, 5.0);
        assert!((t.angle - std::f32::consts::PI).abs() < 1e-4 && t.rate == 5.0 && t.extra == 0.0);
        assert!(entity_list_call(32, |n| n).is_none());
    }
}
