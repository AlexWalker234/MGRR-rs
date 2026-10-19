//! The enemy path graph: node lookups, the A* search with its binary heap,
//! the request entries and the manager's free / active / waiting lists.
//!
//! The exe keeps raw pointers into the graph's node (`+0x48`, 0x30 bytes)
//! and link (`+0x4C`, 0x10 bytes) tables; the port uses indices into
//! [`PathGraph::nodes`] / [`PathGraph::links`]. Every critical section is
//! treated as taken (the lock flags are set in the shipping game).

use bevy::prelude::*;

use super::path_walker::{distance, edge_cost, PathWalker};

/// Node `+0x14` bit 31: the node is disabled.
pub const NODE_DISABLED: u32 = 1 << 31;

/// One graph node (0x30 bytes).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraphNode {
    /// `[0..2]`.
    pub pos: Vec3,
    /// `+0xC`: the id (equal to the node's index in the shipped graphs).
    pub id: i32,
    /// `+0x10`.
    pub radius: f32,
    /// `+0x14`: bit 31 disabled, bit 30 distance costs.
    pub flags: u32,
    /// `+0x20` (count `+0x18`): indices into the link table.
    pub links: Vec<u16>,
    /// `+0x1A`.
    pub layer: u16,
    /// `+0x1C`.
    pub group: i16,
}

impl GraphNode {
    pub fn enabled(&self) -> bool {
        self.flags & NODE_DISABLED == 0
    }
}

/// One link (0x10 bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GraphLink {
    /// `[0]`: the target node's index.
    pub target: u32,
    /// `[1]`.
    pub value: f32,
    /// `[2]`: bit 31 / bit 29 block the link.
    pub flags: u32,
    /// `[3]`: the stored cost.
    pub cost: f32,
}

/// The graph's tables.
#[derive(Debug, Clone, Default)]
pub struct PathGraph {
    /// `+0x30` (count `+0x34`): node indices sorted by id (the first word of
    /// each 0x18-byte order entry).
    pub order: Vec<usize>,
    /// `+0x48`.
    pub nodes: Vec<GraphNode>,
    /// `+0x4C` (count `+0x54`).
    pub links: Vec<GraphLink>,
    /// `+0x50`: the search's node limit.
    pub node_limit: i32,
    /// `+0x118`: the enabled layers.
    pub layer_mask: u32,
}

impl PathGraph {
    fn layer_on(&self, n: &GraphNode) -> bool {
        self.layer_mask & (1 << (n.layer & 31)) != 0
    }

    fn nearest(&self, pos: Vec3, group: i16, keep: impl Fn(&GraphNode) -> bool) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for &i in &self.order {
            let n = &self.nodes[i];
            if !self.layer_on(n) || !n.enabled() || (group >= 0 && n.group != group) || !keep(n) {
                continue;
            }
            let d = n.pos.distance(pos);
            if d <= n.radius && (n.pos.y - pos.y).abs() < 1.0 {
                return Some(i);
            }
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }

    /// Original: 0x00C6B9B0
    ///
    /// The first enabled node on an enabled layer (and in `group` unless it
    /// is negative) whose radius holds `pos` within 1 unit of height, else
    /// the nearest one (the earlier one on ties).
    pub fn node_at(&self, pos: Vec3, group: i16) -> Option<usize> {
        self.nearest(pos, group, |_| true)
    }

    /// Original: 0x00C6BAA0
    ///
    /// [`Self::node_at`] limited to nodes in front of `origin` along `dir`
    /// (`dot(node − origin, dir) >= 0`).
    pub fn node_ahead(&self, pos: Vec3, origin: Vec3, dir: Vec3, group: i16) -> Option<usize> {
        self.nearest(pos, group, |n| (n.pos - origin).dot(dir) >= 0.0)
    }

    /// Original: 0x00C6FCB0
    ///
    /// The node with `id` by a lower-bound search of the order table; none
    /// when it is missing or its layer is off.
    pub fn node_by_id(&self, id: i32) -> Option<usize> {
        let at = self.order.partition_point(|&i| self.nodes[i].id < id);
        let i = *self.order.get(at)?;
        let n = &self.nodes[i];
        (id >= n.id && self.layer_on(n)).then_some(i)
    }

    /// Original: 0x00C6E0B0
    ///
    /// Appends the nodes of `group` (all when negative) in id order while
    /// `list` is below `cap`; returns its length.
    pub fn nodes_of_group(&self, list: &mut Vec<usize>, cap: usize, group: i16) -> usize {
        for &i in &self.order {
            if group < 0 || self.nodes[i].group == group {
                if list.len() >= cap {
                    break;
                }
                list.push(i);
            }
        }
        list.len()
    }

    /// Original: 0x00C69C60
    ///
    /// The link among node `node`'s links whose target is `id`.
    pub fn link_to(&self, node: usize, id: i32) -> Option<usize> {
        // DEVIATION: an out-of-range index is skipped (the exe reads through a null entry).
        self.nodes.get(node)?.links.iter().map(|&l| l as usize).find(|&l| self.links.get(l).is_some_and(|k| k.target as i32 == id))
    }
}

/// The walker's search settings, copied into a request (`+0x844..+0x854`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchFilter {
    /// `+0x844`: links with these flags cost `mult` times more.
    pub flagged: u32,
    /// `+0x84C`.
    pub mult: f32,
    /// `+0x848`: links with these flags are skipped.
    pub exclude: u32,
    /// `+0x850`: links below this value are skipped when it is positive.
    pub min_value: f32,
    /// `+0x854`: the node group, all when negative.
    pub group: i16,
}

impl Default for SearchFilter {
    fn default() -> Self {
        Self { flagged: 0, mult: 1.0, exclude: 0, min_value: -1.0, group: -1 }
    }
}

/// A search request (the head of a request entry).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathRequest {
    /// `[0]`: targets at or past this index are skipped.
    pub node_limit: i32,
    /// `[2]` / `[3]`: node indices.
    pub start: i32,
    pub goal: i32,
    /// `[4]`: the route's length.
    pub result: usize,
    /// `[5]`: an out buffer is set.
    pub has_out: bool,
    /// `[6]`.
    pub cap: usize,
    /// `[7..0xB]`.
    pub filter: SearchFilter,
}

/// One search slot (0x18 bytes, indexed by node id).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SearchSlot {
    /// `[0]`: the node index.
    pub node: Option<usize>,
    /// `[1]`: the parent slot.
    pub parent: Option<usize>,
    /// `[2]`: distance to the goal.
    pub h: f32,
    /// `[3]`: the heap key.
    pub f: f32,
    /// `[4]`.
    pub depth: u32,
    /// `[5]`: bit 0 closed, bit 1 opened.
    pub flags: u8,
}

/// The search state (at `+0x10` of a request entry).
#[derive(Debug, Clone, Default)]
pub struct PathSearch {
    /// `[0]` / `[1]`.
    pub slots: Vec<SearchSlot>,
    /// `[2]`: node ids, from index 1.
    pub heap: Vec<i32>,
    /// `[3]`.
    pub open: usize,
}

impl PathSearch {
    /// Original: 0x00C68720
    ///
    /// Sizes the search to `n` slots: heap entries −1, slots' open / closed
    /// bits and depths cleared, no open nodes.
    pub fn init(&mut self, n: usize) {
        self.heap = vec![-1; n + 1];
        self.slots.resize(n, SearchSlot::default());
        for s in &mut self.slots {
            s.flags &= !3;
            s.depth = 0;
        }
        self.open = 0;
    }

    /// Original: 0x00C688A0
    ///
    /// Initialises 0x500 slots for `req`; false unless it has an out buffer.
    pub fn start(&mut self, req: &PathRequest) -> bool {
        if !req.has_out {
            return false;
        }
        self.init(0x500);
        true
    }

    fn slot(&mut self, id: i32) -> &mut SearchSlot {
        let i = id.max(0) as usize;
        if i >= self.slots.len() {
            // DEVIATION: the slot table grows for ids past its 0x500 slots (the exe writes past it).
            self.slots.resize(i + 1, SearchSlot::default());
        }
        &mut self.slots[i]
    }

    fn key(&self, heap_at: usize) -> f32 {
        self.slots.get(self.heap[heap_at].max(0) as usize).map_or(0.0, |s| s.f)
    }

    /// Original: 0x00C68780
    ///
    /// Pushes a slot id onto the min-heap of `f` keys.
    pub fn push(&mut self, id: i32) {
        self.open += 1;
        if self.heap.len() <= self.open {
            self.heap.resize(self.open + 1, -1);
        }
        self.heap[self.open] = id;
        let mut i = self.open;
        while i >= 2 {
            let p = i >> 1;
            if self.key(p) <= self.key(i) {
                break;
            }
            self.heap.swap(i, p);
            i = p;
        }
    }

    /// Original: 0x00C687F0
    ///
    /// Pops the heap's top slot: the last entry moves to the top and sinks
    /// along the smaller child, without stopping early.
    pub fn pop(&mut self) -> usize {
        let top = self.heap[1];
        self.heap[1] = self.heap[self.open];
        self.open -= 1;
        if self.open > 1 {
            let (mut child, mut parent) = (2, 1);
            while child <= self.open {
                let pick = if child + 1 <= self.open && self.key(child + 1) < self.key(child) { child + 1 } else { child };
                if self.key(pick) < self.key(parent) {
                    self.heap.swap(pick, parent);
                }
                child = pick * 2;
                parent = pick;
            }
        }
        top.max(0) as usize
    }

    fn write_route(&self, g: &PathGraph, from: usize, cap: usize, out: &mut [i32]) {
        let mut at = Some(from);
        while let Some(i) = at {
            let s = &self.slots[i];
            let d = s.depth as usize;
            if d < cap && d < out.len() {
                out[d] = s.node.map_or(-1, |n| g.nodes[n].id);
            }
            at = s.parent;
        }
    }

    /// Original: 0x00C6C440
    ///
    /// Runs the search for `req` over `g`, writing node ids into `out` by
    /// depth. The heap key is the edge cost plus the distance to the goal
    /// (no running path cost). Returns false when a branch passes depth 4
    /// first: the route so far is written and the length set to 4.
    pub fn run(&mut self, g: &PathGraph, req: &mut PathRequest, out: &mut [i32]) -> bool {
        if req.start == req.goal {
            req.result = 1;
            if let Some(o) = out.first_mut() {
                *o = req.start;
            }
            return true;
        }
        // DEVIATION: out-of-range start / goal indices end the search (the exe reads past the table).
        let (Some(start), Some(goal)) = (g.nodes.get(req.start.max(0) as usize).filter(|_| req.start >= 0), g.nodes.get(req.goal.max(0) as usize).filter(|_| req.goal >= 0)) else {
            return true;
        };
        let goal_pos = goal.pos;
        if self.open == 0 {
            let h = distance(start.pos, goal_pos);
            let si = req.start as usize;
            let s = self.slot(start.id);
            if s.flags & 2 == 0 {
                s.flags |= 2;
                *s = SearchSlot { node: Some(si), parent: None, h, f: h, ..*s };
            }
            self.push(start.id);
        }
        while self.open != 0 {
            let cur = self.pop();
            let Some(cur_node) = self.slots[cur].node else { break };
            let cn = &g.nodes[cur_node];
            if cn.id == req.goal {
                req.result = self.slots[cur].depth as usize + 1;
                self.write_route(g, cur, req.cap, out);
                return true;
            }
            self.slots[cur].flags |= 1;
            let depth = self.slots[cur].depth;
            for &li in &cn.links {
                // DEVIATION: an out-of-range link or target is skipped (the exe reads past the table).
                let Some(link) = g.links.get(li as usize) else { continue };
                let lf = link.flags;
                let f = &req.filter;
                if (link.target as i32) >= req.node_limit
                    || f.exclude & lf != 0
                    || lf & (1 << 31 | 1 << 29) != 0
                    || (f.min_value > 0.0 && f.min_value > link.value)
                {
                    continue;
                }
                let Some(tn) = g.nodes.get(link.target as usize) else { continue };
                if !tn.enabled() || (f.group >= 0 && tn.group != f.group) {
                    continue;
                }
                let (flagged, mult) = (f.flagged, f.mult);
                let s = self.slot(tn.id);
                if s.flags & 3 != 0 {
                    continue;
                }
                let mut c = edge_cost(cn.pos, cn.flags, tn.pos, tn.flags, link.cost);
                if flagged & lf != 0 {
                    c *= mult;
                }
                let h = distance(tn.pos, goal_pos);
                *s = SearchSlot { node: Some(link.target as usize), parent: Some(cur), h, f: h + c, depth: depth + 1, flags: s.flags | 2 };
                self.push(tn.id);
            }
            if self.open == 0 {
                return true;
            }
            if depth > 4 {
                req.result = 4;
                // DEVIATION: the route writes are bounds-checked (the exe writes by depth with no cap).
                self.write_route(g, cur, usize::MAX, out);
                return false;
            }
        }
        true
    }
}

/// A request entry's state (`+0x88`).
pub const JOB_RUNNING: i32 = 2;
pub const JOB_DONE: i32 = 3;

/// One request entry.
#[derive(Debug, Clone, Default)]
pub struct PathJob {
    pub req: PathRequest,
    pub search: PathSearch,
    /// The route buffer (the exe writes the walker's `+0` buffer through
    /// `[5]`; the port's job owns it and the manager copies it out).
    pub out: Vec<i32>,
    /// `+0x88`.
    pub state: i32,
    /// `+0xB0`.
    pub requested: bool,
    /// `+0x8CD0`: the walker's id.
    pub walker: Option<u32>,
}

impl PathJob {
    /// Original: 0x00C6A960
    pub fn set_state(&mut self, v: i32) {
        self.state = v;
    }

    /// Original: 0x00C6C720
    ///
    /// Fills the request from `start` to `goal` (nothing when either is −1)
    /// with the walker's filter, starts the search, marks the entry running
    /// and requested and runs it once (done when it finished).
    pub fn request(&mut self, g: &PathGraph, cap: usize, start: i32, goal: i32, filter: Option<SearchFilter>) {
        if start == -1 || goal == -1 {
            return;
        }
        self.req = PathRequest { node_limit: g.node_limit, start, goal, result: 0, has_out: true, cap, filter: filter.unwrap_or_default() };
        // DEVIATION: the job owns its out buffer and the manager copies it to
        // the walker (the exe points the request at the walker's route).
        self.out = vec![0; cap];
        if self.search.start(&self.req) {
            self.set_state(JOB_RUNNING);
            self.requested = true;
            if self.search.run(g, &mut self.req, &mut self.out) {
                self.set_state(JOB_DONE);
            }
        }
    }
}

/// Original: 0x00C6E510
///
/// Searches from `start` to `goal` at once on a local request; the route
/// length is written to `result` (0 without a graph) and returned as
/// "found".
pub fn search_now(g: Option<&PathGraph>, out: &mut [i32], result: &mut usize, start: i32, goal: i32, filter: Option<SearchFilter>) -> bool {
    *result = 0;
    let Some(g) = g else { return false };
    let mut req = PathRequest { node_limit: g.node_limit, start, goal, result: 0, has_out: true, cap: out.len(), filter: filter.unwrap_or_default() };
    let mut search = PathSearch::default();
    search.init(0x500);
    search.run(g, &mut req, out);
    *result = req.result;
    req.result != 0
}

/// The request manager's lists.
#[derive(Debug, Clone, Default)]
pub struct PathManager {
    pub jobs: Vec<PathJob>,
    /// `+0x7F8` / `+0x804`.
    pub free: Vec<usize>,
    /// `+0x7E4`.
    pub active: Vec<usize>,
    /// `+0x81C`: walker ids waiting for a free entry.
    pub waiting: Vec<u32>,
    /// Walkers woken since the caller last drained this; each is restarted
    /// with `set_start_goal(current, last)`.
    pub woken: Vec<u32>,
}

impl PathManager {
    /// `n` free entries (the pool is built outside this range).
    pub fn new(n: usize) -> Self {
        Self { jobs: vec![PathJob::default(); n], free: (0..n).collect(), ..Default::default() }
    }

    /// Original: 0x00C6F6E0
    pub fn pop_free(&mut self) -> Option<usize> {
        (!self.free.is_empty()).then(|| self.free.remove(0))
    }

    /// Original: 0x00C70560
    ///
    /// Takes a free entry for `walker`'s route from `start` to `goal`. With
    /// none free the walker waits (job state 1) and gets an immediate
    /// search. A running entry goes on the active list (job state 2) and is
    /// returned; a finished one sets job state 3 and is released. Returns
    /// the entry and a walker woken by a release.
    pub fn request(&mut self, g: &PathGraph, cap: usize, start: i32, goal: i32, walker: &mut PathWalker) -> (Option<usize>, Option<u32>) {
        let Some(j) = self.pop_free() else {
            if !self.waiting.contains(&walker.id) {
                self.waiting.push(walker.id);
            }
            walker.job_state = 1;
            let filter = walker.filter;
            let cap = cap.min(walker.route.len());
            search_now(Some(g), &mut walker.route[..cap], &mut walker.route_len, start, goal, Some(filter));
            return (None, None);
        };
        let job = &mut self.jobs[j];
        job.request(g, cap, start, goal, Some(walker.filter));
        if job.requested {
            let n = job.out.len().min(walker.route.len());
            walker.route[..n].copy_from_slice(&job.out[..n]);
            walker.route_len = job.req.result;
        }
        if job.requested && job.state != JOB_DONE {
            self.active.push(j);
            self.jobs[j].walker = Some(walker.id);
            walker.job_state = 2;
            return (Some(j), None);
        }
        if self.jobs[j].state == JOB_DONE {
            walker.job_state = 3;
        }
        (None, self.release(j))
    }

    /// Original: 0x00C72330
    ///
    /// Pops the first waiting walker; the caller restarts it with
    /// `set_start_goal(current, last)`.
    pub fn wake(&mut self) -> Option<u32> {
        // DEVIATION: the woken walker is returned for the caller to restart (the exe calls it directly).
        let w = (!self.waiting.is_empty()).then(|| self.waiting.remove(0));
        self.woken.extend(w);
        w
    }

    /// Original: 0x00C72F00
    ///
    /// Clears the entry, returns it to the free list and wakes a waiter.
    pub fn release(&mut self, j: usize) -> Option<u32> {
        let job = self.jobs.get_mut(j)?;
        job.out.clear();
        job.req.has_out = false;
        job.state = 0;
        job.walker = None;
        if !self.free.contains(&j) {
            self.free.push(j);
        }
        if let Some(at) = self.active.iter().position(|&a| a == j) {
            self.active.remove(at);
        }
        self.wake()
    }

    /// Original: 0x00C73010
    ///
    /// Drops `walker` from the waiting list and releases the first active
    /// entry it owns.
    pub fn cancel(&mut self, walker: u32) -> Option<u32> {
        if let Some(at) = self.waiting.iter().position(|&w| w == walker) {
            self.waiting.remove(at);
        }
        let j = *self.active.iter().find(|&&a| self.jobs[a].walker == Some(walker))?;
        self.release(j)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: i32, x: f32, links: &[u16]) -> GraphNode {
        GraphNode { pos: Vec3::new(x, 0.0, 0.0), id, radius: 0.5, links: links.to_vec(), ..Default::default() }
    }

    fn link(target: u32, cost: f32) -> GraphLink {
        GraphLink { target, cost, ..Default::default() }
    }

    /// 0 - 1 - 2 - 3 in a line, plus a dearer shortcut 0 - 3 (an opened node is never
    /// re-parented, so the shortcut wins).
    fn line() -> PathGraph {
        PathGraph {
            order: vec![0, 1, 2, 3],
            nodes: vec![node(0, 0.0, &[0, 6]), node(1, 1.0, &[1, 2]), node(2, 2.0, &[3, 4]), node(3, 3.0, &[5])],
            links: vec![link(1, 1.0), link(0, 1.0), link(2, 1.0), link(1, 1.0), link(3, 1.0), link(2, 1.0), link(3, 99.0)],
            node_limit: 4,
            layer_mask: 1,
        }
    }

    #[test]
    fn lookups() {
        let mut g = line();
        assert_eq!(g.node_at(Vec3::new(1.2, 0.0, 0.0), -1), Some(1));
        assert_eq!(g.node_at(Vec3::new(1.2, 2.0, 0.0), -1), Some(1));
        assert_eq!(g.node_at(Vec3::new(10.0, 0.0, 0.0), 0), Some(3));
        assert_eq!(g.node_at(Vec3::ZERO, 5), None);
        assert_eq!(g.node_ahead(Vec3::new(0.2, 0.0, 0.0), Vec3::new(1.5, 0.0, 0.0), Vec3::X, -1), Some(2));
        assert_eq!(g.node_by_id(2), Some(2));
        assert_eq!(g.node_by_id(9), None);
        g.nodes[2].layer = 3;
        assert_eq!(g.node_by_id(2), None);
        let mut l = vec![];
        assert_eq!(g.nodes_of_group(&mut l, 3, -1), 3);
        assert_eq!(g.link_to(1, 2), Some(2));
        assert_eq!(g.link_to(1, 3), None);
        g.nodes[1].flags |= NODE_DISABLED;
        assert_eq!(g.node_at(Vec3::new(1.2, 0.0, 0.0), -1), Some(0));
    }

    #[test]
    fn heap_orders_by_key() {
        let mut s = PathSearch::default();
        s.init(8);
        for (id, f) in [(1, 5.0), (2, 1.0), (3, 3.0), (4, 2.0)] {
            s.slots[id].f = f;
            s.push(id as i32);
        }
        let order: Vec<usize> = (0..4).map(|_| s.pop()).collect();
        assert_eq!(order, vec![2, 4, 3, 1]);
    }

    #[test]
    fn search_routes() {
        let g = line();
        let mut out = [0; 8];
        let mut n = 0;
        assert!(search_now(Some(&g), &mut out, &mut n, 0, 3, None));
        assert_eq!((n, &out[..2]), (2, &[0, 3][..]));
        let mut g1 = line();
        g1.links[6].flags = 1 << 31;
        assert!(search_now(Some(&g1), &mut out, &mut n, 0, 3, None));
        assert_eq!((n, &out[..4]), (4, &[0, 1, 2, 3][..]));
        assert!(search_now(Some(&g), &mut out, &mut n, 2, 2, None) && n == 1 && out[0] == 2);
        assert!(!search_now(None, &mut out, &mut n, 0, 3, None) && n == 0);
        let f = SearchFilter { exclude: 0, flagged: 0, ..Default::default() };
        let mut g2 = line();
        g2.links[4].flags = 1 << 29;
        assert!(!search_now(Some(&g2), &mut out, &mut n, 0, 3, Some(f)) || out[..n].ends_with(&[3]));
    }

    #[test]
    fn manager_lists() {
        let g = line();
        let mut m = PathManager::new(1);
        let mut w = PathWalker::new(None);
        w.id = 7;
        assert_eq!(m.request(&g, 0x200, 0, 3, &mut w), (None, None));
        assert_eq!((w.job_state, w.route_len, m.free.len()), (3, 2, 1));
        m.free.clear();
        assert_eq!(m.request(&g, 0x200, 0, 3, &mut w), (None, None));
        assert_eq!((w.job_state, m.waiting.clone()), (1, vec![7]));
        m.free.push(0);
        assert_eq!(m.release(0), Some(7));
        m.jobs[0].walker = Some(7);
        m.active.push(0);
        m.free.clear();
        m.cancel(7);
        assert!(m.active.is_empty() && m.free == vec![0]);
    }
}
