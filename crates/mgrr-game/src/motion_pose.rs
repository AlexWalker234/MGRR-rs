//! Motion runtime pose passes, bone constraints and the motion owner's layer
//! slots (0x00E3B310..0x00E3FF90).
//!
//! Engine calls this range makes that are not ported yet come in as closures
//! or as step callbacks (the `*Step` enums), in the order the exe makes them.
#![allow(dead_code)]

use crate::engine_math::{euler_to_quat, quat_to_euler4};
use crate::motion_node::{select_bone, BonePose, BoneTrack, DirectWrite, QuatOps, BONE_DIRECT, BONE_SKIP_SUB};
use crate::motion_play::{blend_sample, Warn};
use crate::motion_tracks::retarget_translation;
use bevy::prelude::Vec3;

// ---------------------------------------------------------------------------
// Bone constraints
// ---------------------------------------------------------------------------

/// Output bone flag that turns the partial-rotation constraint off.
pub const BONE_NO_CONSTRAINT: u16 = 0x0080;

/// Original: 0x00E3B310 (partial-rotation constraint, id 0x723769E0). The
/// output bone (port 0x0FFEA2D0) takes the input bone's (port 0x1F478D91)
/// rotation scaled by the factor parameter 0x5FEC3F39: the input angles go to a
/// quaternion (0x00DDB590), that is slerped from identity by the factor
/// (D3DXQuaternionSlerp, passed in) and goes back to angles in order 5
/// (0x00DDD760). A missing bone (port < 0 or no bone) is `None`; bone lookup
/// 0x00A12210 is the caller's.
pub fn partial_rot_constraint(
    out: Option<&mut BonePose>,
    input: Option<&BonePose>,
    factor: f32,
    slerp: impl FnOnce([f32; 4], [f32; 4], f32) -> [f32; 4],
) {
    let Some(out) = out else { return };
    if out.flags & BONE_NO_CONSTRAINT != 0 {
        return;
    }
    let Some(inp) = input else { return };
    let q = euler_to_quat(Vec3::new(inp.rot[0], inp.rot[1], inp.rot[2]));
    let s = slerp([0.0, 0.0, 0.0, 1.0], q, factor);
    out.rot = quat_to_euler4(s, 5);
}

/// Constraint kinds by their id in the constraint table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    /// 0x5B25272E -> 0x00E3B160.
    B160,
    /// 0x00A94FEE -> 0x00E3AC00.
    AC00,
    /// 0x39156520 -> 0x00E3B3F0.
    B3F0,
    /// 0x55B15E68 -> 0x00E3ADE0.
    ADE0,
    /// 0x62E1D6B0 -> 0x00E3BAB0.
    BAB0,
    /// 0x723769E0 -> 0x00E3B310 ([`partial_rot_constraint`]).
    B310,
}

/// The id switch of 0x00E3C3B0.
pub fn constraint_kind(id: u32) -> Option<ConstraintKind> {
    Some(match id {
        0x5B25_272E => ConstraintKind::B160,
        0x00A9_4FEE => ConstraintKind::AC00,
        0x3915_6520 => ConstraintKind::B3F0,
        0x55B1_5E68 => ConstraintKind::ADE0,
        0x62E1_D6B0 => ConstraintKind::BAB0,
        0x7237_69E0 => ConstraintKind::B310,
        _ => return None,
    })
}

/// Unknown constraint id warning (args: owner name at +0x4B0, id).
pub const WARN_CONSTRAINT_ID: Warn = Warn(0x016C_DFF0);

/// Original: 0x00E3C3B0 (run the constraint table). `count` is the table's
/// entry count (0 without a table); `entry(i)` is the id of entry `i`, or
/// `None` when `i` is past the offset table, in which case the exe keeps the
/// previous entry pointer. `run(i, kind)` calls the constraint; unknown ids warn.
pub fn run_constraints(
    count: usize,
    mut entry: impl FnMut(usize) -> Option<u32>,
    mut run: impl FnMut(usize, ConstraintKind),
    mut warn: impl FnMut(Warn, u32),
) {
    let mut cur: Option<u32> = None;
    for i in 0..count {
        if let Some(id) = entry(i) {
            cur = Some(id);
        }
        // DEVIATION: an out-of-range first entry has no previous pointer in
        // the exe (uninitialised); the port skips it.
        let Some(id) = cur else { continue };
        match constraint_kind(id) {
            Some(k) => run(i, k),
            None => warn(WARN_CONSTRAINT_ID, id),
        }
    }
}

// ---------------------------------------------------------------------------
// Pose passes
// ---------------------------------------------------------------------------

/// Pose pass result bits.
pub const POSE_POS: u8 = 1;
pub const POSE_ROT: u8 = 2;
pub const POSE_SCALE: u8 = 4;

/// A motion in a blend list (+0x0C / +0x18 lists, `next` at +4).
pub trait ListMotion: BoneTrack {
    /// +0x44.
    fn weight(&self) -> f32;
    /// +0x78.
    fn rate(&self) -> f32;
    /// 0x00E25A20 (fade-out amount; 0 in modes 0 and 3).
    fn fade(&self) -> f32;
    /// Bit 19 of (+0x10)->+0x64: components are stored as separate tracks.
    fn split(&self) -> bool;
    /// Remap then 0x00E23960: seek the bone's component track `comp`.
    fn comp(&mut self, bone: i32, comp: u32) -> bool;
}

fn lerp4(a: &mut [f32; 4], b: [f32; 4], k: f32) {
    for i in 0..4 {
        a[i] += k * (b[i] - a[i]);
    }
}

struct Acc {
    pos: [f32; 4],
    rot: [f32; 4],
    scale: [f32; 4],
    pos_sum: f32,
    rot_sum: f32,
    sc_sum: f32,
    pos_fade: f32,
    rot_fade: f32,
    sc_fade: f32,
}

fn accumulate<T: ListMotion, Q: QuatOps>(
    list: &mut [T],
    idx: i32,
    scaled: bool,
    bind: &mut impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) -> Acc {
    let mut a = Acc {
        pos: [0.0; 4],
        rot: [0.0; 4],
        scale: [1.0, 1.0, 1.0, 0.0],
        pos_sum: 0.0,
        rot_sum: 0.0,
        sc_sum: 0.0,
        pos_fade: 0.0,
        rot_fade: 0.0,
        sc_fade: 0.0,
    };
    let mut def = [0.0f32; 4];
    for m in list.iter_mut() {
        let w = if scaled { m.rate() * m.weight() } else { m.weight() };
        if w == 0.0 || !m.has_bone(idx) || !select_bone(m, idx) {
            continue;
        }
        let split = m.split();
        let fade = if scaled { 0.0 } else { m.fade() };
        if !split || m.comp(idx, 0) {
            if a.pos_sum == 0.0 {
                def = bind(idx);
            }
            a.pos_sum += w;
            a.pos_fade += w * fade;
            let s = m.pos(def);
            blend_sample(&mut a.pos, w / a.pos_sum, s);
        }
        if !split || m.comp(idx, 3) {
            a.rot_sum += w;
            a.rot_fade += fade * w;
            let r = m.rot();
            a.rot = q.slerp(a.rot, r, w / a.rot_sum);
        }
        if !split || m.comp(idx, 7) {
            a.sc_sum += w;
            a.sc_fade += w * fade;
            let s = m.scale();
            blend_sample(&mut a.scale, w / a.sc_sum, s);
        }
    }
    a
}

/// Original: 0x00E3C7F0 (blend the +0x0C motion list into one bone). Each
/// motion with weight +0x44 that has the bone adds to running weighted means;
/// the bone then moves toward them by `1 - fade_sum / weight_sum` (bones with
/// [`BONE_DIRECT`] take the means as is). Returns [`POSE_POS`] / [`POSE_ROT`] /
/// [`POSE_SCALE`] for the components written.
pub fn blend_list<T: ListMotion, Q: QuatOps>(
    list: &mut [T],
    bone: &mut BonePose,
    idx: i32,
    mut bind: impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) -> u8 {
    let a = accumulate(list, idx, false, &mut bind, q);
    let mut bits = 0;
    if bone.flags & BONE_DIRECT == 0 {
        if a.pos_sum != 0.0 {
            lerp4(&mut bone.pos, a.pos, 1.0 - a.pos_fade / a.pos_sum);
            bits |= POSE_POS;
        }
        if a.rot_sum != 0.0 {
            bone.rot = q.slerp(bone.rot, a.rot, 1.0 - a.rot_fade / a.rot_sum);
            bits |= POSE_ROT;
        }
        if a.sc_sum != 0.0 {
            lerp4(&mut bone.scale, a.scale, 1.0 - a.sc_fade / a.sc_sum);
            bits |= POSE_SCALE;
        }
    } else {
        if a.pos_sum != 0.0 {
            bone.pos = a.pos;
            bits |= POSE_POS;
        }
        if a.rot_sum != 0.0 {
            bone.rot = a.rot;
            bits |= POSE_ROT;
        }
        if a.sc_sum != 0.0 {
            bone.scale = a.scale;
            bits |= POSE_SCALE;
        }
    }
    bits
}

/// Original: 0x00E3CCD0 (blend the +0x18 overlay list into one bone). Weights
/// are +0x78 * +0x44 with no fade; the bone moves toward the means by the
/// weight sum clamped to 1. There is no [`BONE_DIRECT`] path.
pub fn blend_overlay<T: ListMotion, Q: QuatOps>(
    list: &mut [T],
    bone: &mut BonePose,
    idx: i32,
    mut bind: impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) -> u8 {
    let a = accumulate(list, idx, true, &mut bind, q);
    let mut bits = 0;
    if a.pos_sum > 0.0 {
        lerp4(&mut bone.pos, a.pos, a.pos_sum.min(1.0));
        bits |= POSE_POS;
    }
    if a.rot_sum > 0.0 {
        bone.rot = q.slerp(bone.rot, a.rot, a.rot_sum.min(1.0));
        bits |= POSE_ROT;
    }
    if a.sc_sum > 0.0 {
        lerp4(&mut bone.scale, a.scale, a.sc_sum.min(1.0));
        bits |= POSE_SCALE;
    }
    bits
}

/// Original: 0x00E3D0A0 (write one motion straight into every bone without
/// [`BONE_SKIP_SUB`]).
pub fn write_direct<T: BoneTrack + DirectWrite>(t: &mut T, bones: &mut [BonePose]) {
    for (i, b) in bones.iter_mut().enumerate() {
        if b.flags & BONE_SKIP_SUB != 0 || !select_bone(t, i as i32) {
            continue;
        }
        t.pos_into(&mut b.pos);
        t.rot_into(&mut b.rot);
        t.scale_into(&mut b.scale);
    }
}

/// Original: 0x00E3D170 (blend the single motion into every bone by
/// `1 - fade`, 0x00E25A20, through [`crate::motion_node::blend_bone`]).
pub fn blend_single<T: BoneTrack + DirectWrite, Q: QuatOps>(
    t: &mut T,
    fade: f32,
    bones: &mut [BonePose],
    mut bind: impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) {
    let w = 1.0 - fade;
    for (i, b) in bones.iter_mut().enumerate() {
        if b.flags & BONE_SKIP_SUB != 0 {
            continue;
        }
        crate::motion_node::blend_bone(t, b, i as i32, w, &mut bind, q);
    }
}

/// Original: 0x00E3D1F0 (as [`write_direct`], with the position retargeted
/// by 0x00E23310). `comp0(bone)` is the component-0 seek; when it hits, the
/// sampled position is scaled by the bone's two bind sizes (`sizes(bone)`
/// gives the 0x00A06DE0 / 0x00A06E70 values). Rotation and scale are written
/// whenever the bone was selected.
pub fn write_retargeted<T: BoneTrack + DirectWrite>(
    t: &mut T,
    bones: &mut [BonePose],
    mut comp0: impl FnMut(&mut T, i32) -> bool,
    mut sizes: impl FnMut(i32) -> ([f32; 3], [f32; 3]),
) {
    for (i, b) in bones.iter_mut().enumerate() {
        let idx = i as i32;
        if b.flags & BONE_SKIP_SUB != 0 || !select_bone(t, idx) {
            continue;
        }
        if comp0(t, idx) {
            let mut p = b.pos;
            t.pos_into(&mut p);
            let (size, refs) = sizes(idx);
            let r = retarget_translation([p[0], p[1], p[2]], size, refs);
            b.pos = [r[0], r[1], r[2], p[3]];
        }
        t.rot_into(&mut b.rot);
        t.scale_into(&mut b.scale);
    }
}

/// Original: 0x00E3EBE0 / 0x00E3EC90 (per-bone pose loop). For every bone
/// without [`BONE_SKIP_SUB`]: `base` is 0x00E3C4C0 (EBE0) or [`blend_list`]
/// (EC90); with an overlay list (+0x18) its bits are OR-ed with
/// [`blend_overlay`]'s; with a post hook (+0x24) 0x00E38CD0 gets the bits.
pub fn pose_bones(
    bones: &mut [BonePose],
    overlay: bool,
    post: bool,
    mut base: impl FnMut(usize, &mut BonePose) -> u8,
    mut over: impl FnMut(usize, &mut BonePose) -> u8,
    mut after: impl FnMut(usize, &mut BonePose, u8),
) {
    for (i, b) in bones.iter_mut().enumerate() {
        if b.flags & BONE_SKIP_SUB != 0 {
            continue;
        }
        let mut bits = base(i, b);
        if overlay {
            bits |= over(i, b);
        }
        if post {
            after(i, b, bits);
        }
    }
}

/// Node state read and set by [`update_pose`]: +8 flags and +0x84.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NodeMark {
    pub flags: u32,
    pub f84: u32,
}

/// Node flag: the pose has seen this node.
pub const NODE_POSED: u32 = 2;

/// Engine calls of [`update_pose`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoseStep {
    /// 0x00E34230.
    E34230,
    /// 0x00E34E60.
    E34E60,
    /// 0x00E38970 (bind pose reset).
    BindReset,
    /// 0x00E34DF0.
    E34DF0,
    /// `PTR_018CFBB0[bits]` (mode-1 pose jump table).
    Jump(u32),
    /// 0x00E3EC90.
    BlendPass,
    /// 0x00E3EBE0.
    BasePass,
}

/// Original: 0x00E3EF70 (update the pose). Runs when +0x14 is set. Mode 1
/// takes the bits of 0x00E30000 (`mode1_bits`): bit 0 resets the bind pose,
/// then the jump table runs. Other modes do the blend pass when any +0x0C node
/// is new (no [`NODE_POSED`]) or has +0x84 set, else the base pass. Every node
/// of the three lists is then marked [`NODE_POSED`].
pub fn update_pose(
    active: bool,
    mode: u32,
    lists: [&mut [NodeMark]; 3],
    mode1_bits: impl FnOnce() -> u32,
    mut step: impl FnMut(PoseStep),
) {
    if !active {
        return;
    }
    step(PoseStep::E34230);
    step(PoseStep::E34E60);
    if mode == 1 {
        let bits = mode1_bits();
        if bits & 1 != 0 {
            step(PoseStep::BindReset);
        }
        step(PoseStep::E34DF0);
        step(PoseStep::Jump(bits));
    } else if lists[0].iter().any(|n| n.flags & NODE_POSED == 0 || n.f84 != 0) {
        step(PoseStep::BindReset);
        step(PoseStep::E34DF0);
        step(PoseStep::BlendPass);
    } else {
        step(PoseStep::E34DF0);
        step(PoseStep::BasePass);
    }
    for l in lists {
        for n in l.iter_mut() {
            n.flags |= NODE_POSED;
        }
    }
}

// ---------------------------------------------------------------------------
// Layers
// ---------------------------------------------------------------------------

/// Context block handed to the layer steps (eight words; slots 1 and 2 are
/// floats, 6 and 7 are owner +0x60 / +0x64).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerCtx(pub [u32; 8]);

/// Original: 0x00E3E9D0 (seek the layers): context `{p2, -1.0, -1.0, 0, 0,
/// 0, owner+0x60, owner+0x64}` handed to 0x00E3A9E0 once per layer count.
pub fn seek_layers(count: u32, p2: u32, owner60: u32, owner64: u32, mut seek: impl FnMut(&LayerCtx)) {
    let m1 = (-1.0f32).to_bits();
    let ctx = LayerCtx([p2, m1, m1, 0, 0, 0, owner60, owner64]);
    for _ in 0..count {
        seek(&ctx);
    }
}

/// Layer slot count of the owner.
pub const LAYER_SLOTS: usize = 0x18;
/// Layer header flag that freezes a layer ((+0x20)->+0x64).
pub const LAYER_FROZEN: u32 = 0x1000;

/// Engine calls of [`update_layers`], in order.
pub const LAYER_STEPS: [u32; 6] = [0x00E3_A7F0, 0x00E2_E010, 0x00E2_DCC0, 0x00E2_DAA0, 0x00E2_E1C0, 0x00E3_38F0];

/// Original: 0x00E3ED40 (step the active layers). With layers, the context is
/// `{p2..p7, owner+0x60, owner+0x64}`; each listed layer whose header lacks
/// [`LAYER_FROZEN`] gets the [`LAYER_STEPS`] calls. `header(idx)` is the
/// layer's header flags, `None` for an empty slot.
pub fn update_layers(
    idxs: &[i32],
    args: [u32; 6],
    owner60: u32,
    owner64: u32,
    mut header: impl FnMut(usize) -> Option<u32>,
    mut step: impl FnMut(usize, u32, &LayerCtx),
) {
    if idxs.is_empty() {
        return;
    }
    let ctx = LayerCtx([args[0], args[1], args[2], args[3], args[4], args[5], owner60, owner64]);
    for &i in idxs {
        // DEVIATION: the exe reads the header of a null layer (index outside
        // 0..0x18 or an empty slot) and crashes; the port skips it.
        if i < 0 || i as usize >= LAYER_SLOTS {
            continue;
        }
        let Some(flags) = header(i as usize) else { continue };
        if flags & LAYER_FROZEN != 0 {
            continue;
        }
        for s in LAYER_STEPS {
            step(i as usize, s, &ctx);
        }
    }
}

/// Original: 0x00E3F1E0 (step the owner's layers with its play fields):
/// [`update_layers`] with `{p2, +0xFC, +0x100, +0x108, +0x114, +0xF4 & 0x20}`.
pub fn update_owner_layers(
    idxs: &[i32],
    p2: u32,
    fields: [u32; 4],
    f4: u32,
    owner60: u32,
    owner64: u32,
    header: impl FnMut(usize) -> Option<u32>,
    step: impl FnMut(usize, u32, &LayerCtx),
) {
    let args = [p2, fields[0], fields[1], fields[2], fields[3], f4 & 0x20];
    update_layers(idxs, args, owner60, owner64, header, step);
}

/// Load fields a motion layer resets.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LayerLoad {
    pub f18: u32,
    pub f1c: u32,
    pub f20: u32,
    pub f38: u32,
    pub f3c: u32,
    pub f40: u32,
    pub f54: u32,
    pub f58: u32,
}

/// Original: 0x00E3EAC0 (bind the frame data, 0x00E45E70 = `bind`, and zero
/// +0x38 / +0x3C / +0x40 on success).
pub fn bind_frames(l: &mut LayerLoad, bind: impl FnOnce() -> bool) -> bool {
    if !bind() {
        return false;
    }
    l.f38 = 0;
    l.f3c = 0;
    l.f40 = 0;
    true
}

/// Engine calls of [`load_layer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadStep {
    E456F0,
    E457C0,
    E45890,
    E45960,
    /// 0x00E45E70 inside [`bind_frames`].
    E45E70,
    E45A30,
    E45B00,
}

/// Original: 0x00E3EAF0 (load a layer from parsed data). The chain stops at
/// the first failing step; +0x18 takes `p4` after the first step.
pub fn load_layer(l: &mut LayerLoad, p4: u32, mut step: impl FnMut(LoadStep) -> bool) -> bool {
    if !step(LoadStep::E456F0) {
        return false;
    }
    l.f18 = p4;
    l.f1c = 0;
    l.f20 = 0;
    if !step(LoadStep::E457C0) || !step(LoadStep::E45890) {
        return false;
    }
    l.f54 = 0;
    l.f58 = 0;
    if !step(LoadStep::E45960) || !bind_frames(l, || step(LoadStep::E45E70)) {
        return false;
    }
    step(LoadStep::E45A30) && step(LoadStep::E45B00)
}

/// Original: 0x00E3EE30 (load a named layer). Fails for no data or an empty
/// name. The cXmlBinary is parsed (0x00E05360 + 0x00E062B0 = `parse`); on
/// success the name (0x20 buffer) and +0x20 = `p4` are stored and the layer
/// loads (`load` = [`load_layer`] on the parsed root). The cleanup
/// 0x00E04180 always runs.
pub fn load_named(
    data: bool,
    name: Option<&str>,
    out_name: &mut String,
    out_f20: &mut u32,
    p4: u32,
    parse: impl FnOnce() -> bool,
    load: impl FnOnce(u32) -> bool,
    cleanup: impl FnOnce(),
) -> bool {
    let Some(name) = name.filter(|n| data && !n.is_empty()) else { return false };
    if !parse() {
        cleanup();
        return false;
    }
    *out_name = name.chars().take(0x1F).collect();
    *out_f20 = p4;
    let ok = load(p4);
    cleanup();
    ok
}

/// Original: 0x00E3EEE0 (set the play time). A non-negative time seeks the
/// layers (0x00E3E9D0) first; 0x00E2E450 runs; motions whose header flags have
/// neither 0x40000 nor 0x10 clamp a positive time to 0 before 0x00E230E0.
pub fn set_time(
    t: f32,
    header_flags: u32,
    seek: impl FnOnce(f32),
    e2e450: impl FnOnce(f32),
    set: impl FnOnce(f32),
) {
    if t >= 0.0 {
        seek(t);
    }
    e2e450(t);
    let t = if header_flags & 0x0004_0010 == 0 && t > 0.0 { 0.0 } else { t };
    set(t);
}

/// Original: 0x00E3E620 (root tick). With +0x94 bit 0 and a model (+0x9C):
/// `t` = 0x00E22E70, then 0x00E3A560(t), the +0x2A8 listener's vfunc +8(t)
/// when there is one, 0x00E2FC30(t); +0x94 bit 31 is cleared.
pub fn root_tick(
    f94: &mut u32,
    model: bool,
    has_listener: bool,
    time: impl FnOnce() -> f32,
    mut step: impl FnMut(u32, f32),
) {
    if *f94 & 1 == 0 || !model {
        return;
    }
    let t = time();
    step(0x00E3_A560, t);
    if has_listener {
        step(0x02A8, t);
    }
    step(0x00E2_FC30, t);
    *f94 &= 0x7FFF_FFFF;
}

// ---------------------------------------------------------------------------
// Layer slots
// ---------------------------------------------------------------------------

/// The owner's layer slot table plus an active list of up to four slot
/// indices (the struct at owner +0xA8: `[0]` table, `[1]` count, `[2..]`).
#[derive(Debug)]
pub struct LayerSet<T> {
    pub slots: Option<Vec<Option<T>>>,
    pub count: usize,
    pub idx: [i32; 4],
}

impl<T> Default for LayerSet<T> {
    fn default() -> Self {
        Self { slots: None, count: 0, idx: [0; 4] }
    }
}

/// Empty or missing layer name.
pub const WARN_LAYER_NAME: Warn = Warn(0x016C_CD4C);
/// Active-list add without a slot table.
pub const WARN_NO_SLOTS: Warn = Warn(0x016C_E268);
/// Active list full (arg 4).
pub const WARN_LIST_FULL: Warn = Warn(0x016C_E200);

/// Original: 0x00E3F490 (create a layer): allocate (0x00DD2BC0 + zero
/// 0x10C bytes + 0x00E46170 + 0x00E38260 = `alloc`), then load it
/// (0x00E3EE30); a failed load destroys it.
pub fn create_layer<T>(alloc: impl FnOnce() -> Option<T>, load: impl FnOnce(&mut T) -> bool, destroy: impl FnOnce(T)) -> Option<T> {
    let mut p = alloc()?;
    if load(&mut p) {
        Some(p)
    } else {
        destroy(p);
        None
    }
}

impl<T> LayerSet<T> {
    /// Original: 0x00E3F3B0 (destroy the active layers). Each listed slot
    /// that holds a layer is destroyed (byte 0 / +0x20 zeroed, 0x00E38390,
    /// 0x00E46040, freed) and emptied; the list count drops to 0.
    pub fn clear_active(&mut self, mut destroy: impl FnMut(T)) {
        let Some(slots) = self.slots.as_mut() else { return };
        for &i in &self.idx[..self.count] {
            if let Some(s) = usize::try_from(i).ok().and_then(|i| slots.get_mut(i)) {
                if let Some(l) = s.take() {
                    destroy(l);
                }
            }
        }
        self.count = 0;
    }

    /// Original: 0x00E3F520 (destroy every slot).
    pub fn clear_all(slots: &mut [Option<T>], mut destroy: impl FnMut(T)) {
        for s in slots.iter_mut().take(LAYER_SLOTS) {
            if let Some(l) = s.take() {
                destroy(l);
            }
        }
    }

    /// Original: 0x00E3F570 (create a layer in the first free slot). Returns
    /// the slot index, -1 for a bad name, a full table or a failed create.
    pub fn add_slot(slots: &mut [Option<T>], name: Option<&str>, create: impl FnOnce() -> Option<T>, warn: &mut impl FnMut(Warn)) -> i32 {
        if name.map_or(true, |n| n.is_empty()) {
            warn(WARN_LAYER_NAME);
            return -1;
        }
        let Some(i) = slots.iter().take(LAYER_SLOTS).position(|s| s.is_none()) else { return -1 };
        match create() {
            Some(l) => {
                slots[i] = Some(l);
                i as i32
            }
            None => -1,
        }
    }

    /// Original: 0x00E3F7F0 (create a layer and append it to the active
    /// list). Returns its list position, or -1.
    pub fn add_active(&mut self, name: Option<&str>, create: impl FnOnce() -> Option<T>, mut warn: impl FnMut(Warn, u32)) -> i32 {
        let Some(slots) = self.slots.as_mut() else {
            warn(WARN_NO_SLOTS, 0);
            return -1;
        };
        if self.count > 3 {
            warn(WARN_LIST_FULL, 4);
            return -1;
        }
        let i = Self::add_slot(slots, name, create, &mut |w| warn(w, 0));
        if i == -1 {
            return -1;
        }
        self.idx[self.count] = i;
        self.count += 1;
        (self.count - 1) as i32
    }

    /// Original: 0x00E3FA90 (add a layer if its motion file checks out,
    /// 0x00E36C20(p3, 1) = `check`).
    pub fn add_checked(&mut self, check: impl FnOnce() -> bool, name: Option<&str>, create: impl FnOnce() -> Option<T>, warn: impl FnMut(Warn, u32)) -> i32 {
        if !check() {
            return -1;
        }
        self.add_active(name, create, warn)
    }
}

/// Original: 0x00E3FAC0 (stop layers). With +0xB0 bit 0, 0x00E34D10 gets
/// the stop mode from the motion header flags (`m` = (+0xB8)->+0x64): 2 for
/// 0x10, else bit 18; the bit is cleared. Then 0x00E3F3B0 and 0x00E38620.
pub fn stop_layers(fb0: &mut u32, m: u32, stop: impl FnOnce(u32), clear: impl FnOnce(), reap: impl FnOnce()) {
    if *fb0 & 1 != 0 {
        let arg = if m & 0x10 != 0 { 2 } else { (m >> 18) & 1 };
        stop(arg);
        *fb0 &= !1;
    }
    clear();
    reap();
}

/// Missing companion motion for a layer suffix.
pub const WARN_SUFFIX_CHECK: Warn = Warn(0x016C_DDD8);
/// No node for a layer suffix.
pub const WARN_SUFFIX_NODE: Warn = Warn(0x016C_DE28);

/// Original: 0x00E3FC50 (attach the suffix layers). For each suffix of the
/// four-entry table at 0x01885E40, `name + suffix` (0x20 buffer) names a
/// motion (0x00E356A0 = `find`); the first missing one ends the loop. When
/// the owner is ready (0x00E26E90) and handle `h` resolves to a node (`node`),
/// the node's check (vfunc 0 with 0x01DD9450, 0x00DD6D80 = `check`) gates the
/// layer add (0x00E3F7F0 = `add`).
pub fn attach_suffix_layers<M, N: Copy>(
    name: &str,
    suffixes: &[&str],
    h: i32,
    mut find: impl FnMut(&str) -> Option<M>,
    mut ready: impl FnMut() -> bool,
    mut node: impl FnMut(i32) -> Option<N>,
    mut check: impl FnMut(N) -> bool,
    mut add: impl FnMut(M, &str, N),
    mut warn: impl FnMut(Warn),
) {
    for sfx in suffixes.iter().take(4) {
        let mut buf: String = name.chars().take(0x1F).collect();
        buf.push_str(sfx);
        let Some(m) = find(&buf) else { break };
        if !ready() {
            continue;
        }
        match if h != -1 { node(h) } else { None } {
            Some(n) if check(n) => add(m, &buf, n),
            Some(_) => warn(WARN_SUFFIX_CHECK),
            None => warn(WARN_SUFFIX_NODE),
        }
    }
}

/// Play flag forced while the owner holds +0x90 bit 1.
pub const PLAY_FORCED: u32 = 0x0010_0000;
/// Play flag that skips the suffix layers.
pub const PLAY_NO_LAYERS: u32 = 0x400;
/// Play with no motion (args: owner name, motion id).
pub const WARN_PLAY_NONE: Warn = Warn(0x016C_E2C8);
/// Blend play with no motion.
pub const WARN_BLEND_NONE: Warn = Warn(0x016C_E318);

fn play_common(
    ready: bool,
    motion: bool,
    f90: u32,
    mut flags: u32,
    start: impl FnOnce(u32) -> i32,
    layers: impl FnOnce(i32),
    warn: impl FnOnce(),
) {
    if !ready {
        return;
    }
    if !motion {
        warn();
        return;
    }
    if f90 & 2 != 0 {
        flags |= PLAY_FORCED;
    }
    let h = start(flags);
    if flags & PLAY_NO_LAYERS == 0 {
        layers(h);
    }
}

/// Original: 0x00E3FD90 (play a motion). Runs when ready (0x00E26E90). With
/// a motion, `start(flags)` is 0x00E3E690 and a play without
/// [`PLAY_NO_LAYERS`] attaches the suffix layers (0x00E3FC50) to the new
/// handle; without one it warns [`WARN_PLAY_NONE`] (owner name from +0x4B0
/// or the default string at 0x016CE30C).
pub fn play(ready: bool, motion: bool, f90: u32, flags: u32, start: impl FnOnce(u32) -> i32, layers: impl FnOnce(i32), warn: impl FnOnce(Warn)) {
    play_common(ready, motion, f90, flags, start, layers, || warn(WARN_PLAY_NONE));
}

/// Original: 0x00E3FEA0 (blend-play a motion): as [`play`] with 0x00E3E820.
pub fn play_blend(ready: bool, motion: bool, f90: u32, flags: u32, start: impl FnOnce(u32) -> i32, layers: impl FnOnce(i32), warn: impl FnOnce(Warn)) {
    play_common(ready, motion, f90, flags, start, layers, || warn(WARN_BLEND_NONE));
}

/// Original: 0x00E3FF90 (play by id): the id resolves through 0x00E355E0
/// (`lookup`), the forced flag is applied, then [`play`].
pub fn play_id(
    ready: bool,
    f90: u32,
    mut flags: u32,
    lookup: impl FnOnce() -> bool,
    start: impl FnOnce(u32) -> i32,
    layers: impl FnOnce(i32),
    warn: impl FnOnce(Warn),
) {
    let motion = lookup();
    if f90 & 2 != 0 {
        flags |= PLAY_FORCED;
    }
    play(ready, motion, f90, flags, start, layers, warn);
}

// ---------------------------------------------------------------------------
// Owner setup / teardown
// ---------------------------------------------------------------------------

/// Owner fields set by [`owner_init`] / [`owner_teardown`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnerFields {
    pub f90: u32,
    pub f94: u32,
    pub model: u32,
    pub fa0: u32,
    pub fa4_self: bool,
    pub scale: [f32; 4],
    pub ff0: u32,
    pub fd8: u32,
    pub fdc: u32,
    pub f288: u32,
    pub f28c: u32,
    pub f290: u32,
    pub f294: u32,
    pub f29c: u32,
    pub f2a0: u32,
    pub f334: u32,
    pub f338: u32,
    pub listener: bool,
    pub fa8: bool,
    pub fd4: bool,
}

/// Engine calls of [`owner_teardown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeardownStep {
    /// 0x00E43440, vfunc +4, vfunc 0(1) on the +0x2A8 listener.
    ListenerRelease,
    E35340,
    E35AE0,
    /// 0x00E3F520.
    ClearSlots,
    /// 0x00DD48D0(+0xA8, 0).
    FreeA8,
    /// 0x00A0C7B0 on +0xD4.
    FreeD4,
}

/// Original: 0x00E3F600 (tear the owner down). `listeners` is the global
/// listener count `DAT_01DD93C8`.
pub fn owner_teardown(o: &mut OwnerFields, listeners: &mut i32, mut step: impl FnMut(TeardownStep)) {
    if o.listener {
        step(TeardownStep::ListenerRelease);
        *listeners -= 1;
        o.listener = false;
    }
    step(TeardownStep::E35340);
    o.f29c = 0;
    o.f2a0 = 0;
    o.f28c = 0;
    o.f290 = 0;
    o.f294 = 0;
    step(TeardownStep::E35AE0);
    step(TeardownStep::ClearSlots);
    if o.fa8 {
        step(TeardownStep::FreeA8);
        o.fa8 = false;
    }
    if o.fd4 {
        step(TeardownStep::FreeD4);
        o.fd4 = false;
    }
    o.model = 0;
    o.f94 &= !1;
}

/// Engine calls of [`owner_init`]; the `bool` ones gate the init.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitStep {
    /// 0x00A7C970(model).
    Bind,
    /// 0x00E34180.
    E34180,
    /// 0x00E25E50.
    E25E50,
    /// 0x00E3A4C0.
    E3A4C0,
    /// 0x00E403F0(this + 0x98).
    E403F0,
    /// 0x00E3A400(this + 0x98).
    E3A400,
    /// 0x00A7C740(skeleton + 0x70).
    Skeleton,
}

/// Original: 0x00E3F940 (init the owner for a model). `model` is `p2`;
/// `skel` and `fa0` are the two 0x00A7C800 reads. Any failure tears the owner
/// down ([`owner_teardown`]) and returns false.
pub fn owner_init(
    o: &mut OwnerFields,
    model: u32,
    skel: u32,
    fa0: u32,
    listeners: &mut i32,
    mut step: impl FnMut(InitStep) -> bool,
    teardown: impl FnMut(TeardownStep),
) -> bool {
    let ok = (|| {
        if model == 0 {
            return false;
        }
        step(InitStep::Bind);
        o.f94 = 0;
        o.f90 = 0;
        o.model = model;
        o.fa0 = fa0;
        o.scale = [1.0; 4];
        o.ff0 = 0;
        o.fa4_self = true;
        step(InitStep::E34180);
        o.fd8 = 0;
        o.fdc = 0;
        if !step(InitStep::E25E50) || !step(InitStep::E3A4C0) {
            return false;
        }
        o.f288 = o.fa0;
        if !step(InitStep::E403F0) || !step(InitStep::E3A400) {
            return false;
        }
        if skel != 0 {
            step(InitStep::Skeleton);
        }
        o.f94 = (o.f94 & !1) | 0xE;
        o.f338 = skel;
        o.f334 = 0;
        true
    })();
    if !ok {
        owner_teardown(o, listeners, teardown);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lin;
    impl QuatOps for Lin {
        fn sub_weighted(&mut self, q: [f32; 4], _: [f32; 4], _: f32) -> [f32; 4] { q }
        fn add_weighted(&mut self, q: [f32; 4], _: [f32; 4], _: f32) -> [f32; 4] { q }
        fn slerp(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4] {
            let mut o = q;
            lerp4(&mut o, r, w);
            o
        }
    }

    #[derive(Clone)]
    struct M {
        w: f32,
        rate: f32,
        fade: f32,
        split: bool,
        p: [f32; 4],
        r: [f32; 4],
        s: [f32; 4],
        comps: [bool; 8],
    }
    impl M {
        fn new(w: f32, v: f32) -> Self {
            Self { w, rate: 1.0, fade: 0.0, split: false, p: [v; 4], r: [v; 4], s: [v; 4], comps: [true; 8] }
        }
    }
    impl BoneTrack for M {
        fn has_bone(&self, _: i32) -> bool { true }
        fn remaps(&self) -> bool { false }
        fn reset_cursor(&mut self) {}
        fn remap(&mut self, b: i32) -> i32 { b }
        fn seek(&mut self, _: i32) -> bool { true }
        fn pos(&mut self, _: [f32; 4]) -> [f32; 4] { self.p }
        fn rot(&mut self) -> [f32; 4] { self.r }
        fn scale(&mut self) -> [f32; 4] { self.s }
        fn euler_rot(&self) -> bool { false }
    }
    impl DirectWrite for M {
        fn pos_into(&mut self, p: &mut [f32; 4]) { *p = self.p; }
        fn rot_into(&mut self, r: &mut [f32; 4]) { *r = self.r; }
        fn scale_into(&mut self, s: &mut [f32; 4]) { *s = self.s; }
    }
    impl ListMotion for M {
        fn weight(&self) -> f32 { self.w }
        fn rate(&self) -> f32 { self.rate }
        fn fade(&self) -> f32 { self.fade }
        fn split(&self) -> bool { self.split }
        fn comp(&mut self, _: i32, c: u32) -> bool { self.comps[c as usize] }
    }

    #[test]
    fn partial_rot_scales_from_identity() {
        let input = BonePose { rot: [0.0, 0.6, 0.0, 1.0], ..Default::default() };
        let mut out = BonePose::default();
        let mut f_seen = 0.0;
        partial_rot_constraint(Some(&mut out), Some(&input), 0.5, |a, b, f| {
            assert_eq!(a, [0.0, 0.0, 0.0, 1.0]);
            f_seen = f;
            b
        });
        assert_eq!(f_seen, 0.5);
        // 0x00DDB590 and 0x00DDD760 use opposite handedness, so the angle comes back negated.
        assert!((out.rot[1].abs() - 0.6).abs() < 1e-4, "{:?}", out.rot);
        let mut off = BonePose { flags: BONE_NO_CONSTRAINT, ..Default::default() };
        partial_rot_constraint(Some(&mut off), Some(&input), 1.0, |_, b, _| b);
        assert_eq!(off.rot, [0.0; 4]);
    }

    #[test]
    fn constraints_dispatch_and_warn() {
        let ids = [Some(0x7237_69E0), None, Some(0xDEAD)];
        let mut ran = vec![];
        let mut warns = vec![];
        run_constraints(3, |i| ids[i], |i, k| ran.push((i, k)), |w, id| warns.push((w, id)));
        assert_eq!(ran, vec![(0, ConstraintKind::B310), (1, ConstraintKind::B310)]);
        assert_eq!(warns, vec![(WARN_CONSTRAINT_ID, 0xDEAD)]);
    }

    #[test]
    fn list_blend_weighted_mean_and_fade() {
        let mut l = vec![M::new(1.0, 2.0), M::new(1.0, 4.0)];
        let mut b = BonePose::default();
        let bits = blend_list(&mut l, &mut b, 0, |_| [0.0; 4], &mut Lin);
        assert_eq!(bits, POSE_POS | POSE_ROT | POSE_SCALE);
        assert_eq!(b.pos, [3.0; 4]);
        l[0].fade = 1.0;
        l[1].fade = 1.0;
        let mut b = BonePose::default();
        blend_list(&mut l, &mut b, 0, |_| [0.0; 4], &mut Lin);
        assert_eq!(b.pos, [0.0; 4]);
        let mut d = BonePose { flags: BONE_DIRECT, ..Default::default() };
        l[0].split = true;
        l[0].comps[3] = false;
        l[1].w = 0.0;
        assert_eq!(blend_list(&mut l, &mut d, 0, |_| [0.0; 4], &mut Lin), POSE_POS | POSE_SCALE);
        assert_eq!(d.pos, [2.0; 4]);
    }

    #[test]
    fn overlay_clamps_sum() {
        let mut l = vec![M::new(0.5, 4.0)];
        let mut b = BonePose::default();
        blend_overlay(&mut l, &mut b, 0, |_| [0.0; 4], &mut Lin);
        assert_eq!(b.pos, [2.0; 4]);
        l[0].rate = 4.0;
        let mut b = BonePose::default();
        blend_overlay(&mut l, &mut b, 0, |_| [0.0; 4], &mut Lin);
        assert_eq!(b.pos, [4.0; 4]);
    }

    #[test]
    fn direct_and_retarget_skip_flagged() {
        let mut m = M::new(1.0, 2.0);
        let mut bones = vec![BonePose::default(), BonePose { flags: BONE_SKIP_SUB, ..Default::default() }];
        write_direct(&mut m, &mut bones);
        assert_eq!(bones[0].rot, [2.0; 4]);
        assert_eq!(bones[1].rot, [0.0; 4]);
        let mut bones = vec![BonePose::default()];
        write_retargeted(&mut m, &mut bones, |_, _| true, |_| ([2.0; 3], [1.0; 3]));
        assert_eq!(bones[0].pos, [4.0, 4.0, 4.0, 2.0]);
    }

    #[test]
    fn pose_update_paths_and_marks() {
        let mut a = [NodeMark { flags: NODE_POSED, f84: 0 }];
        let mut b = [NodeMark::default()];
        let mut c: [NodeMark; 0] = [];
        let mut log = vec![];
        update_pose(true, 0, [&mut a, &mut b, &mut c], || 0, |s| log.push(s));
        assert_eq!(log.last(), Some(&PoseStep::BasePass));
        assert_eq!(b[0].flags, NODE_POSED);
        a[0].f84 = 1;
        log.clear();
        update_pose(true, 0, [&mut a, &mut b, &mut c], || 0, |s| log.push(s));
        assert_eq!(log[2..], [PoseStep::BindReset, PoseStep::E34DF0, PoseStep::BlendPass]);
        log.clear();
        update_pose(true, 1, [&mut a, &mut b, &mut c], || 3, |s| log.push(s));
        assert_eq!(log[2..], [PoseStep::BindReset, PoseStep::E34DF0, PoseStep::Jump(3)]);
    }

    #[test]
    fn layers_skip_frozen_and_bad() {
        let mut hits = vec![];
        update_layers(&[0, 1, -1, 30, 2], [0; 6], 6, 7, |i| match i { 0 => Some(0), 1 => Some(LAYER_FROZEN), _ => None }, |i, s, c| {
            assert_eq!(c.0[6], 6);
            hits.push((i, s))
        });
        assert_eq!(hits.len(), 6);
        assert!(hits.iter().all(|h| h.0 == 0));
    }

    #[test]
    fn load_chain_stops_and_resets() {
        let mut l = LayerLoad { f38: 9, ..Default::default() };
        assert!(load_layer(&mut l, 5, |_| true));
        assert_eq!((l.f18, l.f38), (5, 0));
        let mut seen = vec![];
        assert!(!load_layer(&mut l, 5, |s| { seen.push(s); s != LoadStep::E45E70 }));
        assert_eq!(seen.last(), Some(&LoadStep::E45E70));
        let (mut n, mut f20, mut cleaned) = (String::new(), 0, 0);
        assert!(!load_named(true, Some(""), &mut n, &mut f20, 1, || true, |_| true, || cleaned += 1));
        assert_eq!(cleaned, 0);
        assert!(load_named(true, Some("pl0010"), &mut n, &mut f20, 3, || true, |_| true, || cleaned += 1));
        assert_eq!((n.as_str(), f20, cleaned), ("pl0010", 3, 1));
    }

    #[test]
    fn set_time_clamps_without_flags() {
        let mut got = None;
        set_time(2.0, 0, |_| {}, |_| {}, |t| got = Some(t));
        assert_eq!(got, Some(0.0));
        set_time(2.0, 0x10, |_| {}, |_| {}, |t| got = Some(t));
        assert_eq!(got, Some(2.0));
    }

    #[test]
    fn slot_table_add_and_clear() {
        let mut s: LayerSet<u32> = LayerSet::default();
        let mut w = vec![];
        assert_eq!(s.add_active(Some("a"), || Some(1), |x, _| w.push(x)), -1);
        assert_eq!(w, vec![WARN_NO_SLOTS]);
        s.slots = Some((0..LAYER_SLOTS).map(|_| None).collect());
        for k in 0..4 {
            assert_eq!(s.add_active(Some("a"), || Some(k), |_, _| {}), k as i32);
        }
        assert_eq!(s.add_active(Some("a"), || Some(9), |x, a| w.push(if a == 4 { x } else { Warn(0) })), -1);
        assert_eq!(w.last(), Some(&WARN_LIST_FULL));
        let mut gone = vec![];
        s.clear_active(|l| gone.push(l));
        assert_eq!((gone.len(), s.count), (4, 0));
        assert_eq!(create_layer(|| Some(1u32), |_| false, |_| {}), None);
    }

    #[test]
    fn play_forces_flag_and_layers() {
        let (mut fl, mut lay) = (0, None);
        play(true, true, 2, 0, |f| { fl = f; 7 }, |h| lay = Some(h), |_| {});
        assert_eq!((fl, lay), (PLAY_FORCED, Some(7)));
        let mut w = None;
        play_blend(true, false, 0, 0, |_| 0, |_| {}, |x| w = Some(x));
        assert_eq!(w, Some(WARN_BLEND_NONE));
    }

    #[test]
    fn init_failure_tears_down() {
        let mut o = OwnerFields { fd4: true, ..Default::default() };
        let mut n = 1;
        let mut td = vec![];
        assert!(!owner_init(&mut o, 5, 0, 0, &mut n, |s| s != InitStep::E3A4C0, |s| td.push(s)));
        assert!(td.contains(&TeardownStep::FreeD4) && o.model == 0);
        let mut o = OwnerFields::default();
        assert!(owner_init(&mut o, 5, 8, 3, &mut n, |_| true, |_| {}));
        assert_eq!((o.f94, o.f338, o.f288), (0xE, 8, 3));
    }

    #[test]
    fn suffix_layers_stop_at_missing() {
        let mut added = vec![];
        let mut warns = vec![];
        attach_suffix_layers("pl", &["_a", "_b", "_c"], 1, |n| (n != "pl_c").then_some(()), || true, |_| Some(1u8), |_| true, |_, b, _| added.push(b.to_string()), |w| warns.push(w));
        assert_eq!(added, vec!["pl_a", "pl_b"]);
        attach_suffix_layers("pl", &["_a"], -1, |_| Some(()), || true, |_| Some(1u8), |_| true, |_, _, _| {}, |w| warns.push(w));
        assert_eq!(warns, vec![WARN_SUFFIX_NODE]);
    }
}
