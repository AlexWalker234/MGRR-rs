//! `Animation::Motion::Node` default slots and the motion effect binding
//! stops (`Engine: motion runtime`, 0x00E29F00..0x00E2F510). The node tree
//! keeps its children as a sibling list (`+8` first child, child `+0x14`
//! next); the defaults forward a call to every child in list order. Here a
//! node's children are a slice and each forwarded slot a closure, as in
//! [`crate::motion_runtime_ops`].

use crate::camera_core::transform_normal;
use crate::engine_math::euler_matrix;
use bevy::prelude::Vec3;

/// Node motion flag 0x800000: the step uses the time group's own delta.
pub const NFLAG_OWN_DT: u32 = 0x80_0000;
/// Node motion flags 0x40010 / 0x20 (the recursive stop of 0x00E2E540).
pub const NFLAG_STOP_ANY: u32 = 0x4_0010;
pub const NFLAG_STOP_SELF: u32 = 0x20;

/// Original: 0x00E2E390 (slot 2, step children): with flag 0x800000 the
/// delta is replaced by `own_dt` (0x009313F0, the time group's `+0x7C` /
/// 60); then every child's slot +8 gets `(dt, arg)`.
pub fn step_children<N>(flags: u32, dt: f32, arg: u32, own_dt: impl FnOnce() -> f32, children: &mut [N], mut step: impl FnMut(&mut N, f32, u32)) {
    let dt = if flags & NFLAG_OWN_DT != 0 { own_dt() } else { dt };
    for c in children.iter_mut() {
        step(c, dt, arg);
    }
}

/// Original: 0x00E2E3E0 (slot +0xC) and 0x00E2E5C0 (slot +0x20): true when
/// every child's query is true (stops at the first false; no children →
/// true).
pub fn all_children<N>(children: &mut [N], mut q: impl FnMut(&mut N) -> bool) -> bool {
    children.iter_mut().all(|c| q(c))
}

/// Original: 0x00E2E590 (+0x1C), 0x00E2E5F0 (+0x24), 0x00E2E620 (+0x28),
/// 0x00E2E860 (+0x54), 0x00E2F000 and 0x00E2F4F0 (+0x58, the second is
/// `NodeParallel`'s): the call forwarded to every child in order.
pub fn forward<N>(children: &mut [N], f: impl FnMut(&mut N)) {
    children.iter_mut().for_each(f);
}

/// Original: 0x00E2E890 (+0x5C): with any children, one value from
/// 0x00FDBC60 (read once, before the first child) goes to every child.
pub fn forward_value<N, V: Copy>(children: &mut [N], value: impl FnOnce() -> V, mut f: impl FnMut(&mut N, V)) {
    if children.is_empty() {
        return;
    }
    let v = value();
    for c in children.iter_mut() {
        f(c, v);
    }
}

/// A node's effect binding words: `+0x7C` stopped, `+0x80` the owner's four
/// binding slots, `+0x84` this node's binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeBinding {
    pub stopped_7c: bool,
    pub slots_80: [u32; 4],
    pub binding_84: u32,
}

/// Original: 0x00E2E450 (slot +0x18, stop): every child's +0x18 with
/// `(a, b)`; with a binding at `+0x84` the binding is stopped (0x00E2D0E0),
/// each owner slot holding it is cleared and the binding released
/// (`release`: 0x00E2CFE0 + free 0x00DD4920) once per matching slot, then
/// `+0x84` = 0; finally `+0x7C` = 1.
pub fn stop_node<N>(
    me: &mut NodeBinding,
    children: &mut [N],
    a: u32,
    b: u32,
    mut stop_child: impl FnMut(&mut N, u32, u32),
    stop_binding: impl FnOnce(u32),
    mut release: impl FnMut(u32),
) {
    for c in children.iter_mut() {
        stop_child(c, a, b);
    }
    let bind = me.binding_84;
    if bind != 0 {
        stop_binding(bind);
        for s in me.slots_80.iter_mut() {
            if *s == bind {
                *s = 0;
                release(bind);
            }
        }
        me.binding_84 = 0;
    }
    me.stopped_7c = true;
}

/// A node of the recursive stop: its flags `+0x64` and children.
pub trait StopTree {
    fn flags(&self) -> u32;
    fn children_mut(&mut self) -> &mut [Self]
    where
        Self: Sized;
    /// The node's own slot +0x18 with `(a, b)`.
    fn stop(&mut self, a: u32, b: u32);
}

/// Original: 0x00E2E540: a node with any of flags 0x40010 and flag 0x20
/// stops itself (slot +0x18); any other node passes the call to its
/// children recursively.
pub fn stop_tree<N: StopTree>(n: &mut N, a: u32, b: u32) {
    let f = n.flags();
    if f & NFLAG_STOP_ANY != 0 && f & NFLAG_STOP_SELF != 0 {
        n.stop(a, b);
        return;
    }
    for c in n.children_mut().iter_mut() {
        stop_tree(c, a, b);
    }
}

/// Warnings of the seek forwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekWarn {
    /// `DAT_016CD418` (0x00E2F1E0).
    Seek2c,
    /// `DAT_016CD458` (0x00E2F230).
    Seek30,
}

/// Original: 0x00E2F1E0 (`NodeParallel` slot +0x2C) and 0x00E2F230 (+0x30):
/// only the node itself or its parent (`+0x60`, when set) may call; any
/// other caller gets the warning and nothing happens. Otherwise every child
/// gets `(arg, me)`. `me`, `parent` and `from` are node identities.
pub fn seek_children<N>(me: u32, parent: u32, from: u32, which: SeekWarn, warn: impl FnOnce(SeekWarn), children: &mut [N], mut f: impl FnMut(&mut N, u32)) {
    if from != me && parent != 0 && parent != from {
        warn(which);
        return;
    }
    for c in children.iter_mut() {
        f(c, me);
    }
}

/// Original: 0x00E2F510 (`NodePlay` slot 7): every child's +0x1C with `arg`,
/// then play mode `+0x11C` 1 → fade in (0x00E40750), 4 → fade out
/// (0x00E259D0), both with `arg`.
pub fn node_play_slot7<N>(children: &mut [N], arg: f32, mode: u32, mut f: impl FnMut(&mut N, f32), fade_in: impl FnOnce(f32), fade_out: impl FnOnce(f32)) {
    for c in children.iter_mut() {
        f(c, arg);
    }
    match mode {
        1 => fade_in(arg),
        4 => fade_out(arg),
        _ => {}
    }
}

/// Original: 0x00E29F00 / 0x00E29F40 (track set seek by bone id): with a
/// remap table (`+0x28`) the cursor `+0x18` is reset, `+8` set to −1 and
/// the id remapped (0x00E240F0); then `+8` = id and the lookup runs
/// (0x00E23900, or 0x00E23960 with the extra argument).
pub struct TrackCursor {
    pub has_remap_28: bool,
    pub id_8: i32,
    pub cursor_18: u32,
}

impl TrackCursor {
    pub fn seek(&mut self, id: i32, remap: impl FnOnce(i32) -> i32, lookup: impl FnOnce(&mut u32, i32)) {
        let mut id = id;
        if self.has_remap_28 {
            self.cursor_18 = 0;
            self.id_8 = -1;
            id = remap(id);
        }
        self.id_8 = id;
        lookup(&mut self.cursor_18, id);
    }
}

// ---------------------------------------------------------------------------
// Effect bindings (six cEspControlers at +0x10 + 0xB0·k)
// ---------------------------------------------------------------------------

/// cEspControler life words (`+0x9C` of each).
pub const ESP_ALIVE: u32 = 0xABCD_ABCD;
pub const ESP_DEAD: u32 = 0xDEED_BEEF;

/// The controller calls a binding makes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EspOp {
    /// 0x00EAA6E0(t, 0): fade out over `t` frames.
    Fade(usize, f32),
    /// 0x00EAA840: stop.
    Kill(usize),
    /// 0x00EAA9B0: release.
    Release(usize),
    /// vfunc +4 of controller `k`.
    Virt4(usize),
    /// vfunc +0xC of the binding's extension `+0x430`.
    Ext,
    /// `DAT_0163EEF4`: a controller whose life word is neither alive nor dead.
    Warn(usize),
}

/// Original: 0x00E2CFE0 (release a binding): controllers 0 and 3 fade out
/// over 15 frames, both are stopped, then all six are released from the
/// last to the first.
pub fn release_binding(mut op: impl FnMut(EspOp)) {
    op(EspOp::Fade(0, 15.0));
    op(EspOp::Fade(3, 15.0));
    op(EspOp::Kill(0));
    op(EspOp::Kill(3));
    for k in (0..6).rev() {
        op(EspOp::Release(k));
    }
}

/// Original: 0x00E2D0E0 (stop one binding): controller 0 alive → fade over
/// 15 frames (`DAT_0163BCD4`); controllers 1 and 2 alive → their vfunc +4;
/// a life word neither alive nor dead warns; then the extension (`+0x430`)
/// vfunc +0xC when present. `life` are the three controllers' `+0x9C`.
pub fn stop_binding(life: [u32; 3], has_ext: bool, mut op: impl FnMut(EspOp)) {
    for (k, &w) in life.iter().enumerate() {
        if w == ESP_ALIVE {
            op(if k == 0 { EspOp::Fade(0, 15.0) } else { EspOp::Virt4(k) });
        } else if w != ESP_DEAD {
            op(EspOp::Warn(k));
        }
    }
    if has_ext {
        op(EspOp::Ext);
    }
}

/// Original: 0x00E2D400 (stop the four bindings of a model): 0x00E2D0E0
/// inlined on every present slot in order.
pub fn stop_all_bindings(slots: &[Option<([u32; 3], bool)>; 4], mut op: impl FnMut(usize, EspOp)) {
    for (i, s) in slots.iter().enumerate() {
        if let Some((life, ext)) = *s {
            stop_binding(life, ext, |o| op(i, o));
        }
    }
}

// ---------------------------------------------------------------------------
// Root motion delta
// ---------------------------------------------------------------------------

/// Original: 0x00E2CE30 (root-motion delta of a node): the pair (current,
/// previous) of root samples (position xyzw, rotation xyzw) comes from
/// vfunc +0x44 of `+0x10` (or of the node itself when unset). Without one
/// the position and rotation xyz are zeroed (w words untouched). Otherwise
/// all eight words are differences and the position delta is turned by the
/// Euler matrix (0x00DDC1D0 order 5) of the previous rotation scaled by
/// −1.0 (`DAT_016C4358`), as `D3DXVec3TransformNormal`.
pub fn root_delta(out: &mut [f32; 8], pair: Option<([f32; 8], [f32; 8])>) {
    let Some((cur, prev)) = pair else {
        for i in [0, 1, 2, 4, 5, 6] {
            out[i] = 0.0;
        }
        return;
    };
    for i in 0..8 {
        out[i] = cur[i] - prev[i];
    }
    let m = euler_matrix(Vec3::new(-prev[4], -prev[5], -prev[6]), 5);
    let p = transform_normal(Vec3::new(out[0], out[1], out[2]), &m);
    out[0] = p.x;
    out[1] = p.y;
    out[2] = p.z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_uses_own_dt_with_flag() {
        let mut kids = [0.0f32; 2];
        step_children(NFLAG_OWN_DT, 1.0, 0, || 0.5, &mut kids, |c, dt, _| *c = dt);
        assert_eq!(kids, [0.5, 0.5]);
        step_children(0, 1.0, 0, || 0.5, &mut kids, |c, dt, _| *c = dt);
        assert_eq!(kids, [1.0, 1.0]);
    }

    #[test]
    fn all_children_stops_at_first_false() {
        let mut kids = [true, false, true];
        let mut n = 0;
        assert!(!all_children(&mut kids, |c| {
            n += 1;
            *c
        }));
        assert_eq!(n, 2);
        assert!(all_children::<bool>(&mut [], |_| false));
    }

    #[test]
    fn stop_node_releases_each_matching_slot() {
        let mut me = NodeBinding { stopped_7c: false, slots_80: [7, 3, 7, 0], binding_84: 7 };
        let mut rel = 0;
        stop_node::<u8>(&mut me, &mut [], 0, 0, |_, _, _| {}, |b| assert_eq!(b, 7), |_| rel += 1);
        assert_eq!(rel, 2);
        assert_eq!(me.slots_80, [0, 3, 0, 0]);
        assert_eq!(me.binding_84, 0);
        assert!(me.stopped_7c);
    }

    struct T(u32, Vec<T>, bool);
    impl StopTree for T {
        fn flags(&self) -> u32 {
            self.0
        }
        fn children_mut(&mut self) -> &mut [T] {
            &mut self.1
        }
        fn stop(&mut self, _: u32, _: u32) {
            self.2 = true;
        }
    }

    #[test]
    fn stop_tree_needs_both_flag_groups() {
        let mut t = T(0, vec![T(0x10 | 0x20, vec![], false), T(0x20, vec![], false)], false);
        stop_tree(&mut t, 0, 0);
        assert!(!t.2 && t.1[0].2 && !t.1[1].2);
    }

    #[test]
    fn seek_only_from_self_or_parent() {
        let mut kids = [0u32; 2];
        let mut warned = None;
        seek_children(1, 2, 3, SeekWarn::Seek2c, |w| warned = Some(w), &mut kids, |c, m| *c = m);
        assert_eq!(warned, Some(SeekWarn::Seek2c));
        assert_eq!(kids, [0, 0]);
        seek_children(1, 2, 2, SeekWarn::Seek2c, |_| panic!(), &mut kids, |c, m| *c = m);
        assert_eq!(kids, [1, 1]);
        seek_children(1, 0, 9, SeekWarn::Seek30, |_| panic!(), &mut kids, |c, _| *c = 5);
        assert_eq!(kids, [5, 5]);
    }

    #[test]
    fn release_order() {
        let mut ops = vec![];
        release_binding(|o| ops.push(o));
        assert_eq!(ops.len(), 10);
        assert_eq!(ops[1], EspOp::Fade(3, 15.0));
        assert_eq!(ops[4], EspOp::Release(5));
        assert_eq!(ops[9], EspOp::Release(0));
    }

    #[test]
    fn stop_binding_life_words() {
        let mut ops = vec![];
        stop_binding([ESP_ALIVE, ESP_DEAD, 5], true, |o| ops.push(o));
        assert_eq!(ops, vec![EspOp::Fade(0, 15.0), EspOp::Warn(2), EspOp::Ext]);
    }

    #[test]
    fn root_delta_rotates_into_previous_frame() {
        let mut out = [9.0; 8];
        root_delta(&mut out, None);
        assert_eq!(out, [0.0, 0.0, 0.0, 9.0, 0.0, 0.0, 0.0, 9.0]);
        let cur = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let prev = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        root_delta(&mut out, Some((cur, prev)));
        assert!((out[0] - 1.0).abs() < 1e-6 && out[3] == 0.0);
    }

    #[test]
    fn track_cursor_remaps() {
        let mut c = TrackCursor { has_remap_28: true, id_8: 0, cursor_18: 4 };
        c.seek(3, |i| i + 10, |cur, id| *cur = id as u32);
        assert_eq!((c.id_8, c.cursor_18), (13, 13));
    }
}
