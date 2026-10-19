//! The enemy path graph helpers and the path walker's bookkeeping: graph
//! layers, the search's node table, node lookup by id, edge costs and the
//! walker's init / reset.
//!
//! The walker's lock flag is always set in the port.

use bevy::prelude::*;

/// Original: 0x00C68660
///
/// The byte offset of graph layer `n` from the graph base: below 0 the base
/// itself, 4 the last layer at `+0x58AA8`, else `(n + 1)·400`.
pub fn layer_offset(n: i32) -> usize {
    match n {
        n if n < 0 => 0,
        4 => 0x58AA8,
        n => (n as usize + 1) * 400,
    }
}

/// One search node (0x18 bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SearchNode {
    /// `+0x10`.
    pub cost: f32,
    /// `+0x14` (bits 0 / 1 = open / closed).
    pub flags: u32,
}

/// The search's state (at `+0x8C10` on its owner).
#[derive(Debug, Clone, Default)]
pub struct PathSearch {
    pub nodes: Vec<SearchNode>,
    /// The parent buffer.
    pub parent: Vec<i16>,
    /// `[0]`: the node count.
    pub count: i16,
    /// `[3]`.
    pub open: u32,
    /// `+0x8C10` / `+0x8C14`.
    pub from: u32,
    pub to: u32,
    /// `+0x8C18`: the graph is set.
    pub has_graph: bool,
}

impl PathSearch {
    /// Original: 0x00C68720
    ///
    /// Sizes the tables to `n`, clears the open count, the parents (−1), the
    /// open / closed bits and the costs.
    pub fn init(&mut self, n: i16) {
        self.count = n;
        self.open = 0;
        let n = n.max(0) as usize;
        self.parent = vec![-1; n];
        self.nodes.resize(n, SearchNode::default());
        for node in &mut self.nodes {
            node.flags &= !3;
            node.cost = 0.0;
        }
    }

    /// Original: 0x00C688A0
    ///
    /// Starts a search from `from` to `to` over a graph (`graph_ready` = the
    /// graph exists and its `+0x14` is set) with 0x500 nodes; false without
    /// one.
    pub fn start(&mut self, graph_ready: bool, from: u32, to: u32) -> bool {
        if !graph_ready {
            return false;
        }
        self.from = from;
        self.to = to;
        self.has_graph = true;
        self.init(0x500);
        true
    }
}

/// Original: 0x00C68A70 (the from node, `+0x824`) / 0x00C68AA0 (the to
/// node, `+0x828`)
///
/// Bit `n & 31` of the node's `+8` mask; false without a node.
pub fn node_flag(mask: Option<u32>, n: u32) -> bool {
    mask.is_some_and(|m| m & (1 << (n & 31)) != 0)
}

/// A graph entry (0x10 bytes at the table's `+0x4C`, count `+0x54`); the
/// first word is the id.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PathEntry {
    pub id: u32,
    pub pos: Vec3,
}

/// Original: 0x00C69C60
///
/// The entry with `id` among a node's u16 indices (`+0x20`, count `+0x18`).
pub fn node_by_id(id: u32, indices: &[u16], entries: &[PathEntry]) -> Option<usize> {
    // DEVIATION: an out-of-range index is skipped (the exe reads through a null entry).
    indices.iter().map(|i| *i as usize).find(|i| entries.get(*i).is_some_and(|e| e.id == id))
}

/// Original: 0x00C6A830
pub fn distance(a: Vec3, b: Vec3) -> f32 {
    a.distance(b)
}

/// Original: 0x00C6A860
///
/// The edge's stored cost (`+0xC`), or the distance when either end has
/// bit 30 of its `+0x14` word.
pub fn edge_cost(a: Vec3, a_flags: u32, b: Vec3, b_flags: u32, stored: f32) -> f32 {
    if (a_flags | b_flags) & (1 << 30) != 0 {
        distance(a, b)
    } else {
        stored
    }
}

/// The walker's state.
#[derive(Debug, Clone, PartialEq)]
pub struct PathWalker {
    /// `+0x810`: the graph.
    pub graph: Option<Entity>,
    /// `+0x814`: the current node's position.
    pub current: Option<Vec3>,
    /// `+0x818`.
    pub w818: u32,
    /// `+0x81C` / `+0x820`.
    pub next_id: i32,
    pub prev_id: i32,
    /// `+0x824` / `+0x828`: the from / to nodes.
    pub from: Option<usize>,
    pub to: Option<usize>,
    /// `+0x82C`: the route's ids (`[+4]` is the second).
    pub route: Vec<i32>,
    /// `+0x830`.
    pub step: i32,
    /// `+0x834` / `+0x838` / `+0x83C` / `+0x840`.
    pub w834: u32,
    pub w838: u32,
    pub b83c: bool,
    pub w840: u32,
    /// `+0x844` / `+0x848`.
    pub f844: f32,
    pub f848: f32,
    /// `+0x84C`.
    pub scale: f32,
    /// `+0x850`.
    pub f850: f32,
    /// `+0x85C` / `+0x860` / `+0x864`.
    pub w85c: u32,
    pub w860: u32,
    pub w864: u32,
    /// `+0x86C`.
    pub w86c: i32,
    /// `+0x874`.
    pub w874: u32,
    /// `+0x88`.
    pub w88: u32,
}

impl PathWalker {
    /// Original: 0x00C6A9A0
    pub fn new(graph: Option<Entity>) -> Self {
        Self {
            graph,
            current: None,
            w818: 0,
            next_id: -1,
            prev_id: -1,
            from: None,
            to: None,
            route: Vec::new(),
            step: -1,
            w834: 0,
            w838: 0,
            b83c: false,
            w840: 0,
            f844: 0.0,
            f848: 0.0,
            scale: 1.0,
            f850: -1.0,
            w85c: 0,
            w860: 30,
            w864: 0,
            w86c: -1,
            w874: 0,
            w88: 0,
        }
    }

    /// Original: 0x00C6A960
    pub fn set_88(&mut self, v: u32) {
        self.w88 = v;
    }

    /// Original: 0x00C6AA60
    ///
    /// Back to the route's start: with more than one id the next id is the
    /// second and the to node is looked up by it (`find`, `0x00C69C60` on
    /// the graph).
    pub fn reset(&mut self, find: &dyn Fn(i32) -> Option<usize>) {
        self.step = 0;
        self.prev_id = -1;
        self.from = None;
        if self.route.len() > 1 {
            self.next_id = self.route[1];
            self.to = find(self.next_id);
        } else {
            self.next_id = -1;
            self.to = None;
        }
    }

    /// Original: 0x00C6AB00
    ///
    /// Distance² from the current node to `p`, −1 without one.
    pub fn current_dist2(&self, p: Vec3) -> f32 {
        self.current.map_or(-1.0, |c| c.distance_squared(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_helpers() {
        assert_eq!((layer_offset(-1), layer_offset(0), layer_offset(3), layer_offset(4)), (0, 400, 1600, 0x58AA8));
        let mut s = PathSearch::default();
        assert!(!s.start(false, 1, 2));
        assert!(s.start(true, 1, 2));
        assert_eq!((s.count, s.parent.len(), s.parent[0], s.from, s.to), (0x500, 0x500, -1, 1, 2));
        assert!(node_flag(Some(0b100), 2) && node_flag(Some(0b100), 34) && !node_flag(None, 2));
        let entries = [PathEntry { id: 7, pos: Vec3::ZERO }, PathEntry { id: 9, pos: Vec3::X }];
        assert_eq!(node_by_id(9, &[5, 0, 1], &entries), Some(1));
        assert_eq!(node_by_id(3, &[0, 1], &entries), None);
        assert_eq!(edge_cost(Vec3::ZERO, 0, Vec3::X * 3.0, 0, 9.0), 9.0);
        assert_eq!(edge_cost(Vec3::ZERO, 1 << 30, Vec3::X * 3.0, 0, 9.0), 3.0);
    }

    #[test]
    fn walker_reset() {
        let mut w = PathWalker::new(None);
        assert_eq!(w.current_dist2(Vec3::ZERO), -1.0);
        w.current = Some(Vec3::X * 2.0);
        assert_eq!(w.current_dist2(Vec3::ZERO), 4.0);
        w.route = vec![4, 8];
        w.reset(&|id| (id == 8).then_some(3));
        assert_eq!((w.step, w.next_id, w.to), (0, 8, Some(3)));
        w.route.truncate(1);
        w.reset(&|_| Some(1));
        assert_eq!((w.next_id, w.to), (-1, None));
    }
}
