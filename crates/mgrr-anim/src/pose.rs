//! Local bone transforms and blending.

use glam::{Mat4, Quat, Vec3};

/// Euler angles (radians) to a rotation: X applied first, then Y, then Z
/// (`Rz * Ry * Rx` for column vectors), the order MGR:R motions use.
pub fn euler_to_quat(e: Vec3) -> Quat {
    Quat::from_rotation_z(e.z) * Quat::from_rotation_y(e.y) * Quat::from_rotation_x(e.x)
}

/// A bone's transform relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneTransform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for BoneTransform {
    fn default() -> Self {
        BoneTransform { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE }
    }
}

impl BoneTransform {
    /// `T * R * S`.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Linear blend of translation / scale and shortest-path slerp of the
    /// rotation; `w = 0` gives `self`, `w = 1` gives `other`.
    pub fn blend(&self, other: &BoneTransform, w: f32) -> BoneTransform {
        let mut b = other.rotation;
        if self.rotation.dot(b) < 0.0 {
            b = -b;
        }
        BoneTransform {
            translation: self.translation.lerp(other.translation, w),
            rotation: self.rotation.slerp(b, w).normalize(),
            scale: self.scale.lerp(other.scale, w),
        }
    }

    /// The transform reflected through the character's YZ plane (x → −x):
    /// translation x negated, rotation `S·R·S` (quaternion `(x, −y, −z, w)`).
    /// WMB4 bind poses carry no rotation, so a left bone's local frame is the
    /// mirror image of its right partner's.
    pub fn mirrored(&self) -> BoneTransform {
        let q = self.rotation;
        BoneTransform {
            translation: Vec3::new(-self.translation.x, self.translation.y, self.translation.z),
            rotation: Quat::from_xyzw(q.x, -q.y, -q.z, q.w),
            scale: self.scale,
        }
    }
}

/// Local transforms for every bone of a skeleton, plus the motion's root
/// movement (MOT bone id -1), which the caller may apply to the object.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pose {
    pub bones: Vec<BoneTransform>,
    pub root_motion: BoneTransform,
}

impl Pose {
    /// Blends `a` towards `b` by `w` into `self` (all three the same size).
    pub fn blend_from(&mut self, a: &Pose, b: &Pose, w: f32) {
        let w = w.clamp(0.0, 1.0);
        self.bones.clear();
        self.bones.extend(a.bones.iter().zip(&b.bones).map(|(x, y)| x.blend(y, w)));
        self.root_motion = a.root_motion.blend(&b.root_motion, w);
    }

    /// The mirror image of `src` (a mirrored animation-map unit): bone `i`
    /// takes its partner's transform reflected through x = 0
    /// (`Skeleton::mirror_map`); bones off the centre line without a partner
    /// keep their own unreflected transform.
    pub fn mirror_from(&mut self, src: &Pose, map: &[Option<usize>]) {
        self.bones.clear();
        self.bones.extend((0..src.bones.len()).map(|i| match map.get(i).copied().flatten() {
            Some(j) => src.bones.get(j).copied().unwrap_or_default().mirrored(),
            None => src.bones[i],
        }));
        self.root_motion = src.root_motion.mirrored();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_order_is_x_then_y_then_z() {
        // +90 deg about X then +90 deg about Z: +Y -> +Z (X) -> +Z (Z leaves it).
        let q = euler_to_quat(Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, std::f32::consts::FRAC_PI_2));
        let v = q * Vec3::Y;
        assert!((v - Vec3::Z).length() < 1e-5, "{v}");
        // +X -> +X (X) -> +Y (Z)
        let v = q * Vec3::X;
        assert!((v - Vec3::Y).length() < 1e-5, "{v}");
    }

    #[test]
    fn blend_endpoints() {
        let a = BoneTransform { translation: Vec3::X, ..Default::default() };
        let b = BoneTransform { translation: Vec3::Y, rotation: Quat::from_rotation_y(1.0), scale: Vec3::splat(2.0) };
        assert_eq!(a.blend(&b, 0.0).translation, Vec3::X);
        let m = a.blend(&b, 1.0);
        assert!((m.rotation.dot(b.rotation).abs() - 1.0).abs() < 1e-6);
        assert_eq!(a.blend(&b, 0.5).scale, Vec3::splat(1.5));
    }
}
