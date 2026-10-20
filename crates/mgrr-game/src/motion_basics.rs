//! Motion helpers below the node tree (`Engine: motion nodes` /
//! `Engine: Motion player / animation`): the additive / subtractive Euler
//! blends, the per-bone track reads, the bone id remap, the key
//! dequantisation table, the expression operator / bone value / function
//! terms and small clears. These are the concrete pieces behind
//! [`crate::motion_node::QuatOps`], [`crate::motion_node::BoneTrack`] and
//! [`crate::motion_expr::ExprHooks`].

use crate::motion_node::QuatOps;
use bevy::prelude::{Quat, Vec3};

// ---------------------------------------------------------------------------
// Euler blends
// ---------------------------------------------------------------------------

fn q_of(e: [f32; 4]) -> Quat {
    // 0x00DDB6B0 order 5 (Rz·Ry·Rx).
    Quat::from_array(crate::engine_math::euler_to_quat_order(Vec3::new(e[0], e[1], e[2]), 5))
}

fn euler_near(q: Quat, near: [f32; 4]) -> [f32; 4] {
    // 0x00DE13C0 order 5: the triple nearest `near`, w = 1.0.
    crate::engine_math::quat_to_euler_near_order(q.to_array(), Vec3::new(near[0], near[1], near[2]), 5)
}

/// `D3DXQuaternionMultiply(a, b)`: rotation `a` then `b` (Hamilton `b·a`).
fn d3dx_mul(a: Quat, b: Quat) -> Quat {
    b * a
}

/// `D3DXQuaternionSlerp` (shortest arc).
fn d3dx_slerp(a: Quat, b: Quat, t: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    a.slerp(b, t)
}

/// Original: 0x00DE2760 (additive Euler blend): `a` and `b` as quaternions
/// (order 5), `a·b` (D3DX order), slerped from `a` by `t`, back to the
/// triple nearest `a` (0x00DE13C0 order 5; w = 1.0).
pub fn euler_add(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let qa = q_of(a);
    let prod = d3dx_mul(qa, q_of(b));
    euler_near(d3dx_slerp(qa, prod, t), a)
}

/// Original: 0x00DE2850 (subtractive Euler blend): as [`euler_add`] with
/// `a·b⁻¹`.
pub fn euler_sub(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let qa = q_of(a);
    let prod = d3dx_mul(qa, q_of(b).inverse());
    euler_near(d3dx_slerp(qa, prod, t), a)
}

/// The engine's Euler blends as [`QuatOps`]. `slerp` (0x00DE21A0) is the
/// sampler's Euler slerp of `mgrr-anim`, nearest `q`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EulerBlend;

impl QuatOps for EulerBlend {
    fn sub_weighted(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4] {
        euler_sub(q, r, w)
    }
    fn add_weighted(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4] {
        euler_add(q, r, w)
    }
    fn slerp(&mut self, q: [f32; 4], r: [f32; 4], w: f32) -> [f32; 4] {
        euler_near(d3dx_slerp(q_of(q), q_of(r), w), q)
    }
}

// ---------------------------------------------------------------------------
// Track reads
// ---------------------------------------------------------------------------

/// One 0xC-byte key header of a track set: bone (`+0`), channel (`+2`),
/// evaluator index (`+3`) into the table at `PTR_018CF9C8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHead {
    pub bone: i16,
    pub channel: u8,
    pub eval: u8,
}

/// A track set with its read cursor (`+0` keys, cursor word, `+8` flags).
pub trait TrackSet {
    /// The key header at the cursor, `None` past the keys.
    fn head(&self) -> Option<KeyHead>;
    /// Evaluator `eval` of the key at the cursor at `frame`.
    fn eval(&mut self, eval: u8, frame: f32) -> f32;
    /// Advances the cursor by one key.
    fn advance(&mut self);
    /// Flag byte `+8` bit 1: mirrored.
    fn mirrored(&self) -> bool;
}

fn take<T: TrackSet>(t: &mut T, bone: i32, ch: u8, frame: f32) -> Option<f32> {
    let h = t.head()?;
    if h.bone as i32 != bone || h.channel != ch {
        return None;
    }
    let v = t.eval(h.eval, frame);
    t.advance();
    Some(v)
}

/// Original: 0x00E23BB0 (translation of `bone`, channels 0..2). Missing
/// channels take `bind` (x negated when mirrored); a mirrored set negates x
/// at the end (`DAT_016C4358`, −1).
pub fn read_translation<T: TrackSet>(t: &mut T, bone: i32, frame: f32, bind: [f32; 3]) -> [f32; 3] {
    let m = t.mirrored();
    let mut o = [0.0; 3];
    o[0] = take(t, bone, 0, frame).unwrap_or(if m { -bind[0] } else { bind[0] });
    o[1] = take(t, bone, 1, frame).unwrap_or(bind[1]);
    o[2] = take(t, bone, 2, frame).unwrap_or(bind[2]);
    if m {
        o[0] = -o[0];
    }
    o
}

/// Original: 0x00E23F00 (channels 7..9 of `bone` into `out`; absent
/// channels leave `out` as it is).
pub fn read_789_keep<T: TrackSet>(t: &mut T, bone: i32, frame: f32, out: &mut [f32; 3]) {
    for (k, ch) in [7u8, 8, 9].into_iter().enumerate() {
        if let Some(v) = take(t, bone, ch, frame) {
            out[k] = v;
        }
    }
}

/// Original: 0x00E23FD0 (scale of `bone`, channels 7..9, default 1).
pub fn read_scale<T: TrackSet>(t: &mut T, bone: i32, frame: f32) -> [f32; 3] {
    let mut o = [1.0; 3];
    for (k, ch) in [7u8, 8, 9].into_iter().enumerate() {
        o[k] = take(t, bone, ch, frame).unwrap_or(1.0);
    }
    o
}

/// The bone-remap state of a track set (`+0x14` flags, `+0x28` pairs,
/// `+0x2C` count) and the words 0x00E240C0 clears.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackSetState {
    /// `+0`, `+0x10`, `+0x1C`, `+0x28` (cleared by 0x00E240C0).
    pub w0: u32,
    pub w10: u32,
    pub w1c: u32,
    /// `+0x14`: bit 0 = the bone is kept.
    pub flags: u32,
    /// `+0x28` (from, to) pairs; −1 = drop.
    pub pairs: Vec<(i16, i16)>,
}

impl TrackSetState {
    /// Original: 0x00E240C0 (clear words `+0`, `+0x10`, `+0x1C` and the pair
    /// table pointer `+0x28`).
    pub fn clear(&mut self) {
        self.w0 = 0;
        self.w10 = 0;
        self.w1c = 0;
        self.pairs.clear();
    }

    /// Original: 0x00E240F0 (bone remap). Sets flag 1, then walks the pairs:
    /// a `from` match gives its `to` (−1 clears flag 1 and keeps `bone`); a
    /// `to` match gives its `from`; no match keeps `bone`.
    pub fn remap(&mut self, bone: i32) -> i32 {
        self.flags |= 1;
        for &(from, to) in &self.pairs {
            if bone == from as i32 {
                if to != -1 {
                    return to as i32;
                }
                self.flags &= !1;
                return bone;
            }
            if to != -1 && bone == to as i32 {
                return from as i32;
            }
        }
        bone
    }
}

/// Original: 0x00E24400 (key dequantisation table at `DAT_01DD91A0`): entry
/// k (0..64) is 2^(k − 47); entries 64..128 (`+0x100`) are negated
/// (`DAT_016C4358`). 0x00E30480 is a thunk of it.
pub fn key_dequant_table() -> [f32; 128] {
    let mut t = [0.0f32; 128];
    for k in 0..64 {
        let v = 2f32.powi(k as i32 - 47);
        t[k] = v;
        t[k + 64] = -v;
    }
    t
}

// ---------------------------------------------------------------------------
// Expression terms
// ---------------------------------------------------------------------------

/// Original: 0x00E24B50 (expression operator): 0 +, 1 −, 2 ×, 3 ÷ (÷ 0 →
/// the left operand), 4 <, 5 >, 6 and, 7 or (as 0 / 1); others 0.
pub fn apply_op(op: i32, a: f32, b: f32) -> f32 {
    let b01 = |c: bool| if c { 1.0 } else { 0.0 };
    match op {
        0 => a + b,
        1 => a - b,
        2 => a * b,
        3 => {
            if b == 0.0 {
                a
            } else {
                a / b
            }
        }
        4 => b01(a < b),
        5 => b01(a > b),
        6 => b01(a != 0.0 && b != 0.0),
        7 => b01(a != 0.0 || b != 0.0),
        _ => 0.0,
    }
}

/// Original: 0x00E24CB0 (the token at the cursor is a value: tag 0 or 2).
pub fn token_is_value(tag: u8) -> bool {
    tag == 0 || tag == 2
}

/// Position scale of the bone channels (`DAT_016C4350`, 10).
pub const POS_SCALE: f32 = 10.0;
/// Radians to degrees (`DAT_016CCBE0`) and back (`DAT_016CA688`).
pub const RAD_TO_DEG: f32 = 57.295_78;
pub const DEG_TO_RAD: f32 = 0.017_453_292;

/// The bone channels of an expression (`+0x50` position, `+0x70` scale,
/// `+0x90` rotation).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExprBone {
    pub pos: [f32; 3],
    pub scale: [f32; 3],
    pub rot: [f32; 3],
}

/// Warnings of the bone terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExprWarn {
    /// `DAT_016CCBE8` with the bone id.
    NoBone(i16),
    /// `DAT_016CCBAC`: channel 6 or above 9.
    BadChannel(u8),
    /// The function term's argument count or id is invalid (0x00DD5650).
    BadFunction,
    /// The function term is not closed by a tag-7 token (0x00DD5650).
    NoClose,
}

/// Original: 0x00E24CD0 (bone value term; the token's byte `+1` is the
/// channel, `+2` the bone id; the cursor advances 8 bytes before the
/// lookup): 0..2 position × 10, 3..5 rotation in degrees, 7..9 scale.
pub fn bone_value(bone: Option<&ExprBone>, id: i16, channel: u8, warn: &mut impl FnMut(ExprWarn)) -> f32 {
    let Some(b) = bone else {
        warn(ExprWarn::NoBone(id));
        return 0.0;
    };
    match channel {
        0..=2 => b.pos[channel as usize] * POS_SCALE,
        3..=5 => b.rot[channel as usize - 3] * RAD_TO_DEG,
        7..=9 => b.scale[channel as usize - 7],
        _ => {
            warn(ExprWarn::BadChannel(channel));
            0.0
        }
    }
}

/// Original: 0x00E24FF0 (bone value write by channel, the inverse of
/// [`bone_value`]; other channels are ignored).
pub fn bone_write(b: &mut ExprBone, channel: u32, v: f32) {
    match channel {
        0..=2 => b.pos[channel as usize] = v / POS_SCALE,
        3..=5 => b.rot[channel as usize - 3] = v * DEG_TO_RAD,
        7..=9 => b.scale[channel as usize - 7] = v,
        _ => {}
    }
}

/// Original: 0x00E24E20 (function term). The token's byte `+1` is the
/// argument count (1..8), `+2` the function id; the cursor advances 8
/// bytes, each argument is a group (0x00E30D90, `arg`), the closing token
/// must be tag 7 (warned otherwise) and is skipped. Functions: 0 select
/// (`a ? b : c`), 1 abs, 2 ceil (`0x00FDE300`), 3 floor (`0x00FDDCE0`), 4
/// the unidentified `0x00FE090A` (`math4`). DEVIATION: on a bad count or
/// id the exe leaves the id's bits in the result slot; 0 here.
pub fn call_function(
    argc: u8,
    id: i16,
    mut arg: impl FnMut() -> f32,
    close_tag: impl FnOnce() -> u8,
    math4: impl FnOnce(&[f32]) -> f32,
    warn: &mut impl FnMut(ExprWarn),
) -> f32 {
    if !(1..=8).contains(&argc) {
        warn(ExprWarn::BadFunction);
        return 0.0;
    }
    let args: Vec<f32> = (0..argc).map(|_| arg()).collect();
    if close_tag() != 7 {
        warn(ExprWarn::NoClose);
    }
    let a = |i: usize| args.get(i).copied().unwrap_or(0.0);
    match id {
        0 => {
            if a(0) == 0.0 {
                a(2)
            } else {
                a(1)
            }
        }
        1 => a(0).abs(),
        2 => a(0).ceil(),
        3 => a(0).floor(),
        4 => math4(&args),
        _ => {
            warn(ExprWarn::BadFunction);
            0.0
        }
    }
}

// ---------------------------------------------------------------------------
// Small records
// ---------------------------------------------------------------------------

/// The words of a motion slot cleared by 0x00E250E0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotTail {
    /// `+0x24..+0x3C`.
    pub w: [u32; 7],
    /// `+0x40`: weight.
    pub weight: f32,
}

/// Original: 0x00E250E0 (clear a motion slot: `+0x24..+0x3C` zero, weight
/// `+0x40` = 1).
pub fn clear_slot(s: &mut SlotTail) {
    s.w = [0; 7];
    s.weight = 1.0;
}

/// Engine calls of 0x009FD040.
pub trait FirstSetQuery {
    /// Model `+0x18` (the motion player) is set.
    fn has_player(&self) -> bool;
    /// 0x00E240C0 + 0x00E29E50(motion): open the motion's track set.
    fn open(&mut self, motion: u32);
    /// 0x00E29F00(first bone id of `+0x1C`): the set has the bone.
    fn has_first_bone(&mut self) -> bool;
    /// 0x00E29E30: close the set.
    fn close(&mut self);
}

/// Original: 0x009FD040 (does `motion` have tracks for the model's first
/// bone set): false for no motion; true without a player.
pub fn has_motion_for_first_set(q: &mut impl FirstSetQuery, motion: u32) -> bool {
    if motion == 0 {
        return false;
    }
    if q.has_player() {
        q.open(motion);
        let ok = q.has_first_bone();
        q.close();
        return ok;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    #[test]
    fn euler_blends() {
        let a = [0.0, 0.3, 0.0, 1.0];
        let b = [0.0, 0.2, 0.0, 1.0];
        assert!(close(euler_add(a, b, 1.0), [0.0, 0.5, 0.0, 1.0]));
        assert!(close(euler_add(a, b, 0.5), [0.0, 0.4, 0.0, 1.0]));
        assert!(close(euler_sub(a, b, 1.0), [0.0, 0.1, 0.0, 1.0]));
        assert!(close(euler_add(a, b, 0.0), a));
    }

    struct T {
        keys: Vec<(KeyHead, f32)>,
        i: usize,
        mirror: bool,
    }
    impl TrackSet for T {
        fn head(&self) -> Option<KeyHead> {
            self.keys.get(self.i).map(|k| k.0)
        }
        fn eval(&mut self, _: u8, _: f32) -> f32 {
            self.keys[self.i].1
        }
        fn advance(&mut self) {
            self.i += 1;
        }
        fn mirrored(&self) -> bool {
            self.mirror
        }
    }

    #[test]
    fn track_reads() {
        let k = |bone, channel, v| (KeyHead { bone, channel, eval: 0 }, v);
        let mut t = T { keys: vec![k(3, 0, 2.0), k(3, 2, 5.0), k(3, 8, 0.5)], i: 0, mirror: true };
        assert_eq!(read_translation(&mut t, 3, 0.0, [1.0, 1.5, 9.0]), [-2.0, 1.5, 5.0]);
        assert_eq!(read_scale(&mut t, 3, 0.0), [1.0, 0.5, 1.0]);
        let mut t = T { keys: vec![], i: 0, mirror: true };
        assert_eq!(read_translation(&mut t, 3, 0.0, [1.0, 0.0, 0.0])[0], 1.0);
    }

    #[test]
    fn remap_pairs() {
        let mut s = TrackSetState { pairs: vec![(5, 9), (6, -1)], ..Default::default() };
        assert_eq!(s.remap(5), 9);
        assert_eq!(s.remap(9), 5);
        assert_eq!(s.remap(6), 6);
        assert_eq!(s.flags & 1, 0);
        assert_eq!(s.remap(7), 7);
        assert_eq!(s.flags & 1, 1);
    }

    #[test]
    fn dequant_and_ops() {
        let t = key_dequant_table();
        assert_eq!(t[47], 1.0);
        assert_eq!(t[0], 2f32.powi(-47));
        assert_eq!(t[64 + 48], -2.0);
        assert_eq!(apply_op(3, 4.0, 0.0), 4.0);
        assert_eq!(apply_op(4, 1.0, 2.0), 1.0);
        assert_eq!(apply_op(6, 1.0, 0.0), 0.0);
        assert_eq!(apply_op(9, 1.0, 2.0), 0.0);
    }

    #[test]
    fn bone_terms() {
        let mut b = ExprBone::default();
        bone_write(&mut b, 0, 25.0);
        bone_write(&mut b, 4, 90.0);
        let mut w = vec![];
        assert_eq!(bone_value(Some(&b), 1, 0, &mut |x| w.push(x)), 25.0);
        assert!((bone_value(Some(&b), 1, 4, &mut |x| w.push(x)) - 90.0).abs() < 1e-3);
        assert_eq!(bone_value(None, 1, 0, &mut |x| w.push(x)), 0.0);
        assert_eq!(w, vec![ExprWarn::NoBone(1)]);
        let mut args = [0.0f32, 3.0, 4.0].into_iter();
        assert_eq!(call_function(3, 0, || args.next().unwrap(), || 7, |_| 0.0, &mut |_| {}), 4.0);
        assert_eq!(call_function(1, 2, || 1.2, || 7, |_| 0.0, &mut |_| {}), 2.0);
    }
}
