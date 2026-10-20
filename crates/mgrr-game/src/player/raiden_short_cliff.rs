//! `ShortCliffOverJumpStatePl0010`: the decisions of its enter (`0x00BB14D0`), update
//! (`0x00BCC5F0`), execute (`0x00BE0C60`) and exit (`0x00BB16F0`) the controller runs
//! live (`controller/jump.rs` `play_cliff_hop`, `controller/tick.rs` `Act::Cliff`).

/// `0x00A95F70(1/30)`: a hop's blend in seconds (2 frames at 60 Hz).
pub const HOP_BLEND: f32 = 0.033_333_335;
/// `0x00BB1260(.., 0.05)`: the node's blend from the enter (3 frames); 0 from the update.
pub const NODE_BLEND_ENTER: f32 = 0.05;
/// The rate clamp of a hop (`1 / scale` within 0.85..1.15).
pub const RATE_MIN: f32 = 0.85;
pub const RATE_MAX: f32 = 1.15;
/// The "going down" bound of the record's signed height (`+0x10`).
pub const DOWN: f32 = -0.3;

/// Original: 0x00B824B0 -- the next hop `new` continues the hop `old` (the same unit,
/// or the up hops `0x82`/`0x83`/`0x87`/`0x88` among themselves, the down hops
/// `0x84`/`0x85`/`0x89`/`0x8A` likewise, keyed by a second-hop `new`).
pub fn continues(new: u32, old: u32) -> bool {
    if new == old {
        return true;
    }
    match new {
        0x87 | 0x88 => matches!(old, 0x87 | 0x88 | 0x82 | 0x83),
        0x89 | 0x8A => matches!(old, 0x89 | 0x8A | 0x84 | 0x85),
        _ => false,
    }
}

/// The blend (seconds) of a hop unit: 1/30 from the enter; from the update 0 when it
/// continues the last hop (`0x00B824B0`), else 1/30.
pub fn hop_blend(first: bool, new: u32, old: u32) -> f32 {
    if !first && continues(new, old) {
        0.0
    } else {
        HOP_BLEND
    }
}

/// `0x00BB14D0` / `0x00BCC5F0`: the playback rate (`1 / scale` within 0.85..1.15) and
/// the root's height scale (`height / +0x64`, 1 when the height is under the switch
/// height `+0x84` and the record does not go down past -0.3).
pub fn hop_rate_and_lift(scale: f32, height: f32, signed: f32, switch_height: f32, base_height: f32) -> (f32, f32) {
    let mut lift = height / base_height;
    if !(switch_height <= height) && signed > DOWN {
        lift = 1.0;
    }
    let r = 1.0 / scale;
    let rate = if r > RATE_MAX {
        RATE_MAX
    } else if r <= RATE_MIN {
        RATE_MIN
    } else {
        r
    };
    (rate, lift)
}

/// Original: 0x00BB9020 -- the context's `+0x7C`: 0 while the run button is held and
/// the stick is past the walk limit (`+0xD28` > `+0x14C`²), else 1 (let go).
pub fn released(button: bool, stick2: f32, walk_limit: f32) -> bool {
    !(button && walk_limit * walk_limit < stick2)
}

/// What the update asks for when a hop ends without another (`0x00BCC5F0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// `0x00BB8AE0(.., 100)`: a parkour kind (requested last at 100: it replaces an
    /// equal-priority FreeFall).
    Parkour,
    /// FreeFall `0xE` (100).
    Fall,
    /// `0x00BB8D00(.., 0x32, 0, 1)`: Dash / Idle.
    DashOrIdle,
}

/// Original: 0x00BCC5F0 (the end branch) -- with the hop ended and no next record or
/// the stick / button let go: FreeFall when the proxy is off the ground and there is no
/// ground within `kNeedHeightFreeFall` (`+0x160`); then Dash / Idle (0x32) and the
/// parkour request (100). The highest priority wins, a later equal one replacing.
pub fn end(parkour: bool, grounded: bool, ground: Option<f32>, need_free_fall: f32) -> End {
    if parkour {
        End::Parkour
    } else if !grounded && ground.is_none_or(|d| need_free_fall <= d) {
        End::Fall
    } else {
        End::DashOrIdle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continues_families() {
        assert!(continues(0x87, 0x82));
        assert!(continues(0x88, 0x87));
        assert!(continues(0x89, 0x85));
        assert!(!continues(0x87, 0x84));
        assert!(!continues(0x82, 0x87));
        assert!(continues(0x8C, 0x8C));
        assert_eq!(hop_blend(true, 0x87, 0x87), HOP_BLEND);
        assert_eq!(hop_blend(false, 0x87, 0x83), 0.0);
        assert_eq!(hop_blend(false, 0x89, 0x83), HOP_BLEND);
    }

    #[test]
    fn rate_lift_release_end() {
        assert_eq!(hop_rate_and_lift(0.5, 0.2, 0.0, 0.3, 1.0), (1.15, 1.0));
        assert_eq!(hop_rate_and_lift(2.0, 0.2, -0.5, 0.3, 0.5), (0.85, 0.4));
        assert_eq!(hop_rate_and_lift(1.0, 0.6, 0.0, 0.3, 1.0).1, 0.6);
        assert!(!released(true, 4.0, 1.0));
        assert!(released(true, 1.0, 1.0));
        assert!(released(false, 4.0, 1.0));
        assert_eq!(end(true, false, None, 2.0), End::Parkour);
        assert_eq!(end(false, false, Some(2.0), 2.0), End::Fall);
        assert_eq!(end(false, true, None, 2.0), End::DashOrIdle);
        assert_eq!(end(false, false, Some(1.0), 2.0), End::DashOrIdle);
    }
}
