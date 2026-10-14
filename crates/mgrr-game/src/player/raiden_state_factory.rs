//! Raiden (Pl0010) state-machine node factory (`0x00B91CC0`): state id to allocation size.
//! Names are the RTTI class names; ids built by a separate constructor are listed by its address.

/// `(id, allocation size, class name or constructor address)`.
pub const STATE_TABLE: [(u32, u32, &str); 70] = [
    (0x1, 0x30, "AnyDiveRollState"),
    (0x2, 0x64, "AnyHighOverJumpState"),
    (0x3, 0x30, "AnySlidingState"),
    (0x4, 0x64, "AnywayHighJumpState"),
    (0x5, 0x44, "AvoidEnemyState"),
    (0x6, 0x3c, "AvoidMiddleOverJumpState"),
    (0x7, 0x30, "AvoidSlidingState"),
    (0x8, 0x30, "BodyState"),
    (0x9, 0x50, "CatLeapState"),
    (0xa, 0xc0, "DashState"),
    (0xb, 0xe0, "FUN_00b812f0"),
    (0xc, 0x34, "DiveRollState"),
    (0xd, 0x58, "DownwardCliffOverJumpState"),
    (0xe, 0x60, "FreeFallState"),
    (0xf, 0x38, "GlobalState"),
    (0x10, 0x64, "HighOverJumpState"),
    (0x11, 0x50, "IdleState"),
    (0x12, 0xa0, "JumpState"),
    (0x13, 0x38, "LandingState"),
    (0x14, 0x40, "LongCliffOverJumpState"),
    (0x15, 0x34, "LowOverJumpState"),
    (0x16, 0x74, "MiddleCatLeapState"),
    (0x17, 0x50, "MiddleOverJumpState"),
    (0x18, 0x34, "MiddleWallPopState"),
    (0x19, 0x30, "MostHighWallPopState"),
    (0x1a, 0x30, "NarrowScaffoldIdleState"),
    (0x1b, 0x30, "NarrowScaffoldRunState"),
    (0x1c, 0x30, "NarrowScaffoldWalkState"),
    (0x1d, 0xc0, "FUN_00b81fd0"),
    (0x1e, 0x38, "OvercomeContainerState"),
    (0x1f, 0x60, "FUN_00b82140"),
    (0x20, 0x80, "FUN_00b82200"),
    (0x21, 0x38, "OvercomeTrainToTrainState"),
    (0x22, 0x30, "QuickDashState"),
    (0x23, 0x34, "QuickTurnState"),
    (0x24, 0x3c, "RunState"),
    (0x25, 0x38, "ShortCliffOverJumpState"),
    (0x26, 0x38, "SlidingState"),
    (0x27, 0x30, "SlipFallState"),
    (0x28, 0x30, "SlipLandingState"),
    (0x29, 0x38, "TurnState"),
    (0x2a, 0x30, "TwoStageJumpState"),
    (0x2b, 0x54, "UnevenCliffOverJumpState"),
    (0x2c, 0x30, "WalkState"),
    (0x2d, 0x40, "WallEdgeGrabFromBelowState"),
    (0x2e, 0x40, "WallEdgeGrabFromOverState"),
    (0x2f, 0x34, "WallPopState"),
    (0x30, 0x34, "ZangekiChanceState"),
    (0x31, 0x220, "FUN_00b91560"),
    (0x32, 0xe0, "FUN_00b82e30"),
    (0x33, 0x90, "FUN_00b82ec0"),
    (0x34, 0x210, "FUN_00b82f50"),
    (0x35, 0x30, "ZangekiForbidState"),
    (0x36, 0xa0, "ZangekiHoldState"),
    (0x37, 0x30, "ZangekiHugeCutDownState"),
    (0x38, 0x30, "ZangekiHugeCutLeftKesaState"),
    (0x39, 0x30, "ZangekiHugeCutLeftToRightState"),
    (0x3a, 0x30, "ZangekiHugeCutRightKesaState"),
    (0x3b, 0x30, "ZangekiHugeCutRightToLeftState"),
    (0x3c, 0x38, "ZangekiHugeHoldState"),
    (0x3d, 0x38, "ZangekiIdleState"),
    (0x3e, 0x3c, "ZangekiInterceptState"),
    (0x3f, 0x34, "ZangekiLandingState"),
    (0x40, 0x140, "FUN_00b83680"),
    (0x41, 0x40, "ZangekiNormalState"),
    (0x42, 0x220, "FUN_00b837a0"),
    (0x43, 0xa0, "ZangekiReadyState"),
    (0x44, 0x64, "FUN_00b838b0"),
    (0x45, 0xc0, "FUN_00b83a50"),
    (0x46, 0xc0, "FUN_00b83c00"),
];

/// Original: 0x00B91CC0 (state factory): allocation size of state `id`, or None (factory returns null).
pub fn state_alloc_size(id: u32) -> Option<u32> {
    STATE_TABLE.iter().find(|r| r.0 == id).map(|r| r.1)
}

/// Class name (or `FUN_xxxxxxxx` constructor) of state `id`.
pub fn state_class_name(id: u32) -> Option<&'static str> {
    STATE_TABLE.iter().find(|r| r.0 == id).map(|r| r.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_dense() {
        for (i, r) in STATE_TABLE.iter().enumerate() {
            assert_eq!(r.0 as usize, i + 1);
        }
        assert_eq!(state_alloc_size(0x31), Some(0x220));
        assert_eq!(state_class_name(0x11), Some("IdleState"));
        assert_eq!(state_alloc_size(0), None);
        assert_eq!(state_alloc_size(0x47), None);
    }
}
