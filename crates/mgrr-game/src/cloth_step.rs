//! Stages of the chain (cloth) physics step 0x00A01350, in the exe's order.
//!
//! Ported (batch 14): the model-scale check, the per-node pose gather, the
//! bone-frame axis lock (word 0x2F3), the blend toward the animated pose
//! (word 0x2E5 / node +0xFC) and the stretch limit to the parent target
//! (word 0x2D1). Not ported yet (left in the exe's order as host steps of
//! [`StepHost`]): the external force / velocity integration with the wind
//! passes (its stack slots alias in the decompile; needs an x87 pass), the
//! "et0502_fall" ground clamp, the bone rotation write-back, the collision
//! iterations (word 0x2C4), the length iterations (word 0xB12) and the
//! velocity update. [`step`] runs the ported stages and calls the host for
//! the rest.

use crate::chain_setup::{ChainNode, NodeRef};
use crate::cloth_wind::{transform_normal, BoneMatrix};
use crate::cloth_work::ClothWork;
use bevy::prelude::{Mat4, Vec3};

/// Pin id with no pin bone.
pub const NO_PIN: u16 = 0x0FFF;
/// Pin flag that leaves the node free.
pub const PIN_FREE: u16 = 0x2000;
/// Largest allowed difference of the two scale bones (`0.2`).
pub const SCALE_TOLERANCE: f32 = 0.2;

fn f(cw: &ClothWork, i: usize) -> f32 {
    f32::from_bits(cw.w[i])
}

/// A node held by its pin bone (pin id not 0xFFF, no flag 0x2000).
pub fn pinned(n: &ChainNode) -> bool {
    n.pin != NO_PIN && n.pin & PIN_FREE == 0
}

/// Unit axis of word 0x2F2: 0 x, 2 z, anything else y.
pub fn scale_axis(cw: &ClothWork) -> [f32; 3] {
    match cw.w[0x2F2] {
        0 => [1.0, 0.0, 0.0],
        2 => [0.0, 0.0, 1.0],
        _ => [0.0, 1.0, 0.0],
    }
}

fn len3(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Original: 0x00A01350 (scale part): word 0x2C5 = the model's scale
/// (`+0x74`), or the length of the scale axis turned by the bone of word
/// 0x2E6 when that bone exists. With a second model (word 0x2BF) whose bone
/// (word 0x2E7) gives a length more than 0.2 away, the step resets the nodes
/// (0x009FB990) and stops: `None`.
pub fn model_scale(
    cw: &mut ClothWork,
    model_scale: f32,
    bone: Option<BoneMatrix>,
    second: Option<BoneMatrix>,
) -> Option<f32> {
    let axis = scale_axis(cw);
    let mut s = model_scale;
    if let Some(m) = bone {
        s = len3(transform_normal(axis, &m));
    }
    cw.w[0x2C5] = s.to_bits();
    if cw.w[0x2BF] != 0 {
        if let Some(m) = second {
            if SCALE_TOLERANCE < (s - len3(transform_normal(axis, &m))).abs() {
                return None;
            }
        }
    }
    Some(s)
}

/// Original: 0x00A01350 (pose gather): per node, `+0x90` = its bone's
/// position, `+0x70` = the rest offset turned by the bone plus that
/// position, pinned nodes (with word 0x2BE) take their pin bone's position
/// into `+0x80`; the rest / link lengths are scaled.
pub fn gather(
    cw: &ClothWork,
    nodes: &mut [ChainNode],
    scale: f32,
    bone: impl Fn(u16) -> Option<BoneMatrix>,
) {
    for n in nodes.iter_mut() {
        if let Some(m) = bone(n.bone) {
            n.v90 = m[3];
            let o = transform_normal([n.offset[0], n.offset[1], n.offset[2]], &m);
            n.anim[0] = o[0] + m[3][0];
            n.anim[1] = o[1] + m[3][1];
            n.anim[2] = o[2] + m[3][2];
        }
        if cw.w[0x2BE] != 0 && pinned(n) {
            if let Some(m) = n.pin_bone.and_then(&bone) {
                n.pin_pos = m[3];
            }
        }
        n.len_scaled = n.rest_len * scale;
        n.link_scaled = scale * n.link_len;
    }
}

/// Original: 0x00A01350 (axis lock): with word 0x2F3 in 1..3 every node's
/// position goes into its bone's frame (inverse matrix), loses its x / y / z
/// there and comes back to the world.
pub fn axis_lock(cw: &ClothWork, nodes: &mut [ChainNode], bone: impl Fn(u16) -> Option<BoneMatrix>) {
    let lock = cw.w[0x2F3];
    if !(1..=3).contains(&lock) {
        return;
    }
    for n in nodes.iter_mut() {
        let Some(m) = bone(n.bone) else { continue };
        let m = Mat4::from_cols_array_2d(&m);
        let mut local = m.inverse().transform_point3(Vec3::new(n.pos[0], n.pos[1], n.pos[2]));
        match lock {
            1 => local.x = 0.0,
            2 => local.y = 0.0,
            _ => local.z = 0.0,
        }
        let w = m.transform_point3(local);
        n.pos[0] = w.x;
        n.pos[1] = w.y;
        n.pos[2] = w.z;
    }
}

/// Original: 0x00A01350 (pose blend): word 0x2E5 is capped at 1; each node
/// moves toward its animated position by its own rate (`+0xFC`) when that is
/// positive, else by word 0x2E5 (no move at 0).
pub fn blend_to_pose(cw: &mut ClothWork, nodes: &mut [ChainNode]) {
    if 1.0 < f(cw, 0x2E5) {
        cw.w[0x2E5] = 1.0f32.to_bits();
    }
    let base = f(cw, 0x2E5);
    for n in nodes.iter_mut() {
        let rate = if 0.0 < n.original_rate { n.original_rate } else { base };
        if 0.0 < rate {
            for k in 0..4 {
                n.pos[k] += (n.anim[k] - n.pos[k]) * rate;
            }
        }
    }
}

/// The vector a [`NodeRef`] points at.
pub fn target(nodes: &[ChainNode], r: NodeRef) -> [f32; 4] {
    match r {
        NodeRef::Pos(i) => nodes[i].pos,
        NodeRef::V90(i) => nodes[i].v90,
        NodeRef::VA0(i) => nodes[i].va0,
    }
}

/// Original: 0x00A01350 (stretch limit): with word 0x2D1 > 0, pinned and
/// fixed nodes go back to `+0x80`, then a node farther than its scaled rest
/// length from its parent target (`+0xB0`) is pulled toward it by
/// (distance − length) × word 0x2D1 (w lerped by the same factor). Nodes are
/// done in order, so later nodes see earlier results.
pub fn stretch_limit(cw: &ClothWork, nodes: &mut [ChainNode]) {
    let k = f(cw, 0x2D1);
    if !(0.0 < k) {
        return;
    }
    for i in 0..nodes.len() {
        if pinned(&nodes[i]) || nodes[i].fixed {
            nodes[i].pos = nodes[i].pin_pos;
        }
        let Some(up) = nodes[i].up else { continue };
        let t = target(nodes, up);
        let n = &mut nodes[i];
        let d = [t[0] - n.pos[0], t[1] - n.pos[1], t[2] - n.pos[2]];
        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        if n.len_scaled * n.len_scaled < d2 {
            let dist = d2.sqrt();
            let s = (dist - n.len_scaled) * k / dist;
            n.pos[0] += d[0] * s;
            n.pos[1] += d[1] * s;
            n.pos[2] += d[2] * s;
            n.pos[3] += s * (t[3] - n.pos[3]);
        }
    }
}

/// The parts of 0x00A01350 that are not ported yet, in the exe's order.
pub trait StepHost {
    /// 0x009FB990: put every node back on its bone.
    fn reset_nodes(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode]);
    /// Sphere update (0x009FBC50), data / global wind steps (0x009FF5B0 or
    /// 0x009FF680, 0x009FF660) and 0x00A07820 on the model.
    fn pre(&mut self, cw: &mut ClothWork, dt: f32);
    /// Force / velocity integration with the wind passes (dt > 0).
    fn integrate(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode], dt: f32);
    /// "et0502_fall" ground clamp (word 0x2EB).
    fn ground(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode]);
    /// Bone write-back, collision and length iterations, velocities.
    fn solve(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode], dt: f32);
}

/// Inputs of one step from the model.
pub struct StepModel<'a> {
    /// Model `+0x74`.
    pub scale: f32,
    /// Model flags `+0x4C8` (bits 0..1 drop the model).
    pub flags_4c8: u32,
    /// 0x00A12210.
    pub bone: &'a dyn Fn(u16) -> Option<BoneMatrix>,
}

/// Original: 0x00A01350 (chain physics step, partial; see the module notes).
/// Needs words 0 (owner), 6 (node count) and 0x2BC (model) set; a model with
/// `+0x4C8` bits 0..1 clears word 0x2BC and stops. A pending reset (word
/// 0x2F5) puts the nodes back first; word 0x2F6 bit 31 skips the step.
pub fn step(cw: &mut ClothWork, nodes: &mut [ChainNode], model: &StepModel, dt: f32, host: &mut dyn StepHost) {
    if cw.w[0] == 0 || cw.w[6] == 0 || cw.w[0x2BC] == 0 || nodes.is_empty() {
        return;
    }
    if model.flags_4c8 & 3 != 0 {
        cw.w[0x2BC] = 0;
        return;
    }
    if cw.w[0x2F5] != 0 {
        host.reset_nodes(cw, nodes);
    }
    if cw.w[0x2F6] & 0x8000_0000 != 0 {
        return;
    }
    let first = (model.bone)(cw.w[0x2E6] as u16);
    let second = if cw.w[0x2BF] != 0 { (model.bone)(cw.w[0x2E7] as u16) } else { None };
    let Some(scale) = model_scale(cw, model.scale, first, second) else {
        host.reset_nodes(cw, nodes);
        return;
    };
    host.pre(cw, dt);
    gather(cw, nodes, scale, model.bone);
    if 0.0 < dt {
        host.integrate(cw, nodes, dt);
    }
    axis_lock(cw, nodes, model.bone);
    cw.w[0x2F1] = 0;
    if cw.w[0x2EB] != 0 {
        host.ground(cw, nodes);
    }
    blend_to_pose(cw, nodes);
    stretch_limit(cw, nodes);
    host.solve(cw, nodes, dt);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident(p: [f32; 3], s: f32) -> BoneMatrix {
        [[s, 0.0, 0.0, 0.0], [0.0, s, 0.0, 0.0], [0.0, 0.0, s, 0.0], [p[0], p[1], p[2], 1.0]]
    }

    fn node(pin: u16) -> ChainNode {
        ChainNode { pin, ..Default::default() }
    }

    #[test]
    fn scale_from_bone_and_tolerance() {
        let mut cw = ClothWork::default();
        assert_eq!(model_scale(&mut cw, 1.5, None, None), Some(1.5));
        assert_eq!(model_scale(&mut cw, 1.5, Some(ident([0.0; 3], 2.0)), None), Some(2.0));
        assert_eq!(f32::from_bits(cw.w[0x2C5]), 2.0);
        cw.w[0x2BF] = 1;
        assert_eq!(model_scale(&mut cw, 1.0, Some(ident([0.0; 3], 2.0)), Some(ident([0.0; 3], 2.1))), Some(2.0));
        assert_eq!(model_scale(&mut cw, 1.0, Some(ident([0.0; 3], 2.0)), Some(ident([0.0; 3], 2.5))), None);
    }

    #[test]
    fn gather_and_blend() {
        let mut cw = ClothWork::default();
        cw.w[0x2BE] = 1;
        let mut n = vec![node(5), node(NO_PIN)];
        n[0].offset = [1.0, 0.0, 0.0, 0.0];
        n[0].rest_len = 2.0;
        n[0].pin_bone = Some(5);
        let bone = |id: u16| Some(ident([id as f32, 0.0, 0.0], 1.0));
        gather(&cw, &mut n, 0.5, bone);
        assert_eq!(n[0].anim[0], 1.0);
        assert_eq!(n[0].pin_pos[0], 5.0);
        assert_eq!(n[0].len_scaled, 1.0);
        assert_eq!(n[1].pin_pos, [0.0; 4]);
        cw.w[0x2E5] = 3.0f32.to_bits();
        n[1].anim = [4.0, 0.0, 0.0, 0.0];
        n[0].original_rate = 0.5;
        n[0].pos = [3.0, 0.0, 0.0, 0.0];
        blend_to_pose(&mut cw, &mut n);
        assert_eq!(f32::from_bits(cw.w[0x2E5]), 1.0);
        assert_eq!(n[1].pos[0], 4.0);
        assert_eq!(n[0].pos[0], 2.0);
    }

    #[test]
    fn stretch_and_axis_lock() {
        let mut cw = ClothWork::default();
        cw.w[0x2D1] = 0.5f32.to_bits();
        let mut n = vec![node(NO_PIN), node(NO_PIN)];
        n[1].up = Some(NodeRef::Pos(0));
        n[1].len_scaled = 1.0;
        n[1].pos = [3.0, 0.0, 0.0, 0.0];
        stretch_limit(&cw, &mut n);
        assert!((n[1].pos[0] - 2.0).abs() < 1e-6);
        cw.w[0x2F3] = 2;
        n[1].pos = [1.0, 2.0, 3.0, 0.0];
        axis_lock(&cw, &mut n, |_| Some(ident([0.0, 5.0, 0.0], 1.0)));
        assert_eq!([n[1].pos[0], n[1].pos[1], n[1].pos[2]], [1.0, 5.0, 3.0]);
    }
}
