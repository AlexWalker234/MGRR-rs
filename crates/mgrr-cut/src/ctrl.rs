//! The model cut control (`ModelCutCtrl`, an object's `+0x370`): the cut
//! groups' state words, the model's cut boxes, the per-mesh work and the
//! cut work's skeleton (root matrix, bone matrices, per bone set palettes).
//!
//! Layout (exe): `+0x00` .. `+0x08` the request gate words
//! ([`crate::permit`]), `+0x14` the model data, `+0x1C` / `+0x24` the cut group
//! records (12 bytes: state word, name, two `u16`), `+0x38` / `+0x3C` the
//! cut boxes, then the cut work: `+0x10` / `+0x18` ids (−1 = none), `+0x28`
//! cap work, `+0x30` pieces, `+0x40` batch parts, `+0x50` the root matrix,
//! `+0x90` the root bone's bind position, `+0xA0` / `+0xA4` the bone
//! matrices, `+0xA8` / `+0xAC` the bone set palettes (8-byte records:
//! matrices, count), `+0xB0` / `+0xB4` piece handles, `+0xB8` / `+0xBC` the
//! per-mesh work, `+0xC0` a word.

use glam::{Mat4, Vec3};

use crate::cutter::Cutter;
use crate::wmb::{CutBox, CutData};

/// One cut group's 12-byte record (`0x00A1AF00`: state 1 at load, the
/// group's name, its two `u16` links, [`crate::wmb::CutGroup::link`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRecord {
    /// `+0`: the state word the enemies set (`0x00A1ABE0`, `0x00A1BD80`).
    pub state: u32,
    /// `+4`: the group's name.
    pub name: String,
    /// `+8` / `+0xA`.
    pub link: [u16; 2],
}

/// The cut work part of [`ModelCutCtrl`] (`+0x10` .. `+0xC0`): only the
/// skeleton is modelled; the job, pieces, cap work and batch parts are the
/// mesh cutter's own buffers in Rust (`crate::cut_mesh`).
#[derive(Debug, Clone, PartialEq)]
pub struct CutWork {
    /// `+0x10`: the cut job id (−1 = none).
    pub job: i32,
    /// `+0x18`: an id (−1 = none).
    pub id: i32,
    /// `+0x50`: the root matrix (the model's, or its root bone's).
    pub root: Mat4,
    /// `+0x90`: the root bone's bind position (`0x00A06EC0`; zero for the
    /// model root or when the bone has none).
    pub root_bind: Vec3,
    /// `+0xA0` / `+0xA4`: the bone matrices as given.
    pub bones: Vec<Mat4>,
    /// `+0xA8` / `+0xAC`: per bone set, its bones' matrices with the offset
    /// applied ([`ModelCutCtrl::copy_bones`]).
    pub palettes: Vec<Vec<Mat4>>,
}

impl Default for CutWork {
    fn default() -> Self {
        CutWork { job: -1, id: -1, root: Mat4::ZERO, root_bind: Vec3::ZERO, bones: Vec::new(), palettes: Vec::new() }
    }
}

/// The model cut control.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelCutCtrl {
    /// `+0x00` .. `+0x08`: the request gate words (cut-off word, allow
    /// words; [`crate::permit`]). The cut control creation `0x009FD240`
    /// leaves [`crate::permit::CutPermit::CREATED`].
    pub permit: crate::permit::CutPermit,
    /// `+0x1C` / `+0x24`.
    pub groups: Vec<GroupRecord>,
    /// `+0x38` / `+0x3C`: one cut box per cut data box (`0x00A1A1F0`).
    pub boxes: Vec<CutBox>,
    /// `+0xB8` / `+0xBC`: one word per mesh.
    pub mesh_work: Vec<u32>,
    pub work: CutWork,
}

impl ModelCutCtrl {
    /// Everything empty, the work ids −1.
    ///
    /// Original: 0x00A1AD60 (ModelCutCtrl constructor)
    pub fn new() -> ModelCutCtrl {
        ModelCutCtrl::default()
    }

    /// Init from a model's cut data: free, the cut groups (state 1), one cut
    /// box per data box, the per-mesh work. The exe also builds the cut
    /// group work (`0x00A1A330`, 0x1C-byte records for the cap view sets),
    /// which the Rust cap path computes per cut ([`CutData::cap_groups`]).
    /// On a failed allocation the exe frees and returns 0; Rust aborts.
    ///
    /// Original: 0x00A1BEF0 (ModelCutCtrl init; 0x00A1AF00, 0x00A1A1F0, 0x00A1A400)
    pub fn init(&mut self, data: &CutData, mesh_count: usize) -> bool {
        self.free();
        self.groups = data.cut_groups.iter().map(|g| GroupRecord { state: 1, name: g.name.clone(), link: g.link }).collect();
        self.boxes = data.boxes.clone();
        self.alloc_mesh_work(mesh_count)
    }

    /// One zeroed word per mesh (the model data's `+0xE8` count); none
    /// when the count is not positive.
    ///
    /// Original: 0x00A1A400 (per-mesh work)
    pub fn alloc_mesh_work(&mut self, mesh_count: usize) -> bool {
        if mesh_count > 0 {
            self.mesh_work = vec![0; mesh_count];
        }
        true
    }

    /// Free the cut work: ids back to −1, the root matrix, bind position
    /// and the bone buffers cleared.
    ///
    /// Original: 0x00A1A050 (cut work free)
    pub fn free_work(&mut self) {
        self.work = CutWork::default();
    }

    /// Free everything: the cut work, the per-mesh work, the boxes, and the
    /// group records (each reset to state 1, no name, links 0xFFFF, then
    /// dropped).
    ///
    /// Original: 0x00A1BDD0 (ModelCutCtrl free), 0x00A1D230 (its thunk)
    pub fn free(&mut self) {
        self.free_work();
        self.mesh_work.clear();
        self.boxes.clear();
        for g in self.groups.iter_mut().rev() {
            *g = GroupRecord { state: 1, name: String::new(), link: [0xFFFF; 2] };
        }
        self.groups.clear();
    }

    /// Set every cut group's state word; always true.
    ///
    /// Original: 0x00A1ABE0 (set all cut group states)
    pub fn set_all_group_states(&mut self, state: u32) -> bool {
        for g in &mut self.groups {
            g.state = state;
        }
        true
    }

    /// Set the state word of every cut group whose name holds `pattern`
    /// (`strstr`, `0x00FDBBD0`); true when one matched.
    ///
    /// Original: 0x00A1BD80 (set cut group state by name)
    pub fn set_group_state(&mut self, pattern: &str, state: u32) -> bool {
        let mut hit = false;
        for g in &mut self.groups {
            if g.name.contains(pattern) {
                g.state = state;
                hit = true;
            }
        }
        hit
    }

    /// Would `cutter` cut any box ([`Cutter::cuts_on_bone_if_set`] per
    /// box, the first hit wins). The exe builds the cutter from the plane,
    /// centre and radius (`0x00D8B880`) and writes three more words into it
    /// (cutter `+0xD8` / `+0xE0` / `+0xE4`) the box test does not read in
    /// the Rust [`Cutter`].
    ///
    /// Original: 0x00A1A480 (cutter reaches any box; caller 0x00A9F890)
    pub fn reaches(&self, cutter: &Cutter, model: Mat4, bone_world: impl Fn(usize) -> Option<Mat4>) -> bool {
        self.boxes.iter().any(|b| Cutter::cuts_on_bone_if_set(Some(cutter), b.bone, (b.centre, b.axes, b.half), model, &bone_world))
    }

    /// Would `cutter` cut any box, each against its bone
    /// ([`Cutter::cuts_on_bone`]).
    ///
    /// Original: 0x00A1B0B0 (cutter reaches any box, bone-relative; caller 0x00A8E680)
    pub fn reaches_on_bone(&self, cutter: &Cutter, model: Mat4, bone_world: impl Fn(usize) -> Option<Mat4>) -> bool {
        self.boxes.iter().any(|b| cutter.cuts_on_bone(b.bone, (b.centre, b.axes, b.half), model, &bone_world))
    }

    /// Copy the bone matrices into the cut work and fill each bone set's
    /// palette: bone `i`'s matrix with its offset (the skeleton's `+0x35C`
    /// array, 16-byte records) turned by the matrix's axes
    /// (`D3DXVec3TransformNormal`) added to its translation; palette `s`
    /// entry `j` = that matrix of bone `bone_sets[s][j]`. No bones: nothing.
    ///
    /// Original: 0x00A1BF60 (bone matrices into the cut work and palettes)
    pub fn copy_bones(&mut self, bones: &[Mat4], offsets: &[Vec3], bone_sets: &[Vec<u8>]) -> bool {
        if bones.is_empty() {
            return true;
        }
        self.work.bones = bones.to_vec();
        let moved: Vec<Mat4> = bones
            .iter()
            .zip(offsets.iter().copied().chain(std::iter::repeat(Vec3::ZERO)))
            .map(|(m, o)| {
                let mut m = *m;
                let d = m.transform_vector3(o);
                m.w_axis += d.extend(0.0);
                m
            })
            .collect();
        for (pal, set) in self.work.palettes.iter_mut().zip(bone_sets) {
            for (dst, &b) in pal.iter_mut().zip(set) {
                *dst = moved[b as usize];
            }
        }
        true
    }

    /// The cut work's skeleton: one palette per bone set (sized to its bone
    /// count), the root (cut data root bone −1: the model's matrix and a
    /// zero bind position; else that bone's matrix and its bind position,
    /// zero when `bind_pos` has none; a bone out of range fails), then
    /// [`ModelCutCtrl::copy_bones`]. `bones` / `offsets` are the model's (or
    /// its parent model's, record `+0x360`) skeleton.
    ///
    /// Original: 0x00A1C110 (cut work skeleton)
    pub fn skeleton(&mut self, root_bone: i16, model: Mat4, bones: &[Mat4], offsets: &[Vec3], bone_sets: &[Vec<u8>], bind_pos: impl Fn(usize) -> Option<Vec3>) -> bool {
        self.work.palettes = bone_sets.iter().map(|s| vec![Mat4::ZERO; s.len()]).collect();
        if root_bone == -1 {
            self.work.root = model;
            self.work.root_bind = Vec3::ZERO;
        } else {
            let Some(&m) = usize::try_from(root_bone).ok().and_then(|i| bones.get(i)) else {
                return false;
            };
            self.work.root = m;
            self.work.root_bind = bind_pos(root_bone as usize).unwrap_or(Vec3::ZERO);
        }
        self.copy_bones(bones, offsets, bone_sets)
    }
}

/// A cut piece's word array from its cluster's (`+0x28` -> piece `+0x30`,
/// the piece's `+0x44` flag then 1): none when `count` is not positive;
/// `count` zeroes when the cluster has none; else the cluster's first
/// `count` words (the exe shares the pointer when the cluster's `+0x1A`
/// flag is 0 and copies them otherwise; Rust always owns a copy). The exe
/// returns 0 on a failed allocation; Rust aborts.
///
/// Original: 0x00975870 (piece array from its cluster)
pub fn piece_array(count: i32, cluster: Option<&[u32]>) -> Option<Vec<u32>> {
    if count < 1 {
        return None;
    }
    let n = count as usize;
    Some(match cluster {
        None => vec![0; n],
        Some(src) => src.iter().copied().chain(std::iter::repeat(0)).take(n).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wmb::CutGroup;

    fn data() -> CutData {
        CutData {
            cut_groups: vec![
                CutGroup { name: "arm_l".into(), link: [0xFFFF, 0xFFFF] },
                CutGroup { name: "arm_r".into(), link: [0, 3] },
                CutGroup { name: "head".into(), link: [0, 0xFFFF] },
            ],
            boxes: vec![CutBox { bone: -1, centre: Vec3::ZERO, axes: [Vec3::X, Vec3::Y, Vec3::Z], half: Vec3::splat(0.5), cut_group: 0, first_part: 0, part_count: 0 }],
            ..Default::default()
        }
    }

    #[test]
    fn piece_array_counts() {
        assert_eq!(piece_array(0, Some(&[1, 2])), None);
        assert_eq!(piece_array(3, None), Some(vec![0, 0, 0]));
        assert_eq!(piece_array(2, Some(&[7, 8, 9])), Some(vec![7, 8]));
    }

    #[test]
    fn new_has_no_ids() {
        let c = ModelCutCtrl::new();
        assert_eq!((c.work.job, c.work.id), (-1, -1));
        assert!(c.groups.is_empty() && c.boxes.is_empty() && c.mesh_work.is_empty());
    }

    #[test]
    fn init_sets_groups_to_one_and_names_switch_by_substring() {
        let mut c = ModelCutCtrl::new();
        assert!(c.init(&data(), 4));
        assert_eq!(c.mesh_work.len(), 4);
        assert!(c.groups.iter().all(|g| g.state == 1));
        assert!(c.set_group_state("arm", 0));
        assert_eq!(c.groups.iter().map(|g| g.state).collect::<Vec<_>>(), vec![0, 0, 1]);
        assert!(!c.set_group_state("leg", 7));
        assert!(c.set_all_group_states(5));
        assert!(c.groups.iter().all(|g| g.state == 5));
        c.free();
        assert!(c.groups.is_empty() && c.boxes.is_empty() && c.mesh_work.is_empty());
    }

    #[test]
    fn reach_tests_use_the_boxes() {
        let mut c = ModelCutCtrl::new();
        c.init(&data(), 0);
        let hit = Cutter::new(Vec3::ZERO, Vec3::Y, 3.0);
        let miss = Cutter::new(Vec3::new(0.0, 5.0, 0.0), Vec3::Y, 3.0);
        assert!(c.reaches(&hit, Mat4::IDENTITY, |_| None));
        assert!(c.reaches_on_bone(&hit, Mat4::IDENTITY, |_| None));
        assert!(!c.reaches(&miss, Mat4::IDENTITY, |_| None));
        assert!(!c.reaches_on_bone(&miss, Mat4::IDENTITY, |_| None));
    }

    #[test]
    fn skeleton_root_and_palettes() {
        let mut c = ModelCutCtrl::new();
        let bones = [Mat4::from_translation(Vec3::X), Mat4::from_scale(Vec3::splat(2.0))];
        let offsets = [Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)];
        let sets = [vec![1u8, 0], vec![1]];
        assert!(c.skeleton(-1, Mat4::IDENTITY, &bones, &offsets, &sets, |_| Some(Vec3::ONE)));
        assert_eq!(c.work.root, Mat4::IDENTITY);
        assert_eq!(c.work.root_bind, Vec3::ZERO);
        assert_eq!(c.work.bones, bones.to_vec());
        // Bone 1: scale 2, offset (0, 1, 0) turned → translation (0, 2, 0).
        assert_eq!(c.work.palettes[0][0].w_axis.truncate(), Vec3::new(0.0, 2.0, 0.0));
        assert_eq!(c.work.palettes[0][1], bones[0]);
        assert_eq!(c.work.palettes[1][0], c.work.palettes[0][0]);
        assert!(c.skeleton(1, Mat4::IDENTITY, &bones, &offsets, &sets, |_| Some(Vec3::ONE)));
        assert_eq!((c.work.root, c.work.root_bind), (bones[1], Vec3::ONE));
        assert!(!c.skeleton(2, Mat4::IDENTITY, &bones, &offsets, &sets, |_| None));
        c.free_work();
        assert_eq!(c.work, CutWork::default());
    }
}

/// Original: 0x00A1C2F0 (prepare the cut): the skeleton
/// ([`ModelCutCtrl::skeleton`]) must succeed, then the box binding
/// (`0x00971ED0`) runs once per box and one batch part (0x80 bytes,
/// `0x009740F0`, see `render_cut`) is built per model batch; the first
/// failure stops with a "prepare failed" warning. Returns the batch-part
/// count (`+0x44`).
pub fn prepare_cut(skeleton_ok: bool, boxes: usize, mut bind: impl FnMut() -> bool, batches: usize, mut batch: impl FnMut(usize) -> bool) -> Option<usize> {
    if !skeleton_ok {
        return None;
    }
    if !(0..boxes).all(|_| bind()) {
        return None;
    }
    (0..batches).all(&mut batch).then_some(batches)
}

#[cfg(test)]
mod prepare_tests {
    #[test]
    fn prepare_stops_on_failure() {
        assert_eq!(super::prepare_cut(true, 2, || true, 3, |_| true), Some(3));
        assert_eq!(super::prepare_cut(false, 0, || true, 0, |_| true), None);
        assert_eq!(super::prepare_cut(true, 1, || true, 3, |i| i < 2), None);
    }
}
