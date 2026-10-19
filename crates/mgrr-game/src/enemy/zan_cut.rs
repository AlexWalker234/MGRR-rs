//! Cut-plane tests on the Zan target list: 0x00C51ED0 (whether a target is
//! within reach of a cut plane), 0x00C5FB10 (cut one owner's kind-0x10
//! parts) and 0x00C5FD80 (cut the kind-1 targets near the plane).
//!
//! The enemy manager's critical section (`+0x160`, entered only when `+0x178`
//! is non-zero) has no Rust counterpart: the list is borrowed mutably.

use super::zan_list::{ZanList, ZanTarget};
use crate::camera_core::{transform_normal, Mat};
use crate::engine_math::{asin_clamped, euler_matrix};
use crate::game_mgr::Record30;
use bevy::prelude::*;

/// `0x0163CCE0`: the scale from size units to metres.
pub const SIZE_SCALE: f32 = 0.01;
/// `0x01646BE0`: how far a kind-1 target may be from the plane origin.
pub const KIND1_RANGE: f32 = 2.6;

/// The engine calls the cut tests need.
pub trait ZanCutHost {
    /// `0x00A81330`: the entity behind a handle.
    fn resolve(&self, owner: Option<Entity>) -> Option<Entity>;
    /// `0x00A7C8A0`: whether the entity has its game object.
    fn has_object(&self, e: Entity) -> bool;
    /// `0x00A12210`: the bone's world matrix (64 bytes from `+0x10`).
    fn bone_matrix(&self, e: Entity, bone: u32) -> Option<Mat>;
    /// The object's position (`+0x40`).
    fn object_pos(&self, e: Entity) -> Vec3;
    /// The object's entity id (`+0x24`).
    fn object_id(&self, e: Entity) -> u32;
    /// `0x00A7C800`: true when the player's `+0x330` is null or its `+0xCC`
    /// is below 1.
    fn player_free(&self) -> bool;
    /// 0x00C5FB10's Raiden skip: Raiden present (`DAT_01bea100` vt+0x28),
    /// his object exists, the player cast (`0x00DD6D80`) succeeds and
    /// `0x00B88550` is non-zero.
    fn raiden_blocks(&self) -> bool;
    /// `0x00C4B740`: push a marker record.
    fn push_marker(&mut self, m: &Record30);
}

fn row_len(m: &Mat, r: usize) -> f32 {
    Vec3::new(m[r * 4], m[r * 4 + 1], m[r * 4 + 2]).length()
}

/// The Euler angles 0x00C51ED0 / 0x00C5FD80 read back from a matrix.
fn matrix_angles(m: &Mat) -> Vec3 {
    let (l0, l1, l2) = (row_len(m, 0), row_len(m, 1), row_len(m, 2));
    Vec3::new(
        (m[6] / l2).atan2(m[10] / l2),
        asin_clamped(-m[2] / l2),
        // The exe divides m[1] by row 1's length here,
        // unlike 0x00C450D0 which uses row 0.
        (m[1] / l1).atan2(m[0] / l0),
    )
}

/// The cut plane's normal: Y through the plane's re-built rotation.
pub fn plane_axis(plane: &Mat) -> Vec3 {
    transform_normal(Vec3::Y, &euler_matrix(matrix_angles(plane), 5))
}

fn mat_pos(m: &Mat) -> Vec3 {
    Vec3::new(m[12], m[13], m[14])
}

/// Original: 0x00C51ED0
///
/// The target's point (bone position plus its offset along the bone's
/// re-built axes) lies within `(size + extra) * 0.01` of the plane.
/// The exe also builds a matrix from `+0x20..+0x28` (Z, then Y, then X)
/// and extracts angles from it, but none of that reaches the result.
pub fn plane_within_reach(list: &ZanList, host: &dyn ZanCutHost, id: u32, plane: &Mat, extra: f32) -> bool {
    let t = list.copy(id);
    if t.id == u32::MAX || !list.has(id) {
        return false;
    }
    let Some(e) = host.resolve(t.owner) else { return false };
    if !host.has_object(e) {
        return false;
    }
    let Some(m) = host.bone_matrix(e, t.bone) else { return false };
    let r = euler_matrix(matrix_angles(&m), 5);
    let p = mat_pos(&m)
        + transform_normal(Vec3::X, &r) * t.offset.x
        + transform_normal(Vec3::Y, &r) * t.offset.y
        + transform_normal(Vec3::Z, &r) * t.offset.z;
    let axis = plane_axis(plane);
    let d = (axis.dot(p) - axis.dot(mat_pos(plane))).abs();
    // The exe's compare fails only when the limit is below the distance.
    !((t.size + extra) * SIZE_SCALE < d)
}

fn marker(t: &ZanTarget, id: u32, scale: f32) -> Record30 {
    let mut m = Record30::default();
    m.init();
    m.handle = t.owner;
    m.words[0] = t.bone;
    m.words[1] = id;
    m.words[7] = (scale * t.size).to_bits();
    m.words[8] = t.state;
    m.words[10] = t.w4c;
    m
}

/// Original: 0x00C5FB10
///
/// Cuts the first kind-0x10 part of `owner` (any part when `part` is
/// `u32::MAX`) whose `+0x40` is set, whose state is 0 and which is within
/// reach of the plane. Unless `no_queue`, the part is set to state 1, a
/// marker is pushed (`+0x10..+0x1C` from the part's `+0x60..+0x6C`, `+0x20`
/// = `marker_scale` (manager `+0x64`) times the size) and the part is removed.
/// While Raiden blocks (see [`ZanCutHost::raiden_blocks`]) parts whose
/// `+0x54` is 0 are skipped.
#[allow(clippy::too_many_arguments)]
pub fn cut_part(
    list: &mut ZanList,
    host: &mut dyn ZanCutHost,
    owner: Option<Entity>,
    plane: &Mat,
    part: u32,
    extra: f32,
    no_queue: bool,
    marker_scale: f32,
) -> bool {
    for id in list.ids_of(0x10) {
        let t = list.copy(id);
        if host.resolve(t.owner) != owner || (part != u32::MAX && id != part) || t.words[0] == 0 {
            continue;
        }
        if host.raiden_blocks() && t.words[4] == 0 {
            continue;
        }
        let Some(e) = owner else { continue };
        if !host.has_object(e) || !plane_within_reach(list, host, id, plane, extra) || t.state != 0 {
            continue;
        }
        // The exe also takes an asin of the bone matrix here and drops it.
        if !no_queue {
            list.set_state(id, 1);
            let mut m = marker(&t, id, marker_scale);
            for i in 0..4 {
                m.words[3 + i] = t.w60[i];
            }
            host.push_marker(&m);
            list.remove(id);
        }
        return true;
    }
    false
}

/// Whether 0x00C5FD80 queues a marker for this entity id.
fn kind1_marks(obj_id: u32) -> bool {
    obj_id & 0xF0000 == 0x20000 || matches!(obj_id, 0xF0086 | 0xF0087 | 0xF0089)
}

/// Original: 0x00C5FD80
///
/// Every kind-1 target whose object lies within 2.6 of the plane origin and
/// whose bone lies within `reach_scale` (manager `+0x60`) times its size of
/// the plane is set to state 1 (only while the player is free, see
/// [`ZanCutHost::player_free`]). Enemies (`0x2xxxx`) and the ids 0xF0086 /
/// 0xF0087 / 0xF0089 also get a marker (`+0x20` = `marker_scale` times the
/// size).
pub fn cut_kind1(list: &mut ZanList, host: &mut dyn ZanCutHost, plane: &Mat, reach_scale: f32, marker_scale: f32) {
    for id in list.ids_of(1) {
        let t = list.copy(id);
        let Some(e) = host.resolve(t.owner) else { continue };
        if !host.has_object(e) {
            continue;
        }
        let Some(b) = host.bone_matrix(e, t.bone) else { continue };
        if !host.player_free() {
            continue;
        }
        let reach = reach_scale * t.size;
        let axis = plane_axis(plane);
        let q = mat_pos(plane);
        if host.object_pos(e).distance(q) > KIND1_RANGE {
            continue;
        }
        if (axis.dot(mat_pos(&b)) - axis.dot(q)).abs() > reach {
            continue;
        }
        list.set_state(id, 1);
        if kind1_marks(host.object_id(e)) {
            host.push_marker(&marker(&t, id, marker_scale));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::zan_list::ZanHost;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    fn translate(p: Vec3) -> Mat {
        let mut m = crate::camera_core::IDENTITY;
        m[12] = p.x;
        m[13] = p.y;
        m[14] = p.z;
        m
    }

    struct Host {
        bone: Vec3,
        obj: Vec3,
        obj_id: u32,
        free: bool,
        raiden: bool,
        markers: Vec<Record30>,
        next: u32,
    }

    impl ZanCutHost for Host {
        fn resolve(&self, o: Option<Entity>) -> Option<Entity> {
            o
        }
        fn has_object(&self, _: Entity) -> bool {
            true
        }
        fn bone_matrix(&self, _: Entity, _: u32) -> Option<Mat> {
            Some(translate(self.bone))
        }
        fn object_pos(&self, _: Entity) -> Vec3 {
            self.obj
        }
        fn object_id(&self, _: Entity) -> u32 {
            self.obj_id
        }
        fn player_free(&self) -> bool {
            self.free
        }
        fn raiden_blocks(&self) -> bool {
            self.raiden
        }
        fn push_marker(&mut self, m: &Record30) {
            self.markers.push(*m);
        }
    }

    impl ZanHost for Host {
        fn blocked(&self) -> bool {
            false
        }
        fn owner_busy(&self, _: Option<Entity>) -> bool {
            false
        }
        fn take_caution(&mut self, _: Entity) -> Option<bool> {
            Some(false)
        }
        fn double_size(&self) -> bool {
            false
        }
        fn next_id(&mut self) -> u32 {
            self.next += 1;
            self.next
        }
        fn added(&mut self, _: Entity) {}
    }

    fn host(bone: Vec3) -> Host {
        Host { bone, obj: Vec3::ZERO, obj_id: 0x20010, free: true, raiden: false, markers: vec![], next: 0 }
    }

    fn add(list: &mut ZanList, h: &mut Host, kind: u32, size: f32, offset: Vec3) -> u32 {
        let t = ZanTarget { owner: Some(e(5)), kind, size, offset, words: [1, 0, 0, 0, 0], w4c: 7, w60: [1, 2, 3, 4], ..Default::default() };
        list.add(t, h, &|_, _| false)
    }

    #[test]
    fn identity_plane_axis_is_y() {
        let a = plane_axis(&crate::camera_core::IDENTITY);
        assert!((a - Vec3::Y).length() < 1e-5);
    }

    #[test]
    fn reach_uses_offset_and_size() {
        let mut list = ZanList { id_cap: 16, ..Default::default() };
        let mut h = host(Vec3::new(0.0, 0.5, 0.0));
        let id = add(&mut list, &mut h, 0x10, 40.0, Vec3::new(3.0, 0.2, 0.0));
        let plane = crate::camera_core::IDENTITY;
        // 0.7 from the plane: (40 + 40) * 0.01 = 0.8 reaches, 40 * 0.01 doesn't.
        assert!(plane_within_reach(&list, &h, id, &plane, 40.0));
        assert!(!plane_within_reach(&list, &h, id, &plane, 0.0));
        assert!(!plane_within_reach(&list, &h, 99, &plane, 40.0));
    }

    #[test]
    fn cut_part_queues_marker_and_removes() {
        let mut list = ZanList { id_cap: 16, ..Default::default() };
        let mut h = host(Vec3::ZERO);
        let id = add(&mut list, &mut h, 0x10, 10.0, Vec3::ZERO);
        let plane = crate::camera_core::IDENTITY;
        assert!(!cut_part(&mut list, &mut h, Some(e(6)), &plane, u32::MAX, 0.0, false, 100.0));
        assert!(cut_part(&mut list, &mut h, Some(e(5)), &plane, id, 0.0, true, 100.0));
        assert!(h.markers.is_empty() && list.has(id));
        assert!(cut_part(&mut list, &mut h, Some(e(5)), &plane, u32::MAX, 0.0, false, 100.0));
        let m = h.markers[0];
        assert_eq!(m.words[1], id);
        assert_eq!(&m.words[3..7], &[1, 2, 3, 4]);
        assert_eq!(f32::from_bits(m.words[7]), 1000.0);
        assert_eq!(m.words[10], 7);
        assert!(!list.has(id));
    }

    #[test]
    fn cut_part_raiden_skips_unflagged() {
        let mut list = ZanList { id_cap: 16, ..Default::default() };
        let mut h = host(Vec3::ZERO);
        add(&mut list, &mut h, 0x10, 10.0, Vec3::ZERO);
        h.raiden = true;
        assert!(!cut_part(&mut list, &mut h, Some(e(5)), &crate::camera_core::IDENTITY, u32::MAX, 0.0, false, 1.0));
    }

    #[test]
    fn cut_kind1_range_and_marker_ids() {
        let mut list = ZanList { id_cap: 16, ..Default::default() };
        let mut h = host(Vec3::new(0.0, 0.3, 0.0));
        let id = add(&mut list, &mut h, 1, 1.0, Vec3::ZERO);
        let plane = crate::camera_core::IDENTITY;
        h.obj = Vec3::new(2.7, 0.0, 0.0);
        cut_kind1(&mut list, &mut h, &plane, 0.5, 100.0);
        assert_eq!(list.copy(id).state, 0);
        h.obj = Vec3::new(2.5, 0.0, 0.0);
        cut_kind1(&mut list, &mut h, &plane, 0.2, 100.0);
        assert_eq!(list.copy(id).state, 0);
        cut_kind1(&mut list, &mut h, &plane, 0.5, 100.0);
        assert_eq!(list.copy(id).state, 1);
        assert_eq!(h.markers.len(), 1);
        assert!(kind1_marks(0xF0087) && !kind1_marks(0x10010) && !kind1_marks(0xF0088));
    }
}
