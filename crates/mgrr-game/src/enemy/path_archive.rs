//! The waypoint graph's archive serializer (0x00C74490), run on a phase's
//! `_path*.bin` files through `lib::InputBinaryArchive` (see
//! [`super::path_load`]).
//!
//! The per-record readers and writers (nodes 0x00C71A40 / 0x00C74030, links
//! 0x00C72640, `hasParent` 0x00C71D70, `extendData` 0x00C71C80) and the
//! archive's field primitives (0x00C6CF40 u32, 0x00C6D340 i32) come in
//! through [`PathArchive`].

use super::path_graph::{GraphLink, GraphNode, PathGraph};

/// The version word the serializer writes (it is read back but not checked).
pub const PATH_VERSION: u32 = 0x2011_1216;

/// The archive the serializer runs on.
pub trait PathArchive {
    /// vt+0: true when loading.
    fn reading(&self) -> bool;
    /// `0x00C6CF40`: a named u32.
    fn u32(&mut self, name: &str, v: &mut u32) -> bool;
    /// `0x00C6D340`: a named i32.
    fn i32(&mut self, name: &str, v: &mut i32) -> bool;
    /// A `"nodes"` record: 0x00C74030 when saving; when loading the
    /// `"nodes"` scope (vt+0x10 / vt+0x14) around 0x00C71A40.
    fn node(&mut self, n: &mut GraphNode) -> bool;
    /// `0x00C72640`: a `"links"` record.
    fn link(&mut self, l: &mut GraphLink) -> bool;
    /// The `"hasParent"` scope around 0x00C71D70.
    fn has_parent(&mut self) -> bool;
    /// The `"extendData"` scope around 0x00C71C80.
    fn extend_data(&mut self) -> bool;
}

/// The graph's header words around the tables.
#[derive(Debug, Clone, PartialEq)]
pub struct PathHeader {
    /// `+0x24`.
    pub data_type: i32,
    /// `+0x5C`: spare nodes (and 8 spare links each) reserved on load.
    pub append: u32,
    /// `+0x114`: the room count, kept as read (0 or less stays).
    pub room_num: i32,
    /// `+0x94`: the 32 room slots; `[-1, ..]` by default.
    pub room_slots: [i32; ROOM_SLOTS],
}

/// The room slots at `+0x94..+0x114`.
pub const ROOM_SLOTS: usize = 32;

impl PathHeader {
    /// The rooms in use: the first `room_num` slots (none when ≤ 0).
    pub fn rooms(&self) -> &[i32] {
        &self.room_slots[..self.room_num.clamp(0, ROOM_SLOTS as i32) as usize]
    }
}

impl Default for PathHeader {
    fn default() -> Self {
        let mut room_slots = [0; ROOM_SLOTS];
        room_slots[0] = -1;
        PathHeader { data_type: 0, append: 0, room_num: 1, room_slots }
    }
}

/// Original: 0x00C74490
///
/// Saves or loads the graph. Loading reserves `count + append` nodes
/// (the search limit) and `links + append·8` links; the spare nodes get id
/// −1 and the spare links target −1. Each loaded node is put in the id
/// order unless a node with its id is already there. A missing `roomNum`
/// leaves one room (slot 0 = −1); a count of 0 or less is kept. The node
/// order lookup is the lower bound `0x00C6D850` by id (`+0x0C`); the byte
/// `+0x40` the exe passes along is the map's empty comparator and is never
/// read. `relink` is `0x00C681D0(+0x28, +0x78)`, run after a load
/// when `+0x90` is set. Returns false when a record fails.
pub fn serialize_path(g: &mut PathGraph, h: &mut PathHeader, ar: &mut dyn PathArchive, relink: Option<&mut dyn FnMut(&mut PathGraph)>) -> bool {
    let reading = ar.reading();
    let mut version = PATH_VERSION;
    let mut count = if reading { 0 } else { g.order.len() as i32 };
    let mut link_count = g.links.len() as u32;
    ar.u32("version", &mut version);
    ar.i32("id", &mut count);
    ar.i32("dataType", &mut h.data_type);
    ar.u32("linkBufferSize", &mut link_count);
    ar.u32("append", &mut h.append);
    if !reading {
        for &i in &g.order.clone() {
            if !ar.node(&mut g.nodes[i]) {
                return false;
            }
        }
        for l in g.links.iter_mut() {
            if !ar.link(l) {
                return false;
            }
        }
        if !ar.has_parent() || !ar.extend_data() {
            return false;
        }
        if !ar.i32("roomNum", &mut h.room_num) {
            return false;
        }
        // DEVIATION: the exe has no bound past the 32 slots.
        for i in 0..h.room_num.clamp(0, ROOM_SLOTS as i32) as usize {
            // The save writes each room under "roomNum" too.
            if !ar.i32("roomNum", &mut h.room_slots[i]) {
                return false;
            }
        }
        return true;
    }

    let count = count.max(0) as usize;
    let limit = count + h.append as usize;
    g.node_limit = limit as i32;
    g.order.clear();
    g.nodes = vec![GraphNode::default(); limit];
    for i in 0..count {
        let mut n = GraphNode::default();
        // The exe's node result is ignored; the node is filed either way.
        ar.node(&mut n);
        g.nodes[i] = n;
        let id = g.nodes[i].id;
        let at = g.order.partition_point(|&j| g.nodes[j].id < id);
        if g.order.get(at).is_none_or(|&j| id < g.nodes[j].id) {
            g.order.insert(at, i);
        }
    }
    for n in &mut g.nodes[count..] {
        n.id = -1;
    }
    let cap = link_count as usize + h.append as usize * 8;
    g.links = vec![GraphLink::default(); cap];
    for l in g.links.iter_mut().take(link_count as usize) {
        if !ar.link(l) {
            return false;
        }
    }
    for l in g.links.iter_mut().skip(link_count as usize) {
        l.target = u32::MAX;
    }
    if !ar.has_parent() || !ar.extend_data() {
        return false;
    }
    h.room_num = 1;
    h.room_slots[0] = -1;
    if ar.i32("roomNum", &mut h.room_num) {
        // DEVIATION: the exe has no bound past the 32 slots. The slots
        // after a failed read keep their old values, as in the exe.
        for i in 0..h.room_num.clamp(0, ROOM_SLOTS as i32) as usize {
            if !ar.i32("room", &mut h.room_slots[i]) {
                break;
            }
        }
    } else {
        h.room_num = 1;
    }
    if let Some(f) = relink {
        f(g);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Ar {
        reading: bool,
        words: VecDeque<(String, i64)>,
        nodes: VecDeque<GraphNode>,
        links: VecDeque<GraphLink>,
        log: Vec<(String, i64)>,
        out_nodes: Vec<i32>,
    }

    impl Ar {
        fn take(&mut self, name: &str, v: i64) -> Option<i64> {
            if self.reading {
                let (n, v) = self.words.pop_front()?;
                (n == name).then_some(v)
            } else {
                self.log.push((name.into(), v));
                Some(v)
            }
        }
    }

    impl PathArchive for Ar {
        fn reading(&self) -> bool {
            self.reading
        }
        fn u32(&mut self, name: &str, v: &mut u32) -> bool {
            self.take(name, *v as i64).map(|x| *v = x as u32).is_some()
        }
        fn i32(&mut self, name: &str, v: &mut i32) -> bool {
            self.take(name, *v as i64).map(|x| *v = x as i32).is_some()
        }
        fn node(&mut self, n: &mut GraphNode) -> bool {
            if self.reading {
                *n = self.nodes.pop_front().unwrap();
            } else {
                self.out_nodes.push(n.id);
            }
            true
        }
        fn link(&mut self, l: &mut GraphLink) -> bool {
            if self.reading {
                *l = self.links.pop_front().unwrap();
            }
            true
        }
        fn has_parent(&mut self) -> bool {
            true
        }
        fn extend_data(&mut self) -> bool {
            true
        }
    }

    fn node(id: i32) -> GraphNode {
        GraphNode { id, ..Default::default() }
    }

    #[test]
    fn load_reserves_spares_and_orders_ids() {
        let w = |n: &str, v: i64| (n.to_string(), v);
        let mut ar = Ar {
            reading: true,
            words: [w("version", 0x2011_1216), w("id", 3), w("dataType", 2), w("linkBufferSize", 1), w("append", 1), w("roomNum", 2), w("room", 4), w("room", 5)].into(),
            nodes: [node(2), node(0), node(2)].into(),
            links: [GraphLink { target: 1, ..Default::default() }].into(),
            ..Default::default()
        };
        let (mut g, mut h) = (PathGraph::default(), PathHeader::default());
        let mut relinked = false;
        assert!(serialize_path(&mut g, &mut h, &mut ar, Some(&mut |_: &mut PathGraph| relinked = true)));
        assert_eq!(g.node_limit, 4);
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.nodes[3].id, -1);
        assert_eq!(g.order, vec![1, 0]);
        assert_eq!(g.links.len(), 9);
        assert_eq!(g.links[0].target, 1);
        assert_eq!(g.links[8].target, u32::MAX);
        assert_eq!((h.data_type, h.append, h.rooms()), (2, 1, &[4, 5][..]));
        assert!(relinked);
    }

    #[test]
    fn missing_room_count_keeps_one_room() {
        let w = |n: &str, v: i64| (n.to_string(), v);
        let mut ar = Ar { reading: true, words: [w("version", 0), w("id", 0), w("dataType", 0), w("linkBufferSize", 0), w("append", 0)].into(), ..Default::default() };
        let mut h = PathHeader { room_num: 2, ..Default::default() };
        h.room_slots[..2].copy_from_slice(&[7, 8]);
        let mut g = PathGraph::default();
        assert!(serialize_path(&mut g, &mut h, &mut ar, None));
        assert_eq!(h.rooms(), &[-1][..]);
        assert_eq!(h.room_slots[1], 8);
    }

    #[test]
    fn zero_room_count_is_kept() {
        let w = |n: &str, v: i64| (n.to_string(), v);
        let mut ar = Ar { reading: true, words: [w("version", 0), w("id", 0), w("dataType", 0), w("linkBufferSize", 0), w("append", 0), w("roomNum", 0)].into(), ..Default::default() };
        let (mut g, mut h) = (PathGraph::default(), PathHeader::default());
        assert!(serialize_path(&mut g, &mut h, &mut ar, None));
        assert_eq!((h.room_num, h.rooms(), h.room_slots[0]), (0, &[][..], -1));
    }

    #[test]
    fn save_writes_header_and_ordered_nodes() {
        let mut g = PathGraph { nodes: vec![node(5), node(1)], order: vec![1, 0], links: vec![GraphLink::default(); 2], ..Default::default() };
        let mut h = PathHeader { data_type: 3, ..Default::default() };
        h.room_slots[0] = 9;
        let mut ar = Ar::default();
        assert!(serialize_path(&mut g, &mut h, &mut ar, None));
        let names: Vec<_> = ar.log.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        assert_eq!(names, vec![("version", 0x2011_1216), ("id", 2), ("dataType", 3), ("linkBufferSize", 2), ("append", 0), ("roomNum", 1), ("roomNum", 9)]);
        assert_eq!(ar.out_nodes, vec![1, 5]);
    }
}
