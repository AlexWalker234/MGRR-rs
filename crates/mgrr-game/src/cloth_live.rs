//! Live chain (cloth) physics on a model part: the `_0_0_clp/clw/clh.bxm`
//! set of the part's DAT loaded at spawn (0x00A92380, the same set-0 load
//! `BehaviorAppBase` init 0x00A91E90 runs), set up on the part's bones
//! (0x00A04230 → 0x00A039E0) and stepped from the part's late update
//! (0x00A9D3E0 → 0x00A01350) with the object's time scale.
//!
//! Raiden's cloth data (checked on the install): the hair `pl0101`
//! (`pl0101_0_0_clp.bxm`, 23 nodes on bones 0x600.., and a `clw` wind
//! file) and the blade `pl0102` (`pl0102_0_0_clp.bxm`, the 6-node tassel on
//! bones 0xA01..0xA06); neither has a `clh` file. The body `pl0100` and the
//! logic DAT `pl0010` carry none.
//!
//! [`ClothBones`] is the model the chain sees: bone id → the part
//! skeleton's index (`Skeleton::index_of`, the WMB id table 0x00A06DE0) →
//! that bone's **world** matrix (character transform × the part's
//! model-space matrix, as bone `+0x10` holds it in the exe). The step writes
//! bones back into it; [`ClothBones::model_space`] turns them back into the
//! part's skinning pose.

use crate::chain_setup::{self, Chain, ChainModel, ChainNode, NodeRef};
use crate::cloth_bxm::{self, Bxm};
use crate::cloth_solve::Bones;
use crate::cloth_step::{self, StepHost, StepModel};
use crate::cloth_wind::{self, BoneMatrix, ClothArrays};
use crate::cloth_wind_drive::{self, WorldWind};
use crate::cloth_work::{ClothWork, Sphere};
use crate::enemy::item::Lcg;
use crate::obj_base_a9g::{self, UpdateHost, UpdateState};
use bevy::prelude::{Mat4, Vec3};
use mgrr_anim::{Pose, Skeleton};

// ---------------------------------------------------------------------------
// BXM tree over the port's reader
// ---------------------------------------------------------------------------

/// A BXM document as the index tree [`Bxm`] walks (node 0 = the document's
/// root element, as 0x00E041C0 returns it). The exe's value readers are the
/// `sys::InputBxmArchive` text readers (replaced by `mgrr-formats`): the
/// value text is parsed as a number / three numbers.
pub struct BxmTree {
    nodes: Vec<TreeNode>,
}

struct TreeNode {
    name: String,
    value: String,
    children: Vec<i32>,
}

impl BxmTree {
    pub fn new(b: &mgrr_formats::bxm::Bxm) -> Self {
        let mut t = BxmTree { nodes: Vec::new() };
        t.push(&b.root);
        t
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        mgrr_formats::bxm::Bxm::parse(bytes).ok().map(|b| Self::new(&b))
    }

    fn push(&mut self, n: &mgrr_formats::bxm::Node) -> i32 {
        let i = self.nodes.len();
        self.nodes.push(TreeNode { name: n.name.clone(), value: n.value.clone().unwrap_or_default(), children: Vec::new() });
        let kids: Vec<i32> = n.children.iter().map(|c| self.push(c)).collect();
        self.nodes[i].children = kids;
        i as i32
    }

    fn node(&self, i: i32) -> Option<&TreeNode> {
        usize::try_from(i).ok().and_then(|i| self.nodes.get(i))
    }

    fn words(&self, i: i32) -> impl Iterator<Item = &str> {
        self.node(i).map(|n| n.value.as_str()).unwrap_or("").split_whitespace()
    }
}

impl Bxm for BxmTree {
    fn root(&self) -> i32 {
        if self.nodes.is_empty() {
            -1
        } else {
            0
        }
    }
    fn find(&self, node: i32, name: &str) -> i32 {
        self.node(node).and_then(|n| n.children.iter().copied().find(|&c| self.nodes[c as usize].name == name)).unwrap_or(-1)
    }
    fn child_count(&self, node: i32) -> u32 {
        self.node(node).map_or(0, |n| n.children.len() as u32)
    }
    fn child_at(&self, node: i32, i: u32) -> i32 {
        self.node(node).and_then(|n| n.children.get(i as usize).copied()).unwrap_or(-1)
    }
    fn read_u32(&self, node: i32) -> u32 {
        // Signed text ("-1", "-2") keeps its two's-complement word.
        self.words(node).next().and_then(|w| w.parse::<i64>().ok()).map_or(0, |v| v as u32)
    }
    fn read_f32(&self, node: i32) -> f32 {
        self.words(node).next().and_then(|w| w.parse().ok()).unwrap_or(0.0)
    }
    fn read_vec3(&self, node: i32) -> [f32; 3] {
        let mut o = [0.0; 3];
        for (d, w) in o.iter_mut().zip(self.words(node)) {
            *d = w.parse().unwrap_or(0.0);
        }
        o
    }
}

// ---------------------------------------------------------------------------
// The part's bones
// ---------------------------------------------------------------------------

/// Bone flags (`cParts +0xA2`) the step and the dirty update use.
const FLAG_DIRTY: u16 = 0x10;
const FLAG_DONE: u16 = 0x20;
/// Copied bone (0x00A074D0 keeps flag 4): the part's links to the body.
const FLAG_COPIED: u16 = 4;

/// D3D row-vector matrix of a column-vector `Mat4` (row 3 = translation).
pub fn to_rows(m: Mat4) -> BoneMatrix {
    m.to_cols_array_2d()
}

pub fn from_rows(m: &BoneMatrix) -> Mat4 {
    Mat4::from_cols_array_2d(m)
}

/// The model the chain physics runs on: a part's skeleton, its local pose,
/// the character transform and the bones' world matrices.
pub struct ClothBones<'a> {
    pub skeleton: &'a Skeleton,
    pub pose: &'a Pose,
    /// Character (object) world matrix (model `+0x10`).
    pub root: Mat4,
    /// World matrices by part bone index.
    pub world: Vec<Mat4>,
    /// Flags `+0xA2` by part bone index.
    pub flags: Vec<u16>,
    /// Ground ray for the "et0502_fall" clamp.
    pub collision: Option<&'a crate::collision::CollisionWorld>,
    /// The game's LCG as the wind driver draws it (copied from / back to
    /// [`PartCloth::rng`] around a step).
    pub rng: Lcg,
    /// The global wind work `DAT_01BE8EA0` (0x009FFDF0).
    pub world_wind: WorldWind,
}

impl<'a> ClothBones<'a> {
    /// `model` = the part's model-space bone matrices (`PartState::world`);
    /// `links` the part bones copied from the body (flag 4).
    pub fn new(skeleton: &'a Skeleton, pose: &'a Pose, root: Mat4, model: &[Mat4], links: &[(usize, i16)]) -> Self {
        let world = model.iter().map(|m| root * *m).collect();
        let mut flags = vec![0u16; model.len()];
        for &(i, _) in links {
            if let Some(f) = flags.get_mut(i) {
                *f |= FLAG_COPIED;
            }
        }
        ClothBones { skeleton, pose, root, world, flags, collision: None, rng: Lcg::default(), world_wind: WorldWind::default() }
    }

    /// Bone id → part bone index (0x00A06DE0; 0xFFF and unknown ids none).
    pub fn index(&self, id: u16) -> Option<usize> {
        if id >= 0x1000 {
            return None;
        }
        self.skeleton.index_of(id as i16).filter(|&i| i < self.world.len())
    }

    /// The bones back in the part's model space (the skinning pose).
    pub fn model_space(&self, out: &mut Vec<Mat4>) {
        let inv = self.root.inverse();
        out.clear();
        out.extend(self.world.iter().map(|m| inv * *m));
    }

    /// Original: 0x00A15310 (bone world matrix): local pose × the parent's
    /// world (the character for a root bone).
    fn update_world(&mut self, i: usize) {
        let b = &self.skeleton.bones[i];
        let local = self.pose.bones.get(i).map_or(Mat4::from_translation(b.bind_local), |t| t.matrix());
        let parent = b.parent.and_then(|p| self.world.get(p).copied()).unwrap_or(self.root);
        self.world[i] = parent * local;
    }

    /// Original: 0x00A165B0 (update dirty bones) through 0x00A17B00: in
    /// bone order, a bone with flag 0x10, or whose parent has 0x20 while it
    /// has not, is recomputed (unless 0x8004) and gets 0x20.
    pub fn update_dirty(&mut self) {
        for i in 0..self.world.len() {
            let f = self.flags[i];
            let parent_done = self.skeleton.bones[i].parent.is_some_and(|p| self.flags.get(p).is_some_and(|pf| pf & FLAG_DONE != 0));
            let via_parent = parent_done && f & FLAG_DONE == 0;
            if f & FLAG_DIRTY != 0 || via_parent {
                if f & 0x8004 == 0 {
                    self.update_world(i);
                }
                self.flags[i] |= FLAG_DONE;
            }
        }
    }

    /// Original: 0x00A07820 (clear the dirty flags 0x30 of the bones).
    pub fn clear_dirty(&mut self) {
        for f in &mut self.flags {
            *f &= !(FLAG_DIRTY | FLAG_DONE);
        }
    }
}

impl ChainModel for ClothBones<'_> {
    fn bone_matrix(&self, id: u16) -> Option<BoneMatrix> {
        self.index(id).map(|i| to_rows(self.world[i]))
    }
    fn bind_world(&self, id: u16) -> [f32; 4] {
        self.index(id).map_or([0.0; 4], |i| {
            let p = self.skeleton.bones[i].bind_world;
            [p.x, p.y, p.z, 1.0]
        })
    }
}

impl Bones for ClothBones<'_> {
    fn get(&mut self, id: u16) -> Option<BoneMatrix> {
        self.bone_matrix(id)
    }
    fn set(&mut self, id: u16, m: BoneMatrix) {
        if let Some(i) = self.index(id) {
            self.world[i] = from_rows(&m);
        }
    }
    fn refresh(&mut self, id: u16) {
        if let Some(i) = self.index(id) {
            if self.flags[i] & 0x8004 == 0 {
                self.update_world(i);
            }
        }
    }
    fn mark(&mut self, id: u16) {
        if let Some(i) = self.index(id) {
            self.flags[i] |= FLAG_DONE;
        }
    }
}

fn node_ref_mut(nodes: &mut [ChainNode], r: NodeRef) -> &mut [f32; 4] {
    match r {
        NodeRef::Pos(j) => &mut nodes[j].pos,
        NodeRef::V90(j) => &mut nodes[j].v90,
        NodeRef::VA0(j) => &mut nodes[j].va0,
    }
}

impl StepHost for ClothBones<'_> {
    /// 0x009FB990 over the chain nodes (`+0x2` is the node's parent id, the
    /// `+0xB0` target its `up`).
    fn reset_nodes(&mut self, cw: &mut ClothWork, nodes: &mut [ChainNode]) {
        let mut wn: Vec<cloth_wind::Node> = nodes
            .iter()
            .map(|n| cloth_wind::Node { bone: n.bone, link_bone: n.parent, offset: n.offset, v40: n.v40, pos: n.pos, has_link: n.up.is_some() })
            .collect();
        let mut links = Vec::new();
        cw.reset_nodes(&mut wn, Some(1.0), |id| self.bone_matrix(id as u16), |i, t| links.push((i, t)));
        for (n, w) in nodes.iter_mut().zip(&wn) {
            n.pos = w.pos;
            n.v40 = w.v40;
        }
        for (i, t) in links {
            if let Some(r) = nodes[i].up {
                *node_ref_mut(nodes, r) = t;
            }
        }
    }

    /// The pre-step of 0x00A01350: with word 0x2ED (`m_bWorldWindEnable`)
    /// the world wind 0x009FFDF0 (else word 4 = 0); then the local sources'
    /// step 0x009FF680 when the world wind blows, else the data sources'
    /// step 0x009FF5B0 (driver 0x009FBDD0 on each source's bone, the owner's
    /// matrix for a negative id); then the global source 0x009FF660 and
    /// 0x00A07820. The sphere update (0x009FBC50) runs in the caller
    /// ([`LateHost::cloth_step`]), which owns the shape records.
    fn pre(&mut self, cw: &mut ClothWork, dt: f32) {
        let mut rng = self.rng;
        let this = &*self;
        let mut world = false;
        if cw.w[0x2ED] == 0 {
            cw.w[4] = 0;
        } else {
            let r = this.root.w_axis;
            world = cloth_wind_drive::world_wind(cw, Some([r.x, r.y, r.z, r.w]), &this.world_wind, &mut rng);
        }
        if world {
            cloth_wind_drive::step_local_winds(cw, dt, &mut rng);
        } else {
            let bone_of = |id: i32| this.index(id as u16).map_or(0, |i| BONE_HANDLE | i as u32);
            let root = to_rows(this.root);
            cw.step_data_winds(dt, bone_of, |cw, s, b, dt| {
                let m = if b & BONE_HANDLE != 0 { to_rows(this.world[(b & !BONE_HANDLE) as usize]) } else { root };
                cloth_wind_drive::drive_source(cw, s, Some(&m), dt, &mut rng);
            });
        }
        cw.step_global_wind(dt, |cw, s, _, dt| cloth_wind_drive::drive_source(cw, s, None, dt, &mut rng));
        self.rng = rng;
        self.clear_dirty();
    }

    /// 0x0090B490 through the port's collision world: the nearest hit on
    /// the segment.
    fn ground_ray(&mut self, from: [f32; 4], to: [f32; 4]) -> Option<[f32; 4]> {
        let w = self.collision?;
        let a = Vec3::new(from[0], from[1], from[2]);
        let d = Vec3::new(to[0], to[1], to[2]) - a;
        let len = d.length();
        if len <= 0.0 {
            return None;
        }
        let h = w.raycast(a, d / len, len)?;
        Some([h.point.x, h.point.y, h.point.z, 1.0])
    }

    fn refresh_model(&mut self) {
        self.update_dirty();
    }
}

// ---------------------------------------------------------------------------
// Load, set up, step
// ---------------------------------------------------------------------------

/// Handles the cloth work keeps for its model and owner (nonzero = set).
const MODEL_HANDLE: u32 = 1;
const OWNER_HANDLE: u32 = 1;
/// Bone handles the data wind step hands to the driver (index | this bit).
const BONE_HANDLE: u32 = 0x1_0000;

/// One object's cloth (`+0x76C` work, `+0x768` enable).
pub struct PartCloth {
    pub cw: Box<ClothWork>,
    pub arr: ClothArrays,
    pub chain: Chain,
    pub on: bool,
    /// DEVIATION: the exe's wind driver draws from the one shared LCG
    /// (`DAT_01DD0814`); each cloth keeps its own sequence here.
    pub rng: Lcg,
    /// The `clh` hit shape records (words 9 / 0xA hold them in `arr`) with
    /// their spheres, refreshed each step (0x009FBC50).
    pub ats: Vec<crate::cloth_capsules::ClothAt>,
}

/// Original: 0x00A92380 (load the `_0_0_*` cloth set): `<name>_0_0_clp.bxm`
/// from the object's DAT, a new cleared work (0x009FAD80), the init
/// 0x00A04230 on the model with stiffness 0.5 (failure frees the work and
/// logs), then the `clw` wind sources (0x00A04490) and the `clh` hit
/// shapes (0x00A04420), and +0x768 = 1. `None` without a `clp` file or
/// after a failed init.
pub fn load_cloth_0(dat: &mgrr_formats::dat::Dat, name: &str, model: &impl ChainModel, mut log: impl FnMut(&str)) -> Option<PartCloth> {
    let clp = BxmTree::parse(dat.get(&format!("{name}_0_0_clp.bxm"))?)?;
    let mut cw = Box::new(ClothWork::default());
    cw.clear();
    let mut arr = ClothArrays::default();
    let mut chain = Chain::default();
    if !chain_setup::init_from_file(&mut cw, &mut arr, &mut chain, Some(&clp), model, MODEL_HANDLE, OWNER_HANDLE, 0.5, |_| {}) {
        arr.free_all(&mut cw);
        log(&format!("cloth: init failed ({name})"));
        return None;
    }
    if let Some(w) = dat.get(&format!("{name}_0_0_clw.bxm")).and_then(BxmTree::parse) {
        chain_setup::load_wind_sources(&mut cw, Some(&w), OWNER_HANDLE);
    }
    if let Some(h) = dat.get(&format!("{name}_0_0_clh.bxm")).and_then(BxmTree::parse) {
        chain_setup::load_hit_shapes(&mut cw, &mut arr, model, Some(&h), OWNER_HANDLE, |x, n| cloth_bxm::read_at(x, n));
    }
    let ats = shape_records(&arr);
    Some(PartCloth { cw, arr, chain, on: true, rng: Lcg::default(), ats })
}

/// The `clh` shape records 0x00A040E0 left in the sphere array (`+0`
/// bones, `+4` weight, `+8` radius, `+0x10` / `+0x20` offsets).
fn shape_records(arr: &ClothArrays) -> Vec<crate::cloth_capsules::ClothAt> {
    let Some(sp) = arr.spheres.as_ref() else { return Vec::new() };
    sp.iter()
        .map(|r| {
            let b = r[0].to_bits();
            crate::cloth_capsules::ClothAt {
                bones: [b as u16, (b >> 16) as u16],
                weight: r[1],
                radius: r[2],
                offsets: [[r[4], r[5], r[6]], [r[8], r[9], r[10]]],
                sphere: Sphere::default(),
            }
        })
        .collect()
}

/// The late update's cloth part: [`obj_base_a9g::motion_hook`] with the
/// cloth works of this object (the attach follows run in the caller).
struct LateHost<'h, 'b> {
    cloth: &'h mut PartCloth,
    bones: &'h mut ClothBones<'b>,
    time_scale: f32,
}

impl UpdateHost for LateHost<'_, '_> {
    fn time_scale(&mut self) -> f32 {
        self.time_scale
    }
    fn body_pre(&mut self, _: u32) {}
    fn body_post(&mut self, _: u32) {}
    fn nav_step(&mut self, _: u32) {}
    fn pose(&mut self) {}
    fn riding(&mut self) {}
    fn model_motion_on(&mut self) -> bool {
        false
    }
    fn model_pre(&mut self) {}
    fn attach_follow(&mut self, _: bool) {}
    /// `BehaviorAppBase` vt+0x244 is 0x0040DB80 (returns 1).
    fn cloth_active(&mut self) -> bool {
        true
    }
    fn cloth_step(&mut self, _: u32, dt: f32) {
        let PartCloth { cw, chain, ats, .. } = &mut *self.cloth;
        let world = to_rows(self.bones.root);
        // 0x00A12210 reads of the step's model: the bones as they stand
        // when the step starts (its writes go through the host).
        let snapshot: Vec<Mat4> = self.bones.world.clone();
        let skel = self.bones.skeleton;
        let bones_ro = move |id: u16| {
            (id < 0x1000).then(|| skel.index_of(id as i16)).flatten().and_then(|i| snapshot.get(i)).map(|m| to_rows(*m))
        };
        let none = |_: u16| None;
        // 0x009FBC50: the hit spheres from their bone pairs (word 1 = valid).
        let mut owner = (cw.w[0xAFC / 4] != 0).then_some(cw.w[0xAFC / 4]);
        // The radius scale word 0x2C5 as the step sets it first: the model
        // scale (1), or the length of bone word 0x2E6's Y axis.
        let scale = bones_ro(cw.w[0x2E6] as u16).map_or(1.0, |m| (m[1][0] * m[1][0] + m[1][1] * m[1][1] + m[1][2] * m[1][2]).sqrt());
        let ok = crate::cloth_capsules::update_spheres(ats, &mut owner, false, scale, &bones_ro);
        cw.w[0xAFC / 4] = owner.unwrap_or(0);
        cw.w[1] = ok as u32;
        let spheres: Vec<Sphere> = if ok { ats.iter().map(|a| a.sphere).collect() } else { Vec::new() };
        let model = StepModel {
            scale: 1.0,
            flags_4c8: 0,
            bone: &bones_ro,
            world,
            second_world: None,
            second_bone: &none,
            ground: None,
            ground_second: None,
            spheres: &spheres,
        };
        cloth_step::step(cw, &mut chain.nodes, &model, dt, &mut *self.bones);
    }
}

/// Original: 0x00A9D3E0 (cloth part): step the object's cloth work by its
/// time scale while `+0x768` is set. `bones` holds the part's bones after
/// the attach follow; the result is in `bones.world`.
pub fn late_update(cloth: &mut PartCloth, bones: &mut ClothBones, time_scale: f32) {
    let s = UpdateState { cloth_768: cloth.on as u32, cloth_76c: 1, ..Default::default() };
    bones.rng = cloth.rng;
    let mut h = LateHost { cloth, bones, time_scale };
    obj_base_a9g::motion_hook(&s, false, &mut h);
    h.cloth.rng = h.bones.rng;
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_anim::SkeletonBone;

    /// The pre-step drives a data wind source on its bone (or the owner)
    /// and, with world wind on, the local sources instead.
    #[test]
    fn pre_drives_the_wind_sources() {
        let s = skel();
        let pose = s.bind_pose();
        let model: Vec<Mat4> = s.bones.iter().map(|b| Mat4::from_translation(b.bind_world)).collect();
        let mut b = ClothBones::new(&s, &pose, Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0)), &model, &[]);
        let mut cw = ClothWork::default();
        cw.reset(false);
        let mut r = [0u32; 17];
        r[0] = 1;
        r[1] = 0x601;
        r[5] = 1.0f32.to_bits(); // Offset2 x
        r[9] = 0.5f32.to_bits(); // Power
        r[10] = 60.0f32.to_bits(); // Timer
        cw.setup_data_winds(OWNER_HANDLE, 1, &[r]);
        b.pre(&mut cw, 1.0);
        let src = cloth_wind::data_source(0);
        assert_eq!(cw.w[2], 1);
        // at bone 0x601 (5, 0.8, 0): position there, blowing +x at power 0.5
        assert_eq!([f32::from_bits(cw.w[src + 0x14]), f32::from_bits(cw.w[src + 0x15])], [5.0, 0.8]);
        assert_eq!(f32::from_bits(cw.w[src + 0x18]), 0.5);
        // an unknown bone stops the step with word 2 at 0
        cw.w[src + 1] = 0x7FF;
        b.pre(&mut cw, 1.0);
        assert_eq!(cw.w[2], 0);
        // world wind: the local sources take over
        cw.w[0x2ED] = 1;
        b.world_wind = WorldWind { mode: 3, power: 1.0, vec: [1.0, 0.0, 0.0, 0.0] };
        b.pre(&mut cw, 1.0);
        assert_eq!(cw.w[4], 1);
        assert_eq!(f32::from_bits(cw.w[cloth_wind::LOCAL_SOURCES[0] + 0x12]), 1.0);
    }

    fn skel() -> Skeleton {
        let b = |id: i16, parent: Option<usize>, y: f32| SkeletonBone { id, parent, bind_local: Vec3::new(0.0, -0.1, 0.0), bind_world: Vec3::new(0.0, y, 0.0) };
        Skeleton::from_bones(vec![b(0x10, None, 1.0), b(0x600, Some(0), 0.9), b(0x601, Some(1), 0.8)])
    }

    #[test]
    fn bone_ids_map_to_world_matrices() {
        let s = skel();
        let pose = s.bind_pose();
        let model: Vec<Mat4> = s.bones.iter().map(|b| Mat4::from_translation(b.bind_world)).collect();
        let root = Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0));
        let b = ClothBones::new(&s, &pose, root, &model, &[(0, 0x10)]);
        assert_eq!(b.index(0x601), Some(2));
        assert_eq!(b.index(0xFFF), None);
        assert_eq!(b.index(0x777), None);
        let m = b.bone_matrix(0x600).unwrap();
        assert_eq!(m[3], [5.0, 0.9, 0.0, 1.0]);
        assert_eq!(b.bind_world(0x601), [0.0, 0.8, 0.0, 1.0]);
        assert_eq!(b.bind_world(0xFFF), [0.0; 4]);
        assert_eq!(b.flags[0], FLAG_COPIED);
        let mut back = Vec::new();
        b.model_space(&mut back);
        assert!(back[1].abs_diff_eq(model[1], 1e-6));
    }

    #[test]
    fn written_bone_carries_children_on_refresh() {
        let s = skel();
        let pose = s.bind_pose();
        let model: Vec<Mat4> = s.bones.iter().map(|b| Mat4::from_translation(b.bind_world)).collect();
        let mut b = ClothBones::new(&s, &pose, Mat4::IDENTITY, &model, &[(0, 0x10)]);
        let mut m = b.bone_matrix(0x600).unwrap();
        m[3][0] = 1.0;
        b.set(0x600, m);
        b.mark(0x600);
        b.update_dirty();
        // the child follows its written parent, the written bone is kept
        let c = b.bone_matrix(0x601).unwrap();
        assert!((c[3][0] - 1.0).abs() < 1e-6 && (c[3][1] - 0.8).abs() < 1e-6);
        assert_eq!(b.bone_matrix(0x600).unwrap()[3][0], 1.0);
        // the copied (linked) bone never refreshes
        b.flags[0] |= FLAG_DIRTY;
        b.world[0] = Mat4::from_translation(Vec3::splat(9.0));
        b.update_dirty();
        assert_eq!(b.world[0].w_axis.x, 9.0);
        b.clear_dirty();
        assert!(b.flags.iter().all(|f| f & 0x30 == 0));
    }

    #[test]
    fn bxm_tree_reads_signed_and_vectors() {
        let mut root = mgrr_formats::bxm::Node { name: "CLOTH".into(), ..Default::default() };
        root.children.push(mgrr_formats::bxm::Node { name: "a".into(), value: Some("-2".into()), ..Default::default() });
        root.children.push(mgrr_formats::bxm::Node { name: "v".into(), value: Some("0 -0.02 0.5".into()), ..Default::default() });
        let t = BxmTree::new(&mgrr_formats::bxm::Bxm { magic: *b"BXM\0", root });
        assert_eq!(t.root(), 0);
        let a = t.find(0, "a");
        assert_eq!(t.read_u32(a), (-2i32) as u32);
        assert_eq!(t.read_vec3(t.find(0, "v")), [0.0, -0.02, 0.5]);
        assert_eq!(t.find(0, "x"), -1);
        assert_eq!((t.child_count(0), t.child_at(0, 1), t.child_at(0, 5)), (2, 2, -1));
    }

    /// Loads Raiden's hair cloth (`pl0101`) and the blade tassel (`pl0102`)
    /// from the install, sets them up on the bind pose and runs steps.
    #[test]
    #[ignore]
    fn raiden_cloth_runs_without_nans() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("vfs (MGRR_GAME_DIR)");
        for (path, name) in [("pl/pl0101.dat", "pl0101"), ("pl/pl0102.dat", "pl0102")] {
            let bytes = vfs.read(path).expect(path);
            let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
            let wmb = mgrr_formats::wmb::Wmb::parse(dat.get(&format!("{name}.wmb")).unwrap()).unwrap();
            let s = Skeleton::from_wmb(&wmb);
            let pose = s.bind_pose();
            let model: Vec<Mat4> = s.bones.iter().map(|b| Mat4::from_translation(b.bind_world)).collect();
            let root = Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0));
            let b = ClothBones::new(&s, &pose, root, &model, &[]);
            let mut cloth = load_cloth_0(&dat, name, &b, |m| panic!("{m}")).expect(name);
            assert!(!cloth.chain.nodes.is_empty(), "{name}: no nodes");
            assert_eq!(cloth.cw.w[6] as usize, cloth.chain.nodes.len());
            let before = b.world.clone();
            let mut bones = b;
            for k in 0..120 {
                // the attach follow puts the bones back on the pose each frame
                bones.world.clone_from(&before);
                let swing = Mat4::from_translation(Vec3::new((k as f32 * 0.1).sin() * 0.05, 0.0, 0.0));
                bones.root = swing * root;
                for (w, m) in bones.world.iter_mut().zip(&model) {
                    *w = bones.root * *m;
                }
                late_update(&mut cloth, &mut bones, 1.0);
                for n in &cloth.chain.nodes {
                    assert!(n.pos.iter().all(|v| v.is_finite()), "{name} step {k}: {:?}", n.pos);
                }
                assert!(bones.world.iter().all(|m| m.is_finite()), "{name} step {k}");
            }
            eprintln!("{name}: {} nodes, last node {:?}, bone sets {}, winds {} (driven {}, world wind {}, bone {:#x}, power {}), spheres {}", cloth.chain.nodes.len(), cloth.chain.nodes.last().map(|n| n.pos), wmb.bone_sets.len(), cloth.cw.w[0xB], cloth.cw.w[2], cloth.cw.w[0x2ED], cloth.cw.w[0xD], f32::from_bits(cloth.cw.w[0xC + 0x1D]), cloth.ats.len());
        }
    }
}
