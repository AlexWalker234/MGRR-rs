//! Parts attached to a character: hair, face, visor, sheath (`docs/anim.md`).
//!
//! The game builds Raiden from several models and connects them bone to
//! bone (`0x00A8C5F0` → connection object `0x00A8B0F0`, set up for the
//! player by `0x00BBD320`): a bone of the part (by global id) takes the
//! model-space matrix of a bone of the parent model (by global id). The
//! hair's bones 0 / 1 follow the body's neck (4) / head (5), the face's
//! spine / neck / head bones follow the same ids, the sheath's root follows
//! the hip helper `0x710` (`0x711` in the prologue). Bones of the part that
//! are not linked keep their own local pose (the bind offsets, or the part's
//! own motion) under their parent; an unlinked root stays at its bind
//! position in the character's model space.

use crate::pose::Pose;
use crate::skeleton::Skeleton;
use glam::{Mat4, Vec3};

/// "Part bone `child` follows parent bone `parent`" (global bone ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoneLink {
    pub parent: i16,
    pub child: i16,
}

impl BoneLink {
    pub const fn new(parent: i16, child: i16) -> BoneLink {
        BoneLink { parent, child }
    }
}

/// A part model's skeleton and its links to the parent model.
#[derive(Debug, Clone)]
pub struct AttachedPart {
    pub skeleton: Skeleton,
    /// (part bone index, parent bone id) for every link whose child bone
    /// exists in the part.
    pub links: Vec<(usize, i16)>,
    /// The part's own local pose (bind pose unless a motion is applied).
    pub pose: Pose,
}

impl AttachedPart {
    pub fn new(skeleton: Skeleton, links: &[BoneLink]) -> AttachedPart {
        let links = links.iter().filter_map(|l| Some((skeleton.index_of(l.child)?, l.parent))).collect();
        let pose = skeleton.bind_pose();
        AttachedPart { skeleton, links, pose }
    }

    /// Model-space (the parent's model space) matrices of the part's bones,
    /// given the parent's bone matrices by global id.
    pub fn world_matrices(&self, parent: impl Fn(i16) -> Option<Mat4>, out: &mut Vec<Mat4>) {
        out.clear();
        for (i, b) in self.skeleton.bones.iter().enumerate() {
            let linked = self.links.iter().find(|(c, _)| *c == i).and_then(|&(_, p)| parent(p));
            let m = match linked {
                Some(m) => m,
                None => {
                    let local = self.pose.bones.get(i).map_or(Mat4::from_translation(b.bind_local), |t| t.matrix());
                    match b.parent {
                        Some(p) => out[p] * local,
                        // An unlinked root: its bind position (the local of a
                        // root is its model-space position).
                        None => local,
                    }
                }
            };
            out.push(m);
        }
    }

    /// Skinning matrices (`world · translate(−bind_world)`) from `world`.
    pub fn skin_matrices(&self, world: &[Mat4], out: &mut Vec<Mat4>) {
        out.clear();
        out.extend(world.iter().zip(&self.skeleton.bones).map(|(m, b)| *m * Mat4::from_translation(-b.bind_world)));
    }

    /// Poses the unlinked bones with frame `frame` of the part's own motion
    /// (e.g. `pl0103_0000`, which swings the sheath down and back).
    pub fn apply_motion(&mut self, motion: &crate::Motion, frame: f32) {
        motion.sample(&self.skeleton, frame, &mut self.pose);
    }

    /// Object matrix for the part's unskinned meshes: the matrix of bone
    /// `bone` times its inverse bind. The sheath's mesh (along +Z) hangs
    /// down and back only in the frame of bone 1, the bone its motion
    /// rotates (inferred: the batch has no bone reference).
    pub fn object_matrix(&self, world: &[Mat4], bone: usize) -> Mat4 {
        let i = bone.min(world.len().saturating_sub(1));
        match (world.get(i), self.skeleton.bones.get(i)) {
            (Some(m), Some(b)) => *m * Mat4::from_translation(-b.bind_world),
            _ => Mat4::IDENTITY,
        }
    }

    /// Model-space position of a part bone in `world`.
    pub fn bone_position(&self, world: &[Mat4], id: i16) -> Option<Vec3> {
        Some(world.get(self.skeleton.index_of(id)?)?.transform_point3(Vec3::ZERO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skeleton::SkeletonBone;

    fn part() -> Skeleton {
        // Hair-like: root 0 at the neck, bone 1 at the head, bone 0x600 on top.
        Skeleton::from_bones(vec![
            SkeletonBone { id: 0, parent: None, bind_local: Vec3::new(0.0, 1.5, 0.0), bind_world: Vec3::new(0.0, 1.5, 0.0) },
            SkeletonBone { id: 1, parent: Some(0), bind_local: Vec3::new(0.0, 0.1, 0.0), bind_world: Vec3::new(0.0, 1.6, 0.0) },
            SkeletonBone { id: 0x600, parent: Some(1), bind_local: Vec3::new(0.0, 0.2, 0.0), bind_world: Vec3::new(0.0, 1.8, 0.0) },
        ])
    }

    #[test]
    fn linked_bones_follow_and_children_keep_offsets() {
        let p = AttachedPart::new(part(), &[BoneLink::new(4, 0), BoneLink::new(5, 1), BoneLink::new(9, 0x7777)]);
        assert_eq!(p.links, vec![(0, 4), (1, 5)]);
        // The parent's head moved 1 m along +X and turned 90° about Z.
        let head = Mat4::from_translation(Vec3::new(1.0, 1.6, 0.0)) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let neck = Mat4::from_translation(Vec3::new(1.0, 1.5, 0.0));
        let mut w = Vec::new();
        p.world_matrices(|id| match id { 4 => Some(neck), 5 => Some(head), _ => None }, &mut w);
        assert!(w[1].abs_diff_eq(head, 1e-6));
        // 0x600 is 0.2 m "up" in the head's frame, which now points along −X.
        let top = w[2].transform_point3(Vec3::ZERO);
        assert!((top - Vec3::new(0.8, 1.6, 0.0)).length() < 1e-5, "{top}");
        // Skinning matrices are identity in the bind pose.
        let mut bind = Vec::new();
        p.world_matrices(|id| match id { 4 => Some(Mat4::from_translation(Vec3::new(0.0, 1.5, 0.0))), 5 => Some(Mat4::from_translation(Vec3::new(0.0, 1.6, 0.0))), _ => None }, &mut bind);
        let mut skin = Vec::new();
        p.skin_matrices(&bind, &mut skin);
        for m in &skin {
            assert!(m.abs_diff_eq(Mat4::IDENTITY, 1e-6));
        }
    }

    #[test]
    fn unlinked_root_stays_at_bind() {
        let p = AttachedPart::new(part(), &[]);
        let mut w = Vec::new();
        p.world_matrices(|_| None, &mut w);
        assert!((w[2].transform_point3(Vec3::ZERO) - Vec3::new(0.0, 1.8, 0.0)).length() < 1e-6);
        assert!(p.object_matrix(&w, 0).abs_diff_eq(Mat4::IDENTITY, 1e-6));
        assert!(p.object_matrix(&w, 1).abs_diff_eq(Mat4::IDENTITY, 1e-6));
    }
}
