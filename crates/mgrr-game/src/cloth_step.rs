//! Stages of the chain (cloth) physics step 0x00A01350, in the exe's order.
//!
//! Here: the model-scale check, the per-node pose gather, the bone-frame
//! axis lock (word 0x2F3), the blend toward the animated pose (word 0x2E5 /
//! node +0xFC), the stretch limit to the parent target (word 0x2D1) and
//! [`step`], which runs every stage in the exe's order; the later stages
//! (force, integration, ground clamp, rotation pass, collision / length
//! iterations, velocities, bone write-back, twist fix-up) are in
//! [`crate::cloth_solve`]. [`StepHost`] supplies the engine calls (node
//! reset, sphere / wind updates, the ground ray, bones, model refresh).

use crate::chain_setup::{ChainNode, NodeRef};
use crate::cloth_wind::{transform_normal, BoneMatrix};
use crate::cloth_solve::{self, Bones, GroundFrame};
use crate::cloth_work::{ClothWork, Sphere};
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

/// What 0x00A01350 needs from the game around the chain.
pub trait StepHost: Bones {
    /// 0x009FB990: put every node back on its bone.
    fn reset_nodes(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode]);
    /// Word 0x2ED (0x009FFDF0, else word 4 = 0), sphere update (0x009FBC50),
    /// data wind step (0x009FF5B0, or 0x009FF680 after 0x009FFDF0), global
    /// wind step (0x009FF660) and 0x00A07820 on the model.
    fn pre(&mut self, cw: &mut ClothWork, dt: f32);
    /// 0x0090B490 ray (mask 0x1E, "et0502_fall"): the hit point.
    fn ground_ray(&mut self, from: [f32; 4], to: [f32; 4]) -> Option<[f32; 4]>;
    /// 0x00A17B00 on the model (bones refreshed after the write-back).
    fn refresh_model(&mut self);
}

/// Inputs of one step from the model.
pub struct StepModel<'a> {
    /// Model `+0x74`.
    pub scale: f32,
    /// Model flags `+0x4C8` (bits 0..1 drop the model).
    pub flags_4c8: u32,
    /// 0x00A12210.
    pub bone: &'a dyn Fn(u16) -> Option<BoneMatrix>,
    /// Model world matrix `+0x10`.
    pub world: BoneMatrix,
    /// The word 0x2BD model's `+0x10` matrix, when there is one.
    pub second_world: Option<BoneMatrix>,
    /// 0x00A12210 on the word 0x2BD model.
    pub second_bone: &'a dyn Fn(u16) -> Option<BoneMatrix>,
    /// Ground clamp frames of the chain's model and of the word 0x2BF model.
    pub ground: Option<GroundFrame>,
    pub ground_second: Option<GroundFrame>,
    /// The work's collision spheres (words 9 / 0xA).
    pub spheres: &'a [Sphere],
}

/// Original: 0x00A01350 (chain physics step). Needs words 0 (owner), 6
/// (node count) and 0x2BC (model) set; a model with `+0x4C8` bits 0..1
/// clears word 0x2BC and stops. A pending reset (word 0x2F5) puts the
/// nodes back first (and zeroes this step's velocities); word 0x2F6 bit 31
/// skips the step. The debug drawing of the third argument
/// (0x00F96100 spheres, 0x009F7A90, 0x009FC170) is not ported.
pub fn step(cw: &mut ClothWork, nodes: &mut [ChainNode], model: &StepModel, dt: f32, host: &mut dyn StepHost) {
    if cw.w[0] == 0 || cw.w[6] == 0 || cw.w[0x2BC] == 0 || nodes.is_empty() {
        return;
    }
    if model.flags_4c8 & 3 != 0 {
        cw.w[0x2BC] = 0;
        return;
    }
    let reset = cw.w[0x2F5] != 0;
    if reset {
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
    let frame = cloth_solve::force_frame(cw, model.world, model.second_world, |on_second, id| {
        if on_second {
            (model.second_bone)(id)
        } else {
            (model.bone)(id)
        }
    });
    let force = cloth_solve::force(cw, &frame);
    if 0.0 < dt {
        cloth_solve::integrate(cw, nodes, force, dt);
    }
    axis_lock(cw, nodes, model.bone);
    cw.w[0x2F1] = 0;
    if cw.w[0x2EB] != 0 {
        let on_second = cw.w[0x2BF] != 0;
        let fr = if on_second { model.ground_second } else { model.ground };
        if let Some(fr) = fr {
            cloth_solve::ground_clamp(cw, nodes, &fr, on_second, |a, b| host.ground_ray(a, b));
        }
    }
    blend_to_pose(cw, nodes);
    stretch_limit(cw, nodes);
    cloth_solve::rotate_pass(cw, nodes, host, 1.0 / scale);
    let c = cloth_solve::Collide { spheres: model.spheres, dt, closest: &cloth_solve::closest_point };
    cloth_solve::iterate(cw, nodes, &c);
    cloth_solve::velocities(cw, nodes, dt, reset);
    cloth_solve::write_back(cw, nodes, host);
    cloth_solve::twist_fix(nodes, host);
    host.refresh_model();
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

    struct Host {
        bones: std::collections::HashMap<u16, BoneMatrix>,
        refreshed: bool,
    }
    impl Bones for Host {
        fn get(&mut self, id: u16) -> Option<BoneMatrix> {
            self.bones.get(&id).copied()
        }
        fn set(&mut self, id: u16, m: BoneMatrix) {
            self.bones.insert(id, m);
        }
        fn refresh(&mut self, _: u16) {}
        fn mark(&mut self, _: u16) {}
    }
    impl StepHost for Host {
        fn reset_nodes(&mut self, _: &mut ClothWork, _: &mut [ChainNode]) {}
        fn pre(&mut self, _: &mut ClothWork, _: f32) {}
        fn ground_ray(&mut self, _: [f32; 4], _: [f32; 4]) -> Option<[f32; 4]> {
            None
        }
        fn refresh_model(&mut self) {
            self.refreshed = true;
        }
    }

    #[test]
    fn full_step_swings_free_node_under_force() {
        let mut cw = ClothWork::default();
        cw.w[0] = 1;
        cw.w[6] = 2;
        cw.w[0x2BC] = 1;
        cw.w[0x2E6] = 0xFFF;
        cw.w[0x2D0] = (-2i32) as u32;
        cw.w[0x2CD] = (-10.0f32).to_bits();
        cw.w[0x2E8] = 1.0f32.to_bits();
        cw.w[0x2C2] = 1.0f32.to_bits();
        cw.w[0x2C4] = (1 << 16) | 1;
        let mut n = vec![node(5), node(NO_PIN)];
        n[0].bone = 0;
        n[0].pin_bone = Some(0);
        n[0].parent = NO_PIN;
        n[0].up = Some(NodeRef::V90(0));
        n[1].bone = 1;
        n[1].parent = 0;
        n[1].link = NO_PIN;
        n[1].up = Some(NodeRef::Pos(0));
        n[1].offset = [1.0, 0.0, 0.0, 0.0];
        n[1].axis = [1.0, 0.0, 0.0, 0.0];
        n[1].rest_len = 1.0;
        n[1].rot_limit = 4.0;
        n[1].up_k = 1.0;
        n[1].pos = [1.0, 0.0, 0.0, 0.0];
        let mut h = Host { bones: Default::default(), refreshed: false };
        h.bones.insert(0, ident([0.0; 3], 1.0));
        h.bones.insert(1, ident([0.0; 3], 1.0));
        let bones = h.bones.clone();
        let bone = move |id: u16| bones.get(&id).copied();
        let none = |_: u16| None;
        cw.w[0x2BE] = 1;
        let model = StepModel {
            scale: 1.0,
            flags_4c8: 0,
            bone: &bone,
            world: ident([0.0; 3], 1.0),
            second_world: None,
            second_bone: &none,
            ground: None,
            ground_second: None,
            spheres: &[],
        };
        step(&mut cw, &mut n, &model, 0.1, &mut h);
        assert!(h.refreshed);
        // the free node fell (force −10·dt) and stays at the rest length
        assert!(n[1].pos[1] < 0.0);
        let p = n[1].pos;
        assert!(((p[0] * p[0] + p[1] * p[1]).sqrt() - 1.0).abs() < 1e-4, "{p:?}");
        assert!(n[1].v40[1] < 0.0);
        // its bone turned toward it
        let ax = transform_normal([1.0, 0.0, 0.0], &h.bones[&1]);
        assert!((ax[0] - p[0]).abs() < 1e-4 && (ax[1] - p[1]).abs() < 1e-4);
    }
}
