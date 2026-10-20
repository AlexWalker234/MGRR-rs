//! The Gekko's small decision rules, kept pure so they can be tested without
//! a motion library (`docs/re/r00_level.md`, Em0030 actions section).

/// Original: 0x00B64D60 (Em0030 vtable +0x14C, "can take a hit kind").
///
/// Needs hit points left and not removed. Kinds 0x34 / 0x35 always count;
/// the rest only while Raiden is not in his state 1: kinds 0x24 / 0x31 when
/// the Zandatsu flag (vtable +0x1D8) is not up, kinds 0x32 / 0x33 / 0x36
/// always.
pub fn can_take_hit_kind(kind: u32, hp: i32, removed: bool, raiden_state1: bool, zandatsu_ready: bool) -> bool {
    if hp < 1 || removed {
        return false;
    }
    if matches!(kind, 0x34 | 0x35) {
        return true;
    }
    if raiden_state1 {
        return false;
    }
    match kind {
        0x24 | 0x31 => !zandatsu_ready,
        0x32 | 0x33 | 0x36 => true,
        _ => false,
    }
}

/// Original: 0x00B68060 (Em0030 "can jump").
///
/// Not with `SetFlag` 0x80, not while Raiden is in his state 1, and the
/// space probe `+0x17FC` clear.
pub fn can_jump(set_flag: u32, raiden_state1: bool, space_blocked: bool) -> bool {
    set_flag & 0x80 == 0 && !raiden_state1 && !space_blocked
}

/// Original: 0x00B629F0 (Em0030 "may attack": the stomp needs Raiden out of
/// state 1 and the space probe clear).
pub fn may_stomp(raiden_state1: bool, space_blocked: bool) -> bool {
    !raiden_state1 && !space_blocked
}

/// Original: 0x00A952E0 (motion frame crossing test, the forward case):
/// the frame `mark` was passed between the last and the current frame.
/// *Inferred*: the looping branches of the original are not ported.
pub fn crossed(prev: f32, cur: f32, mark: f32) -> bool {
    prev < mark && mark <= cur
}

/// Original: 0x00B6BB80 (Em0030 kick chain, the think of `0x50000`).
///
/// At motion frame 45 of the kick's second part (step > 2), with Raiden
/// inside 8 m (64 m²), the chain bit `+0xE6C` 0x2000 alternates: clear →
/// the second kick `0x50001` and the bit is set; set → two in three (and
/// when it `may_stomp`) the sticking stomp `0x50004`, else the stomp
/// `0x50003`, and the bit is cleared. Returns the action and the new bit.
/// `roll` is the original's `rand(0, 50) % 3`.
pub fn kick_chain(chain: bool, roll: u32, may_stomp: bool) -> (u32, bool) {
    if !chain {
        (0x50001, true)
    } else if roll % 3 != 0 && may_stomp {
        (0x50004, false)
    } else {
        (0x50003, false)
    }
}

/// Original: 0x00B62770 (Em0030: side test for a request). `new` is the
/// requested action, `cur` / `cur_param` the current action and leg state
/// `+0xDC8`, `rel_yaw` the target's relative yaw `+0xA9C`. True → the
/// request is mirrored (bit 31). `0x50000` mirrors with the target on the
/// positive side, `0x50002` / `0x50005` on the negative side; `0x5000B`
/// keeps the side of a running `0x50000` and flips that of a `0x50002`;
/// `0x30000` / `0x40000` / `0x50001` / `0x50003` / `0x50004` keep bit 31.
pub fn side_test(new: u32, cur: u32, cur_param: u32, rel_yaw: f32) -> bool {
    let kept = cur_param & 0x8000_0000 != 0;
    match new {
        0x50000 => rel_yaw > 0.0,
        0x50002 | 0x50005 => rel_yaw < 0.0,
        0x5000B => match cur {
            0x50000 => kept,
            0x50002 => !kept,
            _ => false,
        },
        0x30000 | 0x40000 | 0x50001 | 0x50003 | 0x50004 => kept,
        _ => false,
    }
}

/// Original: 0x00B62610 (Em0030 vtable +0x158): whether a holder may let
/// go with hit kind `kind`: kind 0 unless in `0x30001`, `0x32` / `0x2D` /
/// `0x31` unless in `0xA0002` / `0xA0000` / `0xA0001`; other kinds never.
pub fn may_release(kind: u32, action: u32) -> bool {
    match kind {
        0 => action != 0x30001,
        0x32 => action != 0xA0002,
        0x2D => action != 0xA0000,
        0x31 => action != 0xA0001,
        _ => false,
    }
}

/// Original: 0x00B62A10 (Em0030 "can attack (2)"): as `may_stomp`, and
/// `+0x1810` set.
pub fn may_attack_1810(raiden_state1: bool, space_blocked: bool, f1810: bool) -> bool {
    may_stomp(raiden_state1, space_blocked) && f1810
}

/// Original: 0x00B62A40 (Em0030 "can attack (3)"): Raiden's state 2 →
/// true, else as `may_stomp`.
pub fn may_attack_state2(raiden_state2: bool, raiden_state1: bool, space_blocked: bool) -> bool {
    raiden_state2 || may_stomp(raiden_state1, space_blocked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_kinds() {
        assert!(can_take_hit_kind(0x34, 5, false, true, true));
        assert!(!can_take_hit_kind(0x34, 0, false, false, false));
        assert!(!can_take_hit_kind(0x34, 5, true, false, false));
        assert!(!can_take_hit_kind(0x32, 5, false, true, false));
        assert!(can_take_hit_kind(0x32, 5, false, false, true));
        assert!(can_take_hit_kind(0x24, 5, false, false, false));
        assert!(!can_take_hit_kind(0x31, 5, false, false, true));
        assert!(!can_take_hit_kind(0x40, 5, false, false, false));
    }

    #[test]
    fn jump_and_stomp_gates() {
        assert!(can_jump(0, false, false));
        assert!(!can_jump(0x80, false, false));
        assert!(!can_jump(0, true, false));
        assert!(!can_jump(0, false, true));
        assert!(may_stomp(false, false));
        assert!(!may_stomp(true, false));
    }

    #[test]
    fn frame_cross() {
        assert!(crossed(44.0, 45.0, 45.0));
        assert!(!crossed(45.0, 46.0, 45.0));
        assert!(!crossed(10.0, 20.0, 45.0));
    }

    #[test]
    fn chain_alternates() {
        assert_eq!(kick_chain(false, 1, true), (0x50001, true));
        assert_eq!(kick_chain(true, 1, true), (0x50004, false));
        assert_eq!(kick_chain(true, 3, true), (0x50003, false));
        assert_eq!(kick_chain(true, 2, false), (0x50003, false));
    }

    #[test]
    fn side_and_release() {
        assert!(side_test(0x50000, 0x40000, 0, 0.5));
        assert!(!side_test(0x50000, 0x40000, 0x8000_0000, -0.5));
        assert!(side_test(0x50002, 0x40000, 0, -0.1));
        assert!(side_test(0x5000B, 0x50000, 0x8000_0000, 0.0));
        assert!(side_test(0x5000B, 0x50002, 0, 0.0));
        assert!(!side_test(0x5000B, 0x40000, 0x8000_0000, 0.0));
        assert!(side_test(0x40000, 0x50000, 0x8000_0003, 0.0));
        assert!(!side_test(0x60000, 0x50000, 0x8000_0003, 0.0));
        assert!(may_release(0, 0x10000) && !may_release(0, 0x30001));
        assert!(!may_release(0x32, 0xA0002) && may_release(0x2D, 0xA0002));
        assert!(!may_release(0x10, 0));
        assert!(may_attack_state2(true, true, true) && !may_attack_1810(false, false, false));
    }
}
