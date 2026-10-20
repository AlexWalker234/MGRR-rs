//! Chain (cloth) physics setup from the `_clp` / `_clh` / `_clw` files
//! (`Engine: chain physics / cParts`, 0x00A039E0..0x00A04490).
//!
//! The cloth work ([`ClothWork`], 0xBE0 bytes) gets its settings from the
//! CLOTH_HEADER, then one 0x100-byte [`ChainNode`] per CLOTH_WK_LIST record.
//! Node links the exe keeps as pointers into other nodes (`+0xB0..+0xC4`)
//! are [`NodeRef`]s here.

use crate::cloth_bxm::{self, Bxm, NodeRec};
use crate::cloth_wind::{BoneMatrix, ClothArrays};
use crate::cloth_work::ClothWork;

/// Angle step between neighbouring nodes' phase (`DAT_0163CF60`, 5°).
pub const PHASE_STEP: f32 = 0.087_266_46;

/// A pointer from one node into a node's vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRef {
    /// `node + 0x50` (position).
    Pos(usize),
    /// `node + 0x90`.
    V90(usize),
    /// `node + 0xA0`.
    VA0(usize),
}

/// One 0x100-byte chain node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainNode {
    /// `+0x0`: bone id; `+0x2` parent (`no_up`), `+0x4` child (`no_down`),
    /// `+0x6` link (`no_side`, bit 0x8000 = take the target's own parent
    /// link), `+0x8` side link (`no_poly`), `+0xA` pin bone (`no_fix`).
    pub bone: u16,
    pub parent: u16,
    pub child: u16,
    pub link: u16,
    pub side: u16,
    pub pin: u16,
    /// `+0xC`: rest length (|offset|).
    pub rest_len: f32,
    /// `+0x10`: bind distance to the link bone.
    pub link_len: f32,
    /// `+0x1C`: phase angle.
    pub phase: f32,
    /// `+0x20`: rest offset (to the child, or from the parent).
    pub offset: [f32; 4],
    /// `+0x30`: unit axis of the offset.
    pub axis: [f32; 4],
    /// `+0x40`.
    pub v40: [f32; 4],
    /// `+0x50`: position; `+0x60` previous position.
    pub pos: [f32; 4],
    pub prev: [f32; 4],
    /// `+0xB0`: parent target (own `+0x90` when unlinked); `+0xB8` its
    /// `+0xA0` companion.
    pub up: Option<NodeRef>,
    pub up_a0: Option<NodeRef>,
    /// `+0xB4` / `+0xBC`: link targets.
    pub link_to: Option<NodeRef>,
    pub link_a0: Option<NodeRef>,
    /// `+0xC0` / `+0xC4`: side targets.
    pub side_up: Option<NodeRef>,
    pub side_pos: Option<NodeRef>,
    /// `+0xC8`: parent stiffness; `+0xCC` link stiffness.
    pub up_k: f32,
    pub link_k: f32,
    /// `+0xD0`: rotation limit; `+0xD4`, `+0xD8` zeroed.
    pub rot_limit: f32,
    /// `+0xE0`: (1, 0, 0, ·).
    pub ve0: [f32; 4],
    /// `+0xF0`: the node bone (index of the bone record); `+0xF4` the pin
    /// bone.
    pub bone_ok: bool,
    pub pin_bone: Option<u16>,
    /// `+0xFC`: original rate.
    pub original_rate: f32,
    /// `+0x14` / `+0x18`: rest / link length times the model scale (cloth
    /// step, 0x00A01350).
    pub len_scaled: f32,
    pub link_scaled: f32,
    /// `+0x70`: animated position (bone frame + rest offset).
    pub anim: [f32; 4],
    /// `+0x80`: pin position (the pin bone's).
    pub pin_pos: [f32; 4],
    /// `+0x90`: the node bone's position; `+0xA0` its companion vector.
    pub v90: [f32; 4],
    pub va0: [f32; 4],
    /// `+0xD4`: fixed node (follows `+0x80` like a pinned one).
    pub fixed: bool,
    /// `+0xF8`: per-step weight (1 each step; 0.25 past 1.25 × the
    /// rotation limit).
    pub weight: f32,
    /// `+0xD8`: twist fix-up toward the link bone after the bone write-back
    /// (0x00A01350); setup zeroes it and no ported code sets it.
    pub twist: bool,
}

impl Default for ChainNode {
    fn default() -> Self {
        Self {
            bone: 0,
            parent: 0,
            child: 0,
            link: 0,
            side: 0,
            pin: 0,
            rest_len: 0.0,
            link_len: 0.0,
            phase: 0.0,
            offset: [0.0; 4],
            axis: [0.0; 4],
            v40: [0.0; 4],
            pos: [0.0; 4],
            prev: [0.0; 4],
            up: None,
            up_a0: None,
            link_to: None,
            link_a0: None,
            side_up: None,
            side_pos: None,
            up_k: 0.0,
            link_k: 0.0,
            rot_limit: 0.0,
            ve0: [0.0; 4],
            bone_ok: false,
            pin_bone: None,
            original_rate: 0.0,
            len_scaled: 0.0,
            link_scaled: 0.0,
            anim: [0.0; 4],
            pin_pos: [0.0; 4],
            v90: [0.0; 4],
            va0: [0.0; 4],
            fixed: false,
            weight: 0.0,
            twist: false,
        }
    }
}

/// The model the chain is built on.
pub trait ChainModel {
    /// 0x00A12210: the bone's world matrix, `None` for a missing bone.
    fn bone_matrix(&self, id: u16) -> Option<BoneMatrix>;
    /// 0x00A06DE0 + 0x00A06EC0: bind world position (w = 1) when the model
    /// has a skeleton (`+0x330`). DEVIATION: without one the exe reads
    /// uninitialised stack; zero here.
    fn bind_world(&self, id: u16) -> [f32; 4];
}

/// The chain's node array and setup state.
#[derive(Debug, Clone, Default)]
pub struct Chain {
    pub nodes: Vec<ChainNode>,
}

fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

fn wrap_pi(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

fn find_other(nodes: &[ChainNode], i: usize, bone: u16) -> Option<usize> {
    nodes.iter().enumerate().find(|(j, n)| *j != i && n.bone == bone).map(|(j, _)| j)
}

/// Original: 0x00A039E0 (chain physics setup). `recs` are the CLOTH_WK_LIST
/// records; `up_k` the parent stiffness (0.5 from the callers). Returns
/// false when a referenced bone is missing (nodes stay allocated) or there
/// are no records. `warn` gets `DAT_0163D0AC` (zero offset) and
/// `DAT_0165C40C` (allocation failure, unreachable here).
/// DEVIATION: the w words the exe fills from an uninitialised local
/// (`+0x1C` .. `+0x4C` / `+0xEC`) are 0.
pub fn setup_nodes(
    cw: &mut ClothWork,
    arr: &mut ClothArrays,
    chain: &mut Chain,
    model: &impl ChainModel,
    model_handle: u32,
    owner: u32,
    recs: &[NodeRec],
    recs_handle: u32,
    up_k: f32,
    mut warn: impl FnMut(u32),
) -> bool {
    if recs.is_empty() || recs_handle == 0 {
        return false;
    }
    arr.alloc_nodes(cw, recs.len() as u32);
    chain.nodes = vec![ChainNode::default(); recs.len()];
    let mut phase = 0.0f32;
    for (i, r) in recs.iter().enumerate() {
        let n = &mut chain.nodes[i];
        n.bone = r.no;
        n.parent = r.no_up;
        n.child = r.no_down;
        n.link = r.no_side;
        n.side = r.no_poly;
        n.pin = r.no_fix;
        n.rot_limit = r.rot_limit;
        n.offset = [r.offset[0], r.offset[1], r.offset[2], 1.0];
        n.ve0 = [1.0, 0.0, 0.0, 0.0];
        n.original_rate = r.original_rate;
        let Some(m) = model.bone_matrix(n.bone) else { return false };
        n.bone_ok = true;
        if n.child == 0xFFF {
            if n.parent != 0xFFF {
                if model.bone_matrix(n.parent).is_none() {
                    return false;
                }
                n.offset = sub4(model.bind_world(n.bone), model.bind_world(n.parent));
            }
        } else {
            if model.bone_matrix(n.child).is_none() {
                return false;
            }
            n.offset = sub4(model.bind_world(n.child), model.bind_world(n.bone));
        }
        n.phase = phase;
        phase = wrap_pi(phase + PHASE_STEP);
        let o = n.offset;
        let l2 = o[0] * o[0] + o[1] * o[1] + o[2] * o[2];
        if l2 <= 0.0 {
            n.axis = [0.0, 1.0, 0.0, 0.0];
        } else {
            let l = l2.sqrt();
            n.axis = [o[0] / l, o[1] / l, o[2] / l, o[3]];
        }
        if l2 == 0.0 {
            // Unreachable after the branch above (kept: the exe's guard).
            warn(0x0163_D0AC);
        }
        n.up = Some(NodeRef::V90(i));
        n.link_to = None;
        n.side_up = None;
        n.side_pos = None;
        n.rest_len = l2.sqrt();
        let mut p = [0.0f32; 4];
        for k in 0..3 {
            p[k] = o[0] * m[0][k] + o[1] * m[1][k] + o[2] * m[2][k] + m[3][k];
        }
        n.pos = p;
        n.prev = p;
        n.v40 = [0.0; 4];
        if n.pin != 0xFFF {
            n.pin_bone = model.bone_matrix(n.pin & 0xFFF).map(|_| n.pin & 0xFFF);
        }
    }
    // Parent links.
    for i in 0..chain.nodes.len() {
        chain.nodes[i].up_k = 1.0;
        let parent = chain.nodes[i].parent;
        if parent != 0xFFF {
            if let Some(j) = find_other(&chain.nodes, i, parent) {
                let n = &mut chain.nodes[i];
                n.up_k = up_k;
                n.up = Some(NodeRef::Pos(j));
                n.up_a0 = Some(NodeRef::VA0(j));
            }
        }
    }
    // Links.
    for i in 0..chain.nodes.len() {
        chain.nodes[i].link_k = 1.0;
        let link = chain.nodes[i].link;
        if link & 0xFFF == 0xFFF {
            continue;
        }
        if model.bone_matrix(chain.nodes[i].bone).is_none() {
            return false;
        }
        if let Some(j) = find_other(&chain.nodes, i, link & 0xFFF) {
            let (t, ta) = if link & 0x8000 == 0 {
                (Some(NodeRef::Pos(j)), Some(NodeRef::VA0(j)))
            } else {
                (chain.nodes[j].up, chain.nodes[j].up_a0)
            };
            if model.bone_matrix(chain.nodes[j].bone).is_none() {
                return false;
            }
            let a = model.bind_world(chain.nodes[i].bone);
            let b = model.bind_world(link);
            let d = sub4(b, a);
            let n = &mut chain.nodes[i];
            n.link_to = t;
            n.link_a0 = ta;
            n.link_len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            n.link_k = 0.5;
        }
    }
    // Side links.
    for i in 0..chain.nodes.len() {
        let side = chain.nodes[i].side;
        if side & 0xFFF == 0xFFF {
            continue;
        }
        if model.bone_matrix(chain.nodes[i].bone).is_none() {
            return false;
        }
        if let Some(j) = find_other(&chain.nodes, i, side & 0xFFF) {
            let up = chain.nodes[j].up;
            let n = &mut chain.nodes[i];
            n.side_up = up;
            n.side_pos = Some(NodeRef::Pos(j));
        }
    }
    cw.w[0x2BD] = owner;
    cw.w[0x2BE] = owner;
    cw.w[8] = recs_handle;
    cw.w[0x2BC] = model_handle;
    cw.w[0] = 1;
    true
}

/// Byte offsets (from `+0xB00`) the 28 CLOTH_HEADER words go to, by word;
/// `None` = not copied (word 0 is the node count, word 4 is split in two
/// half-words at `+0xB10` / `+0xB12`).
const SETTINGS_DEST: [Option<usize>; 28] = [
    None,
    Some(0xB04),
    Some(0xB08),
    Some(0xB0C),
    None,
    Some(0xB18),
    Some(0xB30),
    Some(0xB34),
    Some(0xB38),
    Some(0xB40),
    Some(0xB44),
    Some(0xB50),
    Some(0xB54),
    Some(0xB58),
    Some(0xB60),
    Some(0xB70),
    Some(0xB74),
    Some(0xB78),
    Some(0xB80),
    Some(0xB84),
    Some(0xB94),
    Some(0xBD0),
    Some(0xBCC),
    Some(0xBB0),
    Some(0xBB4),
    Some(0xBB8),
    Some(0xBBC),
    Some(0xBA0),
];

/// Original: 0x00A04230 (chain physics init from a `_clp` file). The
/// settings (0x009FAC50 defaults, 0x009FFAE0) go into the work: the
/// iteration counts are the half-words of word 4 (`+0xB10` / `+0xB12`), the
/// three vectors at `+0xB30`, `+0xB50`, `+0xB70` get w = 1. Then the node
/// records (0x009FFB90) and [`setup_nodes`]; a failed setup frees the nodes
/// (0x009FC5E0) but the init still succeeds. False without a file.
#[allow(clippy::too_many_arguments)]
pub fn init_from_file<B: Bxm>(
    cw: &mut ClothWork,
    arr: &mut ClothArrays,
    chain: &mut Chain,
    file: Option<&B>,
    model: &impl ChainModel,
    model_handle: u32,
    owner: u32,
    up_k: f32,
    warn: impl FnMut(u32),
) -> bool {
    let Some(x) = file else { return false };
    let Some(s) = cloth_bxm::load_settings(Some(x)) else { return false };
    for (k, d) in SETTINGS_DEST.iter().enumerate() {
        if let Some(off) = d {
            cw.w[off / 4] = s[k];
        }
    }
    cw.w[0xB10 / 4] = s[4];
    let one = 1.0f32.to_bits();
    cw.w[0xB3C / 4] = one;
    cw.w[0xB5C / 4] = one;
    cw.w[0xB7C / 4] = one;
    let count = s[0] as usize;
    let mut recs = vec![NodeRec::default(); count];
    if cloth_bxm::load_nodes(Some(x), &mut recs) != 0 && !setup_nodes(cw, arr, chain, model, model_handle, owner, &recs, 1, up_k, warn) {
        arr.free_nodes(cw);
        chain.nodes.clear();
    }
    true
}

/// One 0x40-byte collision shape built by 0x00A040E0 (`+0` / `+2` bones,
/// `+4`, `+8`, `+0x10..` and `+0x20..` vectors with w = 1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeRec {
    pub bone_a: u16,
    pub bone_b: u16,
    pub w4: u32,
    pub w8: u32,
    pub v10: [f32; 3],
    pub v20: [f32; 3],
}

/// Original: 0x00A040E0 (chain collision shapes from 0x24-byte records).
/// Both bones of every record must exist, else the shapes are freed and the
/// call fails; on success the owner goes to `+0xAFC`. DEVIATION: word `+0x3C`
/// (an uninitialised local in the exe) is 0.
pub fn setup_shapes(cw: &mut ClothWork, arr: &mut ClothArrays, model: &impl ChainModel, owner: u32, recs: Option<&[ShapeRec]>) -> bool {
    let n = recs.map_or(0, |r| r.len());
    arr.alloc_spheres(cw, n as u32);
    let free = |cw: &mut ClothWork, arr: &mut ClothArrays| {
        if arr.spheres.take().is_some() {
            cw.w[9] = 0;
        }
    };
    let Some(recs) = recs else {
        free(cw, arr);
        return false;
    };
    let one = 1.0f32;
    for (i, r) in recs.iter().enumerate() {
        let s = &mut arr.spheres.as_mut().expect("allocated")[i];
        s[0] = f32::from_bits(r.bone_a as u32 | (r.bone_b as u32) << 16);
        s[1] = f32::from_bits(r.w4);
        s[2] = f32::from_bits(r.w8);
        s[4..7].copy_from_slice(&r.v10);
        s[7] = one;
        s[8..11].copy_from_slice(&r.v20);
        s[11] = one;
        s[12..16].fill(0.0);
        if model.bone_matrix(r.bone_a).is_none() || model.bone_matrix(r.bone_b).is_none() {
            free(cw, arr);
            return false;
        }
    }
    cw.w[0xAFC / 4] = owner;
    true
}

/// Original: 0x00A04420 (`_clh` hit shapes): CLOTH_AT_NUM records
/// (0x009FCB40 / 0x009FCBD0) into [`setup_shapes`].
pub fn load_hit_shapes<B: Bxm>(
    cw: &mut ClothWork,
    arr: &mut ClothArrays,
    model: &impl ChainModel,
    file: Option<&B>,
    owner: u32,
    read: impl Fn(&B, i32) -> ShapeRec,
) {
    let Some(x) = file else { return };
    let n = cloth_bxm::at_num(Some(x));
    if n == 0 {
        return;
    }
    let mut recs = vec![ShapeRec::default(); n as usize];
    if cloth_bxm::load_ats(Some(x), &mut recs, read) != 0 {
        setup_shapes(cw, arr, model, owner, Some(&recs));
    }
}

/// Original: 0x00A04490 (`_clw` wind sources): CLOTH_WIND_NUM records
/// (0x009FCD20 / 0x009FFCA0) into 0x009FBB20.
pub fn load_wind_sources<B: Bxm>(cw: &mut ClothWork, file: Option<&B>, owner: u32) {
    let Some(x) = file else { return };
    let n = cloth_bxm::wind_num(Some(x));
    if n == 0 {
        return;
    }
    let mut recs = vec![[0u32; 17]; n as usize];
    if cloth_bxm::load_winds(Some(x), &mut recs) != 0 {
        cw.setup_data_winds(owner, 1, &recs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct M;
    impl ChainModel for M {
        fn bone_matrix(&self, id: u16) -> Option<BoneMatrix> {
            (id < 0x10).then(|| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, id as f32, 0.0, 1.0]])
        }
        fn bind_world(&self, id: u16) -> [f32; 4] {
            [0.0, -(id as f32), 0.0, 1.0]
        }
    }

    fn rec(no: u16, up: u16, down: u16) -> NodeRec {
        NodeRec { no, no_up: up, no_down: down, ..Default::default() }
    }

    #[test]
    fn chain_of_three() {
        let mut cw = ClothWork::default();
        let mut arr = ClothArrays::default();
        let mut ch = Chain::default();
        let recs = [rec(1, 0xFFF, 2), rec(2, 1, 3), rec(3, 2, 0xFFF)];
        assert!(setup_nodes(&mut cw, &mut arr, &mut ch, &M, 9, 7, &recs, 1, 0.5, |_| {}));
        let n = &ch.nodes;
        assert_eq!(n[0].offset, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(n[0].axis, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(n[0].rest_len, 1.0);
        assert_eq!(n[0].pos, [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(n[2].offset, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!((n[0].up, n[0].up_k), (Some(NodeRef::V90(0)), 1.0));
        assert_eq!((n[1].up, n[1].up_k), (Some(NodeRef::Pos(0)), 0.5));
        assert!((n[2].phase - 2.0 * PHASE_STEP).abs() < 1e-6);
        assert_eq!((cw.w[0], cw.w[0x2BC], cw.w[0x2BD], cw.w[6]), (1, 9, 7, 3));
    }

    #[test]
    fn missing_bone_fails() {
        let mut cw = ClothWork::default();
        let mut arr = ClothArrays::default();
        let mut ch = Chain::default();
        assert!(!setup_nodes(&mut cw, &mut arr, &mut ch, &M, 9, 7, &[rec(0x20, 0xFFF, 0xFFF)], 1, 0.5, |_| {}));
        assert_eq!(cw.w[0], 0);
    }

    #[test]
    fn shapes_need_both_bones() {
        let mut cw = ClothWork::default();
        let mut arr = ClothArrays::default();
        let ok = [ShapeRec { bone_a: 1, bone_b: 2, ..Default::default() }];
        assert!(setup_shapes(&mut cw, &mut arr, &M, 3, Some(&ok)));
        assert_eq!(cw.w[0xAFC / 4], 3);
        let bad = [ShapeRec { bone_a: 1, bone_b: 0x40, ..Default::default() }];
        assert!(!setup_shapes(&mut cw, &mut arr, &M, 3, Some(&bad)));
        assert_eq!(cw.w[9], 0);
    }
}
