//! Physics-job helpers (`0x00D89A90..0x00D8CBF0`): the keyed listener registry, the
//! two slot pools, the cut-budget counters and gate, and the cut / job submitters.
//!
//! The gate at `0x00D8B4E0` logs the Shift-JIS message at `0x016C2644` ("not enough
//! memory for cutting, so the cut ..."), so the counters and the request at `0x00D8C550`
//! belong to the cutting system. The engine calls (memory queries, request building,
//! job submission) go through [`CutHost`] / [`JobHost`].

use std::collections::BTreeMap;

/// A listener in a [`ListenerEntry`] (the object the entry's list points to).
pub trait Listener {
    /// Identity used by [`ListenerEntry::remove`] (the exe compares pointers).
    fn id(&self) -> u32;
    /// vt+0x4: called after the listener is added.
    fn on_added(&mut self);
    /// vt+0x8: called after the listener is removed.
    fn on_removed(&mut self);
    /// vt+0xC: the notification, with the entry's owner and a value.
    fn notify(&mut self, owner: u32, value: u32);
}

/// One registry entry: the owner word at `+0`, the lock (`+0x8`, taken only when `+0x20`
/// is set) and the listener list at `+0x28`.
// DEVIATION: the exe guards the list with a critical section when `+0x20` is set; here
// `&mut` access already makes the list exclusive, so no lock is taken.
pub struct ListenerEntry {
    /// `+0`: passed as the first argument of every notification.
    pub owner: u32,
    /// The list at `+0x28`, in insertion order.
    pub listeners: Vec<Box<dyn Listener>>,
}

impl ListenerEntry {
    /// An empty entry.
    pub fn new(owner: u32) -> Self {
        Self { owner, listeners: Vec::new() }
    }

    /// Original: 0x00D89A90: notifies every listener with `(owner, 0)`, in order.
    pub fn notify_zero(&mut self) {
        self.notify(0);
    }

    /// Original: 0x00D89AF0: notifies every listener with `(owner, value)`, in order.
    pub fn notify(&mut self, value: u32) {
        let owner = self.owner;
        for l in &mut self.listeners {
            l.notify(owner, value);
        }
    }

    /// Original: 0x00D89F90: removes the first listener with `id` (the later ones shift
    /// down) and calls its vt+0x8. Does nothing when it is not in the list.
    pub fn remove(&mut self, id: u32) -> Option<Box<dyn Listener>> {
        let i = self.listeners.iter().position(|l| l.id() == id)?;
        let mut l = self.listeners.remove(i);
        l.on_removed();
        Some(l)
    }
}

/// The registry at `DAT_01DC53D4` (null until created): vt+0x4 finds an entry by key,
/// vt+0x0 finds or creates one.
#[derive(Default)]
pub struct ListenerRegistry {
    entries: BTreeMap<u32, ListenerEntry>,
}

impl ListenerRegistry {
    /// vt+0x4: the entry for `key`.
    pub fn find(&mut self, key: u32) -> Option<&mut ListenerEntry> {
        self.entries.get_mut(&key)
    }

    /// vt+0x0: the entry for `key`, created (owner = `key`) when missing.
    pub fn get_or_create(&mut self, key: u32) -> &mut ListenerEntry {
        self.entries.entry(key).or_insert_with(|| ListenerEntry::new(key))
    }
}

/// Original: 0x00D89E60: when the registry exists and has `key`, notifies its listeners
/// with value 0.
pub fn notify_key(reg: Option<&mut ListenerRegistry>, key: u32) {
    if let Some(e) = reg.and_then(|r| r.find(key)) {
        e.notify_zero();
    }
}

/// Original: 0x00D89E90: as [`notify_key`], but the value passed to the listeners is
/// the function's argument (`key` itself, as the decompile shows it).
pub fn notify_key_with_arg(reg: Option<&mut ListenerRegistry>, key: u32) {
    if let Some(e) = reg.and_then(|r| r.find(key)) {
        e.notify(key);
    }
}

/// Original: 0x00D89EC0: finds or creates the entry for `key`, pushes `listener` on its
/// list (the list's vt+0x8) and calls the listener's vt+0x4. The decompile shows only
/// one stack argument; the pushed value and the vt+0x4 receiver are register-mangled, so
/// this reads them as the listener being added.
pub fn add_listener(reg: &mut ListenerRegistry, key: u32, listener: Box<dyn Listener>) {
    let e = reg.get_or_create(key);
    e.listeners.push(listener);
    if let Some(l) = e.listeners.last_mut() {
        l.on_added();
    }
}

/// Original: 0x00D8A1D0: when `key` has an entry, removes listener `id` from it
/// ([`ListenerEntry::remove`]).
pub fn remove_listener(reg: &mut ListenerRegistry, key: u32, id: u32) -> Option<Box<dyn Listener>> {
    reg.find(key)?.remove(id)
}

/// A 0x130-byte pool slot; only `+0x100` is touched here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveSlot {
    /// `+0x100`: in use.
    pub active: u32,
}

/// A 0x210-byte pool slot; only `+0x1F0` / `+0x1F4` are touched here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefSlot {
    /// `+0x1F0`: set to 1 when the last reference goes.
    pub released: u32,
    /// `+0x1F4`: reference count.
    pub refs: i32,
}

/// A slot pool: the slot array at `+0x18`, its count at `+0x1C` and the dirty flag at
/// `+0x38` (set with an interlocked compare-exchange loop).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pool<T> {
    /// The slots.
    pub slots: Vec<T>,
    /// `+0x38`.
    pub dirty: bool,
}

impl<T> Pool<T> {
    fn slot(&mut self, handle: i32) -> Option<&mut T> {
        if handle < 0 {
            return None;
        }
        self.slots.get_mut(handle as usize)
    }
}

impl Pool<ActiveSlot> {
    /// Original: 0x00D8B330: for a valid handle, clears the slot's `+0x100`, sets the
    /// pool dirty and sets the handle to -1. Out-of-range handles are left alone.
    pub fn release(&mut self, handle: &mut i32) {
        if let Some(s) = self.slot(*handle) {
            s.active = 0;
            self.dirty = true;
            *handle = -1;
        }
    }
}

impl Pool<RefSlot> {
    /// Original: 0x00D8BC00: for a valid handle, drops one reference; when the count
    /// reaches 0 or below, sets `+0x1F0` and the pool dirty. The handle becomes -1 either
    /// way. Out-of-range handles are left alone.
    pub fn release(&mut self, handle: &mut i32) {
        if let Some(s) = self.slot(*handle) {
            s.refs -= 1;
            if s.refs < 1 {
                s.released = 1;
                self.dirty = true;
            }
            *handle = -1;
        }
    }
}

/// The class bits at object `+0x4B4` (`& 0xF0000`) that pick the first counter.
pub const CLASS_MASK: u32 = 0xF0000;
/// The class value that uses `+0x17C` / `+0x180`.
pub const CLASS_A: u32 = 0x20000;
/// The debug flag in `DAT_01BEA090` that refuses every cut.
pub const NO_CUT_FLAG: u32 = 0x100000;
/// Each memory query must report more than this.
pub const MIN_FREE: i32 = 0x100000;

/// The cut counters on the manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutBudget {
    /// `+0x17C`: live cuts of class-A objects.
    pub count_a: i32,
    /// `+0x180`: their limit.
    pub limit_a: i32,
    /// `+0x184`: live cuts of other objects.
    pub count_b: i32,
    /// `+0x188`: their limit.
    pub limit_b: i32,
}

/// The engine calls the cut gate and the cut request make.
pub trait CutHost {
    /// `DAT_01BEA090`.
    fn debug_flags(&self) -> u32;
    /// `0x00DD32C0` (a free-memory query).
    fn free_memory_a(&mut self) -> i32;
    /// `0x00DD3100` (another free-memory query).
    fn free_memory_b(&mut self) -> i32;
    /// `0x00DD5650` with the message at `0x016C2644`, then `0x0093DC20(3)`.
    fn report_no_cut_memory(&mut self);
    /// Object `+0x370` is non-zero.
    fn can_be_cut(&self, obj: u32) -> bool;
    /// Builds the request (`0x00D93A30`, then `0x00D8B880` with the first three
    /// arguments), stores the four extra words and submits it (`0x00A1C430`).
    fn submit_cut(&mut self, obj: u32, req: &CutRequest) -> bool;
    /// Object `+0x4F0` is non-zero.
    fn has_fallback(&self, obj: u32) -> bool;
    /// `0x00A7C8A0`, then vt+0x1C8 on the result when there is one.
    fn run_fallback(&mut self, obj: u32);
}

fn is_class_a(class_word: u32) -> bool {
    class_word & CLASS_MASK == CLASS_A
}

impl CutBudget {
    /// Original: 0x00D8B460: one more cut on an object with class word `class_word`
    /// (object `+0x4B4`).
    pub fn add(&mut self, class_word: u32) {
        if is_class_a(class_word) {
            self.count_a += 1;
        } else {
            self.count_b += 1;
        }
    }

    /// Original: 0x00D8B4A0: one cut fewer.
    pub fn remove(&mut self, class_word: u32) {
        if is_class_a(class_word) {
            self.count_a -= 1;
        } else {
            self.count_b -= 1;
        }
    }

    /// Original: 0x00D8B4E0: whether a new cut is allowed. With the debug flag set it
    /// reports and refuses. Otherwise four memory queries (A, B, A, A, stopping at the
    /// first failure) must each exceed 1 MiB, and the object's counter must be under its
    /// limit.
    pub fn can_cut(&self, class_word: u32, host: &mut dyn CutHost) -> bool {
        if host.debug_flags() & NO_CUT_FLAG != 0 {
            host.report_no_cut_memory();
            return false;
        }
        let memory_ok = host.free_memory_a() > MIN_FREE
            && host.free_memory_b() > MIN_FREE
            && host.free_memory_a() > MIN_FREE
            && host.free_memory_a() > MIN_FREE;
        if !memory_ok {
            return false;
        }
        if is_class_a(class_word) {
            self.count_a < self.limit_a
        } else {
            self.count_b < self.limit_b
        }
    }
}

/// The parts of the `0x00D8C550` request this function fills. `base` is what
/// `0x00D8B880` builds from; the four words are at request `+0xD8..+0xE4`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutRequest {
    /// Arguments 2..=4, passed to `0x00D8B880`.
    pub base: [u32; 3],
    /// `+0xD8`: argument 5.
    pub w_d8: u32,
    /// `+0xDC`: argument 8.
    pub w_dc: u32,
    /// `+0xE0`: argument 6.
    pub w_e0: u32,
    /// `+0xE4`: argument 7.
    pub w_e4: u32,
}

/// Original: 0x00D8C550. When the gate passes and the object can be cut, builds and
/// submits a request and returns whether it was taken. Otherwise, when the object has
/// the `+0x4F0` fallback, runs it; returns false.
#[allow(clippy::too_many_arguments)]
pub fn request_cut(
    budget: &CutBudget,
    host: &mut dyn CutHost,
    obj: u32,
    class_word: u32,
    a2: u32,
    a3: u32,
    a4: u32,
    a5: u32,
    a6: u32,
    a7: u32,
    a8: u32,
) -> bool {
    if budget.can_cut(class_word, host) && host.can_be_cut(obj) {
        let req = CutRequest { base: [a2, a3, a4], w_d8: a5, w_dc: a8, w_e0: a6, w_e4: a7 };
        return host.submit_cut(obj, &req);
    }
    if host.has_fallback(obj) {
        host.run_fallback(obj);
    }
    false
}

/// Job words copied into a new job (`0x3C` dwords at job `+0x10`).
pub const JOB_WORDS: usize = 0x3C;

/// A job record as `0x00D8CBF0` fills it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// `+0x0`: cleared.
    pub head: u32,
    /// `+0x10`: the copied words.
    pub data: [u32; JOB_WORDS],
    /// `+0x100`: the caller's tag.
    pub tag: u32,
    /// `+0x110`, `+0x114`: cleared.
    pub tail: [u32; 2],
}

/// The engine calls of the job submitter.
pub trait JobHost {
    /// The job array at `+0x18` exists.
    fn has_jobs(&self) -> bool;
    /// `0x00D8B020`: allocates a job slot; `None` when full.
    fn alloc(&mut self) -> Option<i32>;
    /// `0x00D93A30` on the new job, then `0x00D8AC30` with the filled job.
    fn submit(&mut self, handle: i32, job: Job);
}

/// Original: 0x00D8CBF0. Allocates a job, fills it (head 0, the 0x3C words, `tag`, the
/// two tail words 0) and submits it. Returns -1 when there is no job array or no free
/// slot. The success return is a register the decompile loses (EBX); this returns the
/// handle from the allocator.
pub fn submit_job(host: &mut dyn JobHost, tag: u32, data: &[u32; JOB_WORDS]) -> i32 {
    if !host.has_jobs() {
        return -1;
    }
    let Some(handle) = host.alloc() else { return -1 };
    host.submit(handle, Job { head: 0, data: *data, tag, tail: [0; 2] });
    handle
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct L(u32, Rc<RefCell<Vec<String>>>);
    impl Listener for L {
        fn id(&self) -> u32 {
            self.0
        }
        fn on_added(&mut self) {
            self.1.borrow_mut().push(format!("add{}", self.0));
        }
        fn on_removed(&mut self) {
            self.1.borrow_mut().push(format!("rm{}", self.0));
        }
        fn notify(&mut self, owner: u32, value: u32) {
            self.1.borrow_mut().push(format!("n{}:{owner}:{value}", self.0));
        }
    }

    #[test]
    fn registry_add_notify_remove() {
        let log = Rc::new(RefCell::new(vec![]));
        let mut reg = ListenerRegistry::default();
        notify_key(None, 5);
        add_listener(&mut reg, 5, Box::new(L(1, log.clone())));
        add_listener(&mut reg, 5, Box::new(L(2, log.clone())));
        notify_key(Some(&mut reg), 5);
        notify_key_with_arg(Some(&mut reg), 5);
        notify_key(Some(&mut reg), 6);
        assert!(remove_listener(&mut reg, 5, 1).is_some());
        assert!(remove_listener(&mut reg, 5, 9).is_none());
        assert!(remove_listener(&mut reg, 7, 2).is_none());
        notify_key(Some(&mut reg), 5);
        assert_eq!(
            *log.borrow(),
            ["add1", "add2", "n1:5:0", "n2:5:0", "n1:5:5", "n2:5:5", "rm1", "n2:5:0"]
        );
    }

    #[test]
    fn pools_release() {
        let mut p = Pool { slots: vec![ActiveSlot { active: 1 }; 2], dirty: false };
        let mut h = 2;
        p.release(&mut h);
        assert_eq!((h, p.dirty), (2, false));
        h = 1;
        p.release(&mut h);
        assert_eq!((h, p.slots[1].active, p.dirty), (-1, 0, true));

        let mut r = Pool { slots: vec![RefSlot { released: 0, refs: 2 }], dirty: false };
        let mut h = 0;
        r.release(&mut h);
        assert_eq!((h, r.slots[0], r.dirty), (-1, RefSlot { released: 0, refs: 1 }, false));
        h = 0;
        r.release(&mut h);
        assert_eq!((r.slots[0].released, r.dirty), (1, true));
    }

    #[derive(Default)]
    struct H {
        flags: u32,
        mem: Vec<i32>,
        reports: u32,
        cuttable: bool,
        fallback: bool,
        fallbacks: u32,
        sent: Vec<CutRequest>,
    }
    impl CutHost for H {
        fn debug_flags(&self) -> u32 {
            self.flags
        }
        fn free_memory_a(&mut self) -> i32 {
            self.mem.remove(0)
        }
        fn free_memory_b(&mut self) -> i32 {
            self.mem.remove(0)
        }
        fn report_no_cut_memory(&mut self) {
            self.reports += 1;
        }
        fn can_be_cut(&self, _: u32) -> bool {
            self.cuttable
        }
        fn submit_cut(&mut self, _: u32, req: &CutRequest) -> bool {
            self.sent.push(*req);
            true
        }
        fn has_fallback(&self, _: u32) -> bool {
            self.fallback
        }
        fn run_fallback(&mut self, _: u32) {
            self.fallbacks += 1;
        }
    }

    #[test]
    fn budget_gate_and_request() {
        let mut b = CutBudget { limit_a: 1, limit_b: 2, ..Default::default() };
        let big = 0x200000;
        let mut h = H { mem: vec![big; 4], cuttable: true, ..Default::default() };
        assert!(b.can_cut(0x20000, &mut h));
        b.add(0x2ABCD);
        assert_eq!(b.count_a, 1);
        h.mem = vec![big; 4];
        assert!(!b.can_cut(0x20000, &mut h));
        h.mem = vec![big; 4];
        assert!(b.can_cut(0x10000, &mut h));
        b.remove(0x20000);
        assert_eq!(b.count_a, 0);
        // A failed query stops the rest.
        h.mem = vec![big, 0x100000, 7, 7];
        assert!(!b.can_cut(0, &mut h));
        assert_eq!(h.mem.len(), 2);
        h.flags = NO_CUT_FLAG;
        assert!(!b.can_cut(0, &mut h));
        assert_eq!(h.reports, 1);

        h.flags = 0;
        h.mem = vec![big; 4];
        assert!(request_cut(&b, &mut h, 1, 0, 2, 3, 4, 5, 6, 7, 8));
        assert_eq!(h.sent[0], CutRequest { base: [2, 3, 4], w_d8: 5, w_dc: 8, w_e0: 6, w_e4: 7 });
        h.cuttable = false;
        h.fallback = true;
        h.mem = vec![big; 4];
        assert!(!request_cut(&b, &mut h, 1, 0, 2, 3, 4, 5, 6, 7, 8));
        assert_eq!(h.fallbacks, 1);
    }

    struct J(bool, Option<i32>, Vec<(i32, Job)>);
    impl JobHost for J {
        fn has_jobs(&self) -> bool {
            self.0
        }
        fn alloc(&mut self) -> Option<i32> {
            self.1
        }
        fn submit(&mut self, handle: i32, job: Job) {
            self.2.push((handle, job));
        }
    }

    #[test]
    fn job_submit() {
        let data = [9u32; JOB_WORDS];
        assert_eq!(submit_job(&mut J(false, Some(1), vec![]), 3, &data), -1);
        assert_eq!(submit_job(&mut J(true, None, vec![]), 3, &data), -1);
        let mut j = J(true, Some(4), vec![]);
        assert_eq!(submit_job(&mut j, 3, &data), 4);
        assert_eq!(j.2[0].1, Job { head: 0, data, tag: 3, tail: [0, 0] });
    }
}
