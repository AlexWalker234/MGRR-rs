//! Motion owner / control-list plumbing (`Engine: motion runtime`,
//! 0x00E2FC30..0x00E3FB10): control node passes, the root-motion delta,
//! node and owner construction words, listener detaching, slot stops, the
//! common "play a motion" call and the owner setup. Engine objects the
//! port keeps elsewhere are reached through closures / traits.

use crate::camera_core::{mul, rot_x, rot_y, rot_z, transform_normal, Mat, IDENTITY};
use crate::motion_play::LinkList;
use crate::motion_pool::{detach_listener, Listener, ListenerChain};
use bevy::prelude::Vec3;

// ---------------------------------------------------------------------------
// Control node passes
// ---------------------------------------------------------------------------

/// Original: 0x00E2FC30 (update every control node of the list with `arg`;
/// `update` is 0x00E41890).
pub fn update_controls<N>(list: &mut [N], arg: f32, mut update: impl FnMut(&mut N, f32)) {
    for n in list.iter_mut() {
        update(n, arg);
    }
}

/// Original: 0x00E30490 (reset every control node of the model's list
/// `+0x32C`; `reset` is 0x00E41880).
pub fn reset_controls<N>(list: &mut [N], mut reset: impl FnMut(&mut N)) {
    for n in list.iter_mut() {
        reset(n);
    }
}

/// Original: 0x00E304B0 (evaluate every control node, vfunc +0x14; when
/// any changed, refresh the model's bones (0x00A17B00) and clear the bone
/// dirty flags (0x00A07820 on `+0xA0`)). Returns whether any changed.
pub fn eval_controls<N>(list: &mut [N], mut eval: impl FnMut(&mut N) -> bool, refresh: impl FnOnce()) -> bool {
    if list.is_empty() {
        return false;
    }
    let mut any = false;
    for n in list.iter_mut() {
        if eval(n) {
            any = true;
        }
    }
    if any {
        refresh();
    }
    any
}

/// Original: 0x00E352E0 (unlink every node of a list; the same body as
/// 0x00E33D50).
pub fn unlink_all(l: &mut LinkList) {
    l.clear();
}

// ---------------------------------------------------------------------------
// Root motion
// ---------------------------------------------------------------------------

/// The root-motion settings of a layer (`+0x48` scale, `+0x4C..+0x54` axis
/// mask, `+0x58` an optional turn matrix: the listing tests the word as a
/// pointer and passes it to `D3DXVec3TransformNormal`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootApply {
    pub scale: f32,
    pub mask: [f32; 3],
    pub turn: Option<Mat>,
}

/// The model words 0x00E30220 moves (`+0x50` position, `+0x90` rotation,
/// `+0xB0` base matrix).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootModel {
    pub pos: [f32; 4],
    pub rot: [f32; 4],
    pub base: Mat,
}

/// Original: 0x00E30220 (apply a root-motion delta: `d[0..4]` translation,
/// `d[4..8]` rotation). The translation is scaled (when the scale is not
/// 1), masked by axis, turned by the yaw when non-zero, then by the model's
/// rotation (Z, Y, X; each only when non-zero) and base matrix, and added
/// to the position (w unrotated); the rotation is added.
/// The turn is the matrix `+0x58` points to; the rotation is built from the
/// identity by pre-multiplying Z, then Y, then X (`Rx·Ry·Rz·base`, from the
/// b15 listing). Caller: the model motion update 0x00E3F050 (modes 0 / 1,
/// `crate::motion_model_update`).
pub fn apply_root_delta(cfg: &RootApply, m: &mut RootModel, d: [f32; 8]) {
    let mut t = [d[0], d[1], d[2], d[3]];
    if cfg.scale != 1.0 {
        for v in t.iter_mut() {
            *v *= cfg.scale;
        }
    }
    let mut v = Vec3::new(t[0] * cfg.mask[0], t[1] * cfg.mask[1], t[2] * cfg.mask[2]);
    if let Some(turn) = &cfg.turn {
        v = transform_normal(v, turn);
    }
    let mut r = IDENTITY;
    if m.rot[2] != 0.0 {
        r = mul(&rot_z(m.rot[2]), &r);
    }
    if m.rot[1] != 0.0 {
        r = mul(&rot_y(m.rot[1]), &r);
    }
    if m.rot[0] != 0.0 {
        r = mul(&rot_x(m.rot[0]), &r);
    }
    let r = mul(&r, &m.base);
    let v = transform_normal(v, &r);
    m.pos[0] += v.x;
    m.pos[1] += v.y;
    m.pos[2] += v.z;
    m.pos[3] += t[3];
    for k in 0..4 {
        m.rot[k] += d[4 + k];
    }
}

/// A root transform out of a layer or the owner (position, rotation, scale).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootPose {
    pub pos: [f32; 4],
    pub rot: [f32; 4],
    pub scale: [f32; 4],
}

/// Original: 0x00E332B0 (a layer's current root transform: the layer node
/// `+0x10`, else the root `+0`, through vfunc +0x48). Zero position and
/// rotation without one.
pub fn layer_root(sample: Option<RootPose>) -> ([f32; 4], [f32; 4]) {
    match sample {
        Some(p) => (p.pos, p.rot),
        None => ([0.0; 4], [0.0; 4]),
    }
}

/// Weight under which a root pose counts as absent (`DAT_0164AFB0`, 2^−23).
pub const WEIGHT_EPS: f32 = 1.192_092_9e-7;

/// Original: 0x00E36D20 (the root's current pose: vfunc +0x4C of `+0x20`
/// gives a pose and its weight; above 2^−23 it is finished by 0x00E40AA0,
/// else identity: zero position / rotation, unit scale).
pub fn root_pose(sample: Option<(RootPose, f32)>, finish: impl FnOnce(RootPose) -> RootPose) -> RootPose {
    if let Some((p, w)) = sample {
        if w > WEIGHT_EPS {
            return finish(p);
        }
    }
    RootPose { pos: [0.0; 4], rot: [0.0; 4], scale: [1.0, 1.0, 1.0, 0.0] }
}

// ---------------------------------------------------------------------------
// Construction words
// ---------------------------------------------------------------------------

/// Original: 0x00E308C0 (eight `Control::NodeSlot::NodeHandler`s: three
/// zero words after each vtable).
pub fn control_handlers() -> [[u32; 3]; 8] {
    [[0; 3]; 8]
}

/// The `NodePlay` words 0x00E33B60 sets before 0x00E42CB0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodePlayInit {
    /// Words 1..5.
    pub w1: [u32; 5],
    /// Words 6 / 7 (−1: no handle / no slot).
    pub handle: i32,
    pub slot: i32,
    /// Words 0x18 / 0x19.
    pub w18: [u32; 2],
    /// Words 0x1A / 0x1C (1.0).
    pub w1a: f32,
    pub w1c: f32,
    /// Words 0x1F..0x25.
    pub w1f: [u32; 7],
}

/// Original: 0x00E33B60 (`NodePlay` ctor; the base words of 0x00E42CB0
/// follow, `motion_pool::BlendHeader`).
pub fn node_play_init() -> NodePlayInit {
    NodePlayInit { w1: [0; 5], handle: -1, slot: -1, w18: [0; 2], w1a: 1.0, w1c: 1.0, w1f: [0; 7] }
}

/// Original: 0x00E33C00 (`NodeSequence` / `NodePlay` slot 21): the values
/// go to the node (0x00E33580), then to every child (vfunc +0x54).
pub fn set_slot_values<N>(me: &mut N, children: &mut [N], a: u32, b: u32, mut set: impl FnMut(&mut N, u32, u32)) {
    set(me, a, b);
    for c in children.iter_mut() {
        set(c, a, b);
    }
}

/// Original: 0x00E33CF0 (free a node under the tree lock): unlink
/// (0x00E431E0, its result returned), detach (vfunc +0x10), release its
/// handle (0x00E42EE0 on `+0x18`), delete (vfunc +4 with 1) and count the
/// tree's nodes down. DEVIATION: the critical section is the caller's
/// borrow.
pub fn free_node(live: &mut u32, unlink: impl FnOnce() -> u32, detach: impl FnOnce(), release: impl FnOnce(), delete: impl FnOnce()) -> u32 {
    let r = unlink();
    detach();
    release();
    delete();
    *live = live.wrapping_sub(1);
    r
}

/// Original: 0x00E34CC0 (node allocator by kind): every kind uses
/// 0x00E43F00; returns 1.
pub fn alloc_by_kind(_kind: i32, alloc: impl FnOnce()) -> u32 {
    alloc();
    1
}

/// The owner words 0x00E35080 sets (the motion owner: four packs, the
/// 0x2A0 state, eight control handlers).
#[derive(Debug, Clone, PartialEq)]
pub struct MotionOwnerInit {
    /// `+0xC`, `+0x2C`, `+0x4C`, `+0x6C`: the four packs' ids (−1).
    pub pack_ids: [i32; 4],
    /// `+8`.
    pub w8: u32,
    /// `+0x90..+0xD4` (`+0xAC` untouched).
    pub w90: [u32; 18],
    /// `+0x28C..+0x2A8` (`+0x298` untouched).
    pub w28c: [u32; 7],
    pub handlers: [[u32; 3]; 8],
    /// `+0x32C`, `+0x330`, `+0x338..+0x340`.
    pub controls: [u32; 5],
}

/// Original: 0x00E35080 (motion owner ctor): the five pack headers
/// (0x00DE3530), ids −1, the state block (0x00A7C930), the slot handlers
/// (0x00E453D0, `motion_pool::SlotHandlers::init`), the control handlers
/// (0x00E308C0) and the control list words.
pub fn motion_owner_init(packs: impl FnMut(), state: impl FnOnce(), slots: impl FnOnce()) -> MotionOwnerInit {
    let mut packs = packs;
    for _ in 0..5 {
        packs();
    }
    state();
    slots();
    MotionOwnerInit { pack_ids: [-1; 4], w8: 0, w90: [0; 18], w28c: [0; 7], handlers: control_handlers(), controls: [0; 5] }
}

/// Original: 0x00E35190 (motion owner dtor): the eight control and the 17
/// motion listeners get their base vtable back (Rust drop here) and the
/// effect bindings are freed (0x00E33350, `BindingSlots::free_all`).
pub fn motion_owner_drop(free_bindings: impl FnOnce()) {
    free_bindings();
}

// ---------------------------------------------------------------------------
// Listeners
// ---------------------------------------------------------------------------

/// Original: 0x00E35340 (detach the owner's eight control listeners from
/// their nodes; each node's chain is its `+0x18` / `+0x1C`).
pub fn detach_control_listeners(ls: &mut [Listener], chains: &mut [ListenerChain], ids: &[usize; 8]) {
    for &i in ids {
        detach_listener(ls, chains, i);
    }
}

/// Original: 0x00E35AB0 (attach a control node to a model: 0x00E33EB0 on
/// the model's control list `+0x98`; nothing without a model).
pub fn attach_control(model: Option<&mut LinkList>, id: usize, init_ok: bool) -> bool {
    match model {
        Some(l) => l.init_append(id, init_ok).0,
        None => false,
    }
}

/// Original: 0x00E35AE0 (free the owner's root node: 0x00E33CF0, detach the
/// root listener `+4` from its node's chain `+0x88` / `+0x8C`, free the
/// effect bindings 0x00E33350).
pub fn free_root(root: &mut Option<usize>, destroy: impl FnOnce(usize), ls: &mut [Listener], chains: &mut [ListenerChain], root_listener: usize, free_bindings: impl FnOnce()) {
    if let Some(r) = root.take() {
        destroy(r);
    }
    detach_listener(ls, chains, root_listener);
    free_bindings();
}

/// Handles below this are owner slots; others go through the global
/// handle table (`DAT_01DD9498`, count `DAT_01DD9488`).
pub const SLOT_HANDLES: u32 = 16;

/// Original: 0x00E35C60 (stop slot `h`): unless `h` is −1, the slot's node
/// stops (vfunc +0x18 with the motion's `+4` and `arg`), and slot 0 also
/// stops the looping parts (0x00E2E540). Then every slot 0..15 whose node
/// is finished (`+0x7C`) loses its listener (0x00E44210), and a finished
/// root (`+0x10`) is detached from the root listener.
pub fn stop_slot<N>(
    h: i32,
    mut node_of: impl FnMut(u32) -> Option<N>,
    stop: impl FnOnce(&N),
    stop_loops: impl FnOnce(),
    mut finished: impl FnMut(&N) -> bool,
    mut detach_slot: impl FnMut(u32),
    root_finished: bool,
    detach_root: impl FnOnce(),
) {
    if h != -1 {
        if let Some(n) = node_of(h as u32) {
            stop(&n);
        }
        if h == 0 {
            stop_loops();
        }
    }
    for u in 0..SLOT_HANDLES {
        if let Some(n) = node_of(u) {
            if finished(&n) {
                detach_slot(u);
            }
        }
    }
    if root_finished {
        detach_root();
    }
}

// ---------------------------------------------------------------------------
// Play
// ---------------------------------------------------------------------------

/// Play flag 0x800: take over the slot's effect binding.
pub const PLAY_TAKE_BINDING: u32 = 0x800;

/// Engine calls of 0x00E3E690 / 0x00E3E820.
pub trait PlayHost {
    type Node;
    /// 0x00E33DF0(h): the slot's binding `+0x84` when its node is not
    /// finished (`+0x7C`); `Err` warns `DAT_016CCE48`. The slot word is
    /// cleared.
    fn take_binding(&mut self, h: i32) -> Result<u32, ()>;
    /// 0x00E35C60 on the slot.
    fn stop_slot(&mut self, h: i32);
    /// The owner has a root (`+0`).
    fn has_root(&self) -> bool;
    /// 0x00E44CE0: a new `NodePlay`.
    fn new_node(&mut self) -> Option<Self::Node>;
    /// 0x00E339B0 (init: slot, name, flags, the owner's name table) then
    /// 0x00E3AAE0 (bind: motion, fade, start, speed).
    fn init(&mut self, n: &mut Self::Node) -> bool;
    /// 0x00E40240: the taken binding becomes the node's.
    fn give_binding(&mut self, n: &mut Self::Node, b: u32);
    /// `+0x90` = owner `+0x114`, `+0x94` = 0, 0x00E26500(parent, 0); then
    /// 0x00E44100 (attach under the root) or 0x00E33A10 (a blend point).
    fn attach(&mut self, n: &mut Self::Node) -> bool;
    /// 0x00E26430.
    fn refresh(&mut self, n: &mut Self::Node) -> bool;
    /// The node's own handle `+0x18`.
    fn handle(&self, n: &Self::Node) -> i32;
    /// 0x00E33DB0: bind slot `h`.
    fn bind_slot(&mut self, h: i32, n: &mut Self::Node) -> bool;
    /// 0x00E442C0: start (listener attach).
    fn start(&mut self, n: Self::Node);
    /// 0x00E2D3C0: release a taken binding.
    fn release_binding(&mut self, b: u32);
    /// 0x00E33CF0.
    fn destroy(&mut self, n: Self::Node);
    /// 0x00DD5650.
    fn warn(&mut self, w: u32);
}

/// Warning when the taken slot is still running (`DAT_016CCE48`).
pub const WARN_TAKE_RUNNING: u32 = 0x016C_CE48;

/// Original: 0x00E3E690 (play a motion in slot `h`). With
/// [`PLAY_TAKE_BINDING`] the slot's binding is taken first (a running slot
/// warns and keeps it); the slot stops; without a root nothing plays (−1).
/// A new `NodePlay` is initialised, given the binding, attached and
/// refreshed, then bound to `h` (or takes its own handle for −1) and
/// started. Returns the handle, or −1 (the binding is released and the
/// node destroyed).
pub fn play_in_slot<H: PlayHost>(host: &mut H, h: i32, flags: u32) -> i32 {
    let mut binding = 0u32;
    if flags & PLAY_TAKE_BINDING != 0 {
        match host.take_binding(h) {
            Ok(b) => binding = b,
            Err(()) => host.warn(WARN_TAKE_RUNNING),
        }
    }
    host.stop_slot(h);
    if !host.has_root() {
        if binding != 0 {
            host.release_binding(binding);
        }
        return -1;
    }
    let Some(mut n) = host.new_node() else { return -1 };
    if host.init(&mut n) {
        if flags & PLAY_TAKE_BINDING != 0 {
            host.give_binding(&mut n, binding);
        }
        if host.attach(&mut n) && host.refresh(&mut n) {
            let id = if h == -1 { Some(host.handle(&n)) } else if host.bind_slot(h, &mut n) { Some(h) } else { None };
            if let Some(id) = id {
                host.start(n);
                return id;
            }
        }
    }
    if binding != 0 {
        host.release_binding(binding);
    }
    host.destroy(n);
    -1
}

/// Warnings of 0x00E3E820: no blend node (`DAT_016CE088`), not a blend node
/// (`DAT_016CE030`).
pub const WARN_NO_BLEND: u32 = 0x016C_E088;
pub const WARN_NOT_BLEND: u32 = 0x016C_E030;

/// Original: 0x00E3E820 (play a motion as a point of the blend node behind
/// `blend`): the handle must name a node of the blend type (RTTI check on
/// `DAT_01DD943C`); then as [`play_in_slot`] without the binding take-over,
/// the node attached as a grid point (0x00E33A10) and bound with fade 0 and
/// speed 1.
pub fn play_blend_point<H: PlayHost>(host: &mut H, blend: Option<bool>, h: i32) -> i32 {
    match blend {
        None => {
            host.warn(WARN_NO_BLEND);
            return -1;
        }
        Some(false) => {
            host.warn(WARN_NOT_BLEND);
            return -1;
        }
        Some(true) => {}
    }
    host.stop_slot(h);
    let Some(mut n) = host.new_node() else { return -1 };
    if host.init(&mut n) && host.attach(&mut n) && host.refresh(&mut n) {
        let id = if h == -1 { Some(host.handle(&n)) } else if host.bind_slot(h, &mut n) { Some(h) } else { None };
        if let Some(id) = id {
            host.start(n);
            return id;
        }
    }
    host.destroy(n);
    -1
}

// ---------------------------------------------------------------------------
// Owner setup
// ---------------------------------------------------------------------------

/// Engine calls of 0x00E3FB10.
pub trait OwnerSetupHost {
    /// 0x00A7C970 + 0x00A7C800: the process's object id (`+0x4B0`).
    fn object_id(&mut self) -> u32;
    /// 0x009F8EA0: the object's name.
    fn name_of(&mut self, id: u32) -> String;
    /// 0x00DE4550: a file of the object's DAT.
    fn file(&mut self, name: &str) -> Option<u32>;
    /// 0x00E3F940: bind the skeleton.
    fn bind(&mut self, skeleton: Option<u32>) -> bool;
    /// 0x00DE36A0 + 0x00DE3CF0 + 0x00DE3EE0: the named resource (curve file
    /// `DAT_016CE2C4`, expression table `DAT_016CE2C0`) when present.
    fn resource(&mut self, which: u32) -> Option<u32>;
    /// 0x00E2C3E0: set the curve file.
    fn set_curves(&mut self, curves: Option<u32>);
}

/// Owner words written by 0x00E3FB10.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnerSetup {
    pub block: [u32; 2],
    pub id: u32,
    pub name: String,
    /// `+0x29C` / `+0x2A0`: the expression table and its `+0xC` records.
    pub expr: Option<u32>,
}

/// Original: 0x00E3FB10 (motion owner setup for a process): the block's
/// two words (twice), the object id (24 bits) and name, the three pack ids
/// −1, the skeleton (`_rag.hkx`, else `_rig.hkx`), then the curve file and
/// the expression table. False without a process or when binding fails.
pub fn owner_setup(host: &mut impl OwnerSetupHost, process: bool, block: [u32; 2]) -> Option<OwnerSetup> {
    if !process {
        return None;
    }
    let id = host.object_id() & 0xFF_FFFF;
    let name = host.name_of(id);
    let skel = host.file("_rag.hkx").or_else(|| host.file("_rig.hkx"));
    if !host.bind(skel) {
        return None;
    }
    let curves = host.resource(0x016C_E2C4);
    host.set_curves(curves);
    let expr = host.resource(0x016C_E2C0);
    Some(OwnerSetup { block, id, name, expr })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_delta_masked_and_scaled() {
        let cfg = RootApply { scale: 2.0, mask: [1.0, 0.0, 1.0], turn: None };
        let mut m = RootModel { pos: [0.0; 4], rot: [0.0; 4], base: IDENTITY };
        apply_root_delta(&cfg, &mut m, [1.0, 5.0, 2.0, 0.0, 0.0, 0.1, 0.0, 0.0]);
        assert_eq!(m.pos, [2.0, 0.0, 4.0, 0.0]);
        assert_eq!(m.rot[1], 0.1);
    }

    #[test]
    fn root_delta_rotation_order_x_then_y() {
        // Rx·Ry (row vectors): X turns first. (0,0,1) by X 90° -> (0,-1,0)
        // in D3DX's RotationX, then Y leaves it on the axis.
        let cfg = RootApply { scale: 1.0, mask: [1.0; 3], turn: None };
        let mut m = RootModel { pos: [0.0; 4], rot: [0.0; 4], base: IDENTITY };
        let h = std::f32::consts::FRAC_PI_2;
        m.rot = [h, h, 0.0, 0.0];
        let rot = m.rot;
        apply_root_delta(&cfg, &mut m, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let want = transform_normal(Vec3::Z, &mul(&rot_x(rot[0]), &rot_y(rot[1])));
        assert!((Vec3::new(m.pos[0], m.pos[1], m.pos[2]) - want).length() < 1e-5);
        assert!(want.y.abs() > 0.99);
    }

    #[test]
    fn root_pose_identity_when_weightless() {
        let p = RootPose { pos: [1.0; 4], rot: [0.0; 4], scale: [2.0; 4] };
        assert_eq!(root_pose(Some((p, 0.0)), |p| p).scale, [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(root_pose(Some((p, 1.0)), |p| p), p);
    }

    struct H {
        root: bool,
        bind_ok: bool,
        log: Vec<&'static str>,
    }
    impl PlayHost for H {
        type Node = u32;
        fn take_binding(&mut self, _: i32) -> Result<u32, ()> {
            Ok(9)
        }
        fn stop_slot(&mut self, _: i32) {
            self.log.push("stop");
        }
        fn has_root(&self) -> bool {
            self.root
        }
        fn new_node(&mut self) -> Option<u32> {
            Some(1)
        }
        fn init(&mut self, _: &mut u32) -> bool {
            true
        }
        fn give_binding(&mut self, _: &mut u32, _: u32) {
            self.log.push("give");
        }
        fn attach(&mut self, _: &mut u32) -> bool {
            true
        }
        fn refresh(&mut self, _: &mut u32) -> bool {
            true
        }
        fn handle(&self, _: &u32) -> i32 {
            42
        }
        fn bind_slot(&mut self, _: i32, _: &mut u32) -> bool {
            self.bind_ok
        }
        fn start(&mut self, _: u32) {
            self.log.push("start");
        }
        fn release_binding(&mut self, _: u32) {
            self.log.push("release");
        }
        fn destroy(&mut self, _: u32) {
            self.log.push("destroy");
        }
        fn warn(&mut self, _: u32) {}
    }

    #[test]
    fn play_paths() {
        let mut h = H { root: true, bind_ok: true, log: vec![] };
        assert_eq!(play_in_slot(&mut h, -1, 0), 42);
        assert_eq!(play_in_slot(&mut h, 3, PLAY_TAKE_BINDING), 3);
        assert_eq!(h.log, ["stop", "start", "stop", "give", "start"]);
        let mut h = H { root: true, bind_ok: false, log: vec![] };
        assert_eq!(play_in_slot(&mut h, 3, PLAY_TAKE_BINDING), -1);
        assert_eq!(h.log, ["stop", "give", "release", "destroy"]);
        assert_eq!(play_blend_point(&mut h, Some(false), 3), -1);
    }
}
