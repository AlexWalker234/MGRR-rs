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
//! * the base-only slots 2/3/4/5/8 (init, enter, execute, post-execute, exit) that jump to
//!   the shared `StateMachineNode` bodies [`node_init`], [`node_enter`], [`node_execute`],
//!   [`node_post_execute`], [`node_exit`], and the `Slot` destructors (`replaced`).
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

/// The per-frame context the node slots receive (the exe passes a pointer; the base only
/// reads the frame time at `+8`).
#[derive(Clone, Copy, Debug, Default)]
pub struct NodeCtx {
    /// Frame time in seconds (`ctx+8`).
    pub dt: f32,
}

/// A child of a state-machine node: the virtuals the base slots forward to.
pub trait NodeChild: LeaveChild {
    /// Child virtual `+0x0C` (enter).
    fn enter(&mut self, ctx: &NodeCtx);
    /// Child virtual `+0x10` (execute).
    fn execute(&mut self, ctx: &NodeCtx);
    /// Child virtual `+0x14` (post-execute).
    fn post_execute(&mut self, ctx: &NodeCtx);
    /// Child virtual `+0x20` (exit).
    fn exit(&mut self, ctx: &NodeCtx);
}

/// Phase values the base slots store at node `+0x14`.
pub mod phase {
    /// Set by init (`0x00D82210`).
    pub const INIT: u32 = 1;
    /// Set by enter (`0x00D82220`).
    pub const ENTER: u32 = 2;
    /// Set by execute (`0x00D82260`).
    pub const EXECUTE: u32 = 3;
    /// Set by post-execute (`0x00D822A0`).
    pub const POST: u32 = 4;
    /// Set by exit (`0x00D82360`).
    pub const EXIT: u32 = 7;
}

/// The base fields of a `StateMachineNode` the shared slots touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NodeBase {
    /// Time in the state, seconds (`+8`).
    pub time: f32,
    /// Phase (`+0x14`), see [`phase`].
    pub phase: u32,
    /// Entered flag (`+0x20`).
    pub entered: bool,
}

/// Original: 0x00D82210 (StateMachineNode vt+8: init/reset). Also the whole body of the 17
/// field-less `[2]` init slots: 0x00B80BA0, 0x00B80CE0, 0x00B80F50, 0x00B81850, 0x00B818E0,
/// 0x00B81AB0, 0x00B81B40, 0x00B81CB0, 0x00B81D50, 0x00B81EC0, 0x00B822F0, 0x00B82380,
/// 0x00B82680, 0x00B82740, 0x00B82870, 0x00B829A0, 0x00B82B70 (thunks to it).
pub fn node_init(base: &mut NodeBase) {
    base.time = 0.0;
    base.phase = phase::INIT;
}

/// Original: 0x00D82220 (StateMachineNode vt+0x0C: enter). Also the base-only `[3]` slots
/// 0x00B80FE0, 0x00B81280, 0x00B81550, 0x00B826A0, 0x00B82FD0, 0x00B83090, 0x00B835A0,
/// 0x00B83630, 0x00B836D0, 0x00B83A10, 0x00B83BC0.
///
/// Children `+0x0C` then `+0x10` enter; the first time only, phase becomes 2 and the
/// entered flag is set.
pub fn node_enter(
    base: &mut NodeBase,
    child_0c: Option<&mut dyn NodeChild>,
    child_10: Option<&mut dyn NodeChild>,
    ctx: &NodeCtx,
) {
    if let Some(c) = child_0c {
        c.enter(ctx);
    }
    if let Some(c) = child_10 {
        c.enter(ctx);
    }
    if !base.entered {
        base.phase = phase::ENTER;
        base.entered = true;
    }
}

/// Original: 0x00D82260 (StateMachineNode vt+0x10: execute). Also the base-only `[4]` slots
/// 0x00B80FF0, 0x00B81560, 0x00B82FE0, 0x00B835B0.
///
/// Children execute (`+0x0C`, `+0x10`), phase 3, the frame time is added to the node time.
pub fn node_execute(
    base: &mut NodeBase,
    child_0c: Option<&mut dyn NodeChild>,
    child_10: Option<&mut dyn NodeChild>,
    ctx: &NodeCtx,
) -> bool {
    if let Some(c) = child_0c {
        c.execute(ctx);
    }
    if let Some(c) = child_10 {
        c.execute(ctx);
    }
    base.phase = phase::EXECUTE;
    base.time = ctx.dt + base.time;
    true
}

/// Original: 0x00D822A0 (StateMachineNode vt+0x14: post-execute). Also the base-only `[5]`
/// slots 0x00B81000, 0x00B81290, 0x00B81570, 0x00B81B60, 0x00B81CD0, 0x00B81D70, 0x00B81EE0,
/// 0x00B82930, 0x00B82C00, 0x00B82DF0, 0x00B82E80, 0x00B82F10, 0x00B82FF0, 0x00B830A0,
/// 0x00B834A0, 0x00B83520, 0x00B83640, 0x00B836E0, 0x00B83760, 0x00B83870.
///
/// Children post-execute (`+0x0C`, `+0x10`), phase 4.
pub fn node_post_execute(
    base: &mut NodeBase,
    child_0c: Option<&mut dyn NodeChild>,
    child_10: Option<&mut dyn NodeChild>,
    ctx: &NodeCtx,
) -> bool {
    if let Some(c) = child_0c {
        c.post_execute(ctx);
    }
    if let Some(c) = child_10 {
        c.post_execute(ctx);
    }
    base.phase = phase::POST;
    true
}

/// Original: 0x00D82360 (StateMachineNode vt+0x20: exit). Also the base-only `[8]` slots
/// 0x00B81020, 0x00B812B0, 0x00B826C0.
///
/// Children exit in reverse order (`+0x10` first), phase 7.
pub fn node_exit(
    base: &mut NodeBase,
    child_0c: Option<&mut dyn NodeChild>,
    child_10: Option<&mut dyn NodeChild>,
    ctx: &NodeCtx,
) -> bool {
    if let Some(c) = child_10 {
        c.exit(ctx);
    }
    if let Some(c) = child_0c {
        c.exit(ctx);
    }
    base.phase = phase::EXIT;
    true
}

/// Original: the 26 empty callbacks `0x00B82C90`, `0x00B82CA0`, `0x00B82CC0`, `0x00B82CD0`,
/// `0x00B82CF0`, `0x00B82D00`, `0x00B82D20`, `0x00B82D30`, `0x00B83910`, `0x00B83920`,
/// `0x00B83940`, `0x00B83950`, `0x00B83970`, `0x00B83980`, `0x00B839A0`, `0x00B839B0`,
/// `0x00B83AC0`, `0x00B83AD0`, `0x00B83AF0`, `0x00B83B00`, `0x00B83B20`, `0x00B83B30`,
/// `0x00B83B50`, `0x00B83B60`, `0x00C1A1C0`, `0x00C1E230` (a single `ret`). Kept as an
/// explicit no-op so call sites that mirror the slot table have something to name.
pub fn empty_slot() {}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rec<'a>(&'static str, &'a std::cell::RefCell<Vec<(&'static str, u32)>>);
    impl LeaveChild for Rec<'_> {
        fn leave(&mut self, arg: u32) {
            self.1.borrow_mut().push((self.0, arg));
        }
    }

    #[derive(Default)]
    #[allow(dead_code)] // test double; the second field is never read
    struct NC(Vec<&'static str>, &'static str);
    impl LeaveChild for NC {
        fn leave(&mut self, _arg: u32) {}
    }
    impl NodeChild for NC {
        fn enter(&mut self, _c: &NodeCtx) {
            self.0.push("enter");
        }
        fn execute(&mut self, _c: &NodeCtx) {
            self.0.push("exec");
        }
        fn post_execute(&mut self, _c: &NodeCtx) {
            self.0.push("post");
        }
        fn exit(&mut self, _c: &NodeCtx) {
            self.0.push("exit");
        }
    }

    #[test]
    fn base_slots_set_phase_and_time() {
        let mut b = NodeBase { time: 5.0, phase: 9, entered: false };
        node_init(&mut b);
        assert_eq!((b.time, b.phase), (0.0, 1));
        let ctx = NodeCtx { dt: 0.5 };
        let mut c = NC::default();
        node_enter(&mut b, Some(&mut c), None, &ctx);
        assert_eq!((b.phase, b.entered), (2, true));
        b.phase = 1;
        node_enter(&mut b, None, None, &ctx);
        assert_eq!(b.phase, 1);
        assert!(node_execute(&mut b, Some(&mut c), None, &ctx));
        assert_eq!((b.phase, b.time), (3, 0.5));
        assert!(node_post_execute(&mut b, None, None, &ctx));
        assert_eq!(b.phase, 4);
        assert!(node_exit(&mut b, Some(&mut c), None, &ctx));
        assert_eq!(b.phase, 7);
        assert_eq!(c.0, vec!["enter", "exec", "exit"]);
        empty_slot();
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
