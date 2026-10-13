//! Raiden's attack collisions per frame (`Pl0000` vtable slot 74,
//! `0x00BBE290`; `docs/combat.md`, "Raiden's attack frames").
//!
//! For each `AttackTrack` entry of the playing motions (the runtime entry is
//! the record `0x00E42550` reads, from its `No` on: `+0` `No`, `+2` `Shape`,
//! `+3` `Dir`, `+4` `Power`, `+6` `PartsNo`, `+0xC` `Offset`, `+0x18` `Rot`,
//! `+0x24` `Size`):
//!
//! * the entry's frame is `bone · T(Offset) · Rz · Ry · Rx` (rotations
//!   applied only when non-zero; `PartsNo` −1 = Raiden's own frame); in a
//!   mirrored motion (the motion node's seq flag `0x40`, `0x00E3A1E0`) the
//!   bone is its mirror partner (`0x00A96170`) and `Offset.x` / `Rot.y` are
//!   negated;
//! * the hit's direction (record `+0x20`) by `Dir`: 0..6 in Raiden's frame
//!   (+Z, −Z, +X, −X, +Y, −Y, none; 2 / 3 swap sides when mirrored), 7..12
//!   in the entry's frame (+X, +Y, +Z, −X, −Y, −Z); other values +Z in
//!   Raiden's frame; its yaw `atan2(x, z)` is the record's `+0x30`, the
//!   attack direction the victim reacts to;
//! * the record (`vtable +0x130`, `0x00BE6E90`) gets `+0x80` / `+0x82` and,
//!   for `Shape` 3, the slash records already open take the entry's frame
//!   (`+0xA0`), `+0xE0` / `+0xE4`, the cut mode (`vtable +0x270`) and the
//!   mode word `+0x760` + min(`No`, 4) (*not ported*: the port's sword cuts
//!   are `crate::blade::cut_gate`'s).
//!
//! The exe also forms the segment `±Size.y` along the entry's local Y
//! (centred on `Offset`), but the collision built by `0x00BE6E90` does not
//! take it from this function; the volume's shape stays
//! `crate::combat::volume`'s.

use crate::player::motion::AttackSeq;
use bevy::prelude::*;

/// The entry's local transform (`Offset`, `Rot`), mirrored as the exe
/// mirrors it. Original: 0x00BBE290 (the per-entry matrix).
pub fn entry_local(a: &AttackSeq, mirror: bool) -> Mat4 {
    let (mut off, mut rot) = (a.offset, a.rot);
    if mirror {
        off.x = -off.x;
        rot.y = -rot.y;
    }
    // D3DX row order Rx · Ry · Rz (then the offset, then the bone): X first.
    let r = Quat::from_rotation_z(rot.z) * Quat::from_rotation_y(rot.y) * Quat::from_rotation_x(rot.x);
    Mat4::from_rotation_translation(r, off)
}

/// The hit direction of an entry in world space: `character` is Raiden's
/// world matrix, `entry` the entry's world frame (`bone · entry_local`).
/// Original: 0x00BBE290 (the `Dir` switch, jump table `0x00BBEB58`).
pub fn direction(dir: u8, character: Mat4, entry: Mat4, mirror: bool) -> Vec3 {
    let side = if mirror { -1.0 } else { 1.0 };
    let (v, frame) = match dir {
        0 => (Vec3::Z, character),
        1 => (Vec3::NEG_Z, character),
        2 => (Vec3::X * side, character),
        3 => (Vec3::NEG_X * side, character),
        4 => (Vec3::Y, character),
        5 => (Vec3::NEG_Y, character),
        6 => (Vec3::ZERO, character),
        7 => (Vec3::X, entry),
        8 => (Vec3::Y, entry),
        9 => (Vec3::Z, entry),
        10 => (Vec3::NEG_X, entry),
        11 => (Vec3::NEG_Y, entry),
        12 => (Vec3::NEG_Z, entry),
        _ => (Vec3::Z, character),
    };
    frame.transform_vector3(v)
}

/// The record's attack yaw `+0x30`: `atan2(x, z)` of [`direction`]
/// (`FPATAN`, 0 for the zero vector).
pub fn yaw(d: Vec3) -> f32 {
    d.x.atan2(d.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(dir: u8) -> AttackSeq {
        AttackSeq { start: 0.0, end: 1.0, no: 1, shape: 1, dir, power: 1, parts: -1, offset: Vec3::new(0.2, 1.0, 0.3), rot: Vec3::new(0.0, 0.5, 0.0), size: Vec3::ONE }
    }

    #[test]
    fn directions_follow_raiden_or_the_entry() {
        let raiden = Mat4::from_rotation_translation(Quat::from_rotation_y(1.0), Vec3::new(5.0, 0.0, 1.0));
        let e = entry(0);
        let world = raiden * entry_local(&e, false);
        // Forward: Raiden's facing yaw.
        assert!((yaw(direction(0, raiden, world, false)) - 1.0).abs() < 1e-5);
        // Back: the opposite.
        assert!((yaw(direction(1, raiden, world, false)).abs() - (std::f32::consts::PI - 1.0)).abs() < 1e-5);
        // Side 2 swaps when mirrored.
        let a = direction(2, raiden, world, false);
        let b = direction(2, raiden, world, true);
        assert!((a + b).length() < 1e-5);
        // 9: the entry's +Z, turned by its own 0.5 rad yaw too.
        assert!((yaw(direction(9, raiden, world, false)) - 1.5).abs() < 1e-5);
        // 6: no direction, yaw 0.
        assert_eq!(yaw(direction(6, raiden, world, false)), 0.0);
    }

    #[test]
    fn mirroring_negates_offset_x_and_yaw() {
        let e = entry(0);
        let m = entry_local(&e, true);
        assert!((m.w_axis.truncate() - Vec3::new(-0.2, 1.0, 0.3)).length() < 1e-6);
        let z = m.transform_vector3(Vec3::Z);
        assert!((yaw(z) + 0.5).abs() < 1e-5);
    }
}
