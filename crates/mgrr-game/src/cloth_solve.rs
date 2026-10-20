//! Later stages of the chain (cloth) physics step 0x00A01350, in the exe's
//! order: force frame and integration, the "et0502_fall" ground clamp, the
//! bone rotation pass with its angle limit, the collision iterations (word
//! 0x2C4 low half) with the nested length iterations (high half, byte
//! 0xB12), the velocity update, the bone write-back and the twist fix-up.
//! Read from the decompile and, where its stack slots alias, from the `L:`
//! listing (notes in `docs/re/functions.md` at 0x00A01350).
//!
//! Matrices are D3D row-vector [`BoneMatrix`]es (row 3 = translation).

use crate::area_geom::closest_on_triangle;
use crate::chain_setup::{ChainNode, NodeRef};
use crate::cloth_step::{pinned, target, NO_PIN, PIN_FREE};
use crate::cloth_wind::{transform_normal, BoneMatrix};
use crate::cloth_work::{push_out, push_out_offset, ClothWork, Sphere};
use crate::engine_math::acos_clamped;
use crate::follow_cam::wrap;
use bevy::prelude::{Mat4, Vec4};
use std::f32::consts::FRAC_PI_2;

/// Smallest turn the rotation passes apply (`DAT_0163E0B8`).
pub const MIN_TURN: f32 = 1.0e-4;
/// Largest turn the rotation passes apply (`DAT_0165C3FC`).
pub const MAX_TURN: f32 = 3.141_492_8;
/// Distance below which a node counts as sitting on its parent (× scaled
/// rest length, `DAT_0163DAFC`).
pub const NEAR: f32 = 0.001;
/// Length used then (× scaled rest length, `DAT_0163B728`).
pub const NEAR_LEN: f32 = 0.1;
/// Past this × the angle limit the node weight drops (`DAT_0163C7BC`).
pub const OVER_LIMIT: f32 = 1.25;
/// That weight (`DAT_0163CB1C`).
pub const OVER_WEIGHT: f32 = 0.25;
/// Cap of 1/dt in the velocity update (`DAT_0163B618`).
pub const INV_DT_MAX: f32 = 10.0;
/// Ray of the ground clamp: from 1 above to 5 below, collision mask 0x1E.
pub const GROUND_UP: f32 = 1.0;
pub const GROUND_DOWN: f32 = 5.0;
pub const GROUND_MASK: u32 = 0x1E;
pub const GROUND_RAY_NAME: &str = "et0502_fall";

fn f(cw: &ClothWork, i: usize) -> f32 {
    f32::from_bits(cw.w[i])
}

/// Bone access of the model the chain runs on.
pub trait Bones {
    /// The bone's world matrix (bone +0x10); `None` for a missing bone.
    fn get(&mut self, id: u16) -> Option<BoneMatrix>;
    /// Replace the bone's world matrix.
    fn set(&mut self, id: u16, m: BoneMatrix);
    /// 0x00A15310: bring the world matrix up to date when bone flags +0xA2
    /// have neither 0x8000 nor 4.
    fn refresh(&mut self, id: u16);
    /// Bone flags +0xA2 |= 0x20 (written by the physics).
    fn mark(&mut self, id: u16);
}

/// D3D matrix product `a * b`.
pub fn mat_mul(a: &BoneMatrix, b: &BoneMatrix) -> BoneMatrix {
    let mut o = [[0.0; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            o[r][c] = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    o
}

/// D3DXMatrixRotationAxis (axis normalised first).
pub fn rot_axis(axis: [f32; 3], angle: f32) -> BoneMatrix {
    let l = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let [x, y, z] = if l > 0.0 { [axis[0] / l, axis[1] / l, axis[2] / l] } else { axis };
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.0],
        [t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.0],
        [t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// D3DXMatrixRotationX.
pub fn rot_x(angle: f32) -> BoneMatrix {
    let (s, c) = angle.sin_cos();
    [[1.0, 0.0, 0.0, 0.0], [0.0, c, s, 0.0], [0.0, -s, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// D3DXMatrixInverse (the transposed bevy matrix has the same inverse).
pub fn mat_inverse(m: &BoneMatrix) -> BoneMatrix {
    Mat4::from_cols_array_2d(m).inverse().to_cols_array_2d()
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn xyz(v: [f32; 4]) -> [f32; 3] {
    [v[0], v[1], v[2]]
}

/// The exe's inlined safe normalise: a zero (or negative) square length
/// gives +y; a NaN component logs `DAT_0163D0AC` and gives +y as well.
pub fn safe_unit(v: [f32; 3]) -> [f32; 3] {
    let l2 = dot3(v, v);
    if !(0.0 < l2) || v.iter().any(|c| c.is_nan()) {
        return [0.0, 1.0, 0.0];
    }
    let l = l2.sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Mutable access to the vector a [`NodeRef`] points at.
pub fn target_mut(nodes: &mut [ChainNode], r: NodeRef) -> &mut [f32; 4] {
    match r {
        NodeRef::Pos(i) => &mut nodes[i].pos,
        NodeRef::V90(i) => &mut nodes[i].v90,
        NodeRef::VA0(i) => &mut nodes[i].va0,
    }
}

fn add_to(nodes: &mut [ChainNode], r: NodeRef, d: [f32; 4], k: f32) {
    let t = target_mut(nodes, r);
    for i in 0..4 {
        t[i] += d[i] * k;
    }
}

/// Original: 0x00A01350 (force frame): with word 0x2D0 ≥ -1 the model's
/// world matrix (+0x10), replaced by the second model's (word 0x2BD) when
/// there is one, then with word 0x2D0 ≥ 0 by that bone's matrix (on the
/// second model when word 0x2F4 is set and it exists). Below -1 the frame
/// is a uniform scale by word 0x2C5.
pub fn force_frame(
    cw: &ClothWork,
    world: BoneMatrix,
    second_world: Option<BoneMatrix>,
    bone: impl Fn(bool, u16) -> Option<BoneMatrix>,
) -> BoneMatrix {
    let s = f(cw, 0x2C5);
    let sel = cw.w[0x2D0] as i32;
    let mut m = [[s, 0.0, 0.0, 0.0], [0.0, s, 0.0, 0.0], [0.0, 0.0, s, 0.0], [0.0, 0.0, 0.0, 1.0]];
    if -2 < sel {
        m = second_world.unwrap_or(world);
        if 0 <= sel {
            let on_second = cw.w[0x2F4] != 0 && second_world.is_some();
            if let Some(b) = bone(on_second, sel as u16) {
                m = b;
            }
        }
    }
    m
}

/// Original: 0x00A01350 (force): words 0x2CC..0x2CE turned by the frame.
/// DEVIATION: the exe's w is an unwritten stack word; 0 here.
pub fn force(cw: &ClothWork, frame: &BoneMatrix) -> [f32; 4] {
    let v = transform_normal([f(cw, 0x2CC), f(cw, 0x2CD), f(cw, 0x2CE)], frame);
    [v[0], v[1], v[2], 0.0]
}

/// Original: 0x00A01350 (integration, dt > 0): previous = position, then
/// position += force·dt + velocity (+0x40)·dt, the data winds (0x009FF550)
/// and local winds (0x009FB780); pinned / fixed nodes go back to +0x80;
/// weight (+0xF8) = 1.
pub fn integrate(cw: &ClothWork, nodes: &mut [ChainNode], force: [f32; 4], dt: f32) {
    for n in nodes.iter_mut() {
        n.prev = n.pos;
        for k in 0..4 {
            n.pos[k] += force[k] * dt;
        }
        for k in 0..4 {
            n.pos[k] += n.v40[k] * dt;
        }
        cw.apply_data_winds(&mut n.pos, dt);
        cw.apply_local_winds(&mut n.pos, dt);
        if pinned(n) || n.fixed {
            n.pos = n.pin_pos;
        }
        n.weight = 1.0;
    }
}

/// Model frame used by the ground clamp: position +0x50, the matrix at
/// +0xB0 (back to the world) and the one at +0xF0 (into the clamp frame).
#[derive(Clone, Copy, Debug)]
pub struct GroundFrame {
    pub pos: [f32; 4],
    pub m_b0: BoneMatrix,
    pub m_f0: BoneMatrix,
}

fn coord(v: [f32; 3], m: &BoneMatrix) -> [f32; 3] {
    let t = transform_normal(v, m);
    [t[0] + m[3][0], t[1] + m[3][1], t[2] + m[3][2]]
}

/// Original: 0x00A01350 ("et0502_fall" ground clamp, word 0x2EB). The frame
/// is the model of word 0x2BF when set, else the chain's model. The model
/// position in the clamp frame casts a ray (0x0090B490, mask 0x1E) from 1
/// above to 5 below; the floor is the hit height, or that position's height
/// + word 0x2F0 without a hit. Free nodes below the floor are lifted to it
/// (in the clamp frame); word 0x2F1 = 1 when that happens on the chain's
/// own model (the exe does not set it on the 0x2BF branch).
pub fn ground_clamp(
    cw: &mut ClothWork,
    nodes: &mut [ChainNode],
    frame: &GroundFrame,
    second: bool,
    mut ray: impl FnMut([f32; 4], [f32; 4]) -> Option<[f32; 4]>,
) {
    let p = coord(xyz(frame.pos), &frame.m_f0);
    let w = frame.pos[3];
    let mut floor = f(cw, 0x2F0) + p[1];
    let from = [p[0], p[1] + GROUND_UP, p[2], w];
    let to = [p[0], p[1] - GROUND_DOWN, p[2], w];
    if let Some(hit) = ray(from, to) {
        floor = hit[1];
    }
    for n in nodes.iter_mut() {
        if pinned(n) {
            continue;
        }
        let mut l = coord(xyz(n.pos), &frame.m_f0);
        if l[1] < floor {
            l[1] = floor;
            let b = coord(l, &frame.m_b0);
            n.pos[0] = b[0];
            n.pos[1] = b[1];
            n.pos[2] = b[2];
            if !second {
                cw.w[0x2F1] = 1;
            }
        }
    }
}

/// Original: 0x00A01350 (bone rotation pass after the stretch limit): each
/// node bone turns its rest axis (+0x30) toward the node from its parent
/// target (+0xB0); the turn is limited by +0xD0 (raised toward word 0x2E3
/// by word 0x2E4), softened by word 0x2C1 past the limit, and drops the
/// node weight to 0.25 past 1.25 × the limit. The bone moves to the target
/// and the node is put back at target + the turned axis × length / scale
/// (length ≥ 0.1 × rest when the node sits on the target, ≤ rest × word
/// 0x2E8). The exe's other branch on `DAT_01B7B374` (0 in the image, no
/// writers found) only differs in w and is not taken.
pub fn rotate_pass<B: Bones + ?Sized>(cw: &ClothWork, nodes: &mut [ChainNode], bones: &mut B, inv_scale: f32) {
    for i in 0..nodes.len() {
        let id = nodes[i].bone;
        bones.refresh(id);
        let (Some(mut m), Some(up)) = (bones.get(id), nodes[i].up) else { continue };
        let t = target(nodes, up);
        let n = &mut nodes[i];
        let a = safe_unit(transform_normal(xyz(n.axis), &m));
        let d = [n.pos[0] - t[0], n.pos[1] - t[1], n.pos[2] - t[2]];
        let d2 = dot3(d, d);
        let mut len = d2.sqrt();
        let mut dir = if d2 > 0.0 { safe_unit(d) } else { [0.0, 1.0, 0.0] };
        if len < n.len_scaled * NEAR {
            if len == 0.0 {
                let o = xyz(n.offset);
                dir = if dot3(o, o) > 0.0 { safe_unit(o) } else { [0.0, 1.0, 0.0] };
            }
            len = n.len_scaled * NEAR_LEN;
        }
        let cap = n.len_scaled * f(cw, 0x2E8);
        if cap < len {
            len = cap;
        }
        let mut angle = acos_clamped(dot3(dir, a));
        if MIN_TURN < angle && angle < MAX_TURN {
            let axis = cross3(a, dir);
            let mut lim = n.rot_limit;
            if lim < f(cw, 0x2E3) {
                lim = (1.0 - f(cw, 0x2E4)) * lim + f(cw, 0x2E4) * f(cw, 0x2E3);
            }
            if lim < angle {
                if OVER_LIMIT * lim < angle {
                    n.weight = OVER_WEIGHT;
                }
                angle = (1.0 - f(cw, 0x2C1)) * lim + angle * f(cw, 0x2C1);
            }
            if axis != [0.0; 3] {
                m = mat_mul(&m, &rot_axis(axis, angle));
            }
        }
        m[3][0] = t[0];
        m[3][1] = t[1];
        m[3][2] = t[2];
        let l = len * inv_scale;
        let v = transform_normal([n.axis[0] * l, n.axis[1] * l, n.axis[2] * l], &m);
        n.pos = [v[0] + t[0], v[1] + t[1], v[2] + t[2], n.axis[3] * l + t[3]];
        bones.set(id, m);
    }
}

/// Collision inputs: the work's spheres (word 1 enables them).
pub struct Collide<'a> {
    pub spheres: &'a [Sphere],
    pub dt: f32,
    /// 0x00D90BF0 for the triangle push (overridable in tests).
    pub closest: &'a dyn Fn([f32; 4], [f32; 4], [f32; 4], [f32; 4]) -> [f32; 3],
}

/// 0x00D90BF0 as the triangle push wants it.
pub fn closest_point(p: [f32; 4], a: [f32; 4], b: [f32; 4], c: [f32; 4]) -> [f32; 3] {
    let q = closest_on_triangle(Vec4::from(p), Vec4::from(a), Vec4::from(b), Vec4::from(c));
    [q.x, q.y, q.z]
}

fn push_tri(cw: &ClothWork, nodes: &mut [ChainNode], refs: [NodeRef; 3], c: &Collide) {
    // The exe passes three pointers; copies are pushed and written back
    // (identical refs never occur in the chain data).
    let mut v = refs.map(|r| target(nodes, r));
    let [a, b, d] = &mut v;
    cw.push_triangle([a, b, d], c.spheres, f(cw, 0x2C6), f(cw, 0x2E1) * c.dt, c.closest);
    for (r, nv) in refs.into_iter().zip(v) {
        *target_mut(nodes, r) = nv;
    }
}

fn avg(vs: &[[f32; 4]]) -> [f32; 4] {
    let k = if vs.len() == 2 { 0.5 } else { 0.333_333_34 };
    let mut o = [0.0; 4];
    for (i, o) in o.iter_mut().enumerate() {
        *o = vs.iter().map(|v| v[i]).sum::<f32>() * k;
    }
    o
}

/// Original: 0x00A01350 (one collision iteration, word 1 set): the
/// accumulators +0xA0 are cleared first (by the caller); without word
/// 0x2EE the node triangles (parent target, node, side targets +0xC0 /
/// +0xC4, order flipped by side flag 0x4000) are pushed out (0x009FB210);
/// every node is pushed out (0x009FADB0); with word 0x2EE the midpoints to
/// the parent and link targets and the two side triangles' centres are
/// pushed out (0x009FAFB0) and the offset added to the node and the points
/// involved (the parent target only when +0xC8 < 1). Radius word 0x2C6,
/// rate word 0x2E1 × dt. Debug spheres are not drawn.
pub fn collide(cw: &ClothWork, nodes: &mut [ChainNode], c: &Collide) {
    let (r, k, s) = (f(cw, 0x2C6), f(cw, 0x2E1) * c.dt, f(cw, 0x2C5));
    if cw.w[0x2EE] == 0 {
        for i in 0..nodes.len() {
            let n = &nodes[i];
            let (Some(su), Some(sp), Some(up)) = (n.side_up, n.side_pos, n.up) else { continue };
            let own = NodeRef::Pos(i);
            if n.side & 0x4000 == 0 {
                push_tri(cw, nodes, [up, own, su], c);
                push_tri(cw, nodes, [su, own, sp], c);
            } else {
                push_tri(cw, nodes, [up, su, own], c);
                push_tri(cw, nodes, [su, sp, own], c);
            }
        }
    }
    for i in 0..nodes.len() {
        let axis = nodes[i].axis;
        push_out(&mut nodes[i].pos, axis, c.spheres, s, r, k);
        if cw.w[0x2EE] == 0 {
            continue;
        }
        let n = nodes[i].clone();
        let own = NodeRef::Pos(i);
        let apply = |nodes: &mut [ChainNode], pts: &[NodeRef], moved: &[NodeRef]| {
            let vs: Vec<[f32; 4]> = pts.iter().map(|r| target(nodes, *r)).collect();
            let o = push_out_offset(avg(&vs), c.spheres, s, r, k);
            add_to(nodes, own, o, 1.0);
            for m in moved {
                add_to(nodes, *m, o, 1.0);
            }
        };
        if let Some(up) = n.up {
            let moved = [up];
            apply(nodes, &[up, own], if n.up_k < 1.0 { &moved[..] } else { &[] });
        }
        if let Some(lk) = n.link_to {
            apply(nodes, &[own, lk], &[lk]);
        }
        if let (Some(up), Some(su), Some(sp)) = (n.up, n.side_up, n.side_pos) {
            apply(nodes, &[su, own], &[su]);
            apply(nodes, &[own, su, up], &[up, su]);
            apply(nodes, &[sp, su, own], &[su, sp]);
        }
    }
}

/// Original: 0x00A01350 (one length iteration): per node, the link target
/// (+0xB4, length +0x18, stiffness word 0x2C3) and then the parent target
/// (+0xB0, length +0x14) pull the node and push the target back, split by
/// the node's mass ratio +0xC8; only stretched pairs unless word 0x2EC.
/// With word 0x2EF the node's share goes into its accumulator +0xA0 and the
/// target's share into the +0xBC / +0xB8 accumulator; after the pass the
/// accumulators are added, cleared, and pinned / fixed nodes reset.
pub fn lengths(cw: &ClothWork, nodes: &mut [ChainNode]) {
    let deferred = cw.w[0x2EF] != 0;
    let always = cw.w[0x2EC] != 0;
    for i in 0..nodes.len() {
        for (tr, acc, rest, k) in [
            (nodes[i].link_to, nodes[i].link_a0, nodes[i].link_scaled, f(cw, 0x2C3)),
            (nodes[i].up, nodes[i].up_a0, nodes[i].len_scaled, 1.0),
        ] {
            let Some(tr) = tr else { continue };
            let t = target(nodes, tr);
            let p = nodes[i].pos;
            let d = [t[0] - p[0], t[1] - p[1], t[2] - p[2], t[3] - p[3]];
            let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if !(0.0 < d2 && (rest * rest < d2 || always)) {
                continue;
            }
            let fct = (d2.sqrt() - rest) * k / d2.sqrt();
            let mass = nodes[i].up_k;
            let back = -((1.0 - mass) * fct);
            if !deferred {
                add_to(nodes, NodeRef::Pos(i), d, fct * mass);
                add_to(nodes, tr, d, back);
            } else {
                add_to(nodes, NodeRef::VA0(i), d, fct * mass);
                if let Some(acc) = acc {
                    add_to(nodes, acc, d, back);
                }
            }
        }
    }
    for n in nodes.iter_mut() {
        if deferred {
            for k in 0..4 {
                n.pos[k] += n.va0[k];
            }
        }
        // DEVIATION: the exe's w is an unwritten stack word; 0 here.
        n.va0 = [0.0; 4];
        if pinned(n) || n.fixed {
            n.pos = n.pin_pos;
        }
    }
}

/// Original: 0x00A01350 (iterations): word 0x2C4's low half times: clear
/// the accumulators, collide (word 1), then the high half (byte 0xB12)
/// length passes.
pub fn iterate(cw: &ClothWork, nodes: &mut [ChainNode], c: &Collide) {
    let outer = cw.w[0x2C4] & 0xFFFF;
    let inner = cw.w[0x2C4] >> 16;
    for _ in 0..outer {
        for n in nodes.iter_mut() {
            // DEVIATION: w is an unwritten stack word in the exe; 0 here.
            n.va0 = [0.0; 4];
        }
        if cw.w[1] != 0 {
            collide(cw, nodes, c);
        }
        for _ in 0..inner {
            lengths(cw, nodes);
        }
    }
}

/// Original: 0x00A01350 (velocities): with dt > 0, +0x40 = (position −
/// previous) × word 0x2C2 × min(1/dt, 10) × weight; zero after a reset in
/// this step.
pub fn velocities(cw: &ClothWork, nodes: &mut [ChainNode], dt: f32, reset: bool) {
    let mut inv = 1.0 / dt;
    if INV_DT_MAX < inv {
        inv = INV_DT_MAX;
    }
    if !(0.0 < dt) {
        return;
    }
    let damp = f(cw, 0x2C2);
    for n in nodes.iter_mut() {
        for k in 0..4 {
            n.v40[k] = (n.pos[k] - n.prev[k]) * damp * inv * n.weight;
        }
        if reset {
            n.v40 = [0.0; 4];
        }
    }
}

/// Original: 0x00A01350 (bone write-back): a node without a parent bone
/// copies its bone's translation into its parent target; pinned / fixed
/// nodes reset; free nodes with a pin bone (flag 0x2000, word 0x2BE) take
/// the pin bone's matrix and sit at its rest offset; the rest turn their
/// bone's axis onto the node (no limit) and move it to the parent target.
/// Every bone is marked (flags +0xA2 |= 0x20).
pub fn write_back<B: Bones + ?Sized>(cw: &ClothWork, nodes: &mut [ChainNode], bones: &mut B) {
    for i in 0..nodes.len() {
        let id = nodes[i].bone;
        let Some(m0) = bones.get(id) else { continue };
        if nodes[i].parent == NO_PIN {
            if let Some(up) = nodes[i].up {
                *target_mut(nodes, up) = m0[3];
            }
        }
        bones.refresh(id);
        let mut m = bones.get(id).unwrap_or(m0);
        let n = &mut nodes[i];
        if pinned(n) || n.fixed {
            n.pos = n.pin_pos;
        }
        let pin_copy = n.pin != NO_PIN && n.pin & PIN_FREE != 0 && cw.w[0x2BE] != 0;
        let pin_m = if pin_copy { n.pin_bone.and_then(|p| bones.get(p)) } else { None };
        if let Some(pm) = pin_m {
            m = pm;
            let n = &mut nodes[i];
            let v = transform_normal(xyz(n.offset), &pm);
            n.pos[0] = v[0] + pm[3][0];
            n.pos[1] = v[1] + pm[3][1];
            n.pos[2] = v[2] + pm[3][2];
        } else if let Some(up) = nodes[i].up {
            let t = target(nodes, up);
            let n = &nodes[i];
            let a = safe_unit(transform_normal(xyz(n.axis), &m));
            let d = safe_unit([n.pos[0] - t[0], n.pos[1] - t[1], n.pos[2] - t[2]]);
            let angle = acos_clamped(dot3(d, a));
            if MIN_TURN < angle && angle < MAX_TURN {
                let axis = cross3(a, d);
                if axis != [0.0; 3] {
                    m = mat_mul(&m, &rot_axis(axis, angle));
                }
            }
            m[3][0] = t[0];
            m[3][1] = t[1];
            m[3][2] = t[2];
        }
        bones.set(id, m);
        bones.mark(id);
    }
}

/// Original: 0x00A01350 (twist fix-up): a node with a link bone (+0x6) and
/// +0xD8 set turns its bone about its own x so the link node's bone lies on
/// the bone's local +z (−z when +0xE8 < 0), measured as atan2(z, y) in the
/// bone's y/z plane minus ±π/2 and wrapped (0x00DDBA30); the translation
/// is kept.
pub fn twist_fix<B: Bones + ?Sized>(nodes: &[ChainNode], bones: &mut B) {
    for (i, n) in nodes.iter().enumerate() {
        if n.link == NO_PIN || !n.twist {
            continue;
        }
        let want = n.link & 0x0FFF;
        let Some(j) = nodes.iter().enumerate().position(|(j, o)| j != i && o.bone == want) else { continue };
        let (Some(m), Some(mj)) = (bones.get(n.bone), bones.get(nodes[j].bone)) else { continue };
        let inv = mat_inverse(&m);
        let l = coord(xyz(mj[3]), &inv);
        let (y, z) = (l[1], l[2]);
        if y * y + z * z <= 0.0 {
            continue;
        }
        let base = if n.ve0[2] < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        let ang = wrap(z.atan2(y) - base);
        let mut r = mat_mul(&rot_x(ang), &m);
        r[3][0] = m[3][0];
        r[3][1] = m[3][1];
        r[3][2] = m[3][2];
        bones.set(n.bone, r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident(p: [f32; 3]) -> BoneMatrix {
        [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [p[0], p[1], p[2], 1.0]]
    }

    #[derive(Default)]
    struct B(std::collections::HashMap<u16, BoneMatrix>, Vec<u16>);
    impl Bones for B {
        fn get(&mut self, id: u16) -> Option<BoneMatrix> {
            self.0.get(&id).copied()
        }
        fn set(&mut self, id: u16, m: BoneMatrix) {
            self.0.insert(id, m);
        }
        fn refresh(&mut self, _: u16) {}
        fn mark(&mut self, id: u16) {
            self.1.push(id);
        }
    }

    fn free() -> ChainNode {
        ChainNode { pin: NO_PIN, parent: NO_PIN, link: NO_PIN, ..Default::default() }
    }

    #[test]
    fn rotation_matrices_match_d3dx() {
        let m = rot_axis([0.0, 0.0, 2.0], FRAC_PI_2);
        let v = transform_normal([1.0, 0.0, 0.0], &m);
        assert!((v[1] - 1.0).abs() < 1e-6 && v[0].abs() < 1e-6);
        let r = rot_x(FRAC_PI_2);
        let v = transform_normal([0.0, 1.0, 0.0], &r);
        assert!((v[2] - 1.0).abs() < 1e-6);
        let inv = mat_inverse(&ident([1.0, 2.0, 3.0]));
        assert_eq!(inv[3][..3], [-1.0, -2.0, -3.0]);
        assert_eq!(safe_unit([0.0; 3]), [0.0, 1.0, 0.0]);
        assert_eq!(safe_unit([f32::NAN, 1.0, 0.0]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn force_frame_and_integration() {
        let mut cw = ClothWork::default();
        cw.w[0x2C5] = 2.0f32.to_bits();
        cw.w[0x2D0] = (-2i32) as u32;
        let fr = force_frame(&cw, ident([5.0; 3]), None, |_, _| None);
        assert_eq!(fr[0][0], 2.0);
        cw.w[0x2CD] = (-1.0f32).to_bits();
        let fv = force(&cw, &fr);
        assert_eq!(fv, [0.0, -2.0, 0.0, 0.0]);
        cw.w[0x2D0] = 0;
        cw.w[0x2F4] = 1;
        let fr = force_frame(&cw, ident([0.0; 3]), Some(ident([1.0; 3])), |second, _| second.then(|| ident([9.0; 3])));
        assert_eq!(fr[3][0], 9.0);
        let mut n = vec![free(), ChainNode { pin: 3, ..free() }];
        n[0].pos = [1.0, 1.0, 0.0, 0.0];
        n[0].v40 = [1.0, 0.0, 0.0, 0.0];
        n[1].pin_pos = [7.0, 0.0, 0.0, 0.0];
        integrate(&cw, &mut n, [0.0, -2.0, 0.0, 0.0], 0.5);
        assert_eq!(n[0].prev, [1.0, 1.0, 0.0, 0.0]);
        assert_eq!(n[0].pos, [1.5, 0.0, 0.0, 0.0]);
        assert_eq!(n[1].pos[0], 7.0);
        assert_eq!(n[0].weight, 1.0);
    }

    #[test]
    fn ground_lifts_free_nodes() {
        let mut cw = ClothWork::default();
        cw.w[0x2F0] = 0.25f32.to_bits();
        let fr = GroundFrame { pos: [0.0, 1.0, 0.0, 1.0], m_b0: ident([0.0; 3]), m_f0: ident([0.0; 3]) };
        let mut n = vec![free(), ChainNode { pin: 2, ..free() }];
        n[0].pos = [0.0, 0.5, 0.0, 0.0];
        n[1].pos = [0.0, 0.5, 0.0, 0.0];
        let mut seen = None;
        ground_clamp(&mut cw, &mut n, &fr, false, |a, b| {
            seen = Some((a[1], b[1]));
            None
        });
        assert_eq!(seen, Some((2.0, -4.0)));
        assert_eq!(n[0].pos[1], 1.25);
        assert_eq!(n[1].pos[1], 0.5);
        assert_eq!(cw.w[0x2F1], 1);
        n[0].pos[1] = 0.0;
        ground_clamp(&mut cw, &mut n, &fr, true, |_, _| Some([0.0, 0.75, 0.0, 0.0]));
        assert_eq!(n[0].pos[1], 0.75);
    }

    #[test]
    fn rotate_pass_turns_bone_and_places_node() {
        let mut cw = ClothWork::default();
        cw.w[0x2E8] = 10.0f32.to_bits();
        cw.w[0x2C1] = 1.0f32.to_bits();
        let mut n = vec![free(), free()];
        n[0].pos = [0.0, 0.0, 0.0, 1.0];
        n[1].up = Some(NodeRef::Pos(0));
        n[1].bone = 1;
        n[1].axis = [1.0, 0.0, 0.0, 0.0];
        n[1].len_scaled = 1.0;
        n[1].rot_limit = 3.0;
        n[1].pos = [0.0, 2.0, 0.0, 0.0];
        let mut b = B::default();
        b.0.insert(1, ident([5.0, 5.0, 5.0]));
        rotate_pass(&cw, &mut n, &mut b, 0.5);
        let m = b.0[&1];
        let ax = transform_normal([1.0, 0.0, 0.0], &m);
        assert!((ax[1] - 1.0).abs() < 1e-5, "{ax:?}");
        assert_eq!(m[3][..3], [0.0, 0.0, 0.0]);
        assert!((n[1].pos[1] - 1.0).abs() < 1e-5 && n[1].pos[0].abs() < 1e-5);
        // limit: angle capped toward +0xD0 with word 0x2C1 = 0 → exactly the limit
        cw.w[0x2C1] = 0;
        n[1].rot_limit = 0.5;
        n[1].pos = [0.0, 2.0, 0.0, 0.0];
        b.0.insert(1, ident([0.0; 3]));
        rotate_pass(&cw, &mut n, &mut b, 1.0);
        let ax = transform_normal([1.0, 0.0, 0.0], &b.0[&1]);
        assert!((ax[1] - 0.5f32.sin()).abs() < 1e-5);
        assert_eq!(n[1].weight, OVER_WEIGHT);
    }

    #[test]
    fn lengths_split_by_mass() {
        let mut cw = ClothWork::default();
        let mut n = vec![free(), free()];
        n[1].up = Some(NodeRef::Pos(0));
        n[1].len_scaled = 1.0;
        n[1].up_k = 0.5;
        n[1].pos = [3.0, 0.0, 0.0, 0.0];
        lengths(&cw, &mut n);
        assert_eq!(n[1].pos[0], 2.0);
        assert_eq!(n[0].pos[0], 1.0);
        cw.w[0x2EF] = 1;
        n[0].pos = [0.0; 4];
        n[1].pos = [3.0, 0.0, 0.0, 0.0];
        n[1].up_a0 = Some(NodeRef::VA0(0));
        lengths(&cw, &mut n);
        assert_eq!(n[1].pos[0], 2.0);
        assert_eq!(n[0].pos[0], 1.0);
        assert_eq!(n[0].va0, [0.0; 4]);
    }

    #[test]
    fn iterate_counts_and_velocity() {
        let mut cw = ClothWork::default();
        cw.w[0x2C4] = (2 << 16) | 1;
        let mut n = vec![free(), free()];
        n[1].up = Some(NodeRef::Pos(0));
        n[1].len_scaled = 1.0;
        n[1].up_k = 1.0;
        n[1].pos = [5.0, 0.0, 0.0, 0.0];
        let c = Collide { spheres: &[], dt: 1.0, closest: &closest_point };
        iterate(&cw, &mut n, &c);
        assert_eq!(n[1].pos[0], 1.0);
        cw.w[0x2C2] = 0.5f32.to_bits();
        n[1].prev = [0.0; 4];
        n[1].weight = 1.0;
        velocities(&cw, &mut n, 0.05, false);
        assert_eq!(n[1].v40[0], 5.0);
        velocities(&cw, &mut n, 0.05, true);
        assert_eq!(n[1].v40, [0.0; 4]);
    }

    #[test]
    fn collide_pushes_out_of_sphere() {
        let mut cw = ClothWork::default();
        cw.w[0x2C5] = 1.0f32.to_bits();
        cw.w[0x2E1] = 1.0f32.to_bits();
        let mut n = vec![free()];
        n[0].pos = [0.5, 0.0, 0.0, 0.0];
        let s = [Sphere { centre: [0.0; 4], radius: 1.0 }];
        let c = Collide { spheres: &s, dt: 1.0, closest: &closest_point };
        collide(&cw, &mut n, &c);
        assert!((n[0].pos[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn write_back_and_twist() {
        let cw = ClothWork::default();
        let mut n = vec![free(), free()];
        n[0].bone = 0;
        n[0].up = Some(NodeRef::V90(0));
        n[1].bone = 1;
        n[1].parent = 0;
        n[1].up = Some(NodeRef::Pos(0));
        n[1].axis = [0.0, 1.0, 0.0, 0.0];
        n[1].pos = [1.0, 0.0, 0.0, 0.0];
        let mut b = B::default();
        b.0.insert(0, ident([0.0, 0.0, 0.0]));
        b.0.insert(1, ident([3.0, 3.0, 3.0]));
        write_back(&cw, &mut n, &mut b);
        let m = b.0[&1];
        assert_eq!(m[3][..3], [0.0, 0.0, 0.0]);
        assert!((transform_normal([0.0, 1.0, 0.0], &m)[0] - 1.0).abs() < 1e-5);
        assert_eq!(b.1, vec![0, 1]);
        // twist: node 0 links bone 1 sitting on its local +y → turned to +z
        let mut t = vec![free(), free()];
        t[0].link = 1;
        t[0].twist = true;
        t[1].bone = 1;
        b.0.insert(0, ident([0.0; 3]));
        b.0.insert(1, ident([0.0, 2.0, 0.0]));
        twist_fix(&t, &mut b);
        let m = b.0[&0];
        let l = coord([0.0, 2.0, 0.0], &mat_inverse(&m));
        assert!((l[2] - 2.0).abs() < 1e-5 && l[1].abs() < 1e-5, "{l:?}");
    }
}
