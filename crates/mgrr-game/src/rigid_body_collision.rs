//! `RigidBodyCollision`: the engine's wrapper around a Havok physics system
//! of rigid bodies that belong to one object (0x008ED304..0x008F7700,
//! "Engine: Physics wrappers").
//!
//! Havok is middleware. As in [`crate::char_control`], the port models the
//! parts of each `hkpRigidBody` the wrapper reads and writes ([`RbBody`]:
//! motion type, quality type, collision user data, transform) and ports the
//! wrapper logic around them. The world add / remove commands become flags.
//!
//! Collection layout (exe): vfunc +8 "has a system" (`+0x14`), +0xC body
//! count, +0x14 body n, +0x1C the physics system (bodies `+8` / count `+0xC`,
//! constraints `+0x14` / count `+0x18`); `+0x34` the owner object, `+0x30`
//! the bone mapping mode. A body's user data (`+0xC`) holds its bone at word
//! `0x10` (-1 = the object root, 0xFFF = none) and flags at word 2.
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::body_user_data::CollisionUserData;
use crate::camera_core::{mul, Mat, IDENTITY};
use crate::engine_math::{asin_clamped, euler_matrix, scale_matrix};

/// User data word of the bone index.
pub const WORD_BONE: usize = 0x10;
/// User data word of the body flags (bit 0: placed from its bone).
pub const WORD_FLAGS: usize = 2;
/// User data word of the collision attribute ("slot 10").
pub const WORD_ATTR: usize = 0xC;
/// User data word of the quality type ("slot 12").
pub const WORD_QUALITY: usize = 0xE;

/// Bone flag bits at bone `+0xA2`.
pub const BONE_FROM_BODY: u16 = 4;
pub const BONE_NO_PARENT: u16 = 2;
pub const BONE_CONSTRAINT_FREE: u16 = 0x100;

/// Havok motion types the wrapper picks (`0x0119F5B0` argument).
pub const MOTION_DYNAMIC: u8 = 1;
pub const MOTION_TYPE_3: u8 = 3;
pub const MOTION_KEYFRAMED: u8 = 4;
pub const MOTION_FIXED: u8 = 5;

/// One `hkpRigidBody` as the wrapper sees it.
#[derive(Clone, Debug)]
pub struct RbBody {
    /// `+0x78` name (low bit masked).
    pub name: String,
    /// The id the name encodes (`0x00912C40`: -1 for "null" / "NULL" /
    /// "hvk", else the number after "._"). Filled by the loader.
    pub id: i16,
    /// `+0xC` collision user data.
    pub user: Option<CollisionUserData>,
    /// `+0x2C` collision filter info (low 5 bits the layer).
    pub filter: u32,
    pub motion_type: u8,
    /// Byte `+0xE8`: 1 = the body drives its bone ("setAllTransform").
    pub drives_bone: u8,
    /// `+0x120` rotation quaternion.
    pub rotation: [f32; 4],
    pub transform: Mat,
    pub friction: f32,
    pub restitution: f32,
    pub max_linear: f32,
    pub max_angular: f32,
    /// Filter refreshes pushed to the world (`0x01194EF0`).
    pub refreshes: u32,
    /// Times the body was activated (`0x00912F30`).
    pub activations: u32,
    pub active: bool,
}

impl Default for RbBody {
    fn default() -> Self {
        RbBody {
            name: String::new(),
            id: -1,
            user: Some(CollisionUserData::default()),
            filter: 0,
            motion_type: MOTION_DYNAMIC,
            drives_bone: 0,
            rotation: [0.0, 0.0, 0.0, 1.0],
            transform: IDENTITY,
            friction: 0.0,
            restitution: 0.0,
            max_linear: 0.0,
            max_angular: 0.0,
            refreshes: 0,
            activations: 0,
            active: false,
        }
    }
}

impl RbBody {
    /// The bone the body maps to: `None` without user data (the exe asks
    /// for bone 0), `Some(-1)` for the object root.
    pub fn bone(&self) -> i32 {
        self.user.map(|u| u.words[WORD_BONE] as i32).unwrap_or(0)
    }

    /// Original: 0x00916410 (name contains `pat`).
    pub fn name_has(&self, pat: &str) -> bool {
        !self.name.is_empty() && self.name.contains(pat)
    }

    /// Original: 0x00916340 (a phantom: layer != 0x1F).
    pub fn is_phantom(&self) -> bool {
        self.filter & 0x1F != 0x1F
    }

    /// Original: 0x00916370 (disable: layer 0x1F, bit 0x8000 cleared).
    pub fn disable(&mut self) {
        if self.filter & 0x1F != 0x1F {
            self.filter = (self.filter & !0x8000) | 0x1F;
            self.refreshes += 1;
        }
    }

    /// Original: 0x0091A8B0 (enable: the layer from user data word 0xF).
    pub fn enable(&mut self) {
        let layer = self.user.map(|u| u.words[0xF]).unwrap_or(0);
        self.filter = (self.filter & 0xFFFF_7FE0) | (layer & 0x1F);
        self.refreshes += 1;
    }

    fn with_user(&mut self, f: impl FnOnce(&mut CollisionUserData)) {
        if let Some(u) = self.user.as_mut() {
            f(u);
        }
    }
}

/// A bone of the owner's model as the wrapper touches it.
#[derive(Clone, Debug)]
pub struct RbBone {
    /// `+0xA2` flags.
    pub flags: u16,
    /// `+0x10` world matrix (translation row at `+0x40`).
    pub matrix: Mat,
    /// `+0x50` saved translation.
    pub saved_pos: [f32; 4],
    /// `+0x70` scale.
    pub scale: [f32; 3],
}

impl Default for RbBone {
    fn default() -> Self {
        RbBone { flags: 0, matrix: IDENTITY, saved_pos: [0.0; 4], scale: [1.0; 3] }
    }
}

/// The owner object: its root (`bone -1`, the object's own `+0x10` matrix)
/// and its bones (`0x00A12210`).
#[derive(Clone, Debug, Default)]
pub struct RbOwner {
    pub root: RbBone,
    pub bones: Vec<Option<RbBone>>,
    /// `+0x358` bone count of the model (or of `+0x360`'s parent model).
    pub model_bones: i16,
    /// Warnings the exe prints.
    pub log: Vec<String>,
}

impl RbOwner {
    /// Original: 0x00A12210 (bone by index; -1 the root).
    pub fn bone_mut(&mut self, i: i32) -> Option<&mut RbBone> {
        if i == -1 {
            return Some(&mut self.root);
        }
        self.bones.get_mut(usize::try_from(i).ok()?)?.as_mut()
    }
}

/// A constraint of the system (`+0x14` array): the body it acts on.
#[derive(Clone, Debug, PartialEq)]
pub struct RbConstraint {
    pub body: usize,
    pub bone: i32,
}

/// The wrapper (`RigidBodyCollection` base + `RigidBodyCollision`).
#[derive(Clone, Debug, Default)]
pub struct RigidBodyCollision {
    /// `+0x14`: the physics system is in the world.
    pub in_world: bool,
    pub bodies: Vec<RbBody>,
    pub constraints: Vec<RbConstraint>,
    /// `+0x30` bone mapping mode.
    pub map_mode: u32,
    /// `+0x18..+0x2C` two Havok arrays (capacity flag 0x80000000).
    pub arrays: [Vec<u32>; 2],
    /// `+0x38`.
    pub field_38: u32,
    /// `HkRemovePhysicsSystem` commands issued.
    pub removals: u32,
}

/// Original: 0x008ED304 (any body in the list is a phantom).
pub fn any_phantom(bodies: &[Option<RbBody>]) -> bool {
    bodies.iter().flatten().any(RbBody::is_phantom)
}

/// Original: 0x008ED474 (bodies whose id is `id`: enable (`on`) / disable,
/// optionally the first only; returns how many). The exe matches with
/// `0x0091A900` (id).
pub fn toggle_by_id(bodies: &mut [Option<RbBody>], id: i16, on: bool, first_only: bool) -> usize {
    let mut n = 0;
    for b in bodies.iter_mut().flatten() {
        if b.id == id {
            if on {
                b.enable();
            } else {
                b.disable();
            }
            n += 1;
            if first_only {
                break;
            }
        }
    }
    n
}

/// Original: 0x008ED654 (bodies whose name holds `pat` are activated; with
/// `first_only` the first such body's result, else true only when every
/// match activated). `activate` is `0x00912F30`.
pub fn activate_by_name(bodies: &mut [Option<RbBody>], pat: &str, first_only: bool, mut activate: impl FnMut(&mut RbBody) -> bool) -> bool {
    let mut all = true;
    for b in bodies.iter_mut().flatten() {
        if b.name_has(pat) {
            let r = activate(b);
            b.activations += 1;
            if first_only {
                return r;
            }
            all &= r;
        }
    }
    all
}

/// The rotation-and-translation the exe hands to Havok for a matrix
/// (`0x008F33D0`): scale stripped, Euler angles taken from the normalised
/// rows (y = asin(-m02 / |row2|), x = atan2(m12, m22) and
/// z = atan2(m01 / |row1|, m00 / |row0|)), rebuilt in order Z, Y, X.
pub fn body_transform_from(m: &Mat) -> Mat {
    let len = |r: usize| (m[r * 4] * m[r * 4] + m[r * 4 + 1] * m[r * 4 + 1] + m[r * 4 + 2] * m[r * 4 + 2]).sqrt();
    let (l0, l1, l2) = (len(0), len(1), len(2));
    // The exe divides row 0's z and row 1's z by row 2's length.
    let y = asin_clamped(-(m[2] / l2));
    let x = (m[6] / l2).atan2(m[10] / l2);
    let z = (m[1] / l1).atan2(m[0] / l0);
    let mut out = euler_matrix(Vec3::new(x, y, z), 5);
    out[12] = m[12];
    out[13] = m[13];
    out[14] = m[14];
    out
}

impl RigidBodyCollision {
    /// Original: 0x008F4670 (constructor): no system, empty arrays.
    pub fn new() -> Self {
        Self::default()
    }

    /// Original: 0x008F46D0 (destructor body): the system leaves the world
    /// (`0x008F1F80`) and both arrays are freed.
    pub fn destroy(&mut self) {
        self.remove_from_world();
        self.arrays = [Vec::new(), Vec::new()];
    }

    /// Original: 0x008F1F80 (remove the physics system from the world with an
    /// `HkRemovePhysicsSystem` command when the world is locked for commands;
    /// `+0x14` = 0).
    pub fn remove_from_world(&mut self) {
        if self.in_world {
            self.removals += 1;
            self.in_world = false;
        }
    }

    fn system_bodies(&mut self) -> &mut [RbBody] {
        &mut self.bodies
    }

    /// Original: 0x008F01E0 (every body's user data slot 0x1F (word 0x21) =
    /// `v`; *inferred*: `v` is the float argument the exe reads from its
    /// stack frame).
    pub fn set_slot_1f(&mut self, v: f32) {
        for b in &mut self.bodies {
            b.with_user(|u| u.set_word(0x21, v.to_bits()));
        }
    }

    /// Original: 0x008F03A0 (set (`on`) or clear `bits` of the attribute
    /// word on every body, `0x009158D0` / `0x00915930`).
    pub fn set_attr_bits(&mut self, bits: u32, on: bool) {
        if !self.in_world {
            return;
        }
        for b in &mut self.bodies {
            b.with_user(|u| u.set_bits(WORD_ATTR, bits, on));
        }
    }

    /// Original: 0x008F0450 (as `set_attr_bits` on the bodies whose name
    /// holds `pat`).
    pub fn set_attr_bits_named(&mut self, pat: &str, bits: u32, on: bool) {
        if !self.in_world {
            return;
        }
        for b in self.bodies.iter_mut().filter(|b| b.name_has(pat)) {
            b.with_user(|u| u.set_bits(WORD_ATTR, bits, on));
        }
    }

    /// Original: 0x008F0FA0 (`0x0091D410`: word 4 = `v`).
    pub fn set_word4(&mut self, v: u32) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_word(4, v));
        }
    }

    /// Original: 0x008F1040 (`0x00917F30`: word 4 |= `v`).
    pub fn or_word4(&mut self, v: u32) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_bits(4, v, true));
        }
    }

    /// Original: 0x008F12D0 (`0x0091D480`: word 5 = `v`).
    pub fn set_word5(&mut self, v: u32) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_word(5, v));
        }
    }

    /// Original: 0x008F1600 (`0x00917BD0`: attribute word |= `v`).
    pub fn or_attr(&mut self, v: u32) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_bits(WORD_ATTR, v, true));
        }
    }

    /// Original: 0x008F18C0 (`0x00917CF0`: flag word 2 |= `v`; the exe's
    /// "clear" names the bits the world refresh removes).
    pub fn or_flags(&mut self, v: u32) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_bits(WORD_FLAGS, v, true));
        }
    }

    /// Original: 0x008F2390 (a body's motion: 0 dynamic (its bone takes the
    /// body, flag 4), 1 keyframed (flag 4 cleared), 2 type 3 (flag cleared),
    /// else fixed).
    pub fn set_motion(&mut self, owner: &mut RbOwner, body: usize, mode: u32) {
        let Some(b) = self.bodies.get_mut(body) else { return };
        let bone = b.bone();
        let (motion, flag) = match mode {
            0 => (MOTION_DYNAMIC, Some(true)),
            1 => (MOTION_KEYFRAMED, Some(false)),
            2 => (MOTION_TYPE_3, Some(false)),
            _ => (MOTION_FIXED, None),
        };
        b.motion_type = motion;
        if let (Some(on), Some(bn)) = (flag, owner.bone_mut(bone)) {
            if on {
                bn.flags |= BONE_FROM_BODY;
            } else {
                bn.flags &= !BONE_FROM_BODY;
            }
        }
    }

    /// Original: 0x008F2440 (motion on the bodies with id `id`; the first only
    /// with `first_only`).
    pub fn set_motion_by_id(&mut self, owner: &mut RbOwner, mode: u32, id: i16, first_only: bool) {
        if !self.in_world {
            return;
        }
        for i in 0..self.bodies.len() {
            if self.bodies[i].id == id {
                self.set_motion(owner, i, mode);
                if first_only {
                    return;
                }
            }
        }
    }

    /// Original: 0x008F2520 (motion on the bodies whose name holds `pat`;
    /// nothing for an empty pattern, `DAT_016416FA`).
    pub fn set_motion_by_name(&mut self, owner: &mut RbOwner, mode: u32, pat: &str, first_only: bool) {
        if pat.is_empty() || !self.in_world {
            return;
        }
        for i in 0..self.bodies.len() {
            if self.bodies[i].name_has(pat) {
                self.set_motion(owner, i, mode);
                if first_only {
                    return;
                }
            }
        }
    }

    /// Original: 0x008F2B00 (bodies with an id → dynamic).
    pub fn dynamic_by_id(&mut self, owner: &mut RbOwner, id: i16, first_only: bool) {
        self.set_motion_by_id(owner, 0, id, first_only);
    }

    /// Original: 0x008F2B20 (bodies with a name → dynamic).
    pub fn dynamic_by_name(&mut self, owner: &mut RbOwner, pat: &str, first_only: bool) {
        self.set_motion_by_name(owner, 0, pat, first_only);
    }

    /// Original: 0x008F30E0 (bodies with an id → keyframed).
    pub fn keyframed_by_id(&mut self, owner: &mut RbOwner, id: i16, first_only: bool) {
        self.set_motion_by_id(owner, 1, id, first_only);
    }

    /// Original: 0x008F2A60 (one body dynamic, its bone flag 4).
    pub fn make_dynamic(&mut self, owner: &mut RbOwner, body: usize) {
        self.set_motion(owner, body, 0);
    }

    /// Original: 0x008F3030 (one body keyframed, its bone flag 4 cleared).
    pub fn make_keyframed(&mut self, owner: &mut RbOwner, body: usize) {
        self.set_motion(owner, body, 1);
    }

    /// Original: 0x008F3970 (motion on every body).
    pub fn set_motion_all(&mut self, owner: &mut RbOwner, mode: u32) {
        if !self.in_world {
            return;
        }
        for i in 0..self.bodies.len() {
            self.set_motion(owner, i, mode);
        }
    }

    /// Original: 0x008F3C70 (all dynamic).
    pub fn all_dynamic(&mut self, owner: &mut RbOwner) {
        self.set_motion_all(owner, 0);
    }

    /// Original: 0x008F3C80 (all keyframed).
    pub fn all_keyframed(&mut self, owner: &mut RbOwner) {
        self.set_motion_all(owner, 1);
    }

    /// Original: 0x008F2630 (every body's bone gets flag 0x100; the
    /// constraints acting on `body` are removed, `0x01197E40`).
    pub fn free_constraints_of(&mut self, owner: &mut RbOwner, body: usize) {
        if !self.in_world {
            return;
        }
        let mut keep = Vec::with_capacity(self.constraints.len());
        for c in self.constraints.drain(..) {
            let bone = self.bodies.get(c.body).map(RbBody::bone).unwrap_or(0);
            if let Some(bn) = owner.bone_mut(bone) {
                bn.flags |= BONE_CONSTRAINT_FREE;
            }
            if c.body != body {
                keep.push(c);
            }
        }
        self.constraints = keep;
    }

    /// Original: 0x008F2CD0 (quality type 4 on every body: Havok quality and
    /// user data word 0xE; with `fast`: friction 1, restitution 1, max linear
    /// 200, max angular 160).
    pub fn set_quality_4(&mut self, fast: bool) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_word(WORD_QUALITY, 4));
            if fast {
                b.friction = 1.0;
                b.restitution = 1.0;
                b.max_linear = 200.0;
                b.max_angular = 160.0;
            }
        }
    }

    /// Original: 0x008F2EA0 (quality type 5 on every body).
    pub fn set_quality_5(&mut self) {
        for b in self.system_bodies() {
            b.with_user(|u| u.set_word(WORD_QUALITY, 5));
        }
    }

    /// Original: 0x008F33D0 ("applyTransformFromObject": the body's
    /// transform from its bone, or the object root for bone -1; then
    /// `0x00918520` pushes it unless the body is fixed (motion 5)).
    pub fn apply_transform_from_object(&mut self, owner: &mut RbOwner, body: usize) {
        let Some(b) = self.bodies.get_mut(body) else { return };
        let src = owner.bone_mut(b.bone()).map(|bn| bn.matrix);
        if let Some(m) = src {
            b.transform = body_transform_from(&m);
        }
    }

    /// Original: 0x008F3840 ("setAllTransform" for a body driving its bone):
    /// the bone takes flag 4 (and 2 when the model has no bones); its matrix
    /// becomes the body's rotation (`+0x120`) and translation; for the object
    /// root the root scale is applied and `+0x50` saves the translation.
    pub fn set_bone_from_body(&self, owner: &mut RbOwner, body: usize) {
        let Some(b) = self.bodies.get(body) else { return };
        let bone = b.bone();
        let no_bones = owner.model_bones < 1;
        let rot = b.rotation;
        let pos = [b.transform[12], b.transform[13], b.transform[14]];
        let Some(bn) = owner.bone_mut(bone) else { return };
        bn.flags |= BONE_FROM_BODY;
        if no_bones {
            bn.flags |= BONE_NO_PARENT;
        }
        let mut m = quat_matrix(rot);
        m[12] = pos[0];
        m[13] = pos[1];
        m[14] = pos[2];
        bn.matrix = m;
        if bone == -1 {
            bn.matrix = mul(&scale_matrix(Vec3::from(bn.scale)), &bn.matrix);
            bn.saved_pos = [bn.matrix[12], bn.matrix[13], bn.matrix[14], bn.matrix[15]];
        }
    }

    /// Original: 0x008F3CB0 (every body placed from its bone,
    /// "applyTransformFromObject").
    pub fn apply_all_from_object(&mut self, owner: &mut RbOwner) {
        if !self.in_world {
            return;
        }
        for i in 0..self.bodies.len() {
            self.apply_transform_from_object(owner, i);
        }
    }

    /// Original: 0x008F40F0 (both ways by `+0xE8`: 1 → the bone from the
    /// body, else the body from the bone).
    pub fn sync_all(&mut self, owner: &mut RbOwner) {
        if !self.in_world {
            return;
        }
        for i in 0..self.bodies.len() {
            if self.bodies[i].drives_bone == 1 {
                self.set_bone_from_body(owner, i);
            } else {
                self.apply_transform_from_object(owner, i);
            }
        }
    }

    /// Original: 0x008F71E0 ("mappingHk2Parts"): bodies flagged in word 2
    /// bit 0 go through `0x008F5CD0` (`from_bone`); the others' bones take
    /// flag 4 and their matrix (the root's `+0x50` saves the translation);
    /// bone 0xFFF is skipped; a missing bone is logged.
    pub fn map_to_parts(&mut self, owner: &mut RbOwner, mut from_bone: impl FnMut(&mut RbOwner, usize)) {
        if !self.in_world {
            return;
        }
        for (i, b) in self.bodies.iter().enumerate() {
            if b.user.is_some_and(|u| u.words[WORD_FLAGS] & 1 != 0) {
                from_bone(owner, i);
                continue;
            }
            let bone = b.bone();
            if bone == -1 {
                let r = &mut owner.root;
                r.matrix = b.transform;
                r.saved_pos = [r.matrix[12], r.matrix[13], r.matrix[14], r.matrix[15]];
            } else if bone != 0xFFF {
                match owner.bone_mut(bone) {
                    Some(bn) => {
                        bn.flags |= BONE_FROM_BODY;
                        bn.matrix = b.transform;
                    }
                    None => owner.log.push(format!("bone {bone} not found")),
                }
            }
        }
    }

    /// Original: 0x008F7700 (by `+0x30`: 0 all bodies (`0x008F71E0`), 1 the
    /// first body only, "mappingHk2PartsNullOnly" (`0x008F3840`)).
    pub fn map_bodies(&mut self, owner: &mut RbOwner, from_bone: impl FnMut(&mut RbOwner, usize)) {
        match self.map_mode {
            0 => self.map_to_parts(owner, from_bone),
            1 if self.in_world && !self.bodies.is_empty() => self.set_bone_from_body(owner, 0),
            _ => {}
        }
    }
}

/// Rotation matrix of a quaternion (x, y, z, w), D3DX row layout. inferred:
/// `0x01005140` is the standard Havok quaternion to row-matrix conversion.
/// (`0x01005140`).
pub fn quat_matrix(q: [f32; 4]) -> Mat {
    let [x, y, z, w] = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
        0.0,
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
        0.0,
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(name: &str, id: i16, bone: i32) -> RbBody {
        let mut b = RbBody { name: name.into(), id, ..Default::default() };
        b.user.as_mut().unwrap().words[WORD_BONE] = bone as u32;
        b
    }

    #[test]
    fn motion_modes_and_bone_flags() {
        let mut owner = RbOwner { bones: vec![Some(RbBone::default()); 4], ..Default::default() };
        let mut rb = RigidBodyCollision { in_world: true, bodies: vec![body("a", 1, 2), body("b", 2, -1)], ..Default::default() };
        rb.all_dynamic(&mut owner);
        assert_eq!(rb.bodies[0].motion_type, MOTION_DYNAMIC);
        assert_eq!(owner.bones[2].as_ref().unwrap().flags & BONE_FROM_BODY, 4);
        assert_eq!(owner.root.flags & BONE_FROM_BODY, 4);
        rb.keyframed_by_id(&mut owner, 1, true);
        assert_eq!(rb.bodies[0].motion_type, MOTION_KEYFRAMED);
        assert_eq!(owner.bones[2].as_ref().unwrap().flags & BONE_FROM_BODY, 0);
        rb.set_motion(&mut owner, 1, 7);
        assert_eq!(rb.bodies[1].motion_type, MOTION_FIXED);
        rb.set_motion_by_name(&mut owner, 0, "", false);
    }

    #[test]
    fn attribute_words_mark_dirty() {
        let mut rb = RigidBodyCollision { in_world: true, bodies: vec![body("x", 0, 0)], ..Default::default() };
        rb.or_attr(0x30);
        rb.set_attr_bits(0x10, false);
        let u = rb.bodies[0].user.unwrap();
        assert_eq!(u.words[WORD_ATTR], 0x20);
        assert_eq!(u.words[0] & 0x400, 0x400);
        rb.set_quality_4(true);
        assert_eq!(rb.bodies[0].user.unwrap().words[WORD_QUALITY], 4);
        assert_eq!(rb.bodies[0].max_linear, 200.0);
        rb.set_slot_1f(2.0);
        assert_eq!(rb.bodies[0].user.unwrap().words[0] >> 31, 1);
    }

    #[test]
    fn toggles_and_constraints() {
        let mut list = vec![Some(body("bar_1", 3, 0)), None, Some(body("bar_2", 3, 1))];
        assert_eq!(toggle_by_id(&mut list, 3, false, false), 2);
        assert!(!any_phantom(&list));
        assert_eq!(toggle_by_id(&mut list, 3, true, true), 1);
        let mut owner = RbOwner { bones: vec![Some(RbBone::default()); 2], ..Default::default() };
        let mut rb = RigidBodyCollision { in_world: true, bodies: vec![body("a", 0, 0), body("b", 0, 1)], ..Default::default() };
        rb.constraints = vec![RbConstraint { body: 0, bone: 0 }, RbConstraint { body: 1, bone: 1 }];
        rb.free_constraints_of(&mut owner, 1);
        assert_eq!(rb.constraints.len(), 1);
        assert_eq!(owner.bones[1].as_ref().unwrap().flags & BONE_CONSTRAINT_FREE, 0x100);
    }

    #[test]
    fn transform_from_identity_keeps_translation() {
        let mut m = IDENTITY;
        m[12] = 3.0;
        let t = body_transform_from(&m);
        assert_eq!(t[12], 3.0);
        assert!((t[0] - 1.0).abs() < 1e-6 && (t[5] - 1.0).abs() < 1e-6);
    }
}
