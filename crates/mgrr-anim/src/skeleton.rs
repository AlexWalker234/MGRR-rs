//! Skeleton built from WMB4 bones.

use crate::pose::{BoneTransform, Pose};
use glam::{Mat4, Vec3};
use mgrr_formats::wmb::Wmb;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SkeletonBone {
    /// Global bone id (what MOT records address).
    pub id: i16,
    /// Local index of the parent; parents always precede children.
    pub parent: Option<usize>,
    /// Bind offset from the parent (WMB bone +0x08).
    pub bind_local: Vec3,
    /// Bind position in model space (WMB bone +0x14).
    pub bind_world: Vec3,
}

#[derive(Debug, Clone, Default)]
pub struct Skeleton {
    pub bones: Vec<SkeletonBone>,
    by_id: HashMap<i16, usize>,
}

impl Skeleton {
    /// Builds the skeleton of a model. Bone ids are resolved with the WMB's
    /// three-level translate table (`Wmb::bone_by_id`), which for every
    /// retail model maps each bone's id back to its own index.
    pub fn from_wmb(wmb: &Wmb) -> Self {
        let bones: Vec<SkeletonBone> = wmb
            .bones
            .iter()
            .enumerate()
            .map(|(i, b)| SkeletonBone {
                id: b.id,
                // Guard against forward references so world matrices can be
                // computed in one pass.
                parent: (b.parent >= 0 && (b.parent as usize) < i).then_some(b.parent as usize),
                bind_local: Vec3::from(b.local_position),
                bind_world: Vec3::from(b.world_position),
            })
            .collect();
        let by_id = bones
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, wmb.bone_by_id(b.id).unwrap_or(i)))
            .collect();
        Skeleton { bones, by_id }
    }

    /// A skeleton from bones given directly (ids map to their own index).
    pub fn from_bones(bones: Vec<SkeletonBone>) -> Self {
        let by_id = bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        Skeleton { bones, by_id }
    }

    pub fn len(&self) -> usize {
        self.bones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// Local index of a global bone id.
    pub fn index_of(&self, id: i16) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    /// Left / right partners for mirrored motions: bone `i` pairs with the
    /// bone whose bind position is `i`'s reflected through x = 0 (within
    /// 2 mm) and whose parent is the partner of `i`'s parent; bones on the
    /// centre line map to themselves; off-centre bones without a partner
    /// (Raiden's sheath helper `0x711`) map to `None`.
    pub fn mirror_map(&self) -> Vec<Option<usize>> {
        let mut map: Vec<Option<usize>> = vec![None; self.bones.len()];
        for (i, b) in self.bones.iter().enumerate() {
            if b.bind_world.x.abs() < 1e-3 {
                map[i] = Some(i);
            }
        }
        // Parents come first (WMB order), so a parent's partner is known.
        for (i, b) in self.bones.iter().enumerate() {
            if map[i].is_some() {
                continue;
            }
            let want = Vec3::new(-b.bind_world.x, b.bind_world.y, b.bind_world.z);
            let parent_partner = b.parent.map(|p| map[p]);
            map[i] = self.bones.iter().enumerate().position(|(j, c)| {
                j != i && c.bind_world.distance(want) < 2e-3 && parent_partner.is_none_or(|pp| pp.is_none() || c.parent == pp)
            });
        }
        map
    }

    /// Translation-only bind pose.
    pub fn bind_pose(&self) -> Pose {
        Pose {
            bones: self.bones.iter().map(|b| BoneTransform { translation: b.bind_local, ..Default::default() }).collect(),
            root_motion: BoneTransform::default(),
        }
    }

    /// Model-space matrices: `world[i] = world[parent] * local[i]`.
    pub fn world_matrices(&self, pose: &Pose, out: &mut Vec<Mat4>) {
        out.clear();
        for (i, b) in self.bones.iter().enumerate() {
            let local = pose.bones.get(i).map_or(Mat4::from_translation(b.bind_local), |t| t.matrix());
            let m = match b.parent {
                Some(p) => out[p] * local,
                None => local,
            };
            out.push(m);
        }
    }

    /// Skinning matrices: `world[i] * inverse_bind[i]`, where the inverse
    /// bind is a translation by `-bind_world` (bind pose has no rotation).
    /// `object` is applied on top (e.g. root motion), identity for in-place.
    pub fn skin_matrices(&self, pose: &Pose, object: Mat4, out: &mut Vec<Mat4>) {
        self.world_matrices(pose, out);
        for (m, b) in out.iter_mut().zip(&self.bones) {
            *m = object * *m * Mat4::from_translation(-b.bind_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain() -> Skeleton {
        let bones = vec![
            SkeletonBone { id: 0, parent: None, bind_local: Vec3::new(0.0, 1.0, 0.0), bind_world: Vec3::new(0.0, 1.0, 0.0) },
            SkeletonBone { id: 7, parent: Some(0), bind_local: Vec3::new(1.0, 0.0, 0.0), bind_world: Vec3::new(1.0, 1.0, 0.0) },
        ];
        let by_id = bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        Skeleton { bones, by_id }
    }

    #[test]
    fn bind_pose_skins_to_identity() {
        let s = chain();
        let mut m = Vec::new();
        s.skin_matrices(&s.bind_pose(), Mat4::IDENTITY, &mut m);
        for x in &m {
            assert!(x.abs_diff_eq(Mat4::IDENTITY, 1e-6));
        }
        assert_eq!(s.index_of(7), Some(1));
    }

    #[test]
    fn parent_rotation_moves_child() {
        let s = chain();
        let mut p = s.bind_pose();
        p.bones[0].rotation = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut w = Vec::new();
        s.world_matrices(&p, &mut w);
        let child = w[1].transform_point3(Vec3::ZERO);
        assert!((child - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5, "{child}");
    }
}
