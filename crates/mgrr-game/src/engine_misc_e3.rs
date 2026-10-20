//! Small engine helpers of the "Engine: Game system / Other functions"
//! rows: handle shortcuts, class casts, the callback-node lists of the
//! object manager, message posting and the bounded `vsprintf` wrappers.

use crate::obj_handle::{checked_cast, cobject_dtor, HandleTable};

/// Original: 0x00808850 (`DebrisLeaveSignalContext` class-info record,
/// `DAT_01B35310`).
pub const DEBRIS_LEAVE_SIGNAL_CONTEXT_CLASS: u32 = 0x01B3_5310;

/// Original: 0x00808870 (`DebrisLeaveSignalContext` destructor: reset to the
/// `SignalContext` vtable, free when bit 0 of `flags`).
pub fn debris_leave_signal_context_dtor(flags: u8, free: impl FnOnce()) {
    cobject_dtor(flags, free);
}

/// Original: 0x0085BF90 (the behaviour of the process behind a handle,
/// `0x00A81330` → `0x00A7C8A0`; 0 for no process).
pub fn handle_behaviour(table: &HandleTable, handle: u32, behaviour: impl FnOnce(u32) -> u32) -> u32 {
    table.resolve_then(handle, behaviour)
}

/// Original: 0x0085C1B0 (the same lookup with the result dropped).
pub fn handle_touch(table: &HandleTable, handle: u32, behaviour: impl FnOnce(u32) -> u32) {
    let _ = table.resolve_then(handle, behaviour);
}

/// Original: 0x008A0770 (the process of the handle word at `*slot` when the
/// handle is non-zero, resolves and the process's `+0x34` is set; else 0).
pub fn handle_process_if_34(table: &HandleTable, handle: u32, word_34: impl FnOnce(u32) -> u32) -> u32 {
    if handle == 0 {
        return 0;
    }
    match table.resolve(handle) {
        Ok(obj) if obj != 0 && word_34(obj) != 0 => obj,
        _ => 0,
    }
}

/// Class records of the three casts below.
pub const CLASS_01BE9C3C: u32 = 0x01BE_9C3C;
pub const CLASS_01B35260: u32 = 0x01B3_5260;
/// `BehaviorDatsu`.
pub const CLASS_BEHAVIOR_DATSU: u32 = 0x01BE_9CA8;

/// Original: 0x00860A80 (cast to the class `0x01BE9C3C`), 0x00860B50
/// (class `0x01B35260`), 0x00860B80 (`BehaviorDatsu`): vtable +4 fills the
/// class record, 0x00DD6D80 tests it. `is_a(obj, class)` stands for both.
pub fn cast_to(obj: u32, class: u32, is_a: impl FnOnce(u32, u32) -> bool) -> u32 {
    checked_cast(obj, |o| is_a(o, class))
}

/// One node of the manager's callback lists (owner at `+4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CallbackNode {
    pub owner: u32,
    pub data: [u32; 2],
}

/// A callback list with its "needs sweep" lock word (`+0x118` / `+0x11C`
/// with next at node `+0xC`; `+0x198` / `+0x19C` with next at `+0x14`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallbackList {
    pub nodes: Vec<CallbackNode>,
    pub sweep: u32,
}

impl CallbackList {
    /// Original: 0x00983FD0 (list `+0x11C`), 0x009841C0 (list `+0x19C`):
    /// unregister by owner. The first node of `owner` gets owner 0 (it is
    /// swept later) and the sweep word is set to 1 atomically; returns its
    /// previous value, or 0 when no node matches.
    pub fn unregister(&mut self, owner: u32) -> u32 {
        match self.nodes.iter_mut().find(|n| n.owner == owner) {
            Some(n) => {
                n.owner = 0;
                std::mem::replace(&mut self.sweep, 1)
            }
            None => 0,
        }
    }
}

/// The message queue of an object (`+0xF8` enabled).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageQueue {
    pub enabled: bool,
    /// Free nodes left in the pool (`0x009853F0`).
    pub free: usize,
    /// Queued `(word 0, message)` nodes (`0x00984F50`).
    pub queued: Vec<(u32, u32)>,
}

/// Original: 0x00987DD0 (post a message): when the queue is enabled and the
/// pool has a node, queue `(0, msg)`; otherwise the `DAT_016529BC` warning
/// (`warn`).
pub fn post_message(q: &mut MessageQueue, msg: u32, warn: impl FnOnce()) {
    if q.enabled && q.free > 0 {
        q.free -= 1;
        q.queued.push((0, msg));
        return;
    }
    warn();
}

/// `vsprintf_s` into a buffer of `cap` bytes: the text when it fits with its
/// terminator, else the CRT's invalid-parameter result (empty).
fn bounded(text: String, cap: usize) -> String {
    if text.len() < cap {
        text
    } else {
        // inferred: vsprintf_s empties the buffer on overflow (CRT, not exe code).
        String::new()
    }
}

/// Original: 0x0099A390 (format into 0x20 bytes).
pub fn format_20(text: String) -> String {
    bounded(text, 0x20)
}

/// Original: 0x0099A460 (format into 0x10 bytes; motion names).
pub fn format_10(text: String) -> String {
    bounded(text, 0x10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unregister_marks_and_sets_sweep() {
        let mut l = CallbackList { nodes: vec![CallbackNode { owner: 5, data: [0; 2] }], sweep: 0 };
        assert_eq!(l.unregister(7), 0);
        assert_eq!(l.unregister(5), 0);
        assert_eq!(l.nodes[0].owner, 0);
        assert_eq!(l.sweep, 1);
    }

    #[test]
    fn post_message_needs_pool() {
        let mut q = MessageQueue { enabled: true, free: 1, queued: vec![] };
        let mut warned = 0;
        post_message(&mut q, 9, || warned += 1);
        post_message(&mut q, 9, || warned += 1);
        assert_eq!(q.queued, vec![(0, 9)]);
        assert_eq!(warned, 1);
    }

    #[test]
    fn bounded_formats() {
        assert_eq!(format_10("pl0010_0123".into()), "pl0010_0123");
        assert_eq!(format_10("0123456789abcdef".into()), "");
        assert_eq!(format_20("0123456789abcdef".into()), "0123456789abcdef");
    }

    #[test]
    fn casts() {
        assert_eq!(cast_to(0, CLASS_BEHAVIOR_DATSU, |_, _| true), 0);
        assert_eq!(cast_to(4, CLASS_BEHAVIOR_DATSU, |_, c| c == CLASS_BEHAVIOR_DATSU), 4);
    }
}
