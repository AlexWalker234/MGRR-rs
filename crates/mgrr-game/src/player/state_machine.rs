//! The `StateMachineNode` tree and its node list (`0x00D821A0..0x00D82F40`).
//!
//! Raiden's (and other actors') states are `StateMachineNode`s. A node has two optional
//! children (`+0x0C` "A", `+0x10` "B"); B also links siblings into a chain. The list of
//! root nodes is a `lib::StaticArray<StateMachineNode*, 32>`. The shared slot bodies
//! (init / enter / execute / post / exit / leave) live in [`super::state_slots`]; this
//! module holds the tree management: the context, construction, transitions (`next id`),
//! child insertion, recursive destroy and the per-list passes.
//!
//! Node header (ctor `0x00D82530`):
//!
//! | off | field |
//! |---|---|
//! | `+0x04` | id |
//! | `+0x08` | time |
//! | `+0x0C` / `+0x10` | children A / B |
//! | `+0x14` | phase ([`super::state_slots::phase`], plus 6 = aborted, 8 = destroyed) |
//! | `+0x18` | destroyed flag |
//! | `+0x1C` | init-done flag |
//! | `+0x20` | entered flag |
//! | `+0x24` | next id (`-1` = stay) |
//! | `+0x28` | priority (`-1`) |
//! | `+0x2C` | parent id (`-1`) |
//!
//! Virtual slots used here: `+8` init, `+0xC` enter, `+0x10` execute, `+0x14` post,
//! `+0x18` slot 6, `+0x1C` slot 7 (abort), `+0x20` exit, `+0x24` leave, `+4` delete.

/// Phase value written by the default slot 7 (`0x00D82320`).
pub const PHASE_ABORTED: u32 = 6;
/// Phase value written when a node is destroyed (`0x00D82760`).
pub const PHASE_DESTROYED: u32 = 8;
/// Phase written when a node is initialised by an insertion routine.
pub const PHASE_INIT: u32 = super::state_slots::phase::INIT;
/// Capacity of the exe's `StaticArray<StateMachineNode*, 32>`.
pub const LIST_CAPACITY: usize = 32;

/// The per-state virtuals. Defaults are empty except [`SmBehaviour::slot7`], whose base
/// body is [`node_abort`].
#[allow(unused_variables)]
pub trait SmBehaviour {
    /// vt+8.
    fn init(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0xC.
    fn enter(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0x10.
    fn execute(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0x14.
    fn post(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0x18.
    fn slot6(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0x1C (base: [`node_abort`]).
    fn slot7(&mut self, node: &mut SmNode, ctx: &mut SmContext) -> bool {
        node_abort(node, ctx)
    }
    /// vt+0x20.
    fn exit(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
    /// vt+0x24.
    fn leave(&mut self, node: &mut SmNode, ctx: &mut SmContext) {}
}

/// A behaviour with only the base slots.
pub struct BaseBehaviour;
impl SmBehaviour for BaseBehaviour {}

/// One `StateMachineNode`.
pub struct SmNode {
    /// `+0x04`.
    pub id: i32,
    /// `+0x08` (not touched by the ctor).
    pub time: f32,
    /// `+0x0C`.
    pub a: Option<Box<SmNode>>,
    /// `+0x10`.
    pub b: Option<Box<SmNode>>,
    /// `+0x14`.
    pub phase: u32,
    /// `+0x18`.
    pub destroyed: bool,
    /// `+0x1C`.
    pub init_done: bool,
    /// `+0x20`.
    pub entered: bool,
    /// `+0x24`.
    pub next_id: i32,
    /// `+0x28`.
    pub priority: i32,
    /// `+0x2C`.
    pub parent_id: i32,
    behaviour: Option<Box<dyn SmBehaviour>>,
}

/// Creates nodes by id: the object reached through `context+4`.
pub trait SmFactory {
    /// Returns the node for `id`. The exe writes to the result without a null check, so the
    /// factory must always return a node.
    fn create(&mut self, id: i32) -> Box<SmNode>;
}

/// `StateMachineContext`.
pub struct SmContext<'a> {
    /// `+4`: the node factory.
    pub factory: &'a mut dyn SmFactory,
    /// `+8`: frame time (the base execute slot adds it to the node time).
    pub dt: f32,
}

impl<'a> SmContext<'a> {
    /// Original: 0x00D821A0 (StateMachineContext ctor): stores the factory, time 0.
    pub fn new(factory: &'a mut dyn SmFactory) -> Self {
        Self { factory, dt: 0.0 }
    }
}

macro_rules! dispatch {
    ($node:expr, $ctx:expr, $m:ident) => {{
        let mut beh = $node.behaviour.take().expect("node behaviour re-entered");
        let r = beh.$m($node, $ctx);
        $node.behaviour = Some(beh);
        r
    }};
}

impl SmNode {
    /// Original: 0x00D82530 (StateMachineNode ctor): children, phase and flags zero; next
    /// id, priority and parent id `-1`. The time field is left as allocated (0 here).
    pub fn new(id: i32, behaviour: Box<dyn SmBehaviour>) -> Self {
        Self {
            id,
            time: 0.0,
            a: None,
            b: None,
            phase: 0,
            destroyed: false,
            init_done: false,
            entered: false,
            next_id: -1,
            priority: -1,
            parent_id: -1,
            behaviour: Some(behaviour),
        }
    }

    /// vt+8.
    pub fn v_init(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, init)
    }
    /// vt+0xC.
    pub fn v_enter(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, enter)
    }
    /// vt+0x10.
    pub fn v_execute(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, execute)
    }
    /// vt+0x14.
    pub fn v_post(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, post)
    }
    /// vt+0x18.
    pub fn v_slot6(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, slot6)
    }
    /// vt+0x1C.
    pub fn v_slot7(&mut self, ctx: &mut SmContext) -> bool {
        dispatch!(self, ctx, slot7)
    }
    /// vt+0x20.
    pub fn v_exit(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, exit)
    }
    /// vt+0x24.
    pub fn v_leave(&mut self, ctx: &mut SmContext) {
        dispatch!(self, ctx, leave)
    }

    /// Original: 0x00D821D0: true when this node or any descendant (A, then B) has `id`.
    pub fn contains(&self, id: i32) -> bool {
        self.id == id
            || self.a.as_ref().is_some_and(|a| a.contains(id))
            || self.b.as_ref().is_some_and(|b| b.contains(id))
    }

    /// Runs init once: init slot, init-done flag, phase 1 (the tail of `0x00D825D0`,
    /// `0x00D82720`, `0x00D82BF0`).
    fn init_once(&mut self, ctx: &mut SmContext) {
        if !self.init_done {
            self.v_init(ctx);
            self.phase = PHASE_INIT;
            self.init_done = true;
        }
    }

    /// Original: 0x00D82410: transition pass.
    ///
    /// With a next id set the node exits, the factory builds the next node, which gets this
    /// node's id as its parent id and is initialised; the new node is returned (the caller
    /// leaves and deletes the old one). Otherwise each child (A, then B) is resolved and a
    /// replaced child is left, deleted and swapped for its replacement; `None` means "still
    /// this node".
    pub fn resolve(&mut self, ctx: &mut SmContext) -> Option<Box<SmNode>> {
        if self.next_id >= 0 {
            self.v_exit(ctx);
            let mut next = ctx.factory.create(self.next_id);
            next.parent_id = self.id;
            next.v_init(ctx);
            return Some(next);
        }
        for slot in [&mut self.a, &mut self.b] {
            if let Some(child) = slot.as_mut() {
                if let Some(r) = child.resolve(ctx) {
                    child.v_leave(ctx);
                    *slot = Some(r); // the old child is deleted (vt+4) by the drop
                }
            }
        }
        None
    }
}

/// Original: 0x00D82320 (StateMachineNode vt+0x1C base): calls slot 7 of child A and B,
/// sets phase 6, returns true.
pub fn node_abort(node: &mut SmNode, ctx: &mut SmContext) -> bool {
    if let Some(a) = node.a.as_mut() {
        a.v_slot7(ctx);
    }
    if let Some(b) = node.b.as_mut() {
        b.v_slot7(ctx);
    }
    node.phase = PHASE_ABORTED;
    true
}

/// Original: 0x00D82720: appends `new` at the end of `node`'s B chain and initialises it
/// once.
pub fn append_to_chain(node: &mut SmNode, mut new: Box<SmNode>, ctx: &mut SmContext) {
    new.init_once(ctx);
    let mut tail = node;
    while tail.b.is_some() {
        tail = tail.b.as_mut().unwrap();
    }
    tail.b = Some(new);
}

/// Original: 0x00D82BF0: adds `new` under `node`: as child A when A is empty, as A's B
/// when that is empty (then initialised once), else at the end of A's B chain via
/// [`append_to_chain`] (which does its own init).
pub fn add_child(node: &mut SmNode, mut new: Box<SmNode>, ctx: &mut SmContext) {
    match node.a.as_mut() {
        None => {
            new.init_once(ctx);
            node.a = Some(new);
        }
        Some(a) if a.b.is_some() => append_to_chain(a, new, ctx),
        Some(a) => {
            new.init_once(ctx);
            a.b = Some(new);
        }
    }
}

/// Original: 0x00D82760: recursive destroy. A node not yet destroyed destroys child B,
/// then child A, runs its exit slot, sets phase 8 and the destroyed flag, and is deleted.
pub fn destroy(mut node: Box<SmNode>, ctx: &mut SmContext) {
    destroy_body(&mut node, ctx);
}

fn destroy_body(node: &mut SmNode, ctx: &mut SmContext) {
    if node.destroyed {
        return;
    }
    if let Some(b) = node.b.take() {
        destroy(b, ctx);
    }
    if let Some(a) = node.a.take() {
        destroy(a, ctx);
    }
    node.v_exit(ctx);
    node.phase = PHASE_DESTROYED;
    node.destroyed = true;
}

/// The node list (`lib::StaticArray<StateMachineNode*, 32>` behind a holder pointer).
// DEVIATION: a `Vec` replaces the fixed 32-entry array; the array's own push/insert
// overflow handling (its vt+8 / vt+0xC) is not part of this batch and is not modelled.
#[derive(Default)]
pub struct NodeList {
    /// The array data.
    pub nodes: Vec<Box<SmNode>>,
}

impl NodeList {
    /// Original: 0x00D82F40: allocates the holder and an empty array of capacity 32. The
    /// exe stores a null holder (or a holder with a null array) when allocation fails and
    /// still returns true; Rust allocation does not fail that way.
    pub fn create() -> Self {
        Self { nodes: Vec::with_capacity(LIST_CAPACITY) }
    }

    /// Original: 0x00D825D0: pushes the node and initialises it once. Returns true.
    pub fn push(&mut self, node: Box<SmNode>, ctx: &mut SmContext) -> bool {
        self.nodes.push(node);
        self.nodes.last_mut().unwrap().init_once(ctx);
        true
    }

    /// Original: 0x00D827E0: true when any listed node or a descendant has `id`.
    pub fn contains(&self, id: i32) -> bool {
        self.nodes.iter().any(|n| n.contains(id))
    }

    /// Original: 0x00D82990: enter then execute on every node. Returns true.
    pub fn enter_execute(&mut self, ctx: &mut SmContext) -> bool {
        for n in &mut self.nodes {
            n.v_enter(ctx);
            n.v_execute(ctx);
        }
        true
    }

    /// Original: 0x00D829E0: post-execute on every node. Returns true.
    pub fn post_execute(&mut self, ctx: &mut SmContext) -> bool {
        for n in &mut self.nodes {
            n.v_post(ctx);
        }
        true
    }

    /// Original: 0x00D82A20: slot 6 on every node. Returns true.
    pub fn slot6(&mut self, ctx: &mut SmContext) -> bool {
        for n in &mut self.nodes {
            n.v_slot6(ctx);
        }
        true
    }

    /// Original: 0x00D82C40: transition pass over the list. A node that resolves to a new
    /// node is left and deleted, its slot removed and the new node inserted at the same
    /// position; the loop stays on that position, so the new node is resolved again.
    pub fn resolve(&mut self, ctx: &mut SmContext) -> bool {
        let mut i = 0;
        while i < self.nodes.len() {
            match self.nodes[i].resolve(ctx) {
                None => i += 1,
                Some(r) => {
                    let mut old = self.nodes.remove(i);
                    old.v_leave(ctx);
                    drop(old);
                    self.nodes.insert(i, r);
                }
            }
        }
        true
    }

    /// Original: 0x00D82D10: destroys every node not yet destroyed (the [`destroy`] body
    /// inline) and empties the list.
    pub fn destroy_all(&mut self, ctx: &mut SmContext) {
        for n in &mut self.nodes {
            destroy_body(n, ctx);
        }
        self.nodes.clear();
    }
}

/// Original: 0x00D82980: [`NodeList::contains`] through the holder; a null holder gives
/// false.
pub fn holder_contains(list: Option<&NodeList>, id: i32) -> bool {
    list.is_some_and(|l| l.contains(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    type Log = Rc<RefCell<Vec<String>>>;

    struct Rec(i32, Log);
    impl SmBehaviour for Rec {
        fn init(&mut self, _: &mut SmNode, _: &mut SmContext) {
            self.1.borrow_mut().push(format!("init{}", self.0));
        }
        fn enter(&mut self, _: &mut SmNode, _: &mut SmContext) {
            self.1.borrow_mut().push(format!("enter{}", self.0));
        }
        fn execute(&mut self, _: &mut SmNode, _: &mut SmContext) {
            self.1.borrow_mut().push(format!("exec{}", self.0));
        }
        fn exit(&mut self, _: &mut SmNode, _: &mut SmContext) {
            self.1.borrow_mut().push(format!("exit{}", self.0));
        }
        fn leave(&mut self, _: &mut SmNode, _: &mut SmContext) {
            self.1.borrow_mut().push(format!("leave{}", self.0));
        }
    }

    struct Fac(Log);
    impl SmFactory for Fac {
        fn create(&mut self, id: i32) -> Box<SmNode> {
            self.0.borrow_mut().push(format!("create{id}"));
            Box::new(SmNode::new(id, Box::new(Rec(id, self.0.clone()))))
        }
    }

    fn node(id: i32, log: &Log) -> Box<SmNode> {
        Box::new(SmNode::new(id, Box::new(Rec(id, log.clone()))))
    }

    #[test]
    fn ctor_defaults_and_contains() {
        let log = Log::default();
        let mut n = node(1, &log);
        assert_eq!((n.next_id, n.priority, n.parent_id, n.phase), (-1, -1, -1, 0));
        n.a = Some(node(2, &log));
        n.a.as_mut().unwrap().b = Some(node(3, &log));
        assert!(n.contains(3) && n.contains(1) && !n.contains(4));
        assert!(!holder_contains(None, 1));
    }

    #[test]
    fn add_child_paths_and_init_once() {
        let log = Log::default();
        let mut fac = Fac(log.clone());
        let mut ctx = SmContext::new(&mut fac);
        assert_eq!(ctx.dt, 0.0);
        let mut root = node(1, &log);
        add_child(&mut root, node(2, &log), &mut ctx);
        add_child(&mut root, node(3, &log), &mut ctx);
        add_child(&mut root, node(4, &log), &mut ctx);
        let a = root.a.as_ref().unwrap();
        assert_eq!(a.id, 2);
        assert_eq!(a.b.as_ref().unwrap().id, 3);
        assert_eq!(a.b.as_ref().unwrap().b.as_ref().unwrap().id, 4);
        assert!(a.init_done && a.phase == PHASE_INIT);
        assert_eq!(*log.borrow(), ["init2", "init3", "init4"]);
    }

    #[test]
    fn resolve_replaces_child_and_list_entry() {
        let log = Log::default();
        let mut fac = Fac(log.clone());
        let mut ctx = SmContext::new(&mut fac);
        let mut list = NodeList::create();
        let mut root = node(1, &log);
        let mut child = node(2, &log);
        child.next_id = 5;
        root.a = Some(child);
        list.push(root, &mut ctx);
        let mut second = node(7, &log);
        second.next_id = 8;
        list.push(second, &mut ctx);
        log.borrow_mut().clear();
        list.resolve(&mut ctx);
        assert_eq!(list.nodes[0].a.as_ref().unwrap().id, 5);
        assert_eq!(list.nodes[0].a.as_ref().unwrap().parent_id, 2);
        assert_eq!(list.nodes[1].id, 8);
        assert_eq!(
            *log.borrow(),
            ["exit2", "create5", "init5", "leave2", "exit7", "create8", "init8", "leave7"]
        );
    }

    #[test]
    fn destroy_order_and_abort() {
        let log = Log::default();
        let mut fac = Fac(log.clone());
        let mut ctx = SmContext::new(&mut fac);
        let mut root = node(1, &log);
        root.a = Some(node(2, &log));
        root.b = Some(node(3, &log));
        assert!(root.v_slot7(&mut ctx));
        assert_eq!(root.phase, PHASE_ABORTED);
        assert_eq!(root.a.as_ref().unwrap().phase, PHASE_ABORTED);
        let mut list = NodeList::create();
        list.nodes.push(root);
        list.enter_execute(&mut ctx);
        log.borrow_mut().clear();
        list.destroy_all(&mut ctx);
        assert!(list.nodes.is_empty());
        assert_eq!(*log.borrow(), ["exit3", "exit2", "exit1"]);
    }
}
