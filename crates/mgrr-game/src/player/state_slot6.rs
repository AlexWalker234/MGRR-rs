//! Raiden state classes, virtual slot 6: the shared "children, phase 5" step.
//!
//! 54 of the 65 state classes (`state_ids::StateClass`) have a slot-6 virtual that is a
//! 5-byte `jmp` to the `StateMachineNode` base implementation `0x00D822E0`; none of
//! them adds behaviour. The base calls slot 6 (`+0x18`) of the two optional child nodes
//! (`+0xC`, then `+0x10`) with the same argument, then sets the phase word (`+0x14`) to 5
//! and returns true. Rust models the children as a slice of boxed nodes.

use super::state_ids::StateClass;

/// Phase value the slot-6 step leaves behind (exe: `+0x14 = 5`).
pub const PHASE_SLOT6: u32 = 5;

/// A node of the state tree: the fields the slot-6 step touches.
pub trait StateNode {
    /// Run the node's slot-6 step with the frame argument.
    fn slot6(&mut self, arg: u32) -> bool;
}

/// Base node state: the two child links and the phase word.
#[derive(Default)]
pub struct StateNodeBase {
    /// Children `+0xC` and `+0x10`, in call order.
    pub children: [Option<Box<dyn StateNode>>; 2],
    /// Phase word at `+0x14`.
    pub phase: u32,
}

impl StateNodeBase {
    /// Original: 0x00D822E0 (StateMachineNode slot 6) - the body every
    /// `StateClass::slot6_address` entry jumps to.
    pub fn slot6(&mut self, arg: u32) -> bool {
        for child in self.children.iter_mut().flatten() {
            child.slot6(arg);
        }
        self.phase = PHASE_SLOT6;
        true
    }
}

impl StateClass {
    /// Address of this class's slot-6 thunk to `0x00D822E0`, or `None` for the classes
    /// that override slot 6 with their own code.
    ///
    /// Original: 0x00B80BC0 AnyDiveRoll[6], 0x00B80C70 AnyHighOverJump[6], 0x00B80D00
    /// AnySliding[6], 0x00B80DB0 AnywayHighJump[6], 0x00B80E50 AvoidEnemy[6], and the
    /// rest of the 0x00B80BC0..0x00B83BD0 run (one entry per class below).
    pub const fn slot6_address(self) -> Option<u32> {
        Some(match self {
            StateClass::AnyDiveRoll => 0x00B80BC0,
            StateClass::AnyHighOverJump => 0x00B80C70,
            StateClass::AnySliding => 0x00B80D00,
            StateClass::AnywayHighJump => 0x00B80DB0,
            StateClass::AvoidEnemy => 0x00B80E50,
            StateClass::AvoidSliding => 0x00B80F70,
            StateClass::Body => 0x00B81010,
            StateClass::CatLeap => 0x00B810D0,
            StateClass::Dash => 0x00B81210,
            StateClass::Dead => 0x00B812A0,
            StateClass::DiveRoll => 0x00B81380,
            StateClass::Global => 0x00B81580,
            StateClass::HighOverJump => 0x00B81660,
            StateClass::LongCliffOverJump => 0x00B81870,
            StateClass::LowOverJump => 0x00B81900,
            StateClass::MiddleWallPop => 0x00B81AD0,
            StateClass::MostHighWallPop => 0x00B81B70,
            StateClass::NarrowScaffoldIdle => 0x00B81CE0,
            StateClass::NarrowScaffoldRun => 0x00B81D80,
            StateClass::NarrowScaffoldWalk => 0x00B81EF0,
            StateClass::OvercomeBridge => 0x00B81FA0,
            StateClass::OvercomeContainer => 0x00B82060,
            StateClass::OvercomeMissile => 0x00B821D0,
            StateClass::OvercomeTrainToTrain => 0x00B82280,
            StateClass::QuickDash => 0x00B82310,
            StateClass::QuickTurn => 0x00B823A0,
            StateClass::Run => 0x00B82440,
            StateClass::ShortCliffOverJump => 0x00B82570,
            StateClass::Sliding => 0x00B82610,
            StateClass::SlipFall => 0x00B826B0,
            StateClass::SlipLanding => 0x00B82760,
            StateClass::Turn => 0x00B82800,
            StateClass::TwoStageJump => 0x00B82890,
            StateClass::Walk => 0x00B829C0,
            StateClass::WallEdgeGrabFromBelow => 0x00B82A60,
            StateClass::WallEdgeGrabFromOver => 0x00B82B00,
            StateClass::WallPop => 0x00B82B90,
            StateClass::ZangekiChance => 0x00B82C10,
            StateClass::ZangekiCut => 0x00B82DC0,
            StateClass::ZangekiDatsuJump => 0x00B82E00,
            StateClass::ZangekiDatsuShort => 0x00B82E90,
            StateClass::ZangekiEventQte => 0x00B82F20,
            StateClass::ZangekiForbid => 0x00B83000,
            StateClass::ZangekiHold => 0x00B830B0,
            StateClass::ZangekiIdle => 0x00B834B0,
            StateClass::ZangekiIntercept => 0x00B83530,
            StateClass::ZangekiLanding => 0x00B835C0,
            StateClass::ZangekiMove => 0x00B83650,
            StateClass::ZangekiNormal => 0x00B836F0,
            StateClass::ZangekiOnParts => 0x00B83770,
            StateClass::ZangekiReady => 0x00B83800,
            StateClass::Zangeki => 0x00B83880,
            StateClass::ZangekiTate => 0x00B83A20,
            StateClass::ZangekiYoko => 0x00B83BD0,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter(std::rc::Rc<std::cell::Cell<u32>>);
    impl StateNode for Counter {
        fn slot6(&mut self, arg: u32) -> bool {
            self.0.set(self.0.get() + arg);
            true
        }
    }

    #[test]
    fn slot6_calls_children_then_sets_phase() {
        let hits = std::rc::Rc::new(std::cell::Cell::new(0));
        let mut n = StateNodeBase::default();
        n.children[0] = Some(Box::new(Counter(hits.clone())));
        n.children[1] = Some(Box::new(Counter(hits.clone())));
        assert!(n.slot6(3));
        assert_eq!((hits.get(), n.phase), (6, PHASE_SLOT6));
    }

    #[test]
    fn fifty_four_thunks() {
        let n = StateClass::ALL.iter().filter(|c| c.slot6_address().is_some()).count();
        assert_eq!(n, 54);
    }
}
