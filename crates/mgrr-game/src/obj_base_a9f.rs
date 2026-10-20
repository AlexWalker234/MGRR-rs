//! Object base members in 0x00A9C200..0x00A9CEF0 (`Blade engine: Object
//! base`): the 0x14-byte record pool return, the pointer-array rebuild and
//! the full 0x50-byte attach records at +0x7C4 (field setters and the two
//! follow passes).
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::camera_core::{euler5, mul, transform_normal, Mat};
use crate::obj_base_a9b::TaggedStack;

/// A pool of 0x14-byte records: base +0x18, count +0x1C, its free stack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordPool {
    pub base_18: u32,
    pub count_1c: u32,
    pub free: TaggedStack,
}

impl RecordPool {
    /// Original: 0x00A9C200 (return a record): records inside the pool go
    /// back on its free stack (`0x00A90D80`); false otherwise.
    pub fn release(&mut self, rec: u32) -> bool {
        if self.base_18 == 0 {
            return false;
        }
        if self.base_18 <= rec && rec < self.base_18 + self.count_1c * 0x14 {
            self.free.push(rec);
            return true;
        }
        false
    }
}

/// Original: 0x00A9C270 (rebuild a pointer array from a range): the count
/// +8 is reset when there is storage +4, then each pointer goes through the
/// array's vfunc +8 (push); false at the first refused one.
pub fn rebuild_from(has_storage: bool, count: &mut u32, items: &[u32], mut push: impl FnMut(u32) -> bool) -> bool {
    if has_storage {
        *count = 0;
    }
    items.iter().all(|&i| push(i))
}

/// A full 0x50-byte attach record (+0x7C4 list).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttachRec50 {
    /// +0 key.
    pub key: u32,
    /// +0x0C parent bone (-1 = the owner itself), +0x10 own bone (-1 = the
    /// attached object itself); also the two words 0x00A9CBA0 sets.
    pub parent_bone_0c: i32,
    pub own_bone_10: i32,
    /// +0x20 / +0x24 / +0x28 rotation x / y / z.
    pub rot: Vec3,
    /// +0x30 offset in the parent frame.
    pub offset_30: Vec3,
    /// +0x40 late flag (post-motion pass).
    pub late_40: u32,
}

/// Original: 0x00A9CBA0 (record by key: +0x0C / +0x10 = a / b).
pub fn attach_set_bones(list: Option<&mut Vec<AttachRec50>>, key: u32, a: i32, b: i32) {
    if let Some(r) = list.and_then(|l| l.iter_mut().find(|r| r.key == key)) {
        r.parent_bone_0c = a;
        r.own_bone_10 = b;
    }
}

/// Original: 0x00A9CC10 (record by key: +0x40 = v).
pub fn attach_set_late(list: Option<&mut Vec<AttachRec50>>, key: u32, v: u32) {
    if let Some(r) = list.and_then(|l| l.iter_mut().find(|r| r.key == key)) {
        r.late_40 = v;
    }
}

/// One node (object or bone) for the follow passes: its matrix +0x10 and
/// position +0x40.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub m: Mat,
    pub pos: Vec3,
}

/// The follow of one record: the child's matrix = rotation (Z, then Y, then
/// X, zero angles skipped) × the parent's matrix; its position = the parent
/// matrix × offset + the parent position. The multiplication order of the
/// rotation build is inferred (stack-mangled decompile).
pub fn follow(r: &AttachRec50, parent: &Node) -> Node {
    let m = mul(&euler5(r.rot), &parent.m);
    let pos = transform_normal(r.offset_30, &parent.m) + parent.pos;
    Node { m, pos }
}

/// Original: 0x00A9CCB0 (pre-motion pass, records with +0x40 == 0) and
/// 0x00A9CEF0 (post-motion pass, +0x40 != 0). `nodes` resolves (child,
/// parent) of a record (`0x00A81330`, `0x00A7C800`, bones `0x00A12210`;
/// `None` when either is gone); `apply` stores the child node and runs its
/// pose update (`0x00A17A40`).
pub fn follow_pass(
    list: Option<&Vec<AttachRec50>>,
    late: bool,
    mut nodes: impl FnMut(&AttachRec50) -> Option<Node>,
    mut apply: impl FnMut(&AttachRec50, Node),
) {
    for r in list.into_iter().flatten() {
        if (r.late_40 != 0) != late {
            continue;
        }
        if let Some(p) = nodes(r) {
            apply(r, follow(r, &p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera_core::IDENTITY;

    #[test]
    fn pool_and_rebuild() {
        let mut p = RecordPool { base_18: 0x100, count_1c: 2, ..Default::default() };
        assert!(p.release(0x114));
        assert!(!p.release(0x128));
        assert_eq!(p.free.count, 1);
        let mut c = 5;
        assert!(rebuild_from(true, &mut c, &[1, 2], |_| true));
        assert_eq!(c, 0);
        assert!(!rebuild_from(false, &mut c, &[1, 2], |i| i == 1));
    }

    #[test]
    fn attach_follow() {
        let mut l = vec![AttachRec50 { key: 4, offset_30: Vec3::X, ..Default::default() }];
        attach_set_bones(Some(&mut l), 4, 3, 7);
        attach_set_late(Some(&mut l), 4, 1);
        assert_eq!((l[0].parent_bone_0c, l[0].own_bone_10, l[0].late_40), (3, 7, 1));
        let parent = Node { m: IDENTITY, pos: Vec3::Y };
        let mut got = None;
        follow_pass(Some(&l), false, |_| Some(parent), |_, n| got = Some(n));
        assert!(got.is_none());
        follow_pass(Some(&l), true, |_| Some(parent), |_, n| got = Some(n));
        assert_eq!(got.unwrap().pos, Vec3::new(1.0, 1.0, 0.0));
    }
}
