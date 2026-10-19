//! Motion owner: the per-object motion manager around the motion tree
//! (`0x00E34D10..0x00E38770`). Camera-track lists, handle API over the
//! local/global node tables, motion-name loaders, root-motion sampling and
//! teardown.
//!
//! Nodes are kept in an arena and referred to by index; the exe's vtable
//! calls are trait methods on [`OwnerNode`].

use crate::motion_events::seconds_to_frames;
use crate::motion_play::{node_by_handle, Warn};

// ---------------------------------------------------------------------------
// Camera-track lists
// ---------------------------------------------------------------------------

/// One intrusive list with a node count. Node word 0 = prev, word 1 = next.
#[derive(Debug, Clone, Default)]
pub struct CountedList {
    pub head: Option<usize>,
    pub tail: Option<usize>,
    pub count: i32,
}

/// The owner's three track lists: kind 1 at `+0x18/+0x1C/+0x20`, kind 2 at
/// `+0x24/+0x28/+0x2C`, any other kind at `+0xC/+0x10/+0x14`.
#[derive(Debug, Clone, Default)]
pub struct TrackLists {
    pub other: CountedList,
    pub kind1: CountedList,
    pub kind2: CountedList,
    /// prev / next per node id.
    pub links: Vec<(Option<usize>, Option<usize>)>,
}

impl TrackLists {
    pub fn with_nodes(n: usize) -> Self {
        Self { links: vec![(None, None); n], ..Default::default() }
    }

    fn list_mut(&mut self, kind: i32) -> &mut CountedList {
        match kind {
            1 => &mut self.kind1,
            2 => &mut self.kind2,
            _ => &mut self.other,
        }
    }

    /// Original: 0x00E34D10. Unlinks `id` from the list for `kind`, fixing
    /// head/tail and the neighbours, clears the node's links and decrements
    /// the list count.
    pub fn unlink(&mut self, id: usize, kind: i32) {
        let (prev, next) = self.links[id];
        let l = self.list_mut(kind);
        if l.head == Some(id) {
            l.head = next;
        }
        if l.tail == Some(id) {
            l.tail = prev;
        }
        l.count -= 1;
        if let Some(p) = prev {
            self.links[p].1 = next;
        }
        if let Some(n) = next {
            self.links[n].0 = prev;
        }
        self.links[id] = (None, None);
    }

    /// Ids of the list for `kind`, head to tail.
    pub fn ids(&self, kind: i32) -> Vec<usize> {
        let l = match kind {
            1 => &self.kind1,
            2 => &self.kind2,
            _ => &self.other,
        };
        let mut out = Vec::new();
        let mut cur = l.head;
        while let Some(i) = cur {
            out.push(i);
            cur = self.links[i].1;
        }
        out
    }
}

/// Track fields touched by the rewinds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TrackRewind {
    /// `+0x10 -> +0x64` & 0x100000: snap frames to 1/512.
    pub snap: bool,
    /// `+0x1C` cursor.
    pub cursor: i32,
    /// `+0x2C` key.
    pub key: i32,
    /// `+0x44` rate.
    pub rate: f32,
    /// `+0x54` time (seconds).
    pub time: f32,
    /// `+0x78` weight.
    pub weight: f32,
    /// `+0x88` time re-derived from frames.
    pub time_88: f32,
    /// `+0x8C` weight * rate.
    pub scaled_8c: f32,
}

/// Original: 0x00E34DF0. For every kind-2 track: frames from `+0x54`, key
/// and cursor reset, `restart(frames)` (0x00E24230), `+0x88` = frames / 60,
/// `+0x8C` = weight * rate.
pub fn rewind_kind2(tracks: &mut [TrackRewind], mut restart: impl FnMut(usize, f32)) {
    for (i, t) in tracks.iter_mut().enumerate() {
        let f = seconds_to_frames(t.time, t.snap);
        t.key = 0;
        t.cursor = -1;
        restart(i, f);
        t.time_88 = f / 60.0;
        t.scaled_8c = t.weight * t.rate;
    }
}

/// Original: 0x00E34E60. For every kind-1 track: key 0, cursor -1,
/// `restart(frames)` with the frame value from `+0x54`.
pub fn rewind_kind1(tracks: &mut [TrackRewind], mut restart: impl FnMut(usize, f32)) {
    for (i, t) in tracks.iter_mut().enumerate() {
        t.key = 0;
        t.cursor = -1;
        restart(i, seconds_to_frames(t.time, t.snap));
    }
}

// ---------------------------------------------------------------------------
// Name loaders
// ---------------------------------------------------------------------------

/// Original: 0x00E355E0. A 3-character motion name first tries `"0" + name`
/// with `.mot` (kind 4); then `name.mot`; then `name_anim.hkx`. `find` is
/// 0x00E30950 (name, extension, kind) -> found.
pub fn load_motion_name(name: &str, mut find: impl FnMut(&str, &str, u32) -> bool) {
    if name.len() == 3 && find(&format!("0{name}"), ".mot", 4) {
        return;
    }
    if !find(name, ".mot", 4) {
        find(name, "_anim.hkx", 4);
    }
}

/// Original: 0x00E356A0. A 5-character sequence name first tries
/// `"0" + name` with `_seq.bxm` (kind 6), then `name_seq.bxm`.
pub fn load_seq_name(name: &str, mut find: impl FnMut(&str, &str, u32) -> bool) {
    if name.len() == 5 && find(&format!("0{name}"), "_seq.bxm", 6) {
        return;
    }
    find(name, "_seq.bxm", 6);
}

// ---------------------------------------------------------------------------
// Expression channels
// ---------------------------------------------------------------------------

/// One 12-byte expression record: bone id (short at +0), channel (byte at
/// +2), expression offset relative to the record (+8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExprRecord {
    pub bone: i16,
    pub channel: u8,
    pub expr_off: i32,
}

/// Original: 0x00E35750. For each record whose bone resolves (0x00A12210),
/// evaluates the expression (0x00E30C80) and writes it to the bone channel
/// (0x00E24FF0). Nothing runs without a model or a header.
pub fn apply_expressions<B>(
    have_model: bool,
    records: Option<&[ExprRecord]>,
    mut bone: impl FnMut(i16) -> Option<B>,
    mut eval: impl FnMut(&ExprRecord) -> f32,
    mut apply: impl FnMut(B, u8, f32),
) {
    let Some(recs) = records else { return };
    if !have_model {
        return;
    }
    for r in recs {
        if let Some(b) = bone(r.bone) {
            let v = eval(r);
            apply(b, r.channel, v);
        }
    }
}

// ---------------------------------------------------------------------------
// Handle API
// ---------------------------------------------------------------------------

/// Vtable slots and fields the owner's handle API touches.
pub trait OwnerNode {
    /// vtable +0x00 + 0x00DD6D70/0x00DD6D80: is the node of type `tag`
    /// (the `DAT_01DD94xx` type descriptor address).
    fn is_type(&self, tag: u32) -> bool;
    /// vtable +0x14.
    fn call_14(&mut self, a: u32, b: u32);
    /// vtable +0x18 (stop / fade out).
    fn stop(&mut self, fade: f32, arg: u32);
    /// vtable +0x20 (finished).
    fn finished(&self) -> bool;
    /// vtable +0x2C.
    fn set_2c(&mut self, v: f32);
    /// vtable +0x30.
    fn set_30(&mut self, v: f32);
    /// vtable +0x34.
    fn get_34(&self) -> f32;
    /// vtable +0x3C.
    fn get_3c(&self) -> f32;
    /// vtable +0x54.
    fn call_54(&mut self, a: u32, b: u32);
    /// `+0x60` parent link is set.
    fn has_parent(&self) -> bool;
    /// `+0x70` = v then vtable +0x60.
    fn set_70(&mut self, v: f32);
    /// `+0x68` = v then vtable +0x64.
    fn set_68(&mut self, v: f32);
    /// `+0x64` flags.
    fn flags(&self) -> u32;
    /// `+0x78`.
    fn value_78(&self) -> f32;
    /// `+0x20` name.
    fn name(&self) -> &str;
    /// `+0x9C..+0xA4`.
    fn set_9c(&mut self, a: u32, b: u32, c: u32);
    /// byte `+0x140`.
    fn set_140(&mut self, v: u8);
}

/// Type descriptor `DAT_01DD943C` (checked by 0x00E36510).
pub const TYPE_943C: u32 = 0x01DD_943C;
/// Type descriptor `DAT_01DD9448` (checked by 0x00E36B80).
pub const TYPE_9448: u32 = 0x01DD_9448;
/// Type descriptor `DAT_01DD9450` (checked by 0x00E36C20).
pub const TYPE_9450: u32 = 0x01DD_9450;

/// The owner's node tables: root (`*owner`), 16 local slots (`+0x20`,
/// stride 0x10) and the global handle table.
#[derive(Debug, Clone)]
pub struct Handles<N> {
    pub nodes: Vec<N>,
    pub root: Option<usize>,
    pub local: [Option<usize>; 16],
    pub table: Vec<(u32, Option<usize>)>,
    pub warns: Vec<Warn>,
}

/// What 0x00E35DE0 asks the caller to do after the stop call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StopFollowUp {
    /// 0x00E33CF0 (destroy) on the node.
    pub destroy: Option<usize>,
    /// 0x00E44210 (local-slot cleanup).
    pub local_cleanup: bool,
}

impl<N: OwnerNode> Handles<N> {
    pub fn new(nodes: Vec<N>) -> Self {
        Self { nodes, root: None, local: [None; 16], table: Vec::new(), warns: Vec::new() }
    }

    fn get(&mut self, h: u32) -> Option<usize> {
        let (n, w) = node_by_handle(&self.local, &self.table, h);
        if let Some(w) = w {
            self.warns.push(w);
        }
        n
    }

    /// Original: 0x00E35DE0. Stops the node behind `h` (vtable +0x18); a
    /// fade of 0 or less also destroys it, and local handles clean the slot.
    pub fn stop(&mut self, fade: f32, h: u32, arg: u32) -> StopFollowUp {
        let mut out = StopFollowUp::default();
        if h == u32::MAX {
            return out;
        }
        if let Some(n) = self.get(h) {
            self.nodes[n].stop(fade, arg);
            if fade <= 0.0 {
                out.destroy = Some(n);
            }
            out.local_cleanup = h < 16;
        }
        out
    }

    /// Original: 0x00E36060. True when `h` is -1 or unbound, or when all
    /// 16 local slots are empty; otherwise vtable +0x20.
    pub fn is_done(&mut self, h: u32) -> bool {
        if h == u32::MAX {
            return true;
        }
        let Some(n) = self.get(h) else { return true };
        let empty = (0..16u32).filter(|&s| self.get(s).is_none()).count();
        if empty < 16 {
            return self.nodes[n].finished();
        }
        true
    }

    /// Original: 0x00E36510. Writes `+0x9C..+0xA4` on a node of type
    /// `DAT_01DD943C`. Unbound handles warn `DAT_016CDCB8`.
    pub fn set_9c(&mut self, h: u32, a: u32, b: u32, c: u32) -> bool {
        if h != u32::MAX {
            if let Some(n) = self.get(h) {
                if !self.nodes[n].is_type(TYPE_943C) {
                    return false;
                }
                self.nodes[n].set_9c(a, b, c);
                return true;
            }
        }
        self.warns.push(Warn(0x016C_DCB8));
        false
    }

    /// Original: 0x00E365C0. vtable +0x14 on the node; false if unbound.
    pub fn call_14(&mut self, h: u32, a: u32, b: u32) -> bool {
        if h == u32::MAX {
            return false;
        }
        match self.get(h) {
            Some(n) => {
                self.nodes[n].call_14(a, b);
                true
            }
            None => false,
        }
    }

    /// Original: 0x00E36640. `(flags & mask) != 0`; false if unbound.
    pub fn has_flags(&mut self, h: u32, mask: u32) -> bool {
        if h == u32::MAX {
            return false;
        }
        self.get(h).is_some_and(|n| self.nodes[n].flags() & mask != 0)
    }

    /// Original: 0x00E366B0. Node name, or the empty string `DAT_016416FA`.
    pub fn name(&mut self, h: u32) -> &str {
        if h == u32::MAX {
            return "";
        }
        match self.get(h) {
            Some(n) => self.nodes[n].name(),
            None => "",
        }
    }

    /// Original: 0x00E36720. Sets the weight (`+0x70`, vtable +0x60) on a
    /// parentless node; a parented node warns `DAT_016CCD98`.
    pub fn set_70(&mut self, h: u32, v: f32) -> bool {
        self.set_unparented(h, v, 0x016C_CD98, |n, v| n.set_70(v))
    }

    /// Original: 0x00E36AC0. Sets the speed (`+0x68`, vtable +0x64) on a
    /// parentless node; a parented node warns `DAT_016CCE10`.
    pub fn set_68(&mut self, h: u32, v: f32) -> bool {
        self.set_unparented(h, v, 0x016C_CE10, |n, v| n.set_68(v))
    }

    fn set_unparented(&mut self, h: u32, v: f32, warn: u32, f: impl FnOnce(&mut N, f32)) -> bool {
        if h == u32::MAX {
            return false;
        }
        let Some(n) = self.get(h) else { return false };
        if self.nodes[n].has_parent() {
            self.warns.push(Warn(warn));
            return false;
        }
        f(&mut self.nodes[n], v);
        true
    }

    /// Original: 0x00E36840. `+0x78`, or 0.
    pub fn value_78(&mut self, h: u32) -> f32 {
        if h == u32::MAX {
            return 0.0;
        }
        self.get(h).map_or(0.0, |n| self.nodes[n].value_78())
    }

    /// `-1` targets the root, otherwise the handle; unbound warns `warn`.
    fn root_or(&mut self, h: u32, warn: u32) -> Option<usize> {
        if h == u32::MAX {
            return self.root;
        }
        let n = self.get(h);
        if n.is_none() {
            self.warns.push(Warn(warn));
        }
        n
    }

    /// Original: 0x00E368B0. vtable +0x2C(v) on the root (h = -1) or the
    /// node; an unbound handle warns `DAT_016CDCF8`.
    pub fn set_2c(&mut self, h: u32, v: f32) {
        if let Some(n) = self.root_or(h, 0x016C_DCF8) {
            self.nodes[n].set_2c(v);
        }
    }

    /// Original: 0x00E36910. vtable +0x30(v); unbound warns `DAT_016CDD40`.
    pub fn set_30(&mut self, h: u32, v: f32) {
        if let Some(n) = self.root_or(h, 0x016C_DD40) {
            self.nodes[n].set_30(v);
        }
    }

    /// Original: 0x00E36970. vtable +0x34, or -1.
    pub fn get_34(&mut self, h: u32) -> f32 {
        if h == u32::MAX {
            return -1.0;
        }
        self.get(h).map_or(-1.0, |n| self.nodes[n].get_34())
    }

    /// Original: 0x00E36A50. vtable +0x3C, or -1.
    pub fn get_3c(&mut self, h: u32) -> f32 {
        if h == u32::MAX {
            return -1.0;
        }
        self.get(h).map_or(-1.0, |n| self.nodes[n].get_3c())
    }

    /// Original: 0x00E36B50. vtable +0x54 on the root (h = -1) or node.
    pub fn call_54(&mut self, h: u32, a: u32, b: u32) {
        let n = if h == u32::MAX { self.root } else { self.get(h) };
        if let Some(n) = n {
            self.nodes[n].call_54(a, b);
        }
    }

    /// Original: 0x00E36B80. Byte `+0x140` on a `DAT_01DD9448` node; other
    /// types warn `DAT_016CDD88`.
    pub fn set_140(&mut self, h: u32, v: u8) {
        if h == u32::MAX {
            return;
        }
        let Some(n) = self.get(h) else { return };
        if self.nodes[n].is_type(TYPE_9448) {
            self.nodes[n].set_140(v);
        } else {
            self.warns.push(Warn(0x016C_DD88));
        }
    }

    /// Original: 0x00E36C20. The node if it is a `DAT_01DD9450` node. With
    /// `warn`, a wrong type warns `DAT_016CDDD8` and an unbound handle
    /// `DAT_016CDE28`.
    pub fn seq_node(&mut self, h: u32, warn: bool) -> Option<usize> {
        let n = if h == u32::MAX { None } else { self.get(h) };
        match n {
            Some(n) if self.nodes[n].is_type(TYPE_9450) => Some(n),
            Some(_) => {
                if warn {
                    self.warns.push(Warn(0x016C_DDD8));
                }
                None
            }
            None => {
                if warn {
                    self.warns.push(Warn(0x016C_DE28));
                }
                None
            }
        }
    }
}

/// Steps of 0x00E36390 / 0x00E36450 (they differ only in the creator,
/// 0x00E44DB0 vs 0x00E44E80). The caller runs 0x00E35C60 first and passes
/// whether a root exists afterwards.
pub struct SpawnSteps<N, C, S, H, B, K, D> {
    pub create: C,
    /// 0x00E339B0, 0x00E265E0, 0x00E44100 and 0x00E26430 in order.
    pub setup: S,
    /// `+0x18` handle of the new node.
    pub handle_of: H,
    /// 0x00E33DB0 (bind to an explicit handle).
    pub bind: B,
    /// 0x00E442C0 (start).
    pub commit: K,
    /// 0x00E33CF0 (destroy on failure).
    pub destroy: D,
    pub _n: std::marker::PhantomData<N>,
}

/// Original: 0x00E36390 / 0x00E36450. Creates a node, sets it up, binds it
/// to `h` (or takes its own handle when `h` is -1) and starts it. Returns
/// the handle, or -1 (failed nodes are destroyed).
pub fn spawn_node<N, C, S, H, B, K, D>(root_present: bool, h: i32, mut st: SpawnSteps<N, C, S, H, B, K, D>) -> i32
where
    C: FnMut() -> Option<N>,
    S: FnMut(&mut N) -> bool,
    H: FnMut(&N) -> i32,
    B: FnMut(i32, &mut N) -> bool,
    K: FnMut(N),
    D: FnMut(N),
{
    if !root_present {
        return -1;
    }
    let Some(mut n) = (st.create)() else { return -1 };
    if (st.setup)(&mut n) {
        if h == -1 {
            let id = (st.handle_of)(&n);
            (st.commit)(n);
            return id;
        }
        if (st.bind)(h, &mut n) {
            (st.commit)(n);
            return h;
        }
    }
    (st.destroy)(n);
    -1
}

// ---------------------------------------------------------------------------
// Root motion
// ---------------------------------------------------------------------------

/// The animation sampler behind `+0x20` (cursor `+0x1C`, key `+0x2C`).
pub trait RootSampler {
    /// 0x00E23860(anim, -1): root key, -1 if none.
    fn root_key(&self) -> i32;
    /// `+0x2C` = key, `+0x1C` = -1 (no seek).
    fn reset(&mut self, key: i32);
    /// 0x00E24230(frame).
    fn seek(&mut self, frame: f32);
    /// 0x00E23AC0.
    fn pos(&mut self) -> [f32; 4];
    /// 0x00E28240.
    fn rot(&mut self) -> [f32; 4];
    /// 0x00E23FD0.
    fn scale(&mut self) -> [f32; 4];
    /// 0x00E29510 / 0x00E29600: position / rotation at the first key.
    fn first(&mut self) -> ([f32; 4], [f32; 4]);
    /// 0x00E297E0 / 0x00E298D0: position / rotation at the last key.
    fn last(&mut self) -> ([f32; 4], [f32; 4]);
}

/// Motion fields read by the root-motion functions.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RootState {
    /// `+0x10 -> +0x64` motion flags.
    pub mflags: u32,
    /// `+0x44` rate.
    pub rate: f32,
    /// `+0x48` previous rate.
    pub prev_rate: f32,
    /// `+0x4C` play flags.
    pub pflags: u32,
    /// `+0x54` time.
    pub time: f32,
    /// `+0x58` previous time.
    pub prev_time: f32,
    /// `+0x64` loop start.
    pub loop_start: f32,
    /// `+0x68` loop length.
    pub loop_len: f32,
    /// `+0x6C` loop count.
    pub loops: i32,
    /// `+0x78` weight.
    pub weight: f32,
    /// 0x00E233C0 result when the model scale (`+0xC -> +0x3C`) exists.
    pub model_scale: Option<f32>,
}

const MF_NO_ROOT: u32 = 0x80;
const MF_LOOP: u32 = 0x4000;
const MF_KEEP_X: u32 = 0x8000;
const MF_KEEP_Y: u32 = 0x10000;
const MF_KEEP_Z: u32 = 0x20000;
const MF_SNAP: u32 = 0x10_0000;
const MF_NO_SCALE: u32 = 0x20_0000;
const MF_FULL_ROT: u32 = 0x100_0000;

fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

fn add_scaled4(a: [f32; 4], k: f32, d: [f32; 4]) -> [f32; 4] {
    [a[0] + k * d[0], a[1] + k * d[1], a[2] + k * d[2], a[3] + k * d[3]]
}

/// Start-frame selection shared by 0x00E37190 / 0x00E37790. Returns the
/// start time (if any) and the adjusted loop count.
fn start_time(st: &RootState) -> (Option<f32>, i32) {
    let mut loops = st.loops;
    let mut prev = st.prev_time;
    if st.pflags & 8 != 0 && st.pflags & 0x20 == 0 {
        prev = st.time;
    }
    if prev >= 0.0 {
        return (Some(prev), loops);
    }
    if st.mflags & MF_LOOP != 0 && (st.mflags >> 27) & 1 == 0 {
        let len = st.loop_len;
        // DEVIATION: the exe loops forever on a non-positive loop length;
        // the port does not wrap then.
        if len > 0.0 {
            let mut d = st.time - st.loop_start;
            while d < 0.0 {
                loops += 1;
                d += len;
            }
            if d >= len {
                loop {
                    loops -= 1;
                    d -= len;
                    if d < len {
                        break;
                    }
                }
            }
            if d >= 0.0 {
                return (Some(d), loops);
            }
        }
    }
    (None, loops)
}

/// Samples the start/end pose and folds whole loop cycles in.
/// Returns (start pos, start rot, end pos, end rot, loops, rot-w cycle).
fn sample_span<S: RootSampler>(st: &RootState, s: &mut S, key: i32) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4], i32, f32) {
    let snap = st.mflags & MF_SNAP != 0;
    let (prev, loops) = start_time(st);
    // DEVIATION: the exe leaves the start w components uninitialised when
    // there is no start sample; the port zeroes them.
    let (sp, sr) = match prev {
        Some(t) => {
            s.reset(key);
            s.seek(seconds_to_frames(t, snap));
            (s.pos(), s.rot())
        }
        None => ([0.0; 4], [0.0; 4]),
    };
    s.reset(key);
    s.seek(seconds_to_frames(st.time, snap));
    let ep = s.pos();
    let er = s.rot();
    (sp, sr, ep, er, loops, 0.0)
}

/// Adds `loops` whole cycles (last - first) to the end pose. Returns the
/// rot-w cycle term (`loops * (last.w - first.w)`).
fn add_cycles<S: RootSampler>(s: &mut S, key: i32, loops: i32, ep: &mut [f32; 4], er: &mut [f32; 4]) -> f32 {
    s.reset(key);
    let (fp, fr) = s.first();
    s.reset(key);
    let (lp, lr) = s.last();
    let k = loops as f32;
    *ep = add_scaled4(*ep, k, sub4(lp, fp));
    let dr = sub4(lr, fr);
    *er = add_scaled4(*er, k, dr);
    k * dr[3]
}

/// Per-axis position weights: the weight, or 1 for axes kept by the flags.
fn axis_weights(st: &RootState) -> [f32; 3] {
    let w = st.weight;
    let pick = |bit: u32| if st.mflags & bit != 0 { 1.0 } else { w };
    [pick(MF_KEEP_X), pick(MF_KEEP_Y), pick(MF_KEEP_Z)]
}

/// Original: 0x00DDC1D0 order 0 followed by `D3DXVec3TransformNormal`:
/// the matrix is built as `M = Rz * Ry * Rx` (each rotation premultiplied,
/// zero angles skipped) and the row vector is transformed by it.
pub fn rotate_euler_xyz(v: [f32; 3], e: [f32; 3]) -> [f32; 3] {
    let [mut x, mut y, mut z] = v;
    if e[2] != 0.0 {
        let (s, c) = e[2].sin_cos();
        (x, y) = (x * c - y * s, x * s + y * c);
    }
    if e[1] != 0.0 {
        let (s, c) = e[1].sin_cos();
        (x, z) = (x * c + z * s, -x * s + z * c);
    }
    if e[0] != 0.0 {
        let (s, c) = e[0].sin_cos();
        (y, z) = (y * c - z * s, y * s + z * c);
    }
    [x, y, z]
}

/// Original: 0x00E37190. Root-motion delta since the previous time:
/// `out[0..4]` position, `out[4..8]` rotation, `out[12]` = rate. The
/// position delta is scaled by the model scale, turned into the start
/// pose's frame (rotation by the negated start rotation) and weighted.
pub fn root_delta<S: RootSampler>(st: &RootState, s: &mut S, out: &mut [f32; 13]) {
    out[12] = st.rate;
    if st.mflags & MF_NO_ROOT != 0 {
        for i in [0, 1, 2, 4, 5, 6] {
            out[i] = 0.0;
        }
        return;
    }
    let key = s.root_key();
    if key == -1 {
        return;
    }
    let (sp, mut sr, ep, er, loops, _) = sample_span(st, s, key);
    let mut dp = sub4(ep, sp);
    let mut dr = sub4(er, sr);
    if loops != 0 {
        let mut zp = dp;
        let mut zr = dr;
        add_cycles(s, key, loops, &mut zp, &mut zr);
        dp = zp;
        dr = zr;
    }
    if let Some(k) = st.model_scale.filter(|_| st.mflags & MF_NO_SCALE == 0) {
        dp = dp.map(|v| v * k);
    }
    if st.mflags & MF_FULL_ROT == 0 {
        sr[0] = 0.0;
        sr[2] = 0.0;
        dr[0] = 0.0;
        dr[2] = 0.0;
    }
    // DAT_016C4358 = -1.0 (double).
    let p = rotate_euler_xyz([dp[0], dp[1], dp[2]], [-sr[0], -sr[1], -sr[2]]);
    let aw = axis_weights(st);
    let w = st.weight;
    out[0] = p[0] * aw[0];
    out[1] = p[1] * aw[1];
    out[2] = p[2] * aw[2];
    out[3] = sr[3] * dp[3];
    for i in 0..4 {
        out[4 + i] = w * dr[i];
    }
}

/// Original: 0x00E37790. Current (end) pose into `cur` and start pose
/// into `start`, both scaled and weighted; `start[12]` = previous rate if
/// not negative, else the rate; finally the previous rate = rate. Returns
/// false when there is no root key.
pub fn root_poses<S: RootSampler>(st: &mut RootState, s: &mut S, cur: &mut [f32; 13], start: &mut [f32; 13]) -> bool {
    cur[12] = st.rate;
    start[12] = if st.prev_rate < 0.0 || st.prev_rate.is_nan() { st.rate } else { st.prev_rate };
    if st.mflags & MF_NO_ROOT != 0 {
        for i in [0, 1, 2, 4, 5, 6] {
            cur[i] = 0.0;
            start[i] = 0.0;
        }
        return true;
    }
    let key = s.root_key();
    if key == -1 {
        return false;
    }
    let (mut sp, mut sr, mut ep, mut er, loops, _) = sample_span(st, s, key);
    // DEVIATION: the w multiplier is uninitialised in the exe when there
    // are no loop cycles; the port uses 0.
    let mut wcycle = 0.0;
    if loops != 0 {
        wcycle = add_cycles(s, key, loops, &mut ep, &mut er);
    }
    if let Some(k) = st.model_scale.filter(|_| st.mflags & MF_NO_SCALE == 0) {
        sp = sp.map(|v| v * k);
        ep = ep.map(|v| v * k);
    }
    if st.mflags & MF_FULL_ROT == 0 {
        sr[0] = 0.0;
        sr[2] = 0.0;
        er[0] = 0.0;
        er[2] = 0.0;
    }
    let aw = axis_weights(st);
    let w = st.weight;
    for (o, p, r) in [(&mut *cur, ep, er), (&mut *start, sp, sr)] {
        o[0] = aw[0] * p[0];
        o[1] = aw[1] * p[1];
        o[2] = aw[2] * p[2];
        o[3] = wcycle * p[3];
        for i in 0..4 {
            o[4 + i] = w * r[i];
        }
    }
    st.prev_rate = st.rate;
    true
}

/// Original: 0x00E37D80. Root pose at the current time: `out[0..4]` pos,
/// `out[4..8]` rot, `out[8..12]` scale, `out[12]` rate. False without a
/// root key.
pub fn root_pose<S: RootSampler>(st: &RootState, s: &mut S, out: &mut [f32; 13]) -> bool {
    out[12] = st.rate;
    let key = s.root_key();
    if key == -1 {
        return false;
    }
    let f = seconds_to_frames(st.time, st.mflags & MF_SNAP != 0);
    s.reset(key);
    s.seek(f);
    out[0..4].copy_from_slice(&s.pos());
    out[4..8].copy_from_slice(&s.rot());
    out[8..12].copy_from_slice(&s.scale());
    true
}

/// Original: 0x00E37E30. First value 0x00E2E0F0 produces among the listed
/// slots (base table of 0x18) whose motion lacks flag 0x1000; 1.0 if none.
pub fn first_slot_value<T>(
    slots: &[Option<T>; 24],
    ids: &[i32],
    mut flags: impl FnMut(&T) -> u32,
    mut value: impl FnMut(&T) -> Option<f32>,
) -> f32 {
    for &id in ids {
        // DEVIATION: an id outside 0..24 or an empty slot reads through a
        // null node in the exe (crash); the port skips it.
        let Some(n) = (if (0..24).contains(&id) { slots[id as usize].as_ref() } else { None }) else {
            continue;
        };
        if flags(n) & 0x1000 == 0 {
            if let Some(v) = value(n) {
                return v;
            }
        }
    }
    1.0
}

// ---------------------------------------------------------------------------
// Event records and teardown
// ---------------------------------------------------------------------------

/// Original: 0x00E38160 / 0x00E381E0. When the object is live (`+0x14`
/// and 0x00A7C800), fires every record with flag 0x8000 whose mask
/// intersects `mask` (0x00E2DFA0 for the 32-byte records, 0x00E932F40 for
/// the 0x44-byte ones), then frees the record vector.
pub fn fire_and_free<R>(
    live: bool,
    records: &mut Vec<R>,
    mask: u32,
    mut rec_flags: impl FnMut(&R) -> (u32, u32),
    mut fire: impl FnMut(&R),
) {
    if live {
        for r in records.iter() {
            let (flags, bits) = rec_flags(r);
            if flags & 0x8000 != 0 && bits & mask != 0 {
                fire(r);
            }
        }
    }
    *records = Vec::new();
}

/// Original: 0x00E38260 / 0x00E38390 (identical). Frees the seven event
/// vectors at `+4, +0x28, +0x40, +0x60, +0x78, +0xBC, +0xD4`.
pub fn free_event_vectors<R>(vecs: &mut [Vec<R>; 7]) {
    for v in vecs.iter_mut() {
        *v = Vec::new();
    }
}

/// Original: 0x00E38770. Sets or clears `mask` in the node flags (`+0x64`).
/// With bit 0x40000 the node's track entry (`+0xA8`) moves between lists:
/// on, when the motion flags have 0x10 or lack 0x40000; off, when they have
/// 0x10 or 0x40000 (0x00E34D10 with kind 2 for 0x10, else bit 18, then
/// 0x00E43F00 relinks). Every child then gets vtable +0x14(mask, on).
pub fn switch_flags(
    flags: &mut u32,
    motion_flags: u32,
    mask: u32,
    on: bool,
    mut relink: impl FnMut(i32),
    mut children: impl FnMut(u32, bool),
) {
    if mask & 0x40000 != 0 {
        let u = motion_flags;
        let moves = if on { u & 0x10 != 0 || u & 0x40000 == 0 } else { u & 0x10 != 0 || u & 0x40000 != 0 };
        if moves {
            let kind = if u & 0x10 != 0 { 2 } else { ((u >> 18) & 1) as i32 };
            relink(kind);
        }
    }
    if on {
        *flags |= mask;
    } else {
        *flags &= !mask;
    }
    children(mask, on);
}

/// Original: 0x00E38620 / 0x00E38730. Tears down the node tree: 0x00E38730
/// first frees the `+0x90` buffer; then the list is cleared (0x00E33D50),
/// each child is unlinked, released (vtable +0x10, 0x00E42EE0, vtable +4)
/// and the global node count `DAT_01DD9480` drops; finally the `+0x84`
/// binding is released (0x00E2D0E0 / 0x00E2D3C0).
// DEVIATION: the exe walks the children under lock `DAT_01DD9458`; the
// port relies on `&mut` exclusivity.
pub fn delete_tree<C>(
    buffer_90: &mut Option<Vec<u8>>,
    children: &mut Vec<C>,
    live_count: &mut i32,
    binding: &mut Option<u32>,
    mut release: impl FnMut(C),
    mut unbind: impl FnMut(u32),
) {
    *buffer_90 = None;
    for c in children.drain(..) {
        release(c);
        *live_count -= 1;
    }
    if let Some(b) = binding.take() {
        unbind(b);
    }
}

/// Original: 0x00E35B70. Deletes every child whose vtable +0xC reports
/// it finished.
// DEVIATION: lock `DAT_01DD9458` replaced by `&mut` exclusivity.
pub fn reap_children<C>(children: &mut Vec<C>, mut finished: impl FnMut(&C) -> bool) {
    children.retain(|c| !finished(c));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlink_middle_and_ends() {
        let mut t = TrackLists::with_nodes(3);
        t.kind2 = CountedList { head: Some(0), tail: Some(2), count: 3 };
        t.links = vec![(None, Some(1)), (Some(0), Some(2)), (Some(1), None)];
        t.unlink(1, 2);
        assert_eq!(t.ids(2), vec![0, 2]);
        assert_eq!(t.kind2.count, 2);
        t.unlink(0, 2);
        assert_eq!(t.kind2.head, Some(2));
        t.unlink(2, 2);
        assert_eq!((t.kind2.head, t.kind2.tail, t.kind2.count), (None, None, 0));
    }

    #[test]
    fn rewinds() {
        let mut ts = [TrackRewind { time: 0.5, weight: 2.0, rate: 3.0, cursor: 7, key: 9, ..Default::default() }];
        let mut got = vec![];
        rewind_kind2(&mut ts, |i, f| got.push((i, f)));
        assert_eq!(got, vec![(0, 30.0)]);
        assert_eq!((ts[0].key, ts[0].cursor, ts[0].time_88, ts[0].scaled_8c), (0, -1, 0.5, 6.0));
        rewind_kind1(&mut ts, |_, f| assert_eq!(f, 30.0));
    }

    #[test]
    fn name_loaders() {
        let mut tried = vec![];
        load_motion_name("abc", |n, e, k| {
            tried.push(format!("{n}{e}:{k}"));
            false
        });
        assert_eq!(tried, ["0abc.mot:4", "abc.mot:4", "abc_anim.hkx:4"]);
        tried.clear();
        load_seq_name("ab", |n, e, _| {
            tried.push(format!("{n}{e}"));
            true
        });
        assert_eq!(tried, ["ab_seq.bxm"]);
        tried.clear();
        load_seq_name("abcde", |n, e, _| {
            tried.push(format!("{n}{e}"));
            true
        });
        assert_eq!(tried, ["0abcde_seq.bxm"]);
    }

    #[derive(Default)]
    struct N {
        ty: u32,
        parent: bool,
        rate: f32,
        flags: u32,
        finished: bool,
        stopped: Option<f32>,
        b140: u8,
    }
    impl OwnerNode for N {
        fn is_type(&self, tag: u32) -> bool { self.ty == tag }
        fn call_14(&mut self, _: u32, _: u32) {}
        fn stop(&mut self, f: f32, _: u32) { self.stopped = Some(f) }
        fn finished(&self) -> bool { self.finished }
        fn set_2c(&mut self, v: f32) { self.rate = v }
        fn set_30(&mut self, _: f32) {}
        fn get_34(&self) -> f32 { 4.0 }
        fn get_3c(&self) -> f32 { 5.0 }
        fn call_54(&mut self, _: u32, _: u32) {}
        fn has_parent(&self) -> bool { self.parent }
        fn set_70(&mut self, v: f32) { self.rate = v }
        fn set_68(&mut self, _: f32) {}
        fn flags(&self) -> u32 { self.flags }
        fn value_78(&self) -> f32 { 0.25 }
        fn name(&self) -> &str { "n" }
        fn set_9c(&mut self, _: u32, _: u32, _: u32) {}
        fn set_140(&mut self, v: u8) { self.b140 = v }
    }

    #[test]
    fn handle_api() {
        let mut h = Handles::new(vec![N { finished: true, flags: 0x10, ..Default::default() }, N { parent: true, ty: TYPE_9448, ..Default::default() }]);
        h.local[0] = Some(0);
        h.table = vec![(0, None), (0x0000_0100, Some(1))];
        assert!(h.is_done(0));
        h.nodes[0].finished = false;
        assert!(!h.is_done(0));
        h.nodes[0].finished = true;
        assert!(h.is_done(5));
        assert!(h.has_flags(0, 0x10));
        assert!(h.set_70(0, 2.0));
        assert!(!h.set_70(0x0000_0100, 2.0));
        assert_eq!(h.warns, vec![Warn(0x016C_CD98)]);
        h.set_140(0x0000_0100, 7);
        assert_eq!(h.nodes[1].b140, 7);
        h.set_140(0, 1);
        assert_eq!(h.warns.last(), Some(&Warn(0x016C_DD88)));
        assert_eq!(h.seq_node(3, true), None);
        assert_eq!(h.warns.last(), Some(&Warn(0x016C_DE28)));
        let f = h.stop(0.0, 0, 0);
        assert_eq!(f, StopFollowUp { destroy: Some(0), local_cleanup: true });
        assert_eq!(h.get_34(u32::MAX), -1.0);
        h.root = Some(0);
        h.set_2c(u32::MAX, 9.0);
        assert_eq!(h.nodes[0].rate, 9.0);
    }

    #[test]
    fn spawn() {
        let mut destroyed = 0;
        let mut started = 0;
        let r = spawn_node(true, -1, SpawnSteps {
            create: || Some(5i32),
            setup: |_: &mut i32| true,
            handle_of: |n: &i32| *n + 0x100,
            bind: |_, _: &mut i32| true,
            commit: |_| started += 1,
            destroy: |_| destroyed += 1,
            _n: std::marker::PhantomData,
        });
        assert_eq!((r, started, destroyed), (0x105, 1, 0));
        let r = spawn_node(true, 3, SpawnSteps {
            create: || Some(5i32),
            setup: |_: &mut i32| true,
            handle_of: |n: &i32| *n,
            bind: |_, _: &mut i32| false,
            commit: |_| started += 1,
            destroy: |_| destroyed += 1,
            _n: std::marker::PhantomData,
        });
        assert_eq!((r, started, destroyed), (-1, 1, 1));
    }

    /// Linear root track: pos = (frame, 0, 2*frame), rot y = frame/100.
    struct Lin {
        f: f32,
    }
    impl RootSampler for Lin {
        fn root_key(&self) -> i32 { 0 }
        fn reset(&mut self, _: i32) {}
        fn seek(&mut self, f: f32) { self.f = f }
        fn pos(&mut self) -> [f32; 4] { [self.f, 0.0, 2.0 * self.f, 1.0] }
        fn rot(&mut self) -> [f32; 4] { [0.0, self.f / 100.0, 0.0, 0.0] }
        fn scale(&mut self) -> [f32; 4] { [1.0; 4] }
        fn first(&mut self) -> ([f32; 4], [f32; 4]) { ([0.0; 4], [0.0; 4]) }
        fn last(&mut self) -> ([f32; 4], [f32; 4]) { ([60.0, 0.0, 120.0, 1.0], [0.0, 0.6, 0.0, 0.0]) }
    }

    #[test]
    fn root_delta_basic() {
        let st = RootState { rate: 1.0, time: 1.0, prev_time: 0.5, weight: 1.0, ..Default::default() };
        let mut out = [0.0; 13];
        root_delta(&st, &mut Lin { f: 0.0 }, &mut out);
        // start yaw 0.3 -> rotated by -0.3 about Y.
        let (s, c) = (-0.3f32).sin_cos();
        let (x, z) = (30.0f32, 60.0f32);
        assert!((out[0] - (x * c + z * s)).abs() < 1e-3);
        assert!((out[2] - (-x * s + z * c)).abs() < 1e-3);
        assert!((out[5] - 0.3).abs() < 1e-6);
        assert_eq!(out[12], 1.0);
    }

    #[test]
    fn root_delta_wraps_loops() {
        // No previous time: loop wrap from time 2.5s, loop start 0, len 1.
        let st = RootState { mflags: MF_LOOP, time: 2.5, prev_time: -1.0, loop_len: 1.0, weight: 0.5, ..Default::default() };
        assert_eq!(start_time(&st), (Some(0.5), -2));
        let mut out = [0.0; 13];
        root_delta(&RootState { mflags: MF_NO_ROOT, ..st }, &mut Lin { f: 0.0 }, &mut out);
        assert_eq!(out[0], 0.0);
    }

    #[test]
    fn root_poses_and_pose() {
        let mut st = RootState { rate: 2.0, prev_rate: -1.0, time: 1.0, prev_time: 0.0, weight: 1.0, mflags: MF_KEEP_X, model_scale: Some(2.0), ..Default::default() };
        let (mut cur, mut start) = ([0.0; 13], [0.0; 13]);
        assert!(root_poses(&mut st, &mut Lin { f: 0.0 }, &mut cur, &mut start));
        assert_eq!((cur[0], cur[2], start[12], st.prev_rate), (120.0, 240.0, 2.0, 2.0));
        let mut out = [0.0; 13];
        assert!(root_pose(&st, &mut Lin { f: 0.0 }, &mut out));
        assert_eq!(out[0], 60.0);
    }

    #[test]
    fn euler_order() {
        let v = rotate_euler_xyz([1.0, 0.0, 0.0], [0.0, 0.0, std::f32::consts::FRAC_PI_2]);
        assert!((v[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn slot_value_and_flags() {
        let mut slots: [Option<(u32, Option<f32>)>; 24] = [None; 24];
        slots[2] = Some((0x1000, Some(3.0)));
        slots[3] = Some((0, Some(4.0)));
        assert_eq!(first_slot_value(&slots, &[-1, 2, 3], |n| n.0, |n| n.1), 4.0);
        assert_eq!(first_slot_value(&slots, &[30], |n| n.0, |n| n.1), 1.0);

        let mut f = 0;
        let mut kinds = vec![];
        switch_flags(&mut f, 0x10, 0x40001, true, |k| kinds.push(k), |_, _| {});
        assert_eq!((f, kinds.clone()), (0x40001, vec![2]));
        switch_flags(&mut f, 0x40000, 0x40000, false, |k| kinds.push(k), |_, _| {});
        assert_eq!((f, kinds), (1, vec![2, 1]));

        let mut recs = vec![(0x8000u32, 1u32), (0, 1), (0x8000, 2)];
        let mut fired = 0;
        fire_and_free(true, &mut recs, 1, |r| *r, |_| fired += 1);
        assert_eq!((fired, recs.len()), (1, 0));
    }
}
