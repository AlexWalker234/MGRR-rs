//! Motion runtime helpers (batch 10, "Engine: motion runtime" rows
//! 0x00E26850..). Pure ports: engine services (allocator, hash, motion
//! lookup, logging) are passed in as closures; fields are named by byte
//! offset in the original object.
#![allow(dead_code)]

use bevy::prelude::{Quat, Vec3, Vec4};

use crate::engine_math::wrap3;
use crate::motion_tracks::BlendFader;

// ---------------------------------------------------------------------------
// NodePlay accessors
// ---------------------------------------------------------------------------

/// The parts of a playing motion node these accessors touch.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NodePlay {
    pub flags_b0: u32,
    pub frame_fc: f32,
    pub length_110: f32,
    pub loops_118: i32,
    pub f138: f32,
    pub f13c: f32,
}

impl NodePlay {
    /// Original: 0x00E26850 (NodePlay vtable slot 10: store a pair, set flag 4).
    pub fn set_pair(&mut self, a: f32, b: f32) {
        self.flags_b0 |= 4;
        self.f138 = a;
        self.f13c = b;
    }

    /// Original: 0x00E26870 (current frame).
    pub fn frame(&self) -> f32 {
        self.frame_fc
    }

    /// Original: 0x00E26880 (total elapsed frames including completed loops).
    pub fn total_frame(&self) -> f32 {
        self.loops_118 as f32 * self.length_110 + self.frame_fc
    }

    /// Original: 0x00E268A0 (motion length).
    pub fn length(&self) -> f32 {
        self.length_110
    }
}

/// Original: 0x00E268B0. `count` is the vtable `+0x3C` query; when it is
/// positive the outputs are (count, float field `+0x6C`), else both zero.
pub fn count_and_field(count: impl Fn() -> f32, f6c: f32) -> (f32, f32) {
    if count() > 0.0 {
        (count(), f6c)
    } else {
        (0.0, 0.0)
    }
}

/// Original: 0x00E26920 (empty virtual).
pub fn noop() {}

/// Original: 0x00E269C0. Index of the first occupied slot (16 slots) whose
/// name equals `name`, or -1.
pub fn find_slot_by_name(slots: &[Option<&str>; 16], name: &str) -> i32 {
    for (i, s) in slots.iter().enumerate() {
        if let Some(n) = s {
            if *n == name {
                return i as i32;
            }
        }
    }
    -1
}

// ---------------------------------------------------------------------------
// Quaternion / bone record helpers
// ---------------------------------------------------------------------------

/// Hamilton product (w last, glam layout).
fn ham(a: Vec4, b: Vec4) -> Vec4 {
    Vec4::new(
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    )
}

/// Original: 0x00E26A20. Builds (v, 1), multiplies by `q` and then by the
/// inverse of `q` with D3DX quaternion products (D3DX order is reversed
/// relative to Hamilton), i.e. `q * (v,1) * q^-1`, and keeps xyz: `v`
/// rotated by `q`. (functions.md called this a "relative rotation"; it is
/// a vector rotation.)
pub fn rotate_vec_by_quat(v: Vec3, q: Quat) -> Vec3 {
    let qv = Vec4::new(q.x, q.y, q.z, q.w);
    let n = qv.length_squared();
    let inv = Vec4::new(-q.x / n, -q.y / n, -q.z / n, q.w / n);
    let p = ham(qv, Vec4::new(v.x, v.y, v.z, 1.0));
    let r = ham(p, inv);
    Vec3::new(r.x, r.y, r.z)
}

/// The bone record fields written by 0x00E26D90 / 0x00E26DF0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BoneXform {
    pub f50: [f32; 4],
    pub f70: [f32; 4],
    pub f90: [f32; 4],
    pub flags_94: u32,
}

impl BoneXform {
    /// Original: 0x00E26D90 (`src[0..4]` -> +0x50, `src[4..8]` -> +0x90,
    /// `src[8..12]` -> +0x70).
    pub fn write_full(&mut self, src: &[f32; 12]) {
        self.f70.copy_from_slice(&src[8..12]);
        self.f50.copy_from_slice(&src[0..4]);
        self.f90.copy_from_slice(&src[4..8]);
    }

    /// Original: 0x00E26DF0 (as 0x00E26D90 without +0x70).
    pub fn write_no_70(&mut self, src: &[f32; 12]) {
        self.f50.copy_from_slice(&src[0..4]);
        self.f90.copy_from_slice(&src[4..8]);
    }
}

/// Original: 0x00E26E50 (set/clear bit 1 of +0x94).
pub fn set_flag_94_bit1(flags: &mut u32, on: bool) {
    if on {
        *flags |= 2;
    } else {
        *flags &= !2;
    }
}

/// Which warning 0x00E26E90 emits.
#[derive(Debug, Clone, PartialEq)]
pub enum FlagWarn {
    /// DAT_016CD108 with the owner's name (`+0x4B0` of the owner object).
    Named(String),
    /// DAT_016CD0D4 (owner could not be resolved).
    Anonymous,
}

/// Original: 0x00E26E90. Silent when bit 1 of +0x94 is set; otherwise
/// warns, naming the owner when 0x00A81330/0x00A7C8A0 resolve it.
pub fn check_flag_94(flags: u32, owner_name: impl FnOnce() -> Option<String>) -> Option<FlagWarn> {
    if flags & 2 != 0 {
        return None;
    }
    Some(match owner_name() {
        Some(n) => FlagWarn::Named(n),
        None => FlagWarn::Anonymous,
    })
}

// ---------------------------------------------------------------------------
// Child list broadcast
// ---------------------------------------------------------------------------

/// Original: 0x00E26FA0 / 0x00E26FD0 / 0x00E26FF0. Calls one virtual
/// (`+8(arg)`, `+0xC`, `+0x10`) on every child in the `+8` / `+0x14` list.
pub fn for_each_child<T>(children: &mut [T], mut f: impl FnMut(&mut T)) {
    for c in children.iter_mut() {
        f(c);
    }
}

/// Original: 0x00E27010. Calls `+0x18(a, b)` on every child; true when any
/// returned non-zero.
pub fn any_child<T>(children: &mut [T], mut f: impl FnMut(&mut T) -> bool) -> bool {
    let mut hit = false;
    for c in children.iter_mut() {
        if f(c) {
            hit = true;
        }
    }
    hit
}

// ---------------------------------------------------------------------------
// Motion bank packs
// ---------------------------------------------------------------------------

/// One pack slot (stride 0x20 from +0xC).
#[derive(Debug, Clone, PartialEq)]
pub struct PackSlot {
    pub id_0c: i32,
    pub obj_10: i32,
    pub name_14: String,
    pub data_24: (u32, u32),
}

impl Default for PackSlot {
    fn default() -> Self {
        Self { id_0c: -1, obj_10: -1, name_14: String::new(), data_24: (0, 0) }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MotionBank {
    pub slots: [PackSlot; 4],
}

impl MotionBank {
    fn load_slot(
        slot: &mut PackSlot,
        id: i32,
        obj: i32,
        lookup: &mut impl FnMut(i32) -> Option<(u32, u32)>,
        name_of: &mut impl FnMut(u32) -> String,
    ) -> bool {
        match lookup(id) {
            Some(d) => {
                slot.obj_10 = obj;
                slot.id_0c = id;
                let mut n = name_of(obj as u32 & 0xFF_FFFF);
                n.truncate(15);
                slot.name_14 = n;
                slot.data_24 = d;
                true
            }
            None => false,
        }
    }

    /// Original: 0x00E272B0 (set the main pack). `reset` stands for
    /// 0x00DE3530, `lookup` for 0x009FE6B0, `name_of` for 0x009F8EA0.
    pub fn set_main(
        &mut self,
        id: i32,
        obj: i32,
        reset: impl FnOnce(),
        mut lookup: impl FnMut(i32) -> Option<(u32, u32)>,
        mut name_of: impl FnMut(u32) -> String,
    ) {
        let obj = if obj == -1 { id } else { obj };
        if id == -1 {
            return;
        }
        for s in self.slots.iter_mut() {
            s.id_0c = -1;
        }
        reset();
        Self::load_slot(&mut self.slots[0], id, obj, &mut lookup, &mut name_of);
    }

    /// Original: 0x00E27330 (add a pack in the first free of slots 1..3).
    /// Returns true once a free slot was used, even if the load failed.
    pub fn add(
        &mut self,
        id: i32,
        obj: i32,
        mut lookup: impl FnMut(i32) -> Option<(u32, u32)>,
        mut name_of: impl FnMut(u32) -> String,
    ) -> bool {
        if id == -1 {
            return false;
        }
        let obj = if obj == -1 { self.slots[0].obj_10 } else { obj };
        for s in self.slots[1..].iter_mut() {
            if s.id_0c == -1 {
                Self::load_slot(s, id, obj, &mut lookup, &mut name_of);
                return true;
            }
        }
        false
    }

    /// Original: 0x00E273E0. Per used slot, hashes `<slot>_<name><suffix>`
    /// (0x00E03EA0) and looks it up (0x00DE3E90); first hit wins.
    pub fn find_prefixed<R>(
        &self,
        name: &str,
        suffix: &str,
        hash: impl Fn(&str) -> u32,
        mut find: impl FnMut(u32) -> Option<R>,
    ) -> Option<R> {
        for s in self.slots.iter().filter(|s| s.id_0c != -1) {
            let mut key = format!("{}_{}{}", s.name_14, name, suffix);
            key.truncate(31);
            if let Some(r) = find(hash(&key)) {
                return Some(r);
            }
        }
        None
    }

    /// Original: 0x00E27480. Hashes `<name><suffix>` once and looks it up
    /// once per used slot.
    pub fn find_plain<R>(
        &self,
        name: &str,
        suffix: &str,
        hash: impl Fn(&str) -> u32,
        mut find: impl FnMut(u32) -> Option<R>,
    ) -> Option<R> {
        let h = hash(&format!("{}{}", name, suffix));
        for _ in self.slots.iter().filter(|s| s.id_0c != -1) {
            if let Some(r) = find(h) {
                return Some(r);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Track component readers
// ---------------------------------------------------------------------------

/// One track record header: bone (short) and component (byte +2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackKey {
    pub bone: i16,
    pub comp: u8,
}

fn read_comps(
    recs: &[TrackKey],
    idx: &mut usize,
    bone: i16,
    comps: [u8; 3],
    value: &mut impl FnMut(usize) -> f32,
) -> Vec3 {
    let mut out = [0.0f32; 3];
    for (o, c) in out.iter_mut().zip(comps) {
        if let Some(r) = recs.get(*idx) {
            if r.bone == bone && r.comp == c {
                *o = value(*idx);
                *idx += 1;
            }
        }
    }
    Vec3::from(out)
}

/// Original: 0x00E29510 / 0x00E297E0 (position: components 0..2; the
/// mirror flag `ctx+8 & 1` negates x).
pub fn read_position(
    recs: &[TrackKey],
    idx: &mut usize,
    bone: i16,
    mirror: bool,
    mut value: impl FnMut(usize) -> f32,
) -> Vec3 {
    let mut v = read_comps(recs, idx, bone, [0, 1, 2], &mut value);
    if mirror {
        v.x *= -1.0;
    }
    v
}

/// Original: 0x00E29600 / 0x00E298D0 (rotation: components 3..5, wrapped
/// with 0x00DDBDB0; mirror negates y and z). Euler angles, not a quaternion
/// as functions.md said.
pub fn read_rotation(
    recs: &[TrackKey],
    idx: &mut usize,
    bone: i16,
    mirror: bool,
    mut value: impl FnMut(usize) -> f32,
) -> Vec3 {
    let mut v = wrap3(read_comps(recs, idx, bone, [3, 4, 5], &mut value));
    if mirror {
        v.y = -v.y;
        v.z = -v.z;
    }
    v
}

// ---------------------------------------------------------------------------
// Motion file binding
// ---------------------------------------------------------------------------

/// The header fields 0x00E29E50 reads from a motion file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotHeader {
    pub version_04: u32,
    pub records_off_0c: u32,
    pub count_10: u32,
    pub rate_15: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MotBinding {
    pub file_00: Option<MotHeader>,
    pub rate_04: u8,
    pub bone_08: i32,
    pub records_0c: Option<u32>,
    pub cursors_10: Option<Vec<u32>>,
    pub f14: u32,
    pub f18: u32,
}

impl MotBinding {
    /// Original: 0x00E29E30 (free the cursor buffer).
    pub fn release(&mut self) {
        self.cursors_10 = None;
    }

    /// Original: 0x00E29E50. `alloc_ok` stands in for the 0x00DD29B0 result;
    /// on failure DAT_016CD248 is logged and false is returned.
    pub fn bind(&mut self, file: Option<MotHeader>, alloc_ok: bool) -> bool {
        self.release();
        self.file_00 = file;
        match file {
            None => {
                self.records_0c = None;
                self.f14 = 0;
            }
            Some(h) => {
                self.records_0c = Some(h.records_off_0c);
                self.f14 = 0;
                if !alloc_ok {
                    return false;
                }
                self.cursors_10 = Some(vec![0; h.count_10 as usize]);
                self.rate_04 = if h.version_04 < 0x2011_1109 || h.rate_15 == 0 { 0x3C } else { h.rate_15 };
            }
        }
        self.f18 = 0;
        self.bone_08 = -1;
        true
    }
}

// ---------------------------------------------------------------------------
// Curves
// ---------------------------------------------------------------------------

/// Original: 0x00E24360. Cubic Hermite over a key interval [t0, t1].
pub fn hermite_range(t0: f32, v0: f32, out0: f32, t1: f32, v1: f32, in1: f32, t: f32) -> f32 {
    let s = (t - t0) / (t1 - t0);
    let s2 = s * s;
    let s3 = s2 * s;
    (s3 - s2) * in1 + (s3 - 2.0 * s2 + s) * out0 + (3.0 * s2 - 2.0 * s3) * v1
        + (2.0 * s3 - 3.0 * s2 + 1.0) * v0
}

/// A curve key (16 bytes: t, v, in tangent, out tangent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveKey {
    pub t: f32,
    pub v: f32,
    pub tin: f32,
    pub tout: f32,
}

/// Bound curve set (0x00E2C3E0 fields).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveSet {
    pub curves: Vec<Vec<CurveKey>>,
}

/// Result of 0x00E2C3E0.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveBind {
    Unbound,
    /// Count was zero: DAT_016CD27C logged, file nulled.
    Empty,
    Bound(CurveSet),
}

/// Original: 0x00E2C3E0. Parses the curve file (`+4` count, `+8` offset
/// table, `+0x10` entry table of {u16 key count, i32 key offset at +4}).
pub fn bind_curves(file: Option<&[u8]>) -> CurveBind {
    let Some(b) = file else { return CurveBind::Unbound };
    let rd = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let rf = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let count = rd(4) as usize;
    if count == 0 {
        return CurveBind::Empty;
    }
    let table = rd(0x10) as usize;
    let mut curves = Vec::with_capacity(count);
    for n in 0..count {
        let e = table + n * 8;
        let kc = u16::from_le_bytes([b[e], b[e + 1]]) as usize;
        let ko = rd(e + 4) as usize;
        let keys = (0..kc)
            .map(|i| {
                let k = ko + i * 16;
                CurveKey { t: rf(k), v: rf(k + 4), tin: rf(k + 8), tout: rf(k + 12) }
            })
            .collect();
        curves.push(keys);
    }
    CurveBind::Bound(CurveSet { curves })
}

/// Original: 0x00E2C500 (bind with arg1 only when arg2 is non-zero).
pub fn bind_curves_if(file: Option<&[u8]>, enable: bool) -> CurveBind {
    bind_curves(if enable { file } else { None })
}

impl CurveSet {
    /// Original: 0x00E2C450 (the tail at 0x00E2C4B4 is part of it).
    pub fn sample(&self, n: usize, t: f32) -> f32 {
        let keys = &self.curves[n];
        for (i, k) in keys.iter().enumerate() {
            if t <= k.t {
                if i == 0 {
                    return k.v;
                }
                let p = &keys[i - 1];
                return hermite_range(p.t, p.v, p.tout, k.t, k.v, k.tin, t);
            }
        }
        keys[keys.len() - 1].v
    }
}

// ---------------------------------------------------------------------------
// Expression terms
// ---------------------------------------------------------------------------

/// Which evaluator 0x00E2C540 dispatches a term tag to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TermKind {
    /// Tag 1: 0x00E30D90.
    Tag1,
    /// Tag 3: 0x00E24CD0.
    Tag3,
    /// Tag 4: inline float at +4, cursor advances 8 bytes.
    Const(f32),
    /// Tag 6: 0x00E24E20.
    Tag6,
    /// Tag 8: 0x00E30DE0.
    Tag8,
    /// Anything else: DAT_016CD2A4 logged, value 0.
    Unknown,
}

/// Original: 0x00E2C540 (term tag dispatch).
pub fn classify_term(tag: u8, inline: f32) -> TermKind {
    match tag {
        1 => TermKind::Tag1,
        3 => TermKind::Tag3,
        4 => TermKind::Const(inline),
        6 => TermKind::Tag6,
        8 => TermKind::Tag8,
        _ => TermKind::Unknown,
    }
}

// ---------------------------------------------------------------------------
// Root motion / tree / controller teardown
// ---------------------------------------------------------------------------

/// Original: 0x00E2CE30 (partial). Position delta `cur - prev`, rotation
/// delta `cur - prev`; the position delta is then taken into the previous
/// frame's local space with `to_prev_local` (the 0x00DDC1D0 order-5 matrix
/// of the negated previous rotation + D3DXVec3TransformNormal).
pub fn root_motion_delta(
    sample: Option<((Vec3, Vec3), (Vec3, Vec3))>,
    to_prev_local: impl Fn(Vec3, Vec3) -> Vec3,
) -> (Vec3, Vec3) {
    match sample {
        Some(((cp, cr), (pp, pr))) => {
            let d = to_prev_local(cp - pp, pr);
            (d, cr - pr)
        }
        None => (Vec3::ZERO, Vec3::ZERO),
    }
}

/// A motion tree node (children at +8, siblings at +0x14, name at +0x20).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeNode {
    pub name: String,
    pub children: Vec<TreeNode>,
}

/// Original: 0x00E2CF80 (depth-first find by name).
pub fn tree_find<'a>(node: &'a TreeNode, name: &str) -> Option<&'a TreeNode> {
    if node.name == name {
        return Some(node);
    }
    node.children.iter().find_map(|c| tree_find(c, name))
}

pub const CTRL_LIVE: u32 = 0xABCD_ABCD;
pub const CTRL_DEAD: u32 = 0xDEED_BEEF;

/// What 0x00E2D0E0 does with a state's `+0xAC` magic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MagicAction {
    /// Fade out over 15 frames (0x00EAA6E0).
    Fade15,
    Nothing,
    /// DAT_0163EEF4 warning.
    Warn,
}

/// Original: 0x00E2D0E0 (per-state magic check; the `+0x15C`/`+0x20C`/
/// `+0x430` virtual calls follow it for every state).
pub fn classify_magic(m: u32) -> MagicAction {
    match m {
        CTRL_LIVE => MagicAction::Fade15,
        CTRL_DEAD => MagicAction::Nothing,
        _ => MagicAction::Warn,
    }
}

/// Original: 0x00E2D3C0. Clears every slot holding `p`; returns true if
/// the caller must tear it down (0x00E2CFE0) and free it (0x00DD4920).
pub fn detach_slot<T: PartialEq + Copy>(slots: &mut [Option<T>; 4], p: Option<T>) -> bool {
    for s in slots.iter_mut() {
        if *s == p {
            *s = None;
        }
    }
    p.is_some()
}

/// The fader with the delta at +0x10 stepped by 0x00E2D750.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepFader {
    pub fader: BlendFader,
    pub delta_10: f32,
}

impl StepFader {
    /// Original: 0x00E2D750. Returns true when DAT_016CD140 is logged
    /// (states 1 and 4).
    pub fn step(&mut self, dt: f32) -> bool {
        match self.fader.state {
            0 | 3 | 6 => self.delta_10 = 0.0,
            2 | 5 => self.delta_10 = dt,
            _ => {}
        }
        match self.fader.state {
            1 | 4 => return true,
            2 => self.fader.fade_in_step(dt),
            5 => self.fader.fade_out_step(dt),
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_frame_counts_loops() {
        let n = NodePlay { frame_fc: 5.0, length_110: 30.0, loops_118: 2, ..Default::default() };
        assert_eq!(n.total_frame(), 65.0);
    }

    #[test]
    fn rotate_matches_glam() {
        let q = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.3);
        let v = Vec3::new(1.0, 2.0, 3.0);
        assert!((rotate_vec_by_quat(v, q) - q * v).length() < 1e-5);
    }

    #[test]
    fn slot_name_search() {
        let mut s: [Option<&str>; 16] = [None; 16];
        s[3] = Some("hip");
        assert_eq!(find_slot_by_name(&s, "hip"), 3);
        assert_eq!(find_slot_by_name(&s, "x"), -1);
    }

    #[test]
    fn bank_add_uses_free_slot() {
        let mut b = MotionBank::default();
        b.set_main(0x10, -1, || {}, |_| Some((1, 2)), |o| format!("pl{:04x}", o));
        assert_eq!(b.slots[0].obj_10, 0x10);
        assert!(b.add(0x20, -1, |_| None, |_| String::new()));
        assert_eq!(b.slots[1].id_0c, -1);
        assert!(b.add(0x20, -1, |_| Some((0, 0)), |_| "a".into()));
        assert_eq!(b.slots[1].obj_10, 0x10);
    }

    #[test]
    fn position_skips_missing_components() {
        let recs = [TrackKey { bone: 1, comp: 0 }, TrackKey { bone: 1, comp: 2 }];
        let mut i = 0;
        let v = read_position(&recs, &mut i, 1, true, |k| (k + 1) as f32);
        assert_eq!(v, Vec3::new(-1.0, 0.0, 2.0));
        assert_eq!(i, 2);
    }

    #[test]
    fn bind_rate_by_version() {
        let mut m = MotBinding::default();
        let h = MotHeader { version_04: 0x2011_1109, records_off_0c: 0x20, count_10: 3, rate_15: 30 };
        assert!(m.bind(Some(h), true));
        assert_eq!(m.rate_04, 30);
        assert_eq!(m.cursors_10.as_ref().unwrap().len(), 3);
        let old = MotHeader { version_04: 0x2011_0000, ..h };
        assert!(m.bind(Some(old), true));
        assert_eq!(m.rate_04, 0x3C);
        assert!(!m.bind(Some(h), false));
    }

    #[test]
    fn hermite_endpoints() {
        assert_eq!(hermite_range(0.0, 2.0, 0.0, 10.0, 5.0, 0.0, 0.0), 2.0);
        assert_eq!(hermite_range(0.0, 2.0, 0.0, 10.0, 5.0, 0.0, 10.0), 5.0);
    }

    #[test]
    fn curve_parse_and_sample() {
        let mut b = vec![0u8; 0x60];
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[0x10..0x14].copy_from_slice(&0x18u32.to_le_bytes());
        b[0x18..0x1A].copy_from_slice(&2u16.to_le_bytes());
        b[0x1C..0x20].copy_from_slice(&0x20u32.to_le_bytes());
        for (i, f) in [0.0f32, 1.0, 0.0, 0.0, 10.0, 3.0, 0.0, 0.0].iter().enumerate() {
            b[0x20 + i * 4..0x24 + i * 4].copy_from_slice(&f.to_le_bytes());
        }
        let CurveBind::Bound(c) = bind_curves(Some(&b)) else { panic!() };
        assert_eq!(c.sample(0, -1.0), 1.0);
        assert_eq!(c.sample(0, 99.0), 3.0);
        assert!((c.sample(0, 5.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn tree_find_depth_first() {
        let t = TreeNode {
            name: "root".into(),
            children: vec![TreeNode { name: "a".into(), children: vec![TreeNode { name: "b".into(), children: vec![] }] }],
        };
        assert_eq!(tree_find(&t, "b").unwrap().name, "b");
        assert!(tree_find(&t, "z").is_none());
    }

    #[test]
    fn step_fader_states() {
        let mut f = StepFader { fader: BlendFader { state: 2, weight: 0.0, time: 0.0, end: 2.0 }, delta_10: 0.0 };
        assert!(!f.step(1.0));
        assert_eq!(f.delta_10, 1.0);
        assert!((f.fader.weight - 0.5).abs() < 1e-6);
        f.fader.state = 1;
        assert!(f.step(1.0));
    }
}
