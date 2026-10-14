//! Raiden's attack collisions per frame (`Pl0000` vtable slot 74,
//! `0x00BBE290`; `docs/combat.md`, "Raiden's attack frames").
//!
//! Slot 74 first runs the shared attack-collision builder `0x00A9F960`
//! (every character's), then feeds the slash records. For each `AttackTrack`
//! entry of the playing motions (the runtime entry is the record
//! `0x00E42550` reads, from its `No` on: `+0` `No`, `+2` `Shape`, `+3`
//! `Dir`, `+4` `Power`, `+6` `PartsNo`, `+8` the record's `+0x80` word,
//! `+0xC` `Offset`, `+0x18` `Rot`, `+0x24` `Size`):
//!
//! * the entry's frame is `bone · T(Offset) · Rz · Ry · Rx` (rotations
//!   applied only when non-zero; `PartsNo` −1 = Raiden's own frame, and a
//!   bone id the lookup `0x00A12210` does not find keeps Raiden's frame too);
//!   in a mirrored motion (the layer-0 motion node's flag word `+0x64` bit
//!   `0x40`, `0x00E3A1E0` → `0x00E36640`) the bone is its mirror partner
//!   ([`mirror_partner`], `0x00A96170`) and `Offset.x` / `Rot.y` are
//!   negated;
//! * the hit's direction (record `+0x20`) by `Dir`: 0..6 in Raiden's frame
//!   (+Z, −Z, +X, −X, +Y, −Y, none; 2 / 3 swap sides when mirrored), 7..12
//!   in the entry's frame (+X, +Y, +Z, −X, −Y, −Z); other values +Z in
//!   Raiden's frame; its yaw `atan2(x, z)` is the record's `+0x30`, the
//!   attack direction the victim reacts to;
//! * `0x00A9F960` asks the record of `vtable +0x130` (Raiden: `0x00BE6E90`,
//!   `crate::raiden_hits`), then by `No`: 0 = the "attack coming" area
//!   (`0x00C63390`, no collision), 1 = record type `0x147` with damage
//!   999999 (no Raiden entry has it), 2 / 3 = nothing; `Shape` 3 makes no
//!   collision either ([`makes_collision`]). Otherwise the shape
//!   (`crate::combat::volume`): 0 `CollisionSphere` radius `Size.x`;
//!   1 `CollisionCapsule` radius `Size.x`, length 2 · `Size.y` (× the
//!   owner's `+0x784` scale) along the entry's local Y, centred on `Offset`
//!   (`ShapeCapsule` `0x00A6B450`: ±length / 2); 2 `CollisionBox` stored as
//!   2 · `Size` and halved by the box (`0x00D787D0`), so half extents
//!   `Size`; 4 `CollisionCylinder` radius `Size.x`, height 2 · `Size.y`;
//!   others none. An existing collision with the same record words `+0x80`
//!   / `+0x82` is refreshed instead of made again.
//! * `Shape` 3 entries feed the slash records ([`slash_feed`]).
//!
//! Raiden's defence collisions (`DefenseCol`, [`DEFENSE`]) are made once by
//! his init `0x00C02660`; the body (set 0) is his hurtbox ([`body_hurtbox`]);
//! the collision manager's pair rules are [`pair_gate`].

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

/// Does the entry make an attack collision (`0x00A9F960`)? `No` 0 (the
/// "attack coming" area), 2, 3 and `Shape` 3 do not; shapes past 4 neither
/// (the shape switch's default logs an error).
/// Original: 0x00A9F960 (the `No` / `Shape` switches)
pub fn makes_collision(a: &AttackSeq) -> bool {
    !matches!(a.no, 0 | 2 | 3) && matches!(a.shape, 0 | 1 | 2 | 4)
}

/// The mirror partner of a bone id (`0x00A96170`): the model's pair list
/// (`+0xD8` / `+0xDC`, filled by `0x00A95E20`; Raiden's is
/// `crate::player::controller::MIRROR_PAIRS`) is searched in order, pairs
/// whose second id is −1 skipped; the first id gives the second and the
/// second the first. Ids off the list keep their own id.
/// Original: 0x00A96170
pub fn mirror_partner(pairs: &[(i16, i16)], id: i16) -> i16 {
    for &(a, b) in pairs {
        if b == -1 {
            continue;
        }
        if id == a {
            return b;
        }
        if id == b {
            return a;
        }
    }
    id
}

/// What `0x00BBE290` writes into Raiden's open attack records for a
/// `Shape` 3 entry: `+0x94` = 1 (the record carries a cut plane), the
/// entry's world frame `+0xA0`, `Size.x` / `Size.y` `+0xE0` / `+0xE4`, the
/// cut mode `vtable +0x270` (`+0x392C`) at `+0xE8`, `+0xEC` = 0 and `+0xF0`
/// = `+0x760` + min(`No`, 4). The port keeps the frame, the size and
/// min(`No`, 4); `+0x392C` / `+0x760` are not ported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlashRecord {
    pub frame: Mat4,
    pub size: Vec2,
    pub step: u32,
}

/// The slash-record feed of one `Shape` 3 entry: nothing while Raiden is in
/// Blade Mode (`vtable +0x32C`, slot 203); with the player manager's mode
/// `+0x58` 4 or 8 only for a record of type 1 or with `+0x3B9C` (`mode_ok`;
/// R-00 plays neither mode). Every open record takes the last `Shape` 3
/// entry's values; records are refreshed (and `+0x94` cleared) by
/// `0x00A9F960` before the feed runs, so a record carries the plane exactly
/// on the frames a `Shape` 3 entry is active.
/// Original: 0x00BBE290 (the `Shape` 3 branch)
pub fn slash_feed(a: &AttackSeq, entry_world: Mat4, in_blade_mode: bool, mode_ok: bool) -> Option<SlashRecord> {
    (a.shape == 3 && !in_blade_mode && mode_ok).then(|| SlashRecord { frame: entry_world, size: Vec2::new(a.size.x, a.size.y), step: a.no.min(4) })
}

/// One of Raiden's defence capsules (`DefenseCol`, made by his init
/// `0x00C02660` on bone 0 with `0x00D7DEA0`: no offset, no rotation, so
/// ±`length` / 2 along bone 0's local Y, `ShapeCapsule` `0x00A6B450`).
/// `set` is the collision's `+0x380`, the id `0x00A93910` / `0x00A938C0`
/// switch on / off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DefenseCol {
    pub set: u32,
    /// The name's first bytes (`0x0041CD00`).
    pub name: &'static str,
    pub length: f32,
    pub radius: f32,
    /// On after the init.
    pub on: bool,
    /// The collision's `+0x384` bits ([`PAIR_EVERY_FRAME`],
    /// [`PAIR_PER_COLLISION`]).
    pub flags: u32,
}

/// `+0x384` bit 0 (on either collision of a pair; `0x00A9F960` sets it on
/// an attack collision whose record has `+0x90` bit `0x4000000`): the
/// collision manager's pass `0x00D7DC80` skips the "this attack already
/// hit this owner" test (`0x00D77EF0` on the attack collision's records,
/// keyed by the defence collision's owner key `+0x374`), so the pair is
/// recorded every frame it touches; and the record's word `+0xC` is 0
/// instead of 1 (`0x00D79B40` / `0x00D79CD0` / `0x00D79F30`; what reads
/// that word was not found).
pub const PAIR_EVERY_FRAME: u32 = 1;
/// `+0x384` bit 1, read on the defence collision only: after an earlier
/// hit on the same owner the pair still goes on unless this very
/// collision already holds a live record of the attack (`0x00D77F50`:
/// same `+0x354` / `+0x358` or the attack's key), and the attack
/// collision's hit-owner list (`+0x438`, `0x00D77BF0`) does not stop it.
pub const PAIR_PER_COLLISION: u32 = 2;

/// The manager's pair gate (`0x00D7DC80`) between an attack collision
/// (list `+8`, added by `0x00A9F960` / `0x00A8C370`) and a defence
/// collision (list `+0x10`, `DefenseCol`, `0x00A93A00`), before the
/// group-mask test, the different-owner test and the shape test:
/// `attack_hit_owner` = the attack collision already holds a live record
/// against the defence collision's owner key; `defence_holds_attack` =
/// the defence collision holds a live record of this attack collision;
/// `attack_listed_owner` = the owner pair is on the attack collision's
/// hit-owner list. The pair is tested (and recorded on a touch) when true.
/// Original: 0x00D7DC80 (the `+0x384` tests)
pub fn pair_gate(attack_flags: u32, defence_flags: u32, attack_hit_owner: bool, defence_holds_attack: bool, attack_listed_owner: bool) -> bool {
    let every = (attack_flags | defence_flags) & PAIR_EVERY_FRAME != 0;
    let per_col = defence_flags & PAIR_PER_COLLISION != 0;
    if !every && attack_hit_owner && (!per_col || defence_holds_attack) {
        return false;
    }
    !attack_listed_owner || per_col
}

/// Raiden's three defence capsules in the init's order: set 1
/// (`DAT_0163DADC` 1.1, `DAT_0163D2E8` 0.7; `+0x2C0C` = 0, off), set 3
/// (`DAT_016401F8` 1.9, `DAT_0163D224` 0.9; `+0x2C08` = 0, off: the slash
/// deflect window's volume, `controller::cut_deflect`) and set 0, the body
/// (`DAT_0163CFAC` 1.3, `DAT_0163BAF8` 0.3, on). Sets 1 and 3 also get
/// `+0x384` |= 3 ([`PAIR_EVERY_FRAME`] | [`PAIR_PER_COLLISION`]): an enemy
/// attack that already struck the body is still recorded on them, every
/// frame it touches. Collision groups (`0x00D7DEA0`'s first argument):
/// set 1 `0x10`, set 3 3, the body 1. Users: set 1 is switched on / off
/// by the free-run deflect `0x00BC4200` (while `vtable +0x330` holds;
/// also by `0x00B7E310`) and read through `0x00ABAEC0(.., 1)`; set 3 by
/// the slash window `0x00BC44D0`; set 0 is collected by the damage
/// handler `0x00C04430` (`0x00AC2080(0)`): Raiden's hurtbox
/// ([`body_hurtbox`]).
/// Original: 0x00C02660 (the DefenseCol part)
pub const DEFENSE: [DefenseCol; 3] = [
    DefenseCol { set: 1, name: "SignsAnd", length: 1.1, radius: 0.7, on: false, flags: PAIR_EVERY_FRAME | PAIR_PER_COLLISION },
    DefenseCol { set: 3, name: "MISSILE_", length: 1.9, radius: 0.9, on: false, flags: PAIR_EVERY_FRAME | PAIR_PER_COLLISION },
    DefenseCol { set: 0, name: "Body", length: 1.3, radius: 0.3, on: true, flags: 0 },
];

/// The free-run deflect's volume (set 1).
pub const FREE_RUN_DEFENSE: DefenseCol = DEFENSE[0];
/// The slash deflect window's volume (set 3).
pub const MISSILE_DEFENSE: DefenseCol = DEFENSE[1];
/// The body (set 0): the volume enemy attacks hit Raiden through.
pub const BODY_DEFENSE: DefenseCol = DEFENSE[2];

/// Raiden's hurtbox: the body capsule (set 0) on bone 0's world matrix.
/// Enemy attack collisions are paired only with `DefenseCol`s (the
/// manager's list `+0x10`), and the damage handler `0x00C04430` takes the
/// set-0 records (`0x00AC2080(0)` → `0x00A936D0` over `+0x7A8`).
/// Without a posed bone 0 (no animator yet) the character capsule stands
/// in (port fallback).
/// Original: 0x00C02660, 0x00C04430 (set 0 as the hit volume)
pub fn body_hurtbox(bone0: Option<Mat4>, feet: Vec3) -> (Vec3, Vec3, f32) {
    match bone0 {
        Some(m) => BODY_DEFENSE.capsule(m),
        None => {
            let r = crate::player::physics::RADIUS;
            (feet + Vec3::Y * r, feet + Vec3::Y * (crate::player::physics::HEIGHT - r), r)
        }
    }
}

/// Hit-record kinds the deflect readers take (`0x00ADD6D0`, `0x00BC4200`;
/// the enemies' damage intakes skip the same set): not 0, 1, 2, `0x1B0`,
/// `0x147`.
pub fn deflect_kind(kind: u32) -> bool {
    !matches!(kind, 0 | 1 | 2 | 0x1B0 | 0x147)
}

/// One hit record as `0x00ADD6D0` reads it (0x150 bytes): `+0` kind,
/// `+0x8C` flags, `+0x94`, `+0x100` the contact point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchRecord {
    pub kind: u32,
    pub flags: u32,
    pub w94: u32,
    pub point: Vec3,
}

/// A projectile touched by an attack (`BehaviorBulletBase` family vtable
/// `+0x308`): the record taken, the point it warps to (with `warp`:
/// position `+0x50` and `+0x40`), and the word its `+0x198` passes on
/// (1): to its own `+0x19C` and to the attacker's `+0x1A4` (`0x00A8CDE0`,
/// the attacker callback); then a cleared hit record (`0x00C76F00`) and
/// its `vtable +0x318` (its end / blast). The rocket's update
/// `0x00AD7100` asks with (`warp` 1, `strict` 0) and ends at once on a
/// hit (`0x00ACC0A0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touched {
    pub index: usize,
    pub warp: Option<Vec3>,
    pub word: u32,
}

/// `0x00ADD6D0`: over the records of the projectile's set-0 defence
/// collisions (`0x00AC2080(0)`), unless its `+0xF24` is 0 (`armed`) or
/// the player is in a Blade Mode slow mode (`0x00C13920` → `0x00B8C050`,
/// `player_busy`): the first record of a [`deflect_kind`] (with `strict`:
/// also `+0x8C` without `0x40000000` and `+0x94` 0).
/// Original: 0x00ADD6D0
pub fn touched_by_attack(records: &[TouchRecord], armed: bool, player_busy: bool, warp: bool, strict: bool) -> Option<Touched> {
    if !armed || player_busy {
        return None;
    }
    let index = records.iter().position(|r| deflect_kind(r.kind) && (!strict || (r.flags & 0x4000_0000 == 0 && r.w94 == 0)))?;
    Some(Touched { index, warp: warp.then_some(records[index].point), word: 1 })
}

/// `0x00ADD8D0` (vtable `+0x30C` of the same `BehaviorBulletBase`
/// family; RAY's pods ask it every flight frame, `0x00ADAA00`): the same
/// scan as [`touched_by_attack`] without the strict test, the warp only
/// with its argument (the pods pass 0), and no callback, no cleared record
/// and no `vtable +0x318`; it only answers. A pod so touched goes to its
/// state 3 instead of flying (`0x00EAA6E0(1.0, 0)`, `0x00ACC2F0(180, 0)`:
/// its effects and model stop; then state 100 with `+0xF10` / `+0x4E4`
/// set, so it neither flies nor hits again). No blast and no damage.
/// Original: 0x00ADD8D0
pub fn touched_quietly(records: &[TouchRecord], armed: bool, player_busy: bool) -> Option<usize> {
    if !armed || player_busy {
        return None;
    }
    records.iter().position(|r| deflect_kind(r.kind))
}

impl DefenseCol {
    /// The capsule in world space from bone 0's world matrix.
    pub fn capsule(&self, bone0: Mat4) -> (Vec3, Vec3, f32) {
        let h = self.length * 0.5;
        (bone0.transform_point3(Vec3::new(0.0, -h, 0.0)), bone0.transform_point3(Vec3::new(0.0, h, 0.0)), self.radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collisions_by_no_and_shape() {
        let mut e = entry(0);
        e.no = 4;
        assert!(makes_collision(&e));
        e.shape = 3;
        assert!(!makes_collision(&e));
        e.shape = 4;
        assert!(makes_collision(&e));
        e.no = 2;
        assert!(!makes_collision(&e));
        e.no = 0;
        assert!(!makes_collision(&e));
        e.no = 4;
        e.shape = 5;
        assert!(!makes_collision(&e));
    }

    #[test]
    fn mirror_partner_off_list_keeps_id() {
        let pairs = [(0xA, 6), (0x701, 0x700), (0x20, -1)];
        assert_eq!(mirror_partner(&pairs, 0xA), 6);
        assert_eq!(mirror_partner(&pairs, 6), 0xA);
        assert_eq!(mirror_partner(&pairs, 0x700), 0x701);
        assert_eq!(mirror_partner(&pairs, 0x20), 0x20);
        assert_eq!(mirror_partner(&pairs, 0x711), 0x711);
    }

    #[test]
    fn slash_feed_outside_blade_mode() {
        let mut e = entry(0);
        e.shape = 3;
        e.no = 52;
        e.size = Vec3::new(4.4, 1.3, 1.0);
        let r = slash_feed(&e, Mat4::IDENTITY, false, true).unwrap();
        assert_eq!((r.size, r.step), (Vec2::new(4.4, 1.3), 4));
        assert!(slash_feed(&e, Mat4::IDENTITY, true, true).is_none());
        e.shape = 1;
        assert!(slash_feed(&e, Mat4::IDENTITY, false, true).is_none());
    }

    #[test]
    fn defence_capsule_on_bone_zero() {
        let (a, b, r) = MISSILE_DEFENSE.capsule(Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(MISSILE_DEFENSE.set, 3);
        assert!((a - Vec3::new(0.0, 0.05, 0.0)).length() < 1e-5 && (b - Vec3::new(0.0, 1.95, 0.0)).length() < 1e-5);
        assert_eq!(r, 0.9);
    }

    #[test]
    fn body_is_the_hurtbox() {
        let (a, b, r) = body_hurtbox(Some(Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0))), Vec3::ZERO);
        assert!((a.y - 0.35).abs() < 1e-5 && (b.y - 1.65).abs() < 1e-5 && r == 0.3);
        let (a, _, r) = body_hurtbox(None, Vec3::ZERO);
        assert_eq!((a.y, r), (crate::player::physics::RADIUS, crate::player::physics::RADIUS));
        assert_eq!(FREE_RUN_DEFENSE.set, 1);
        assert_eq!(BODY_DEFENSE.flags, 0);
    }

    #[test]
    fn pair_gate_bits() {
        // A plain pair: once per owner.
        assert!(pair_gate(0, 0, false, false, false));
        assert!(!pair_gate(0, 0, true, false, false));
        assert!(!pair_gate(0, 0, false, false, true));
        // Sets 1 / 3 (bits 0 and 1): still recorded after the body hit.
        assert!(pair_gate(0, 3, true, true, true));
        // Bit 1 alone: per collision.
        assert!(pair_gate(0, 2, true, false, true));
        assert!(!pair_gate(0, 2, true, true, false));
        // Bit 0 on the attack: every frame, the owner list still applies.
        assert!(pair_gate(1, 0, true, true, false));
        assert!(!pair_gate(1, 0, true, true, true));
    }

    #[test]
    fn touch_filter() {
        let rec = |kind, flags| TouchRecord { kind, flags, w94: 0, point: Vec3::X };
        let recs = [rec(0x147, 0), rec(0x10, 0x4000_0000), rec(0x11, 0)];
        assert_eq!(touched_by_attack(&recs, true, false, true, false), Some(Touched { index: 1, warp: Some(Vec3::X), word: 1 }));
        assert_eq!(touched_by_attack(&recs, true, false, false, true).map(|t| t.index), Some(2));
        assert!(touched_by_attack(&recs, true, true, true, false).is_none());
        assert!(touched_by_attack(&recs, false, false, true, false).is_none());
        assert!(touched_by_attack(&recs[..1], true, false, true, false).is_none());
    }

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
