//! `Animation::PostControl` bone constraints (0x00E3AC00..0x00E3BAB0) and
//! the sequence I/O / parameter lookups they read (0x00E33F30..0x00E340C0).
//!
//! Every constraint reads an output bone (port 0x0FFEA2D0) and an input bone
//! (port 0x1F478D91) of the owner's model, skips an output bone with flag
//! 0x80 (+0xA2), works on the input bone's angles as a quaternion (order 5,
//! 0x00DDB590) and writes the result back as angles (0x00DDD760, order 5).
//! The constraint table walk (0x00E3C3B0) is
//! [`crate::motion_pose::run_constraints`]; [`run_post_control`] resolves the
//! bones and dispatches one entry, in the table's order.

use crate::engine_math::{acos_clamped, euler_to_quat, quat_to_euler4};
use crate::motion_node::BonePose;
use crate::motion_pose::{partial_rot_constraint, ConstraintKind, BONE_NO_CONSTRAINT};
use crate::motion_runtime::rotate_vec_by_quat;
use crate::player::hand_ik::arc;
use bevy::prelude::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Output bone port.
pub const PORT_OUT: u32 = 0x0FFE_A2D0;
/// Input bone port.
pub const PORT_IN: u32 = 0x1F47_8D91;

/// Parameter hashes.
pub const P_AXIS: u32 = 0x721D_4591;
pub const P_AXIS2: u32 = 0x7BD0_1908;
pub const P_TWIST: u32 = 0x28FE_FC52;
pub const P_SWING: u32 = 0x746B_1E53;
pub const P_SLIDE_MIN: u32 = 0x2AFF_9948;
pub const P_SLIDE_MAX: u32 = 0x16F2_A611;
pub const P_SLIDE_AXIS: u32 = 0x7201_C8DB;
pub const P_SLIDE_GAIN: u32 = 0x2133_A0CB;
pub const P_AIM_AXIS_A: u32 = 0x488D_F340;
pub const P_AIM_AXIS_B: u32 = 0x4240_804D;
pub const P_GAIN1: u32 = 0x126E_4A83;
pub const P_MIN1: u32 = 0x116F_FFB0;
pub const P_MAX1: u32 = 0x2D62_C0E9;
pub const P_GAIN2: u32 = 0x18A3_398E;
pub const P_MIN2: u32 = 0x39D5_1EAB;
pub const P_MAX2: u32 = 0x05D8_21F2;
pub const P_DIR: [u32; 3] = [0x6EB2_42A0, 0x19B5_7236, 0x00BC_238C];
pub const P_UP: [u32; 3] = [0x03B9_EAFF, 0x74BE_DA69, 0x6DB7_8BD3];
/// Fraction of 0x00E3B310.
pub const P_FRACTION: u32 = 0x5FEC_3F39;

/// Degrees to radians (`DAT_016CA688`, a double).
const DEG: f32 = 0.017_453_292;
/// Smallest swing sum that is not treated as zero (`DAT_016CDFE0`, 1e-10).
const SUM_EPS: f32 = 1e-10;

/// One parameter record (0xC bytes): hash, kind (0 / 2 integer, 1 float),
/// value word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    pub hash: u32,
    pub kind: u32,
    pub value: u32,
}

/// A post-control node's I/O: the output / input port tables (hash, bone
/// index pairs; counts at header bytes +4 / +5) and the parameters (+6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostIo {
    pub outputs: Vec<(u32, i32)>,
    pub inputs: Vec<(u32, i32)>,
    pub params: Vec<Param>,
}

impl PostIo {
    /// Original: 0x00E33F30 (output port by hash; −1 and a warning naming
    /// "Output" when missing).
    pub fn output(&self, hash: u32) -> i32 {
        self.outputs.iter().find(|p| p.0 == hash).map_or(-1, |p| p.1)
    }

    /// Original: 0x00E33FB0 (input port by hash; −1 when missing).
    pub fn input(&self, hash: u32) -> i32 {
        self.inputs.iter().find(|p| p.0 == hash).map_or(-1, |p| p.1)
    }

    /// Original: 0x00E34030 ("ParamS32"): the value of a kind 0 / 2 record,
    /// else 0 (wrong kind warns through 0x00E2FD20).
    pub fn s32(&self, hash: u32) -> i32 {
        match self.params.iter().find(|p| p.hash == hash) {
            Some(p) if p.kind == 0 || p.kind == 2 => p.value as i32,
            _ => 0,
        }
    }

    /// Original: 0x00E340C0 ("ParamF32"): the value of a kind 1 record, else 0.
    pub fn f32(&self, hash: u32) -> f32 {
        match self.params.iter().find(|p| p.hash == hash) {
            Some(p) if p.kind == 1 => f32::from_bits(p.value),
            _ => 0.0,
        }
    }
}

fn q_in(b: &BonePose) -> Quat {
    let q = euler_to_quat(Vec3::new(b.rot[0], b.rot[1], b.rot[2]));
    Quat::from_xyzw(q[0], q[1], q[2], q[3])
}

fn write_rot(b: &mut BonePose, q: Quat) {
    b.rot = quat_to_euler4([q.x, q.y, q.z, q.w], 5);
}

/// `D3DXQuaternionSlerp(identity, q, t)` (shortest arc).
fn slerp_from_identity(q: Quat, t: f32) -> Quat {
    let q = if q.w < 0.0 { -q } else { q };
    Quat::IDENTITY.slerp(q, t)
}

/// Unit axis 0 x, 1 y, 2 z scaled by `s`; `None` for other values (the exe
/// leaves the vector uninitialised).
fn axis(i: i32, s: f32) -> Option<Vec3> {
    Some(match i {
        0 => Vec3::new(s, 0.0, 0.0),
        1 => Vec3::new(0.0, s, 0.0),
        2 => Vec3::new(0.0, 0.0, s),
        _ => return None,
    })
}

/// Swing (arc from `v` to `q·v`) and twist (`swing⁻¹·q`, Hamilton) of `q`.
fn swing_twist(q: Quat, v: Vec3) -> (Quat, Quat) {
    let swing = arc(v, rotate_vec_by_quat(v, q));
    (swing, swing.conjugate() * q)
}

/// Original: 0x00E3AC00 (constraint 0x00A94FEE): the input rotation split
/// into swing and twist about the negative axis `P_AXIS` (`DAT_0163B73C` =
/// −1); the output rotation is `slerp(I, swing, P_SWING)` after
/// `slerp(I, twist, P_TWIST)`.
pub fn twist_swing(out: &mut BonePose, input: &BonePose, io: &PostIo) {
    let (tw, sw) = (io.f32(P_TWIST), io.f32(P_SWING));
    // DEVIATION: an axis outside 0..2 leaves the exe's vector uninitialised;
    // the port leaves the bone unchanged.
    let Some(v) = axis(io.s32(P_AXIS), -1.0) else { return };
    let (swing, twist) = swing_twist(q_in(input), v);
    write_rot(out, slerp_from_identity(swing, sw) * slerp_from_identity(twist, tw));
}

/// Original: 0x00E3B160 (constraint 0x5B25272E): the twist part only of
/// [`twist_swing`], weighted by `P_TWIST`.
pub fn twist_only(out: &mut BonePose, input: &BonePose, io: &PostIo) {
    let tw = io.f32(P_TWIST);
    // DEVIATION: as in `twist_swing` for an axis outside 0..2.
    let Some(v) = axis(io.s32(P_AXIS), -1.0) else { return };
    let (_, twist) = swing_twist(q_in(input), v);
    write_rot(out, slerp_from_identity(twist, tw));
}

/// Original: 0x00E3ADE0 (constraint 0x55B15E68): twist of the input
/// rotation about axis A (`P_AXIS`, positive) weighted by `P_TWIST` becomes
/// the output rotation; the rotated axis A dotted with `B × A` (B =
/// `P_AXIS2`) times `P_SLIDE_GAIN`, clamped to `[P_SLIDE_MIN, P_SLIDE_MAX]`
/// and divided by 10 (`DAT_016C4350`) replaces the output position's
/// component `P_SLIDE_AXIS` (0..2; others leave the position). Equal axes do
/// nothing.
pub fn twist_slide(out: &mut BonePose, input: &BonePose, io: &PostIo) {
    let (ia, ib) = (io.s32(P_AXIS), io.s32(P_AXIS2));
    let tw = io.f32(P_TWIST);
    let (lo, hi) = (io.f32(P_SLIDE_MIN), io.f32(P_SLIDE_MAX));
    let slide_axis = io.s32(P_SLIDE_AXIS);
    let gain = io.f32(P_SLIDE_GAIN);
    if ia == ib {
        return;
    }
    // DEVIATION: an axis outside 0..2 is uninitialised in the exe; skipped.
    let (Some(a), Some(b)) = (axis(ia, 1.0), axis(ib, 1.0)) else { return };
    let c = b.cross(a);
    let q = q_in(input);
    let a_rot = rotate_vec_by_quat(a, q);
    let (_, twist) = swing_twist(q, a);
    let slide = clamp(a_rot.dot(c) * gain, lo, hi) / 10.0;
    match slide_axis {
        0 => out.pos[0] = slide,
        1 => out.pos[1] = slide,
        2 => out.pos[2] = slide,
        _ => {}
    }
    write_rot(out, slerp_from_identity(twist, tw));
}

/// Original: 0x004FBD50: `x` below `lo` gives `lo`, above `hi` gives `hi`.
pub fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if hi < x {
        hi
    } else {
        x
    }
}

/// Limits of the two-axis aim (gains and limits in degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimLimits {
    pub gain1: f32,
    pub min1: f32,
    pub max1: f32,
    pub gain2: f32,
    pub min2: f32,
    pub max2: f32,
}

impl AimLimits {
    fn read(io: &PostIo) -> Self {
        Self {
            gain1: io.f32(P_GAIN1),
            min1: io.f32(P_MIN1),
            max1: io.f32(P_MAX1),
            gain2: io.f32(P_GAIN2),
            min2: io.f32(P_MIN2),
            max2: io.f32(P_MAX2),
        }
    }
}

/// The shared body of 0x00E3B3F0 / 0x00E3BAB0: `n` is the aim axis, `a` and
/// `b` the two swing axes (n = a × b). The input rotation `q` turns `n` by
/// `angle` (acos of the normalised dot); the split between the axes is
/// `f = atan2(|n'·a|, |n'·b|) · 2/π`. Swing 1 = (1 − f, or f − 1 when
/// `n'·b` > 0) · angle · gain1 clamped to [min1, max1]°; swing 2 = ±f (sign
/// of `n'·a`) · angle · gain2 clamped to [min2, max2]°. With s = |s1| + |s2|
/// ≥ 1e-10 the new aim is `sin(s2·π/2 / s)·sin s · a + sin(−s1·π/2 / s)·sin s
/// · b + w·n` (w = √clamp(1 − …², 0, 1), negative past s > π/2); the result
/// is the arc from `n` to it.
pub fn aim_core(n: Vec3, a: Vec3, b: Vec3, q: Quat, l: &AimLimits) -> Quat {
    let n2 = rotate_vec_by_quat(n, q);
    let angle = acos_clamped(n.dot(n2) / (n2.length() * n.length()));
    let sb = n2.dot(b) * -1.0;
    let da = n2.dot(a);
    let f = da.abs().atan2(sb.abs()) * std::f32::consts::FRAC_2_PI;
    let g1 = if 0.0 <= sb { 1.0 - f } else { f - 1.0 };
    let s1 = clamp(g1 * angle * l.gain1, l.min1 * DEG, l.max1 * DEG);
    let g2 = if da < 0.0 { -f } else { f };
    let s2 = clamp(g2 * angle * l.gain2, l.min2 * DEG, l.max2 * DEG);
    let sum = s1.abs() + s2.abs();
    let (mut ca, mut cb) = (0.0, 0.0);
    if SUM_EPS <= sum {
        let s = sum.sin();
        let inv = 1.0 / sum;
        ca = (s2 * FRAC_PI_2 * inv).sin() * s;
        cb = (s1 * -FRAC_PI_2 * inv).sin() * s;
    }
    let mut w = clamp(1.0 - ca * ca - cb * cb, 0.0, 1.0).sqrt();
    if FRAC_PI_2 < sum {
        w = -w;
    }
    arc(n, a * ca + b * cb + n * w)
}

/// Original: 0x00E3B3F0 (constraint 0x39156520): [`aim_core`] with unit
/// axes A = `P_AIM_AXIS_A`, B = `P_AIM_AXIS_B` (equal axes do nothing) and
/// n = A × B.
pub fn aim_axes(out: &mut BonePose, input: &BonePose, io: &PostIo) {
    let (ia, ib) = (io.s32(P_AIM_AXIS_A), io.s32(P_AIM_AXIS_B));
    let lim = AimLimits::read(io);
    if ia == ib {
        return;
    }
    // DEVIATION: an axis outside 0..2 is uninitialised in the exe; skipped.
    let (Some(a), Some(b)) = (axis(ia, 1.0), axis(ib, 1.0)) else { return };
    write_rot(out, aim_core(a.cross(b), a, b, q_in(input), &lim));
}

/// The exe's normalise (0x00DDF460) with the zero fallback (0, 1, 0) and the
/// 0x00DD5650 warning.
fn unit(v: Vec3) -> Vec3 {
    if v.length_squared() > 0.0 {
        v.normalize()
    } else {
        Vec3::Y
    }
}

/// Original: 0x00E3BAB0 (constraint 0x62E1D6B0): [`aim_core`] on explicit
/// vectors: n = |`P_DIR`|, side = |n × |`P_UP`||, up = |side × n|; the up
/// vector takes axis A's place and the side axis B's.
pub fn aim_vectors(out: &mut BonePose, input: &BonePose, io: &PostIo) {
    let v = |h: [u32; 3]| Vec3::new(io.f32(h[0]), io.f32(h[1]), io.f32(h[2]));
    let lim = AimLimits::read(io);
    let n = unit(v(P_DIR));
    let up = unit(v(P_UP));
    let side = unit(n.cross(up));
    let up = unit(side.cross(n));
    write_rot(out, aim_core(n, up, side, q_in(input), &lim));
}

/// Original: 0x00E3C3B0's per-entry dispatch with the shared bone checks:
/// the output port's bone (0x00A12210) must exist without flag 0x80, then the
/// input port's bone. `bone(port)` maps a port's bone index to a slot of
/// `bones`. Returns whether the constraint ran.
pub fn run_post_control(
    kind: ConstraintKind,
    io: &PostIo,
    bones: &mut [BonePose],
    bone: impl Fn(i32) -> Option<usize>,
) -> bool {
    let o = io.output(PORT_OUT);
    if o < 0 {
        return false;
    }
    let Some(oi) = bone(o).filter(|&i| i < bones.len()) else { return false };
    if bones[oi].flags & BONE_NO_CONSTRAINT != 0 {
        return false;
    }
    let i = io.input(PORT_IN);
    if i < 0 {
        return false;
    }
    let Some(ii) = bone(i).filter(|&i| i < bones.len()) else { return false };
    let input = bones[ii];
    let out = &mut bones[oi];
    match kind {
        ConstraintKind::AC00 => twist_swing(out, &input, io),
        ConstraintKind::ADE0 => twist_slide(out, &input, io),
        ConstraintKind::B160 => twist_only(out, &input, io),
        ConstraintKind::B3F0 => aim_axes(out, &input, io),
        ConstraintKind::BAB0 => aim_vectors(out, &input, io),
        ConstraintKind::B310 => {
            let f = io.f32(P_FRACTION);
            partial_rot_constraint(Some(out), Some(&input), f, |a, b, t| {
                let qa = Quat::from_xyzw(a[0], a[1], a[2], a[3]);
                let qb = Quat::from_xyzw(b[0], b[1], b[2], b[3]);
                let qb = if qa.dot(qb) < 0.0 { -qb } else { qb };
                let r = qa.slerp(qb, t);
                [r.x, r.y, r.z, r.w]
            })
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(rot: [f32; 3]) -> BonePose {
        BonePose { rot: [rot[0], rot[1], rot[2], 1.0], ..Default::default() }
    }

    fn io(params: &[(u32, u32, u32)]) -> PostIo {
        PostIo {
            outputs: vec![(PORT_OUT, 0)],
            inputs: vec![(PORT_IN, 1)],
            params: params.iter().map(|&(hash, kind, value)| Param { hash, kind, value }).collect(),
        }
    }

    fn f(h: u32, v: f32) -> (u32, u32, u32) {
        (h, 1, v.to_bits())
    }

    #[test]
    fn lookups_follow_kinds() {
        let p = io(&[(P_AXIS, 0, 2), (P_AXIS2, 1, 5), f(P_TWIST, 0.5)]);
        assert_eq!(p.s32(P_AXIS), 2);
        assert_eq!(p.s32(P_AXIS2), 0);
        assert_eq!(p.f32(P_TWIST), 0.5);
        assert_eq!(p.f32(P_AXIS), 0.0);
        assert_eq!(p.output(PORT_OUT), 0);
        assert_eq!(p.input(PORT_OUT), -1);
        assert_eq!(clamp(5.0, 0.0, 1.0), 1.0);
        assert_eq!(clamp(-5.0, 0.0, 1.0), 0.0);
        assert_eq!(clamp(0.5, 0.0, 1.0), 0.5);
    }

    #[test]
    fn twist_keeps_rotation_about_axis() {
        // Input: 0.6 rad about x, axis 0: twist is all of it, swing none.
        let p = io(&[(P_AXIS, 0, 0), f(P_TWIST, 0.5), f(P_SWING, 1.0)]);
        let mut out = pose([0.0; 3]);
        twist_only(&mut out, &pose([0.6, 0.0, 0.0]), &p);
        assert!((out.rot[0] - 0.3).abs() < 1e-4, "{:?}", out.rot);
        let mut out = pose([0.0; 3]);
        twist_swing(&mut out, &pose([0.6, 0.0, 0.0]), &p);
        assert!((out.rot[0] - 0.3).abs() < 1e-4, "{:?}", out.rot);
        // Rotation about y with axis x is all swing.
        let mut out = pose([0.0; 3]);
        twist_swing(&mut out, &pose([0.0, 0.4, 0.0]), &io(&[(P_AXIS, 0, 0), f(P_SWING, 0.5)]));
        assert!((out.rot[1] - 0.2).abs() < 1e-4 && out.rot[0].abs() < 1e-4, "{:?}", out.rot);
    }

    #[test]
    fn twist_slide_writes_position() {
        // A = x, B = y: c = y × x = −z; input 90° about y takes x to −z.
        let p = io(&[
            (P_AXIS, 0, 0),
            (P_AXIS2, 0, 1),
            f(P_TWIST, 1.0),
            f(P_SLIDE_MIN, -100.0),
            f(P_SLIDE_MAX, 100.0),
            (P_SLIDE_AXIS, 0, 1),
            f(P_SLIDE_GAIN, 5.0),
        ]);
        let mut out = pose([0.0; 3]);
        out.pos = [1.0, 2.0, 3.0, 1.0];
        twist_slide(&mut out, &pose([0.0, FRAC_PI_2, 0.0]), &p);
        assert!((out.pos[1] - 0.5).abs() < 1e-4, "{:?}", out.pos);
        assert_eq!(out.pos[0], 1.0);
    }

    #[test]
    fn aim_identity_and_limits() {
        let lim = AimLimits { gain1: 1.0, min1: -90.0, max1: 90.0, gain2: 1.0, min2: -90.0, max2: 90.0 };
        let (a, b) = (Vec3::X, Vec3::Y);
        let r = aim_core(a.cross(b), a, b, Quat::IDENTITY, &lim);
        assert!(r.angle_between(Quat::IDENTITY) < 1e-3);
        // Zero gains: no swing at all.
        let zero = AimLimits { gain1: 0.0, gain2: 0.0, ..lim };
        let r = aim_core(a.cross(b), a, b, Quat::from_rotation_y(0.5), &zero);
        assert!(r.angle_between(Quat::IDENTITY) < 1e-3);
        // A turn about y moves z toward x: the result moves n the same way,
        // limited to 10°.
        let lim10 = AimLimits { min1: -10.0, max1: 10.0, min2: -10.0, max2: 10.0, ..lim };
        let r = aim_core(Vec3::Z, a, b, Quat::from_rotation_y(0.5), &lim10);
        let moved = r * Vec3::Z;
        assert!(moved.x > 0.0);
        assert!((moved.angle_between(Vec3::Z) - 10f32.to_radians()).abs() < 1e-3, "{moved:?}");
    }

    #[test]
    fn dispatch_checks_bones() {
        let p = io(&[(P_AXIS, 0, 0), f(P_TWIST, 1.0)]);
        let mut bones = [pose([0.0; 3]), pose([0.3, 0.0, 0.0])];
        assert!(run_post_control(ConstraintKind::B160, &p, &mut bones, |i| Some(i as usize)));
        assert!((bones[0].rot[0] - 0.3).abs() < 1e-4);
        bones[0].flags = BONE_NO_CONSTRAINT;
        bones[0].rot = [0.0; 4];
        assert!(!run_post_control(ConstraintKind::B160, &p, &mut bones, |i| Some(i as usize)));
        assert_eq!(bones[0].rot[0], 0.0);
    }
}
