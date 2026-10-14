//! Shared bodies of the Raiden state-machine node's small virtual slots.
//!
//! The retail executable has one class per Raiden state (AnyDiveRoll, Dash, Zangeki, ...)
//! each with a node (`StateMachineNode`). Two groups of their virtuals carry no state
//! specific logic:
//!
//! * the scalar-deleting destructors (62 of them, `0x00B90BC0..0x00B91C60`): they restore
//!   the base vtable, run the member destructors where the state owns members and free the
//!   object when the delete flag is set. In Rust that is `Drop` plus `Box`/`Vec` ownership,
//!   so nothing is ported (status `replaced`).
//! * "slot 9" (62 one-line wrappers, `0x00B80BD0..0x00B83BE0`): each forwards to the base
//!   node's leave routine (`0x00D823A0`) and returns true. That routine is [`node_leave`].

/// A child of a state-machine node that can be told the node is being left.
pub trait LeaveChild {
    /// Child virtual `+0x24` (slot 9) with the node's argument.
    fn leave(&mut self, arg: u32);
}

/// Original: 0x00D823A0 (StateMachineNode vt+0x24: leave)
///
/// A node keeps up to two children (at `+0x0C` and `+0x10`). Leaving calls slot 9 of the
/// `+0x10` child first, then of the `+0x0C` child (each only when present) and reports
/// success.
pub fn node_leave(
    child_0c: Option<&mut dyn LeaveChild>,
    child_10: Option<&mut dyn LeaveChild>,
    arg: u32,
) -> bool {
    if let Some(c) = child_10 {
        c.leave(arg);
    }
    if let Some(c) = child_0c {
        c.leave(arg);
    }
    true
}

/// Original: the 62 `[9]` wrappers `0x00B80BD0..0x00B83BE0` (AnyDiveRoll[9] ... ZangekiYoko[9]).
/// They return the result of [`node_leave`] unchanged.
pub fn state_slot9(
    child_0c: Option<&mut dyn LeaveChild>,
    child_10: Option<&mut dyn LeaveChild>,
    arg: u32,
) -> bool {
    node_leave(child_0c, child_10, arg)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rec<'a>(&'static str, &'a std::cell::RefCell<Vec<(&'static str, u32)>>);
    impl LeaveChild for Rec<'_> {
        fn leave(&mut self, arg: u32) {
            self.1.borrow_mut().push((self.0, arg));
        }
    }

    #[test]
    fn leave_calls_children_in_order() {
        let log = std::cell::RefCell::new(Vec::new());
        let mut a = Rec("0c", &log);
        let mut b = Rec("10", &log);
        assert!(state_slot9(Some(&mut a), Some(&mut b), 7));
        assert_eq!(*log.borrow(), vec![("10", 7), ("0c", 7)]);
        assert!(node_leave(None, None, 0));
    }
}
