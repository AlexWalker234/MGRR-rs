//! Motion / control node pools and their glue (0x00E40240..0x00E46890):
//! the generation-tagged handle table, the parent/child/sibling node links,
//! node listeners, pool allocators, node header constructors, the fade
//! state and the play-work reset.
//!
//! Pointers become ids into caller-owned arenas; the exe's per-table
//! critical section is dropped (see `docs/guide/09-deviations.md`).

use crate::motion_play::Warn;

pub const WARN_POST_CONTROL_SET: Warn = Warn(0x016C_C9B8);
pub const WARN_HANDLE_RANGE: Warn = Warn(0x0166_3F7C);
pub const WARN_HANDLE_FREE: Warn = Warn(0x0166_3F4C);
pub const WARN_HANDLE_STALE: Warn = Warn(0x0166_3F18);
pub const WARN_SIBLING_LINKED: Warn = Warn(0x016C_CF54);
pub const WARN_CHILD_HAS_PARENT: Warn = Warn(0x016C_D628);
pub const WARN_SIBLING_PARENT: Warn = Warn(0x016C_D5F0);
pub const WARN_POOL_FULL: Warn = Warn(0x016C_DB5C);
pub const WARN_POOL_ALLOC: Warn = Warn(0x016C_DB1C);
pub const WARN_CONTROL_FULL: Warn = Warn(0x016C_DC24);
pub const WARN_CONTROL_ALLOC: Warn = Warn(0x016C_DBE4);

/// The exe's -1 handle.
pub const NO_HANDLE: u32 = u32::MAX;

// ---------------------------------------------------------------- handles

/// Generation-tagged handle table: handle = `(gen << 16 | index) << 8`.
#[derive(Debug, Clone)]
pub struct HandleTable<T> {
    /// `(tag, payload)`; a free slot has tag -1.
    pub entries: Vec<(u32, Option<T>)>,
    pub used: usize,
    pub cursor: usize,
    pub gen: u32,
}

fn bump_gen(gen: u32) -> u32 {
    let g = gen + 1;
    if g > 0xFF {
        0
    } else {
        g
    }
}

fn make_handle(gen: u32, idx: usize) -> u32 {
    ((gen << 16) | idx as u32) << 8
}

impl<T> HandleTable<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            entries: (0..cap).map(|_| (NO_HANDLE, None)).collect(),
            used: 0,
            cursor: 0,
            gen: 0,
        }
    }

    /// Original: 0x00E434D0
    pub fn alloc(&mut self, payload: T) -> u32 {
        let cap = self.entries.len();
        if self.used == cap {
            return NO_HANDLE;
        }
        let mut cursor = self.cursor;
        let mut gen = self.gen;
        let mut found = None;
        for _ in 0..cap {
            if cursor >= cap {
                gen = bump_gen(gen);
                cursor = 0;
            }
            if self.entries[cursor].0 == NO_HANDLE {
                found = Some(cursor);
                break;
            }
            cursor += 1;
        }
        // DEVIATION: when the scan finds no free slot the exe writes the
        // entry at the cursor past the scan anyway; the port fails.
        let Some(idx) = found else {
            return NO_HANDLE;
        };
        while make_handle(gen, idx) == 0xFFFF_FF00 {
            gen = bump_gen(gen);
        }
        let h = make_handle(gen, idx);
        self.entries[idx] = (h, Some(payload));
        self.used += 1;
        self.cursor = idx + 1;
        self.gen = gen;
        h
    }

    /// Original: 0x00E42EE0
    pub fn release(&mut self, h: u32) -> Option<Warn> {
        if h & 0xFFFF_FF00 == 0xFFFF_FF00 {
            return None;
        }
        let idx = ((h as i32 >> 8) & 0xFFFF) as usize;
        if idx >= self.entries.len() {
            return Some(WARN_HANDLE_RANGE);
        }
        let tag = self.entries[idx].0;
        if tag & 0xFFFF_FF00 == 0xFFFF_FF00 {
            return Some(WARN_HANDLE_FREE);
        }
        if tag != h {
            return Some(WARN_HANDLE_STALE);
        }
        self.entries[idx] = (NO_HANDLE, None);
        self.used -= 1;
        None
    }
}

// ------------------------------------------------------------- node links

/// Node tree links (`+4` parent, `+8` first child, `+0xC` last child,
/// `+0x10` previous sibling, `+0x14` next sibling).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Links {
    pub parent: Option<usize>,
    pub first: Option<usize>,
    pub last: Option<usize>,
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

/// Original: 0x00E431E0 / 0x00E43440 (identical bodies)
pub fn unlink(n: &mut [Links], me: usize) {
    let Links { parent, prev, next, .. } = n[me];
    if let Some(p) = parent {
        if n[p].first == Some(me) {
            n[p].first = next;
        }
        if n[p].last == Some(me) {
            n[p].last = prev;
        }
        n[me].parent = None;
    }
    if let Some(p) = prev {
        n[p].next = next;
    }
    if let Some(x) = next {
        n[x].prev = prev;
    }
    n[me].prev = None;
    n[me].next = None;
}

/// Original: 0x00E415E0. Puts an unlinked `child` just before `sib` in its
/// sibling chain (parent untouched).
pub fn insert_before(n: &mut [Links], child: usize, sib: usize) -> Result<(), Warn> {
    if n[child].prev.is_some() || n[child].next.is_some() {
        return Err(WARN_SIBLING_LINKED);
    }
    let before = n[sib].prev;
    n[child].next = Some(sib);
    n[child].prev = before;
    if let Some(b) = before {
        n[b].next = Some(child);
    }
    n[sib].prev = Some(child);
    Ok(())
}

/// Original: 0x00E433A0. Adds `child` under `parent` before `sib`, or at
/// the end when `sib` is `None`. The first-child pointer is moved to the
/// child before the sibling insert is known to succeed (as in the exe).
pub fn add_child(
    n: &mut [Links],
    parent: usize,
    child: usize,
    sib: Option<usize>,
) -> Result<(), Warn> {
    if n[child].parent.is_some() {
        return Err(WARN_CHILD_HAS_PARENT);
    }
    if let Some(s) = sib {
        if n[s].parent != Some(parent) {
            return Err(WARN_SIBLING_PARENT);
        }
    }
    if n[parent].first == sib {
        n[parent].first = Some(child);
    }
    match sib {
        None => {
            if let Some(l) = n[parent].last {
                n[l].next = Some(child);
                n[child].prev = Some(l);
            }
            n[parent].last = Some(child);
            n[child].parent = Some(parent);
            Ok(())
        }
        Some(s) => {
            insert_before(n, child, s)?;
            n[child].parent = Some(parent);
            Ok(())
        }
    }
}

/// Original: 0x00E44100
pub fn append_child(n: &mut [Links], parent: usize, child: usize) -> Result<(), Warn> {
    if n[child].parent.is_some() {
        return Err(WARN_CHILD_HAS_PARENT);
    }
    if n[parent].first.is_none() {
        n[parent].first = Some(child);
    }
    if let Some(l) = n[parent].last {
        n[l].next = Some(child);
        n[child].prev = Some(l);
    }
    n[parent].last = Some(child);
    n[child].parent = Some(parent);
    Ok(())
}

// -------------------------------------------------------------- listeners

/// Listener links (`+4` prev, `+8` next, `+0xC` owner node).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Listener {
    pub prev: Option<usize>,
    pub next: Option<usize>,
    pub owner: Option<usize>,
}

/// A node's listener chain (`+0x88` head, `+0x8C` tail).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ListenerChain {
    pub head: Option<usize>,
    pub tail: Option<usize>,
}

/// Original: 0x00E44210. Only an owned listener is unlinked.
pub fn detach_listener(ls: &mut [Listener], owners: &mut [ListenerChain], me: usize) {
    let Some(o) = ls[me].owner else {
        return;
    };
    ls[me].owner = None;
    let Listener { prev, next, .. } = ls[me];
    if owners[o].head == Some(me) {
        owners[o].head = next;
    }
    if owners[o].tail == Some(me) {
        owners[o].tail = prev;
    }
    if let Some(p) = prev {
        ls[p].next = next;
    }
    if let Some(x) = next {
        ls[x].prev = prev;
    }
    ls[me].prev = None;
    ls[me].next = None;
}

/// Node flag at `+0x64` that accepts listeners.
pub const NODE_LISTENABLE: u32 = 0x100;

/// Original: 0x00E442C0. Attaches an unowned listener to a listenable
/// node through `attach` (0x00E44030).
pub fn attach_listener_if(node_flags: u32, listener: &Listener, attach: impl FnOnce()) {
    if node_flags & NODE_LISTENABLE != 0 && listener.owner.is_none() {
        attach();
    }
}

// ------------------------------------------------------------ small glue

/// Original: 0x00E40240. Sets the post-control pointer; a second non-null
/// set while one is held only warns.
pub fn set_post_control(slot: &mut Option<u32>, new: Option<u32>) -> Option<Warn> {
    if new.is_some() && slot.is_some() {
        return Some(WARN_POST_CONTROL_SET);
    }
    *slot = new;
    None
}

/// Original: 0x00E403F0. Reads the id word (`+8`) of an optional object.
pub fn read_id<T>(p: Option<&T>, id: impl Fn(&T) -> u32) -> Option<u32> {
    p.map(id)
}

/// Fade state (`+0x74` state, `+0x78` weight, `+0x7C` time, `+0x80` length).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fade {
    pub state: u32,
    pub weight: f32,
    pub time: f32,
    pub len: f32,
}

impl Fade {
    /// Original: 0x00E40750
    pub fn start(&mut self, t: f32) {
        if t < 0.0 {
            self.state = 1;
            return;
        }
        match self.state {
            0 => self.weight = 0.0,
            2 => {
                if self.len - self.time < t {
                    return;
                }
            }
            3 | 5 | 6 => return,
            _ => {}
        }
        if t <= 0.0 {
            self.state = 3;
            self.weight = 1.0;
        } else {
            self.state = 2;
            self.time = 0.0;
            self.len = t;
        }
    }
}

/// Player motion work: 0x26 dwords plus the byte at `+0x98`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayWork {
    pub w: [u32; 0x26],
    pub b98: u8,
}

impl PlayWork {
    /// Original: 0x00E42CB0. Clears the listed words and sets the four
    /// float defaults; other words keep their values.
    pub fn reset(&mut self) {
        const ZERO: [usize; 19] = [
            0, 1, 2, 3, 4, 5, 9, 0xC, 0xF, 0x13, 0x15, 0x18, 0x19, 0x1B, 0x1C, 0x1D, 0x1F, 0x20,
            0x21,
        ];
        for i in ZERO {
            self.w[i] = 0;
        }
        self.w[0x14] = 1.0f32.to_bits();
        self.w[0x16] = (-1.0f32).to_bits();
        self.w[0x1A] = (-1.0f32).to_bits();
        self.w[0x1E] = 1.0f32.to_bits();
        self.b98 = 0;
    }
}

// ----------------------------------------------------------- node headers

/// Blend / parallel node header words `1..0x2B` (vtable at 0 set by the
/// caller).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendHeader {
    pub w: [u32; 0x2C],
}

fn header_common(w: &mut [u32; 0x2C]) {
    for i in 1..=5 {
        w[i] = 0;
    }
    w[6] = NO_HANDLE;
    w[7] = NO_HANDLE;
    w[0x18] = 0;
    w[0x19] = 0;
    w[0x1A] = 1.0f32.to_bits();
    w[0x1C] = 1.0f32.to_bits();
    for i in 0x1F..=0x25 {
        w[i] = 0;
    }
}

impl BlendHeader {
    /// Original: 0x00E44520 (NodeBlend constructor body)
    pub fn init_blend(&mut self) {
        header_common(&mut self.w);
        self.w[0x2A] = 0;
        self.w[0x2B] = 0;
    }

    /// Original: 0x00E445C0 (NodeParallel constructor body; no `+0xA8`)
    pub fn init_parallel(&mut self) {
        header_common(&mut self.w);
    }

    /// Original: 0x00E445A0. Blend parameter at `+0xA8`.
    pub fn blend_param(&self) -> f32 {
        f32::from_bits(self.w[0x2A])
    }

    /// Handle word at `+0x18`.
    pub fn handle(&self) -> u32 {
        self.w[6]
    }
}

/// Slot handler block: `+0` word, a Unit::NodeHandler at `+4` (3 words),
/// 16 NodeSlot::NodeHandlers at `+0x14` (3 words each after the vtable),
/// tail words `0x46..0x4A`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlotHandlers {
    pub w0: u32,
    pub unit: [u32; 3],
    pub slots: [[u32; 3]; 16],
    pub tail: [u32; 5],
}

impl SlotHandlers {
    /// Original: 0x00E453D0
    pub fn init(&mut self) {
        *self = Self::default();
    }
}

// ------------------------------------------------------------------ pools

/// The node kinds the pool allocators build, with their object sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolKind {
    /// Original: 0x00E44C10 (constructor 0x00E445C0)
    Parallel,
    /// Original: 0x00E44CE0 (constructor 0x00E33B60)
    Play,
    /// Original: 0x00E44DB0 (0x00E44520 then the Grid vtable)
    GridBlend,
    /// Original: 0x00E44E80 (0x00E44520 then the Ring vtable)
    RingBlend,
}

impl PoolKind {
    pub fn size(self) -> usize {
        match self {
            Self::Parallel => 0x98,
            Self::Play => 0x144,
            Self::GridBlend | Self::RingBlend => 0xB0,
        }
    }
}

/// Pool bookkeeping (capacity and live count).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pool {
    pub cap: u32,
    pub count: u32,
}

/// A pooled node with a handle word at `+0x18`.
pub trait PooledNode {
    fn handle(&self) -> u32;
    fn set_handle(&mut self, h: u32);
}

/// Shared body of 0x00E44C10 / 0x00E44CE0 / 0x00E44DB0 / 0x00E44E80.
/// `make` allocates and constructs the node (returning its arena id),
/// `destroy` is 0x00E33CF0 for a node that could not be registered.
pub fn pool_alloc<N: PooledNode>(
    pool: &mut Pool,
    table: &mut HandleTable<usize>,
    kind: PoolKind,
    make: impl FnOnce(PoolKind) -> Option<(usize, N)>,
    destroy: impl FnOnce(N),
) -> Result<N, Warn> {
    if pool.count >= pool.cap {
        return Err(WARN_POOL_FULL);
    }
    let Some((id, mut node)) = make(kind) else {
        return Err(WARN_POOL_ALLOC);
    };
    pool.count += 1;
    let h = table.alloc(id);
    if h != NO_HANDLE && node.handle() == NO_HANDLE {
        node.set_handle(h);
        return Ok(node);
    }
    if h != NO_HANDLE {
        let _ = table.release(h);
    }
    destroy(node);
    // The exe returns null without a further warning here.
    Err(Warn(0))
}

/// Control::Node (0x20 bytes): vtable plus 7 cleared words.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ControlNode {
    pub w: [u32; 7],
}

/// Original: 0x00E450F0
pub fn alloc_control_node(pool: &mut Pool, heap_ok: bool) -> Result<ControlNode, Warn> {
    if pool.count >= pool.cap {
        return Err(WARN_CONTROL_FULL);
    }
    if !heap_ok {
        return Err(WARN_CONTROL_ALLOC);
    }
    pool.count += 1;
    Ok(ControlNode::default())
}

// ---------------------------------------------------- destructors / stubs

/// Scalar-deleting destructor tail shared by 0x00E41BA0 / 0x00E41C10 /
/// 0x00E441C0 (Motion::NodeListener), 0x00E42BF0 / 0x00E44430
/// (Control::NodeListener), 0x00E41CE0 (PostControl::Work), 0x00E440E0 /
/// 0x00E45520 / 0x00E45540 / 0x00E45560 / 0x00E45580 (Motion::Node) and
/// 0x00E45490 (Control::Node): the object memory is freed only when bit 0
/// of the flag is set. Rust ownership drops the value either way.
pub fn deletes_storage(flags: u8) -> bool {
    flags & 1 != 0
}

/// Original: 0x00E454D0 (NodePlay destructor): frees the `+0xCC` buffer,
/// then runs the Node destructor.
pub fn drop_play_buffer(buf: &mut Option<Vec<u8>>) {
    *buf = None;
}

/// Original: 0x00E41CA0 / 0x00E41CB0 / 0x00E41CC0 / 0x00E46880 / 0x00E46890
/// (empty bodies / thunks to empty functions).
pub fn noop() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_alloc_release() {
        let mut t = HandleTable::<u32>::new(2);
        let a = t.alloc(10);
        let b = t.alloc(11);
        assert_eq!(a, 0);
        assert_eq!(b, 1 << 8);
        assert_eq!(t.alloc(12), NO_HANDLE);
        assert_eq!(t.release(a), None);
        assert_eq!(t.release(a), Some(WARN_HANDLE_FREE));
        // Wraps to slot 0 with the next generation.
        let c = t.alloc(13);
        assert_eq!(c, (1 << 16) << 8);
        assert_eq!(t.release(a), Some(WARN_HANDLE_STALE));
        assert_eq!(t.release(5 << 8), Some(WARN_HANDLE_RANGE));
        assert_eq!(t.release(NO_HANDLE), None);
    }

    #[test]
    fn gen_wraps_past_ff() {
        assert_eq!(bump_gen(0xFF), 0);
        assert_eq!(bump_gen(3), 4);
    }

    #[test]
    fn link_ops() {
        let mut n = vec![Links::default(); 5];
        append_child(&mut n, 0, 1).unwrap();
        append_child(&mut n, 0, 2).unwrap();
        assert_eq!(append_child(&mut n, 0, 2), Err(WARN_CHILD_HAS_PARENT));
        add_child(&mut n, 0, 3, Some(1)).unwrap();
        assert_eq!(n[0].first, Some(3));
        assert_eq!((n[3].next, n[1].prev), (Some(1), Some(3)));
        assert_eq!(add_child(&mut n, 1, 4, Some(2)), Err(WARN_SIBLING_PARENT));
        add_child(&mut n, 0, 4, None).unwrap();
        assert_eq!(n[0].last, Some(4));
        unlink(&mut n, 3);
        assert_eq!(n[0].first, Some(1));
        assert_eq!(n[1].prev, None);
        unlink(&mut n, 4);
        assert_eq!(n[0].last, Some(2));
        assert_eq!(n[2].next, None);
    }

    #[test]
    fn insert_before_rejects_linked() {
        let mut n = vec![Links::default(); 3];
        n[0].next = Some(2);
        assert_eq!(insert_before(&mut n, 0, 1), Err(WARN_SIBLING_LINKED));
    }

    #[test]
    fn listener_detach() {
        let mut ls = vec![Listener::default(); 3];
        let mut owners = vec![ListenerChain { head: Some(0), tail: Some(2) }];
        ls[0] = Listener { prev: None, next: Some(1), owner: Some(0) };
        ls[1] = Listener { prev: Some(0), next: Some(2), owner: Some(0) };
        ls[2] = Listener { prev: Some(1), next: None, owner: Some(0) };
        detach_listener(&mut ls, &mut owners, 0);
        assert_eq!(owners[0].head, Some(1));
        assert_eq!(ls[1].prev, None);
        detach_listener(&mut ls, &mut owners, 2);
        assert_eq!(owners[0].tail, Some(1));
        let mut hit = false;
        attach_listener_if(0x100, &ls[0], || hit = true);
        assert!(hit);
    }

    #[test]
    fn fade_states() {
        let mut f = Fade { state: 0, weight: 0.5, ..Default::default() };
        f.start(10.0);
        assert_eq!((f.state, f.weight, f.len), (2, 0.0, 10.0));
        f.time = 8.0;
        f.start(5.0); // remaining 2 < 5: kept
        assert_eq!(f.len, 10.0);
        f.start(0.0);
        assert_eq!((f.state, f.weight), (3, 1.0));
        f.start(4.0);
        assert_eq!(f.state, 3);
        f.start(-1.0);
        assert_eq!(f.state, 1);
    }

    #[test]
    fn post_control_and_reset() {
        let mut s = None;
        assert_eq!(set_post_control(&mut s, Some(1)), None);
        assert_eq!(set_post_control(&mut s, Some(2)), Some(WARN_POST_CONTROL_SET));
        assert_eq!(set_post_control(&mut s, None), None);
        assert_eq!(s, None);
        let mut w = PlayWork { w: [7; 0x26], b98: 1 };
        w.reset();
        assert_eq!(w.w[6], 7);
        assert_eq!(f32::from_bits(w.w[0x16]), -1.0);
        assert_eq!(w.b98, 0);
    }

    struct N(u32);
    impl PooledNode for N {
        fn handle(&self) -> u32 {
            self.0
        }
        fn set_handle(&mut self, h: u32) {
            self.0 = h;
        }
    }

    #[test]
    fn pool_paths() {
        let mut pool = Pool { cap: 1, count: 0 };
        let mut t = HandleTable::new(4);
        let n = pool_alloc(&mut pool, &mut t, PoolKind::Play, |_| Some((0, N(NO_HANDLE))), |_| {})
            .unwrap();
        assert_eq!(n.0, 0);
        assert_eq!(
            pool_alloc(&mut pool, &mut t, PoolKind::Play, |_| Some((1, N(NO_HANDLE))), |_| {})
                .err(),
            Some(WARN_POOL_FULL)
        );
        pool.cap = 4;
        assert_eq!(
            pool_alloc::<N>(&mut pool, &mut t, PoolKind::Parallel, |_| None, |_| {}).err(),
            Some(WARN_POOL_ALLOC)
        );
        let mut destroyed = false;
        let r = pool_alloc(&mut pool, &mut t, PoolKind::GridBlend, |_| Some((2, N(5))), |_| {
            destroyed = true
        });
        assert!(r.is_err() && destroyed);
        assert_eq!(t.used, 1);
        assert_eq!(PoolKind::RingBlend.size(), 0xB0);
    }

    #[test]
    fn headers() {
        let mut h = BlendHeader { w: [9; 0x2C] };
        h.init_parallel();
        assert_eq!(h.handle(), NO_HANDLE);
        assert_eq!(h.w[0x2A], 9);
        h.init_blend();
        assert_eq!(h.blend_param(), 0.0);
        let mut p = Pool { cap: 1, count: 0 };
        assert!(alloc_control_node(&mut p, true).is_ok());
        assert_eq!(alloc_control_node(&mut p, true), Err(WARN_CONTROL_FULL));
        assert!(deletes_storage(1) && !deletes_storage(0));
    }
}
