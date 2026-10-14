//! Raiden state-class type ids (the 65 one-instruction `[0]` virtuals).
//!
//! Each state class of Raiden's state machine overrides a virtual that returns the
//! address of a class-static id word (`DAT_01BE9DDC..01BE9EF4`, one 4-byte slot per
//! class, allocated in registration order). The RTTI-style cast `0x00DD6D80` compares
//! that pointer against the target class's slot, so the slot address is the class
//! identity. In Rust the identity is the [`StateClass`] variant; the slot address is
//! kept as [`StateClass::slot_address`] for cross-reference with the exe.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StateClass {
    AnyDiveRoll,
    AnyHighOverJump,
    AnySliding,
    AnywayHighJump,
    AvoidEnemy,
    AvoidMiddleOverJump,
    AvoidSliding,
    Body,
    CatLeap,
    Dash,
    Dead,
    DiveRoll,
    DownwardCliffOverJump,
    FreeFall,
    Global,
    HighOverJump,
    Idle,
    Jump,
    Landing,
    LongCliffOverJump,
    LowOverJump,
    MiddleCatLeap,
    MiddleOverJump,
    MiddleWallPop,
    MostHighWallPop,
    NarrowScaffoldIdle,
    NarrowScaffoldRun,
    NarrowScaffoldWalk,
    OvercomeBridge,
    OvercomeContainer,
    OvercomeEnemy,
    OvercomeMissile,
    OvercomeTrainToTrain,
    QuickDash,
    QuickTurn,
    Run,
    ShortCliffOverJump,
    Sliding,
    SlipFall,
    SlipLanding,
    Turn,
    TwoStageJump,
    UnevenCliffOverJump,
    Walk,
    WallEdgeGrabFromBelow,
    WallEdgeGrabFromOver,
    WallPop,
    ZangekiChance,
    ZangekiDatsuJump,
    ZangekiDatsuShort,
    ZangekiEventQte,
    ZangekiForbid,
    ZangekiHold,
    ZangekiIdle,
    ZangekiIntercept,
    ZangekiLanding,
    ZangekiMove,
    ZangekiNormal,
    ZangekiOnParts,
    ZangekiReady,
    Zangeki,
    ZangekiTate,
    ZangekiYoko,
    ZangekiCut,
    StateMachineContext,
}

impl StateClass {
    /// Every class, in function-address order.
    pub const ALL: [StateClass; 65] = [
        StateClass::AnyDiveRoll,
        StateClass::AnyHighOverJump,
        StateClass::AnySliding,
        StateClass::AnywayHighJump,
        StateClass::AvoidEnemy,
        StateClass::AvoidMiddleOverJump,
        StateClass::AvoidSliding,
        StateClass::Body,
        StateClass::CatLeap,
        StateClass::Dash,
        StateClass::Dead,
        StateClass::DiveRoll,
        StateClass::DownwardCliffOverJump,
        StateClass::FreeFall,
        StateClass::Global,
        StateClass::HighOverJump,
        StateClass::Idle,
        StateClass::Jump,
        StateClass::Landing,
        StateClass::LongCliffOverJump,
        StateClass::LowOverJump,
        StateClass::MiddleCatLeap,
        StateClass::MiddleOverJump,
        StateClass::MiddleWallPop,
        StateClass::MostHighWallPop,
        StateClass::NarrowScaffoldIdle,
        StateClass::NarrowScaffoldRun,
        StateClass::NarrowScaffoldWalk,
        StateClass::OvercomeBridge,
        StateClass::OvercomeContainer,
        StateClass::OvercomeEnemy,
        StateClass::OvercomeMissile,
        StateClass::OvercomeTrainToTrain,
        StateClass::QuickDash,
        StateClass::QuickTurn,
        StateClass::Run,
        StateClass::ShortCliffOverJump,
        StateClass::Sliding,
        StateClass::SlipFall,
        StateClass::SlipLanding,
        StateClass::Turn,
        StateClass::TwoStageJump,
        StateClass::UnevenCliffOverJump,
        StateClass::Walk,
        StateClass::WallEdgeGrabFromBelow,
        StateClass::WallEdgeGrabFromOver,
        StateClass::WallPop,
        StateClass::ZangekiChance,
        StateClass::ZangekiDatsuJump,
        StateClass::ZangekiDatsuShort,
        StateClass::ZangekiEventQte,
        StateClass::ZangekiForbid,
        StateClass::ZangekiHold,
        StateClass::ZangekiIdle,
        StateClass::ZangekiIntercept,
        StateClass::ZangekiLanding,
        StateClass::ZangekiMove,
        StateClass::ZangekiNormal,
        StateClass::ZangekiOnParts,
        StateClass::ZangekiReady,
        StateClass::Zangeki,
        StateClass::ZangekiTate,
        StateClass::ZangekiYoko,
        StateClass::ZangekiCut,
        StateClass::StateMachineContext,
    ];

    /// Exe address of the class's static id word (what the `[0]` virtual returns).
    ///
    /// Original: 0x00B80C10 AnyDiveRoll, 0x00B80CC0 AnyHighOverJump, 0x00B80D50
    /// AnySliding, 0x00B80E00 AnywayHighJump, 0x00B80EA0 AvoidEnemy, 0x00B80F30
    /// AvoidMiddleOverJump, 0x00B80FC0 AvoidSliding, 0x00B81080 Body, 0x00B81120
    /// CatLeap, 0x00B81260 Dash, 0x00B81320 Dead, 0x00B813D0 DiveRoll, and the rest
    /// of the 0x00B80C10..0x00B83C40 run plus 0x00B91590 ZangekiCut and 0x00BD3610
    /// StateMachineContext (one entry per class below, address in the comment).
    pub const fn slot_address(self) -> u32 {
        match self {
            StateClass::AnyDiveRoll => 0x01BE9DDC, // 0x00B80C10
            StateClass::AnyHighOverJump => 0x01BE9DE0, // 0x00B80CC0
            StateClass::AnySliding => 0x01BE9DE4, // 0x00B80D50
            StateClass::AnywayHighJump => 0x01BE9DE8, // 0x00B80E00
            StateClass::AvoidEnemy => 0x01BE9DEC, // 0x00B80EA0
            StateClass::AvoidMiddleOverJump => 0x01BE9DF0, // 0x00B80F30
            StateClass::AvoidSliding => 0x01BE9DF4, // 0x00B80FC0
            StateClass::Body => 0x01BE9DF8, // 0x00B81080
            StateClass::CatLeap => 0x01BE9DFC, // 0x00B81120
            StateClass::Dash => 0x01BE9E00, // 0x00B81260
            StateClass::Dead => 0x01BE9E04, // 0x00B81320
            StateClass::DiveRoll => 0x01BE9E08, // 0x00B813D0
            StateClass::DownwardCliffOverJump => 0x01BE9E0C, // 0x00B81470
            StateClass::FreeFall => 0x01BE9E10, // 0x00B81500
            StateClass::Global => 0x01BE9E14, // 0x00B81600
            StateClass::HighOverJump => 0x01BE9E18, // 0x00B816B0
            StateClass::Idle => 0x01BE9E1C, // 0x00B81740
            StateClass::Jump => 0x01BE9E20, // 0x00B817A0
            StateClass::Landing => 0x01BE9E24, // 0x00B81830
            StateClass::LongCliffOverJump => 0x01BE9E28, // 0x00B818C0
            StateClass::LowOverJump => 0x01BE9E2C, // 0x00B81950
            StateClass::MiddleCatLeap => 0x01BE9E30, // 0x00B819F0
            StateClass::MiddleOverJump => 0x01BE9E34, // 0x00B81A90
            StateClass::MiddleWallPop => 0x01BE9E38, // 0x00B81B20
            StateClass::MostHighWallPop => 0x01BE9E3C, // 0x00B81BC0
            StateClass::NarrowScaffoldIdle => 0x01BE9E40, // 0x00B81D30
            StateClass::NarrowScaffoldRun => 0x01BE9E44, // 0x00B81DD0
            StateClass::NarrowScaffoldWalk => 0x01BE9E48, // 0x00B81F40
            StateClass::OvercomeBridge => 0x01BE9E4C, // 0x00B82000
            StateClass::OvercomeContainer => 0x01BE9E50, // 0x00B820B0
            StateClass::OvercomeEnemy => 0x01BE9E54, // 0x00B82170
            StateClass::OvercomeMissile => 0x01BE9E58, // 0x00B82230
            StateClass::OvercomeTrainToTrain => 0x01BE9E5C, // 0x00B822D0
            StateClass::QuickDash => 0x01BE9E60, // 0x00B82360
            StateClass::QuickTurn => 0x01BE9E64, // 0x00B823F0
            StateClass::Run => 0x01BE9E68, // 0x00B82490
            StateClass::ShortCliffOverJump => 0x01BE9E6C, // 0x00B825C0
            StateClass::Sliding => 0x01BE9E70, // 0x00B82660
            StateClass::SlipFall => 0x01BE9E74, // 0x00B82720
            StateClass::SlipLanding => 0x01BE9E78, // 0x00B827B0
            StateClass::Turn => 0x01BE9E7C, // 0x00B82850
            StateClass::TwoStageJump => 0x01BE9E80, // 0x00B828E0
            StateClass::UnevenCliffOverJump => 0x01BE9E84, // 0x00B82980
            StateClass::Walk => 0x01BE9E88, // 0x00B82A10
            StateClass::WallEdgeGrabFromBelow => 0x01BE9E8C, // 0x00B82AB0
            StateClass::WallEdgeGrabFromOver => 0x01BE9E90, // 0x00B82B50
            StateClass::WallPop => 0x01BE9E94, // 0x00B82BE0
            StateClass::ZangekiChance => 0x01BE9E98, // 0x00B82C60
            StateClass::ZangekiDatsuJump => 0x01BE9EA0, // 0x00B82E60
            StateClass::ZangekiDatsuShort => 0x01BE9EA4, // 0x00B82EF0
            StateClass::ZangekiEventQte => 0x01BE9EA8, // 0x00B82F90
            StateClass::ZangekiForbid => 0x01BE9EAC, // 0x00B83070
            StateClass::ZangekiHold => 0x01BE9EB0, // 0x00B83100
            StateClass::ZangekiIdle => 0x01BE9ECC, // 0x00B83500
            StateClass::ZangekiIntercept => 0x01BE9ED0, // 0x00B83580
            StateClass::ZangekiLanding => 0x01BE9ED4, // 0x00B83610
            StateClass::ZangekiMove => 0x01BE9ED8, // 0x00B836B0
            StateClass::ZangekiNormal => 0x01BE9EDC, // 0x00B83740
            StateClass::ZangekiOnParts => 0x01BE9EE0, // 0x00B837D0
            StateClass::ZangekiReady => 0x01BE9EE4, // 0x00B83850
            StateClass::Zangeki => 0x01BE9EE8, // 0x00B838E0
            StateClass::ZangekiTate => 0x01BE9EEC, // 0x00B83A90
            StateClass::ZangekiYoko => 0x01BE9EF0, // 0x00B83C40
            StateClass::ZangekiCut => 0x01BE9E9C, // 0x00B91590
            StateClass::StateMachineContext => 0x01BE9EF4, // 0x00BD3610
        }
    }

    /// Address of the `[0]` virtual that returns this class's id.
    pub const fn virtual_address(self) -> u32 {
        match self {
            StateClass::AnyDiveRoll => 0x00B80C10,
            StateClass::AnyHighOverJump => 0x00B80CC0,
            StateClass::AnySliding => 0x00B80D50,
            StateClass::AnywayHighJump => 0x00B80E00,
            StateClass::AvoidEnemy => 0x00B80EA0,
            StateClass::AvoidMiddleOverJump => 0x00B80F30,
            StateClass::AvoidSliding => 0x00B80FC0,
            StateClass::Body => 0x00B81080,
            StateClass::CatLeap => 0x00B81120,
            StateClass::Dash => 0x00B81260,
            StateClass::Dead => 0x00B81320,
            StateClass::DiveRoll => 0x00B813D0,
            StateClass::DownwardCliffOverJump => 0x00B81470,
            StateClass::FreeFall => 0x00B81500,
            StateClass::Global => 0x00B81600,
            StateClass::HighOverJump => 0x00B816B0,
            StateClass::Idle => 0x00B81740,
            StateClass::Jump => 0x00B817A0,
            StateClass::Landing => 0x00B81830,
            StateClass::LongCliffOverJump => 0x00B818C0,
            StateClass::LowOverJump => 0x00B81950,
            StateClass::MiddleCatLeap => 0x00B819F0,
            StateClass::MiddleOverJump => 0x00B81A90,
            StateClass::MiddleWallPop => 0x00B81B20,
            StateClass::MostHighWallPop => 0x00B81BC0,
            StateClass::NarrowScaffoldIdle => 0x00B81D30,
            StateClass::NarrowScaffoldRun => 0x00B81DD0,
            StateClass::NarrowScaffoldWalk => 0x00B81F40,
            StateClass::OvercomeBridge => 0x00B82000,
            StateClass::OvercomeContainer => 0x00B820B0,
            StateClass::OvercomeEnemy => 0x00B82170,
            StateClass::OvercomeMissile => 0x00B82230,
            StateClass::OvercomeTrainToTrain => 0x00B822D0,
            StateClass::QuickDash => 0x00B82360,
            StateClass::QuickTurn => 0x00B823F0,
            StateClass::Run => 0x00B82490,
            StateClass::ShortCliffOverJump => 0x00B825C0,
            StateClass::Sliding => 0x00B82660,
            StateClass::SlipFall => 0x00B82720,
            StateClass::SlipLanding => 0x00B827B0,
            StateClass::Turn => 0x00B82850,
            StateClass::TwoStageJump => 0x00B828E0,
            StateClass::UnevenCliffOverJump => 0x00B82980,
            StateClass::Walk => 0x00B82A10,
            StateClass::WallEdgeGrabFromBelow => 0x00B82AB0,
            StateClass::WallEdgeGrabFromOver => 0x00B82B50,
            StateClass::WallPop => 0x00B82BE0,
            StateClass::ZangekiChance => 0x00B82C60,
            StateClass::ZangekiDatsuJump => 0x00B82E60,
            StateClass::ZangekiDatsuShort => 0x00B82EF0,
            StateClass::ZangekiEventQte => 0x00B82F90,
            StateClass::ZangekiForbid => 0x00B83070,
            StateClass::ZangekiHold => 0x00B83100,
            StateClass::ZangekiIdle => 0x00B83500,
            StateClass::ZangekiIntercept => 0x00B83580,
            StateClass::ZangekiLanding => 0x00B83610,
            StateClass::ZangekiMove => 0x00B836B0,
            StateClass::ZangekiNormal => 0x00B83740,
            StateClass::ZangekiOnParts => 0x00B837D0,
            StateClass::ZangekiReady => 0x00B83850,
            StateClass::Zangeki => 0x00B838E0,
            StateClass::ZangekiTate => 0x00B83A90,
            StateClass::ZangekiYoko => 0x00B83C40,
            StateClass::ZangekiCut => 0x00B91590,
            StateClass::StateMachineContext => 0x00BD3610,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_distinct_words() {
        for (i, a) in StateClass::ALL.iter().enumerate() {
            assert_eq!(a.slot_address() % 4, 0);
            for b in &StateClass::ALL[i + 1..] {
                assert_ne!(a.slot_address(), b.slot_address());
            }
        }
        assert_eq!(StateClass::Walk.slot_address(), 0x01BE9E88);
    }
}
