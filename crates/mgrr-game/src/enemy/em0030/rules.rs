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
}
