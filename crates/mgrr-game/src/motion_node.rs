//! Motion owner, second half (`0x00E37EF0..0x00E3AB70`): effect events,
//! timed-event firing, owner flag switches, root creation, the bone pose
//! blenders (subtract / add / lerp) and the node step.
//!
//! Engine calls that are not ported yet come in as traits or closures.
#![allow(dead_code)]

use crate::engine_math::{add_angles, sub_angles};
use crate::motion_owner::{root_delta, root_pose, root_poses, RootSampler, RootState};
use crate::motion_play::Warn;
use bevy::prelude::Vec3;

// ---------------------------------------------------------------------------
// Thunks
// ---------------------------------------------------------------------------

/// Original: 0x00E38840 (thunk to 0x00E37190).
pub fn root_delta_thunk<S: RootSampler>(st: &RootState, s: &mut S, out: &mut [f32; 13]) {
    root_delta(st, s, out)
}

/// Original: 0x00E38850 (thunk to 0x00E37790).
pub fn root_poses_thunk<S: RootSampler>(st: &mut RootState, s: &mut S, cur: &mut [f32; 13], start: &mut [f32; 13]) -> bool {
    root_poses(st, s, cur, start)
}

/// Original: 0x00E38860 (thunk to 0x00E37D80).
pub fn root_pose_thunk<S: RootSampler>(st: &RootState, s: &mut S, out: &mut [f32; 13]) -> bool {
    root_pose(st, s, out)
}

// ---------------------------------------------------------------------------
// Effect events (0x00E37EF0)
// ---------------------------------------------------------------------------

/// Pack id that means "no pack".
pub const NO_PACK: i32 = 0xFFF;

/// Hooks for the effect event.
pub trait EffectHooks {
    /// Pack id for kind 0 (0x00E00B40 on the name at +0x10), 2 (0x00E001B0
    /// on +0x10) or 3 (0x00931460 on the caller's arg).
    fn pack(&mut self, kind: i32) -> i32;
    /// Node +0x7C is set (effect slot busy).
    fn busy(&self) -> bool;
    /// Node +0x84 is non-null.
    fn has_effect(&self) -> bool;
    /// 0x00E258F0; stores the result at node +0x84. Returns success.
    fn create_effect(&mut self) -> bool;
    /// Builds the params (0x00E257F0 bone, 0x00E01CA0 init, offset +0x24..+0x2C,
    /// the 0x00DFFB20/0x00E020F0/0x00DFFBA0/0x00DFFB90/0x00DFFBC0 setters) and
    /// starts it with 0x00931400.
    fn start(&mut self, pack: i32);
    fn warn(&mut self, w: Warn);
}

/// Original: 0x00E37EF0 (fire one effect event). `once` is the node record's
/// fired-bit words at +0x1C/+0x20; `ev_flags` is event +8, `kind` event +0xC.
pub fn fire_effect<H: EffectHooks>(once: &mut [u32; 2], index: u32, ev_flags: u32, kind: i32, h: &mut H) {
    let pack = match kind {
        0 | 2 | 3 => {
            let p = h.pack(kind);
            if p == NO_PACK {
                return;
            }
            p
        }
        1 => 0,
        _ => return,
    };
    if ev_flags & 1 != 0 {
        if index < 0x40 {
            let bit = 0x8000_0000u32 >> (index & 31);
            let w = &mut once[(index >> 5) as usize];
            if *w & bit != 0 {
                return;
            }
            *w |= bit;
        } else {
            h.warn(Warn(0x016C_DEF8));
        }
    }
    if h.busy() {
        h.warn(Warn(0x016C_CE48));
        h.warn(Warn(0x016C_DEB8));
        return;
    }
    if !h.has_effect() && !h.create_effect() {
        h.warn(Warn(0x016C_DEB8));
        return;
    }
    h.start(pack);
}

// ---------------------------------------------------------------------------
// Timed event lists (0x00E3A7F0 / 0x00E3A8C0 / 0x00E3A9E0)
// ---------------------------------------------------------------------------

/// Record flag: fires when the node ends.
pub const EV_ON_END: u32 = 0x8000;

/// One 0x30-byte event record: word 0 mask, word 1 key, word 2 flags.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventRec {
    pub mask: u32,
    pub key: u32,
    pub flags: u32,
}

/// Original: 0x00E3A7F0. When the list is live (+0x14), fires every non-end
/// record whose mask meets `mask` and whose key passes the window test
/// (0x00E25F70 with args 1..5).
pub fn fire_window_events(
    live: bool,
    recs: &[EventRec],
    mask: u32,
    mut in_window: impl FnMut(u32) -> bool,
    mut fire: impl FnMut(usize, &EventRec),
) {
    if !live {
        return;
    }
    for (i, r) in recs.iter().enumerate() {
        if r.flags & EV_ON_END == 0 && r.mask & mask != 0 && in_window(r.key) {
            fire(i, r);
        }
    }
}

/// Original: 0x00E3A8C0. Fires the on-end records that meet `mask` (when
/// live), then frees the vector.
pub fn fire_end_events(live: bool, recs: &mut Vec<EventRec>, mask: u32, mut fire: impl FnMut(usize, &EventRec)) {
    if live {
        for (i, r) in recs.iter().enumerate() {
            if r.flags & EV_ON_END != 0 && r.mask & mask != 0 {
                fire(i, r);
            }
        }
    }
    *recs = Vec::new();
}

/// Steps of the node event teardown, in exe order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopStep {
    /// 0x00E3A8C0.
    EndEvents,
    /// 0x00E381E0.
    TimedEvents,
    /// Free the vector at +0x40 (count +0x48, owned +0x4C).
    FreeVec40,
    /// Zero +0xAC, +0xB0, +0xB4.
    ZeroAc,
    /// Free the vector at +0x78 (count +0x80, owned +0x84).
    FreeVec78,
    /// Free the vector at +0xBC (count +0xC4, owned +0xC8).
    FreeVecBc,
    /// 0x00E38160.
    FireAndFree,
}

/// Original: 0x00E3A9E0 (node event teardown order).
pub const STOP_STEPS: [StopStep; 7] = [
    StopStep::EndEvents,
    StopStep::TimedEvents,
    StopStep::FreeVec40,
    StopStep::ZeroAc,
    StopStep::FreeVec78,
    StopStep::FreeVecBc,
    StopStep::FireAndFree,
];

/// Original: 0x00E3A9E0. Runs the teardown steps in order.
pub fn stop_events(mut step: impl FnMut(StopStep)) {
    for s in STOP_STEPS {
        step(s);
    }
}

// ---------------------------------------------------------------------------
// Owner flags (0x00E3A1A0 / 0x00E3A1E0)
// ---------------------------------------------------------------------------

/// Original: 0x00E3A1A0. A non-negative mask goes to the node handle
/// (0x00E365C0); a negative one sets or clears `mask & 0x7FFFFFFF` in the
/// owner flags at +0x98.
pub fn set_flags(owner_flags: &mut u32, mask: i32, on: bool, node: impl FnOnce(u32, bool)) {
    if mask >= 0 {
        node(mask as u32, on);
    } else {
        let m = mask as u32 & 0x7FFF_FFFF;
        if on {
            *owner_flags |= m;
        } else {
            *owner_flags &= !m;
        }
    }
}

/// Original: 0x00E3A1E0. A negative mask tests the owner flags (sign bit
/// included); otherwise the node handle's flags (0x00E36640).
pub fn test_flags(owner_flags: u32, mask: i32, node: impl FnOnce(u32) -> bool) -> bool {
    if mask < 0 {
        owner_flags & mask as u32 != 0
    } else {
        node(mask as u32)
    }
}

// ---------------------------------------------------------------------------
// Control list / roots (0x00E3A360 / 0x00E3A400 / 0x00E3A4C0 / 0x00E3A560)
// ---------------------------------------------------------------------------

/// Original: 0x00E3A360. After `pre` (0x00E352E0), every control in the
/// list is unlinked from its slot, released (vtable +4, then delete) and the
/// global control count (DAT_01DD93C8) dropped.
pub fn clear_controls<C>(
    list: &mut Vec<C>,
    live_count: &mut i32,
    pre: impl FnOnce(),
    mut unlink_slot: impl FnMut(&C),
    mut release: impl FnMut(C),
) {
    pre();
    for c in list.drain(..) {
        unlink_slot(&c);
        release(c);
        *live_count -= 1;
    }
}

/// Original: 0x00E3A400 (create the control root). Only with no root and all
/// eight slots empty; otherwise, or when 0x00E450F0 fails, it warns
/// DAT_016CDF40, releases any root (0x00E43440, vtable +4, delete, count
/// down), runs 0x00E35340 and fails.
pub fn create_control_root<C>(
    root: &mut Option<C>,
    tag: &mut u32,
    new_tag: u32,
    slots_empty: bool,
    live_count: &mut i32,
    create: impl FnOnce() -> Option<C>,
    release: impl FnOnce(C),
    reset: impl FnOnce(),
    warn: impl FnOnce(Warn),
) -> bool {
    if root.is_none() && slots_empty {
        if let Some(c) = create() {
            *root = Some(c);
            *tag = new_tag;
            return true;
        }
    }
    warn(Warn(0x016C_DF40));
    if let Some(c) = root.take() {
        release(c);
        *live_count -= 1;
    }
    reset();
    false
}

/// Original: 0x00E3A4C0 (create the motion root). Only with no root and all
/// sixteen slots empty: 0x00E44C10, then 0x00E339B0(-2, "RootNode", 0,
/// owner+0x118), zero node +0x90/+0x94, then 0x00E26430. Any failure warns
/// DAT_016CDF74, runs 0x00E35AE0 and fails.
pub fn create_motion_root<N>(
    root: &mut Option<N>,
    tag: &mut u32,
    new_tag: u32,
    slots_empty: bool,
    create: impl FnOnce() -> Option<N>,
    mut name: impl FnMut(&mut N, &str) -> bool,
    mut zero_90: impl FnMut(&mut N),
    mut finish: impl FnMut(&mut N) -> bool,
    reset: impl FnOnce(),
    warn: impl FnOnce(Warn),
) -> bool {
    if root.is_none() && slots_empty {
        if let Some(mut n) = create() {
            if name(&mut n, "RootNode") {
                zero_90(&mut n);
                if finish(&mut n) {
                    *root = Some(n);
                    *tag = new_tag;
                    return true;
                }
            }
        }
    }
    warn(Warn(0x016C_DF74));
    reset();
    false
}

/// Original: 0x00E3A560. Reaps finished children (0x00E35B70), reads the
/// root's frame (vtable +0x40) and restarts it there with a -1 blend
/// (vtable +8).
pub fn restart_root(reap: impl FnOnce(), frame: impl FnOnce() -> f32, restart: impl FnOnce(f32, f32)) {
    reap();
    let f = frame();
    restart(f, -1.0);
}

// ---------------------------------------------------------------------------
// Node start / step (0x00E3AAE0 / 0x00E3AB70)
// ---------------------------------------------------------------------------

/// Fields 0x00E3AAE0 writes on a started node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartFields {
    /// +0x130.
    pub f130: f32,
    /// +0x134.
    pub f134: u32,
    /// +0x70.
    pub f70: u32,
    /// +0x68.
    pub f68: f32,
}

/// Original: 0x00E3AAE0. Binds the node (0x00E36F60); on failure warns
/// DAT_016CDFA4. Then +0x130 = -1, +0x134 = 0, +0x70 = `arg`, vtable +0x60,
/// +0x68 = 1, vtable +0x64.
pub fn start_node(
    f: &mut StartFields,
    arg: u32,
    bind: impl FnOnce() -> bool,
    mut vt: impl FnMut(u32, &mut StartFields),
    warn: impl FnOnce(Warn),
) -> bool {
    if !bind() {
        warn(Warn(0x016C_DFA4));
        return false;
    }
    f.f130 = -1.0;
    f.f134 = 0;
    f.f70 = arg;
    vt(0x60, f);
    f.f68 = 1.0;
    vt(0x64, f);
    true
}

/// Node flag: take the step from the system clock (0x009313F0).
pub const NODE_SYS_DT: u32 = 0x0080_0000;

/// Original: 0x00E3AB70 (node step). `owner_flags` is the owner's +0x64; bit
/// 27 clear lets the advance (0x00E333A0) fire events. A true result logs
/// through 0x00E2D750.
pub fn step_node(
    node_flags: u32,
    dt: f32,
    arg: u32,
    owner_flags: u32,
    sys_dt: impl FnOnce() -> f32,
    speed: impl FnOnce() -> f32,
    advance: impl FnOnce(f32, f32, u32, bool) -> bool,
    log: impl FnOnce(f32),
) {
    let dt = if node_flags & NODE_SYS_DT != 0 { sys_dt() } else { dt };
    let s = speed();
    if advance(dt, s, arg, (owner_flags >> 27) & 1 == 0) {
        log(dt);
    }
}

// ---------------------------------------------------------------------------
// Bone pose blending (0x00E38970 / 0x00E38CD0 / 0x00E39380)
// ---------------------------------------------------------------------------

/// Bone flag (+0xA2 low byte): skip in the subtract pass.
pub const BONE_SKIP_SUB: u16 = 0x0008;
/// Bone flag (+0xA2): write the sample directly instead of lerping.
pub const BONE_DIRECT: u16 = 0x1000;

/// The pose fields of a bone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BonePose {
    /// +0x50.
    pub pos: [f32; 4],
    /// +0x70.
    pub scale: [f32; 4],
    /// +0x90.
    pub rot: [f32; 4],
    /// +0xA0.
    pub index: i16,
    /// +0xA2.
    pub flags: u16,
}

/// One motion's bone track sampler.
pub trait BoneTrack {
    /// 0x00E25AA0.
    fn has_bone(&self, bone: i32) -> bool;
    /// Remap flag (+0x3C on list motions, +0x28 on the single motion).
    fn remaps(&self) -> bool;
    /// Cursor reset (+0x2C = 0 / +0x1C = -1, or +0x18 / +8).
    fn reset_cursor(&mut self);
    /// 0x00E240F0.
    fn remap(&mut self, bone: i32) -> i32;
    /// Stores the key and seeks to it (0x00E23900).
    fn seek(&mut self, key: i32) -> bool;
    /// Position with the bind pose as default (0x00E23BB0; 0x00E239D0 on the
    /// single motion).
    fn pos(&mut self, bind: [f32; 4]) -> [f32; 4];
    /// 0x00E28240.
    fn rot(&mut self) -> [f32; 4];
    /// 0x00E23FD0.
    fn scale(&mut self) -> [f32; 4];
    /// File version >= 0x20111109 with header byte +0x14 == 1: rotations are
    /// angle triples, not quaternions.
    fn euler_rot(&self) -> bool;
}

/// Quaternion helpers that are not ported yet.
pub trait QuatOps {
    /// 0x00DE2850: remove `r` weighted by `w` from `q`.
    fn sub_weighted(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4];
    /// 0x00DE2760: add `r` weighted by `w` to `q`.
    fn add_weighted(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4];
    /// 0x00DE21A0: slerp from `q` toward `r` by `w`.
    fn slerp(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4];
}

/// Shared cursor setup: remap when flagged, then seek.
pub(crate) fn select_bone<T: BoneTrack>(t: &mut T, bone: i32) -> bool {
    let key = if t.remaps() {
        t.reset_cursor();
        t.remap(bone)
    } else {
        bone
    };
    t.seek(key)
}

fn angles(r: [f32; 4], w: f32) -> Vec3 {
    Vec3::new(r[0] * w, r[1] * w, r[2] * w)
}

fn set_angles(rot: &mut [f32; 4], v: Vec3) {
    rot[0] = v.x;
    rot[1] = v.y;
    rot[2] = v.z;
}

/// A motion on the subtract list: +0x88 time, +0x8C weight.
pub struct SubMotion<T> {
    pub track: T,
    pub time: f32,
    pub weight: f32,
}

/// Original: 0x00E38970 (subtract pass). Every motion with a time >= 0 is
/// primed at `time * frame_scale` (0x00E24230, frame_scale = DAT_016CCD90);
/// then for each bone not flagged [`BONE_SKIP_SUB`], each such motion with a
/// non-zero weight that samples the bone takes its weighted difference from
/// the bind pose off the bone.
pub fn subtract_pass<T: BoneTrack, Q: QuatOps>(
    motions: &mut [SubMotion<T>],
    bones: &mut [BonePose],
    frame_scale: f32,
    mut prime: impl FnMut(&mut T, f32),
    mut bind: impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) {
    if motions.is_empty() {
        return;
    }
    for m in motions.iter_mut() {
        if m.time >= 0.0 {
            m.track.reset_cursor();
            prime(&mut m.track, m.time * frame_scale);
        }
    }
    for b in bones.iter_mut() {
        if b.flags & BONE_SKIP_SUB != 0 {
            continue;
        }
        let idx = b.index as i32;
        for m in motions.iter_mut() {
            let w = m.weight;
            if !(m.time >= 0.0) || w == 0.0 || !m.track.has_bone(idx) {
                continue;
            }
            if !select_bone(&mut m.track, idx) {
                continue;
            }
            let bp = bind(idx);
            let p = m.track.pos(bp);
            let r = m.track.rot();
            let s = m.track.scale();
            for i in 0..4 {
                b.pos[i] -= w * (p[i] - bp[i]);
            }
            if m.track.euler_rot() {
                let v = sub_angles(Vec3::new(b.rot[0], b.rot[1], b.rot[2]), angles(r, w));
                set_angles(&mut b.rot, v);
            } else {
                b.rot = q.sub_weighted(b.rot, r, w);
            }
            for i in 0..3 {
                b.scale[i] -= w * (s[i] - 1.0);
            }
            b.scale[3] -= w * (s[3] - bp[3]);
        }
    }
}

/// A motion on the add list: weight = +0x78 * +0x44.
pub struct AddMotion<T> {
    pub track: T,
    pub w78: f32,
    pub w44: f32,
}

/// Init bits for [`add_pass`]: pose set from bind / rotation zeroed / scale
/// set to one before the first contribution.
pub const INIT_POS: u32 = 1;
pub const INIT_ROT: u32 = 2;
pub const INIT_SCALE: u32 = 4;

/// Original: 0x00E38CD0 (additive pass on one bone). `init` holds the bits
/// already set; the first contributing motion fills the rest. `rest_w` is
/// DAT_01DD94CC, the fourth of the unit-scale statics (the one-time init
/// sets only the first three to 1). Returns the updated init bits.
pub fn add_pass<T: BoneTrack, Q: QuatOps>(
    motions: &mut [AddMotion<T>],
    bone: &mut BonePose,
    idx: i32,
    mut init: u32,
    rest_w: f32,
    mut bind: impl FnMut(i32) -> [f32; 4],
    q: &mut Q,
) -> u32 {
    let unit = [1.0, 1.0, 1.0, rest_w];
    for m in motions.iter_mut() {
        let w = m.w78 * m.w44;
        if w == 0.0 || !m.track.has_bone(idx) {
            continue;
        }
        if !select_bone(&mut m.track, idx) {
            continue;
        }
        let bp = bind(idx);
        if init & INIT_POS == 0 {
            init |= INIT_POS;
            bone.pos = bp;
        }
        if init & INIT_ROT == 0 {
            init |= INIT_ROT;
            bone.rot[0] = 0.0;
            bone.rot[1] = 0.0;
            bone.rot[2] = 0.0;
        }
        if init & INIT_SCALE == 0 {
            init |= INIT_SCALE;
            bone.scale[0] = 1.0;
            bone.scale[1] = 1.0;
            bone.scale[2] = 1.0;
        }
        let p = m.track.pos(bp);
        let r = m.track.rot();
        let s = m.track.scale();
        for i in 0..4 {
            bone.pos[i] += w * (p[i] - bp[i]);
        }
        if m.track.euler_rot() {
            let v = add_angles(Vec3::new(bone.rot[0], bone.rot[1], bone.rot[2]), angles(r, w));
            set_angles(&mut bone.rot, v);
        } else {
            bone.rot = q.add_weighted(bone.rot, r, w);
        }
        for i in 0..4 {
            bone.scale[i] += w * (s[i] - unit[i]);
        }
    }
    init
}

/// Direct writers for [`blend_bone`]'s 0x1000 path.
pub trait DirectWrite {
    /// 0x00E239D0 into the bone position.
    fn pos_into(&mut self, pos: &mut [f32; 4]);
    /// 0x00E278A0 into the bone rotation.
    fn rot_into(&mut self, rot: &mut [f32; 4]);
    /// 0x00E23F00 into the bone scale.
    fn scale_into(&mut self, scale: &mut [f32; 4]);
}

/// Original: 0x00E39380 (blend one motion into one bone by `w`). Bones with
/// [`BONE_DIRECT`] take the sample as is; others lerp position and scale and
/// slerp rotation (0x00DE21A0) toward it.
pub fn blend_bone<T: BoneTrack + DirectWrite, Q: QuatOps>(
    t: &mut T,
    bone: &mut BonePose,
    idx: i32,
    w: f32,
    bind: impl FnOnce(i32) -> [f32; 4],
    q: &mut Q,
) {
    if !select_bone(t, idx) {
        return;
    }
    if bone.flags & BONE_DIRECT == 0 {
        let p = t.pos(bind(idx));
        for i in 0..4 {
            bone.pos[i] += w * (p[i] - bone.pos[i]);
        }
        let r = t.rot();
        bone.rot = q.slerp(bone.rot, r, w);
        let s = t.scale();
        for i in 0..4 {
            bone.scale[i] += w * (s[i] - bone.scale[i]);
        }
    } else {
        t.pos_into(&mut bone.pos);
        t.rot_into(&mut bone.rot);
        t.scale_into(&mut bone.scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fx {
        pack: i32,
        busy: bool,
        has: bool,
        create_ok: bool,
        started: Vec<i32>,
        warns: Vec<u32>,
    }
    impl EffectHooks for Fx {
        fn pack(&mut self, _: i32) -> i32 { self.pack }
        fn busy(&self) -> bool { self.busy }
        fn has_effect(&self) -> bool { self.has }
        fn create_effect(&mut self) -> bool {
            self.has = self.create_ok;
            self.create_ok
        }
        fn start(&mut self, p: i32) { self.started.push(p) }
        fn warn(&mut self, w: Warn) { self.warns.push(w.0) }
    }

    #[test]
    fn effect_once_bits() {
        let mut fx = Fx { pack: 7, create_ok: true, ..Default::default() };
        let mut once = [0u32; 2];
        fire_effect(&mut once, 33, 1, 0, &mut fx);
        assert_eq!(once[1], 0x4000_0000);
        fire_effect(&mut once, 33, 1, 0, &mut fx);
        assert_eq!(fx.started, vec![7]);
        // kind 1 skips the pack check; index >= 0x40 warns and continues.
        fx.pack = NO_PACK;
        fire_effect(&mut once, 0x40, 1, 1, &mut fx);
        assert_eq!(fx.started, vec![7, 0]);
        assert_eq!(fx.warns, vec![0x016C_DEF8]);
        fire_effect(&mut once, 0, 0, 2, &mut fx);
        fire_effect(&mut once, 0, 0, 9, &mut fx);
        assert_eq!(fx.started.len(), 2);
    }

    #[test]
    fn effect_busy_and_create_fail() {
        let mut fx = Fx { pack: 1, busy: true, ..Default::default() };
        let mut once = [0; 2];
        fire_effect(&mut once, 0, 0, 0, &mut fx);
        assert_eq!(fx.warns, vec![0x016C_CE48, 0x016C_DEB8]);
        let mut fx = Fx { pack: 1, ..Default::default() };
        fire_effect(&mut once, 0, 0, 0, &mut fx);
        assert_eq!(fx.warns, vec![0x016C_DEB8]);
        assert!(fx.started.is_empty());
    }

    #[test]
    fn window_and_end_events() {
        let recs = vec![
            EventRec { mask: 1, key: 5, flags: 0 },
            EventRec { mask: 2, key: 6, flags: 0 },
            EventRec { mask: 1, key: 7, flags: EV_ON_END },
            EventRec { mask: 1, key: 8, flags: 0 },
        ];
        let mut got = vec![];
        fire_window_events(true, &recs, 1, |k| k < 8, |i, _| got.push(i));
        assert_eq!(got, vec![0]);
        fire_window_events(false, &recs, 1, |_| true, |i, _| got.push(i));
        assert_eq!(got, vec![0]);
        let mut v = recs.clone();
        fire_end_events(true, &mut v, 1, |i, _| got.push(i));
        assert_eq!(got, vec![0, 2]);
        assert!(v.is_empty());
        let mut order = vec![];
        stop_events(|s| order.push(s));
        assert_eq!(order.first(), Some(&StopStep::EndEvents));
        assert_eq!(order.last(), Some(&StopStep::FireAndFree));
    }

    #[test]
    fn owner_flags() {
        let mut f = 0u32;
        let mut node = None;
        set_flags(&mut f, 0x8000_0003u32 as i32, true, |_, _| unreachable!());
        assert_eq!(f, 3);
        set_flags(&mut f, 0x8000_0001u32 as i32, false, |_, _| unreachable!());
        assert_eq!(f, 2);
        set_flags(&mut f, 4, true, |m, on| node = Some((m, on)));
        assert_eq!(node, Some((4, true)));
        assert!(test_flags(2, 0x8000_0002u32 as i32, |_| false));
        assert!(!test_flags(2, 0x8000_0001u32 as i32, |_| true));
        assert!(test_flags(0, 1, |m| m == 1));
    }

    #[test]
    fn roots() {
        let (mut root, mut tag, mut live) = (None, 0, 5);
        assert!(create_control_root(&mut root, &mut tag, 9, true, &mut live, || Some(1), |_| {}, || {}, |_| {}));
        assert_eq!((root, tag), (Some(1), 9));
        let mut warned = 0;
        let mut reset = false;
        assert!(!create_control_root(&mut root, &mut tag, 3, true, &mut live, || Some(2), |_| {}, || reset = true, |w| warned = w.0));
        assert_eq!((root, live, warned, reset), (None, 4, 0x016C_DF40, true));

        let mut mroot: Option<u32> = None;
        let ok = create_motion_root(&mut mroot, &mut tag, 4, true, || Some(0), |_, n| n == "RootNode", |n| *n = 0x90, |_| true, || {}, |_| {});
        assert!(ok && mroot == Some(0x90) && tag == 4);
        let mut m2: Option<u32> = None;
        let mut w = 0;
        assert!(!create_motion_root(&mut m2, &mut tag, 5, true, || Some(0), |_, _| true, |_| {}, |_| false, || {}, |x| w = x.0));
        assert_eq!((m2, w), (None, 0x016C_DF74));

        let mut list = vec![1, 2, 3];
        let mut live = 3;
        let mut freed = vec![];
        clear_controls(&mut list, &mut live, || {}, |_| {}, |c| freed.push(c));
        assert_eq!((list.len(), live, freed), (0, 0, vec![1, 2, 3]));
    }

    #[test]
    fn start_and_step() {
        let mut f = StartFields { f130: 0.0, f134: 1, f70: 0, f68: 0.0 };
        let mut seen = vec![];
        assert!(start_node(&mut f, 6, || true, |o, s| seen.push((o, s.f68)), |_| {}));
        assert_eq!(seen, vec![(0x60, 0.0), (0x64, 1.0)]);
        assert_eq!((f.f130, f.f134, f.f70), (-1.0, 0, 6));
        let mut w = 0;
        assert!(!start_node(&mut f, 6, || false, |_, _| {}, |x| w = x.0));
        assert_eq!(w, 0x016C_DFA4);

        let mut logged = None;
        step_node(NODE_SYS_DT, 1.0, 0, 1 << 27, || 0.5, || 2.0, |dt, s, _, ev| { assert_eq!((dt, s, ev), (0.5, 2.0, false)); true }, |d| logged = Some(d));
        assert_eq!(logged, Some(0.5));
    }

    struct Tr {
        pos: [f32; 4],
        rot: [f32; 4],
        scale: [f32; 4],
        euler: bool,
    }
    impl BoneTrack for Tr {
        fn has_bone(&self, b: i32) -> bool { b == 3 }
        fn remaps(&self) -> bool { false }
        fn reset_cursor(&mut self) {}
        fn remap(&mut self, b: i32) -> i32 { b }
        fn seek(&mut self, _: i32) -> bool { true }
        fn pos(&mut self, _: [f32; 4]) -> [f32; 4] { self.pos }
        fn rot(&mut self) -> [f32; 4] { self.rot }
        fn scale(&mut self) -> [f32; 4] { self.scale }
        fn euler_rot(&self) -> bool { self.euler }
    }
    impl DirectWrite for Tr {
        fn pos_into(&mut self, p: &mut [f32; 4]) { *p = self.pos }
        fn rot_into(&mut self, r: &mut [f32; 4]) { *r = self.rot }
        fn scale_into(&mut self, s: &mut [f32; 4]) { *s = self.scale }
    }
    struct Q;
    impl QuatOps for Q {
        fn sub_weighted(&mut self, q: [f32; 4], _: [f32; 4], _: f32) -> [f32; 4] { [q[0] - 1.0, q[1], q[2], q[3]] }
        fn add_weighted(&mut self, q: [f32; 4], _: [f32; 4], _: f32) -> [f32; 4] { [q[0] + 1.0, q[1], q[2], q[3]] }
        fn slerp(&mut self, _: [f32; 4], r: [f32; 4], _: f32) -> [f32; 4] { r }
    }

    fn tr(euler: bool) -> Tr {
        Tr { pos: [2.0, 4.0, 6.0, 1.0], rot: [0.2, 0.0, 0.0, 1.0], scale: [3.0, 1.0, 1.0, 1.0], euler }
    }

    #[test]
    fn subtract_and_add() {
        let bind = |_| [1.0, 1.0, 1.0, 1.0];
        let mut ms = vec![SubMotion { track: tr(true), time: 0.0, weight: 0.5 }];
        let mut bones = vec![
            BonePose { index: 3, pos: [10.0; 4], scale: [2.0; 4], rot: [0.5, 0.0, 0.0, 0.0], flags: 0 },
            BonePose { index: 3, flags: BONE_SKIP_SUB, ..Default::default() },
        ];
        let mut primed = vec![];
        subtract_pass(&mut ms, &mut bones, 30.0, |_, f| primed.push(f), bind, &mut Q);
        assert_eq!(primed, vec![0.0]);
        assert_eq!(bones[0].pos, [9.5, 8.5, 7.5, 10.0]);
        assert!((bones[0].rot[0] - 0.4).abs() < 1e-6);
        assert_eq!(bones[0].scale, [1.0, 2.0, 2.0, 2.0]);
        assert_eq!(bones[1], BonePose { index: 3, flags: BONE_SKIP_SUB, ..Default::default() });

        let mut am = vec![AddMotion { track: tr(false), w78: 0.5, w44: 2.0 }];
        let mut b = BonePose { pos: [9.0; 4], rot: [5.0; 4], scale: [9.0; 4], ..Default::default() };
        let init = add_pass(&mut am, &mut b, 3, INIT_SCALE, 0.0, bind, &mut Q);
        assert_eq!(init, 7);
        assert_eq!(b.pos, [2.0, 4.0, 6.0, 1.0]);
        assert_eq!(b.rot, [1.0, 0.0, 0.0, 5.0]);
        assert_eq!(b.scale, [11.0, 9.0, 9.0, 10.0]);
        // A bone the track does not sample is untouched.
        let mut b2 = BonePose::default();
        assert_eq!(add_pass(&mut am, &mut b2, 1, 0, 0.0, bind, &mut Q), 0);
    }

    #[test]
    fn blend_one_bone() {
        let mut t = tr(false);
        let mut b = BonePose { pos: [0.0; 4], scale: [1.0; 4], ..Default::default() };
        blend_bone(&mut t, &mut b, 3, 0.5, |_| [0.0; 4], &mut Q);
        assert_eq!(b.pos, [1.0, 2.0, 3.0, 0.5]);
        assert_eq!(b.scale, [2.0, 1.0, 1.0, 1.0]);
        assert_eq!(b.rot, t.rot);
        let mut d = BonePose { flags: BONE_DIRECT, ..Default::default() };
        blend_bone(&mut t, &mut d, 3, 0.1, |_| [0.0; 4], &mut Q);
        assert_eq!((d.pos, d.scale), (t.pos, t.scale));
    }
}
