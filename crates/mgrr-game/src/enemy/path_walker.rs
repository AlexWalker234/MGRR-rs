//! The enemy path graph helpers and the path walker: graph layers, edge
//! costs and the walker that follows a searched route node by node (the
//! search itself is in `path_graph`).
//!
//! The walker's lock flag is always set in the port.

use bevy::prelude::*;

use super::path_graph::{PathGraph, PathManager, SearchFilter, JOB_RUNNING};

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

/// Original: 0x00C68A70 (the from node, `+0x824`) / 0x00C68AA0 (the to
/// node, `+0x828`)
///
/// Bit `n & 31` of the node's `+8` mask; false without a node.
pub fn node_flag(mask: Option<u32>, n: u32) -> bool {
    mask.is_some_and(|m| m & (1 << (n & 31)) != 0)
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

/// A ray the walker asks for; the caller casts it and reports the hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayRequest {
    pub from: Vec4,
    pub to: Vec4,
    pub mask: u32,
    pub mask2: u32,
    pub flags: u32,
    pub name: &'static str,
}

/// A ray's result (`0x00907560`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RayHit {
    pub hit: bool,
    pub pos: Vec4,
    pub normal: Vec3,
}

/// The walker's state.
#[derive(Debug, Clone, PartialEq)]
pub struct PathWalker {
    /// The port's handle for the manager's lists (the exe uses the pointer).
    pub id: u32,
    /// `+0`: the route's node ids (0x200 words).
    pub route: Vec<i32>,
    /// `+0x800..+0x80C`: the route's first four ids.
    pub head: [i32; 4],
    /// `+0x810`: the graph.
    pub graph: Option<Entity>,
    /// `+0x814` / `+0x818`: the current and last nodes.
    pub current: Option<usize>,
    pub last: Option<usize>,
    /// `+0x81C` / `+0x820`.
    pub next_id: i32,
    pub prev_id: i32,
    /// `+0x824` / `+0x828`: the links into and out of the current node.
    pub from: Option<usize>,
    pub to: Option<usize>,
    /// `+0x82C`.
    pub route_len: usize,
    /// `+0x830`.
    pub step: i32,
    /// `+0x834`: the request entry.
    pub job: Option<usize>,
    /// `+0x838`: 1 waiting, 2 running, 3 done.
    pub job_state: i32,
    /// `+0x83C`.
    pub arrived: bool,
    /// `+0x840`.
    pub w840: u32,
    /// `+0x844..+0x854`.
    pub filter: SearchFilter,
    /// `+0x858`: the node-skip ray.
    pub skip_ray: Option<RayRequest>,
    /// `+0x85C`: the skip ray's height.
    pub height: f32,
    /// `+0x860` / `+0x864`.
    pub mask: u32,
    pub mask2: u32,
    /// `+0x868`: the waypoint probe ray.
    pub probe_ray: Option<RayRequest>,
    /// `+0x86C`: the probe's phase (−1 idle).
    pub phase: i32,
    /// `+0x870`.
    pub probe_mask: u32,
    /// `+0x874` / `+0x878`: the probe's goal and start nodes.
    pub probe_node: Option<usize>,
    pub probe_start: Option<usize>,
    /// `+0x880` / `+0x890`.
    pub start: Vec4,
    pub goal: Vec4,
}

impl PathWalker {
    /// Original: 0x00C6A9A0
    pub fn new(graph: Option<Entity>) -> Self {
        Self {
            id: 0,
            route: vec![0; 0x200],
            head: [0; 4],
            graph,
            current: None,
            last: None,
            next_id: -1,
            prev_id: -1,
            from: None,
            to: None,
            route_len: 0,
            step: -1,
            job: None,
            job_state: 0,
            arrived: false,
            w840: 0,
            // DEVIATION: the init leaves the group (`+0x854`) unset; the port starts it at 0.
            filter: SearchFilter { flagged: 0, mult: 1.0, exclude: 0, min_value: -1.0, group: 0 },
            skip_ray: None,
            height: 0.0,
            mask: 30,
            mask2: 0,
            probe_ray: None,
            phase: -1,
            probe_mask: 0,
            probe_node: None,
            probe_start: None,
            start: Vec4::ZERO,
            goal: Vec4::ZERO,
        }
    }

    /// Original: 0x00C6AA60
    ///
    /// Back to the route's start: with more than one id the next id is the
    /// second and the to link is the current node's link to it.
    pub fn reset(&mut self, g: &PathGraph) {
        self.step = 0;
        self.prev_id = -1;
        self.from = None;
        if self.route_len > 1 {
            self.next_id = self.route[1];
            self.to = self.current.and_then(|c| g.link_to(c, self.next_id));
        } else {
            self.next_id = -1;
            self.to = None;
        }
    }

    /// Original: 0x00C6AB00
    ///
    /// Distance² from the current node to `p`, −1 without one.
    pub fn current_dist2(&self, g: &PathGraph, p: Vec3) -> f32 {
        self.current.map_or(-1.0, |c| g.nodes[c].pos.distance_squared(p))
    }

    /// Original: 0x00C6AB70
    ///
    /// The XZ distance² from the current node to `p`, −1 without one.
    pub fn current_xz_dist2(&self, g: &PathGraph, p: Vec3) -> f32 {
        self.current.map_or(-1.0, |c| {
            let d = g.nodes[c].pos - p;
            d.x * d.x + d.z * d.z
        })
    }

    /// Original: 0x00C6C8F0
    ///
    /// The route's entry is still searching and the walker has used up the
    /// part found so far.
    pub fn waiting_on_search(&self, mgr: &PathManager) -> bool {
        self.job.is_some_and(|j| mgr.jobs[j].state == JOB_RUNNING) && (self.route_len as u32) <= (self.step + 1) as u32
    }

    /// Original: 0x00C6C950
    ///
    /// Starts the waypoint probe from `start` to `goal` when idle: the start
    /// node is the one at `start` (group 0) and a ray goes from 0.1 above
    /// `start` to 0.1 above it. `owner` is the owner's collision mask
    /// (`+0x764 → +0x110`) and the id from `0x009F8B40`; without one the
    /// mask is 7 and the id 0.
    pub fn probe_begin(&mut self, g: &PathGraph, start: Vec4, goal: Vec4, owner: Option<(u32, u32)>) -> bool {
        if self.graph.is_none() || self.phase != -1 {
            return false;
        }
        self.start = start;
        self.goal = goal;
        self.probe_node = g.node_at(start.truncate(), 0);
        let Some(n) = self.probe_node else { return false };
        let (m, id) = owner.unwrap_or((7, 0));
        self.probe_mask = id << 16 | (m & 0x1F);
        let p = g.nodes[n].pos;
        self.probe_ray = Some(RayRequest {
            from: Vec4::new(start.x, start.y + 0.1, start.z, start.w),
            to: Vec4::new(p.x, p.y + 0.1, p.z, 1.0),
            mask: self.probe_mask,
            mask2: 0,
            flags: 0x10,
            name: "waypoint1",
        });
        self.phase = 0;
        true
    }

    /// Original: 0x00C70730
    ///
    /// Asks the manager for a route from `from` to `to` (unless the walker
    /// is already waiting) and, when one is running, waiting or done, moves
    /// onto it.
    pub fn set_start_goal(&mut self, g: &PathGraph, mgr: &mut PathManager, from: Option<usize>, to: Option<usize>) -> bool {
        let (Some(f), Some(t)) = (from, to) else { return false };
        if self.graph.is_none() {
            return false;
        }
        if self.job_state != 1 {
            self.reset_full(mgr);
            let (fid, tid) = (g.nodes[f].id, g.nodes[t].id);
            self.job = mgr.request(g, 0x200, fid, tid, self).0;
        }
        if self.job.is_some() || self.job_state == 1 || self.job_state == 3 {
            self.current = from;
            self.last = to;
            self.reset(g);
            self.head.copy_from_slice(&self.route[..4]);
            return true;
        }
        false
    }

    /// Original: 0x00C70800
    ///
    /// Steps onto the next node of the route; false at the last node (which
    /// sets `arrived`), at the route's end or when the next node is missing.
    pub fn next_node(&mut self, g: &PathGraph) -> bool {
        if self.current == self.last {
            self.arrived = true;
            return false;
        }
        if self.route_len == 0 || ((self.step + 1) as u32) >= self.route_len as u32 {
            return false;
        }
        self.step += 1;
        self.prev_id = self.current.map_or(-1, |c| g.nodes[c].id);
        if self.next_id == -1 {
            self.next_id = self.route[self.step as usize];
        }
        self.current = g.node_by_id(self.next_id);
        self.from = self.to;
        let Some(c) = self.current else {
            warn!("path walker: route node {} missing", self.next_id);
            return false;
        };
        let after = self.step as usize + 1;
        if after < self.route_len {
            self.next_id = self.route[after];
            self.to = g.link_to(c, self.next_id);
        } else {
            self.next_id = -1;
            self.to = None;
        }
        self.skip_ray = None;
        true
    }

    /// Original: 0x00C70CA0
    ///
    /// Asks for the node-skip ray from `p` to the next node (both raised by
    /// `height`) when neither link has flags; otherwise drops it.
    pub fn skip_check(&mut self, g: &PathGraph, p: Vec4) {
        let n = g.node_by_id(self.next_id);
        let flags = |l: Option<usize>| l.map_or(0, |l| g.links[l].flags);
        match n {
            Some(n) if self.graph.is_some() && flags(self.to) == 0 && flags(self.from) == 0 => {
                let (q, h) = (g.nodes[n].pos, self.height);
                self.skip_ray = Some(RayRequest {
                    from: Vec4::new(p.x, p.y + h, p.z, p.w),
                    to: Vec4::new(q.x, q.y + h, q.z, 1.0),
                    mask: self.mask,
                    mask2: self.mask2,
                    flags: 0,
                    name: "ChkNodeSkip",
                });
            }
            _ => self.skip_ray = None,
        }
    }

    /// Original: 0x00C70DB0
    ///
    /// Steps on when the current node lies behind `p` relative to the next
    /// one (the flat directions to them have a dot of −0.85 or less).
    pub fn turn_check(&mut self, g: &PathGraph, p: Vec3) {
        let (Some(c), Some(n)) = (self.current, g.node_by_id(self.next_id)) else { return };
        let flat = |q: Vec3| Vec3::new(q.x - p.x, 0.0, q.z - p.z);
        let (a, b) = (flat(g.nodes[c].pos), flat(g.nodes[n].pos));
        if (a.x == 0.0 && a.z == 0.0) || (b.x == 0.0 && b.z == 0.0) {
            return;
        }
        let unit = |v: Vec3| {
            let l2 = v.length_squared();
            if l2 <= 0.0 {
                warn!("path walker: zero-length direction");
                Vec3::Y
            } else {
                v / l2.sqrt()
            }
        };
        if unit(a).dot(unit(b)) <= -0.85 {
            self.next_node(g);
        }
    }

    /// Original: 0x00C70F90
    ///
    /// False while `p` is inside the current, previous or next node (XZ
    /// within its radius and within 1 unit of height).
    pub fn off_route(&self, g: &PathGraph, p: Vec3) -> bool {
        let near = [self.current, g.node_by_id(self.prev_id), g.node_by_id(self.next_id)];
        !near.into_iter().flatten().any(|i| {
            let n = &g.nodes[i];
            let d = n.pos - p;
            d.x * d.x + d.z * d.z < n.radius * n.radius && (p.y - n.pos.y).abs() < 1.0
        })
    }

    /// Original: 0x00C730C0
    ///
    /// Clears the route and the probe, releases the request entry, leaves
    /// the waiting list and drops both rays. Walkers woken by the release
    /// are left in [`PathManager::woken`].
    pub fn reset_full(&mut self, mgr: &mut PathManager) {
        self.next_id = -1;
        self.prev_id = -1;
        self.step = -1;
        self.phase = -1;
        self.current = None;
        self.last = None;
        self.from = None;
        self.to = None;
        self.route_len = 0;
        self.arrived = false;
        if let Some(j) = self.job.take() {
            mgr.release(j);
        }
        self.job_state = 0;
        mgr.cancel(self.id);
        self.skip_ray = None;
        self.probe_ray = None;
    }

    fn probe_hit(&mut self, g: &PathGraph, hit: RayHit, from: Vec4) {
        if hit.hit && hit.normal.y < 0.86 {
            self.probe_node = None;
        }
        if self.probe_node.is_none() && self.graph.is_some() {
            self.probe_node = g.node_ahead(from.truncate(), hit.pos.truncate(), (from - hit.pos).truncate(), 0);
        }
    }

    /// Original: 0x00C73380 (also the thunk 0x00C73E90, called from 0x00A9D2F0)
    ///
    /// Advances the waypoint probe. Phase 0 settles the start node from the
    /// first ray's `hit` (a steep hit or no node picks the nearest node in
    /// front of the hit) and casts the second ray from the goal; phase 1
    /// waits for it (`done`), settles the goal node the same way and starts
    /// the route between them. A failed step resets the walker.
    pub fn probe_step(&mut self, g: &PathGraph, mgr: &mut PathManager, hit: RayHit, done: bool) {
        match self.phase {
            0 => {
                if self.probe_ray.is_some() {
                    self.probe_hit(g, hit, self.start);
                }
                self.probe_start = self.probe_node;
                self.probe_node = g.node_at(self.goal.truncate(), 0);
                if let Some(n) = self.probe_node {
                    let (q, s) = (g.nodes[n].pos, self.goal);
                    self.probe_ray = Some(RayRequest {
                        from: Vec4::new(s.x, s.y + 0.25, s.z, s.w),
                        to: Vec4::new(q.x, q.y + 0.25, q.z, 1.0),
                        mask: self.probe_mask,
                        mask2: 0,
                        flags: 0x10,
                        name: "waypoint2",
                    });
                    self.phase += 1;
                    return;
                }
                self.probe_ray = None;
            }
            1 => {
                if self.probe_ray.is_none() || !done {
                    return;
                }
                self.probe_hit(g, hit, self.goal);
                self.probe_ray = None;
                let (s, e) = (self.probe_start, self.probe_node);
                if self.set_start_goal(g, mgr, s, e) {
                    self.turn_check(g, self.start.truncate());
                    self.phase = -1;
                    return;
                }
            }
            _ => return,
        }
        self.reset_full(mgr);
        self.phase = -1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::path_graph::{GraphLink, GraphNode};

    fn graph() -> PathGraph {
        let node = |id: i32, x: f32, links: &[u16]| GraphNode { pos: Vec3::new(x, 0.0, 0.0), id, radius: 0.5, links: links.to_vec(), ..Default::default() };
        let link = |target: u32| GraphLink { target, cost: 1.0, ..Default::default() };
        PathGraph {
            order: vec![0, 1, 2],
            nodes: vec![node(0, 0.0, &[0]), node(1, 2.0, &[1, 2]), node(2, 4.0, &[3])],
            links: vec![link(1), link(0), link(2), link(1)],
            node_limit: 3,
            layer_mask: 1,
        }
    }

    #[test]
    fn graph_helpers() {
        assert_eq!((layer_offset(-1), layer_offset(0), layer_offset(3), layer_offset(4)), (0, 400, 1600, 0x58AA8));
        assert!(node_flag(Some(0b100), 2) && node_flag(Some(0b100), 34) && !node_flag(None, 2));
        assert_eq!(edge_cost(Vec3::ZERO, 0, Vec3::X * 3.0, 0, 9.0), 9.0);
        assert_eq!(edge_cost(Vec3::ZERO, 1 << 30, Vec3::X * 3.0, 0, 9.0), 3.0);
    }

    #[test]
    fn walker_reset() {
        let g = graph();
        let mut w = PathWalker::new(None);
        assert_eq!(w.current_dist2(&g, Vec3::ZERO), -1.0);
        w.current = Some(1);
        assert_eq!(w.current_dist2(&g, Vec3::new(0.0, 1.0, 0.0)), 5.0);
        assert_eq!(w.current_xz_dist2(&g, Vec3::new(0.0, 1.0, 0.0)), 4.0);
        w.route[..2].copy_from_slice(&[1, 2]);
        w.route_len = 2;
        w.reset(&g);
        assert_eq!((w.step, w.next_id, w.to), (0, 2, Some(2)));
        w.route_len = 1;
        w.reset(&g);
        assert_eq!((w.next_id, w.to), (-1, None));
    }

    #[test]
    fn walks_a_route() {
        let g = graph();
        let mut m = PathManager::new(2);
        let mut w = PathWalker::new(Some(Entity::PLACEHOLDER));
        assert!(!w.set_start_goal(&g, &mut m, None, Some(2)));
        assert!(w.set_start_goal(&g, &mut m, Some(0), Some(2)));
        assert_eq!((w.job_state, w.route_len, w.head[..3].to_vec(), w.next_id), (3, 3, vec![0, 1, 2], 1));
        assert!(!w.waiting_on_search(&m));
        assert!(!w.off_route(&g, Vec3::new(0.1, 0.0, 0.0)) && w.off_route(&g, Vec3::new(3.0, 0.0, 0.0)));
        assert!(w.next_node(&g));
        assert_eq!((w.current, w.prev_id, w.next_id, w.from, w.to), (Some(1), 0, 2, Some(0), Some(2)));
        w.turn_check(&g, Vec3::new(3.0, 0.0, 0.0));
        assert_eq!((w.current, w.next_id), (Some(2), -1));
        assert!(!w.next_node(&g) && w.arrived);
        w.next_id = 9;
        w.skip_check(&g, Vec4::new(0.0, 0.0, 0.0, 1.0));
        assert!(w.skip_ray.is_none());
        w.next_id = 1;
        w.from = None;
        w.to = None;
        w.height = 0.5;
        w.skip_check(&g, Vec4::new(0.0, 0.0, 0.0, 1.0));
        assert_eq!(w.skip_ray.map(|r| (r.to, r.mask, r.name)), Some((Vec4::new(2.0, 0.5, 0.0, 1.0), 30, "ChkNodeSkip")));
        w.reset_full(&mut m);
        assert_eq!((w.current, w.route_len, w.job_state, w.skip_ray), (None, 0, 0, None));
    }

    #[test]
    fn probe_routes() {
        let g = graph();
        let mut m = PathManager::new(2);
        let mut w = PathWalker::new(Some(Entity::PLACEHOLDER));
        assert!(w.probe_begin(&g, Vec4::new(0.1, 0.0, 0.0, 1.0), Vec4::new(4.0, 0.0, 0.0, 1.0), None));
        assert_eq!((w.phase, w.probe_mask, w.probe_ray.map(|r| r.name)), (0, 7, Some("waypoint1")));
        assert!(!w.probe_begin(&g, Vec4::ZERO, Vec4::ZERO, None));
        w.probe_step(&g, &mut m, RayHit::default(), false);
        assert_eq!((w.phase, w.probe_start, w.probe_node), (1, Some(0), Some(2)));
        w.probe_step(&g, &mut m, RayHit::default(), false);
        assert_eq!(w.phase, 1);
        w.probe_step(&g, &mut m, RayHit::default(), true);
        assert_eq!((w.phase, w.route_len, w.probe_ray), (-1, 3, None));
    }
}

