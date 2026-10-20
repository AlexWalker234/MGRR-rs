//! Physics wrappers of the blade engine (`0x0092F970`..`0x00930610`,
//! "Blade engine: Physics wrappers"): the radial pushes a bullet or blast
//! gives every dynamic body around a point, the 16-byte key table lookup and
//! the rigid attribute records copied into a body cinfo.

use super::physics::PiecePhysics;
use bevy::prelude::*;

/// Original: 0x0092FD20 (radial impulse, per body): a body whose centre is
/// within `radius` (inclusive) of `point` gets `strength` along point → body
/// (normalised, (0, 1, 0) when it sits on the point). The w lane of the
/// exe's vector (body w − point w, × strength) feeds nothing.
pub fn radial_impulse(point: Vec3, radius: f32, strength: f32, centre: Vec3) -> Option<Vec3> {
    let d = centre - point;
    if d.length() > radius {
        return None;
    }
    let dir = if d == Vec3::ZERO { d } else { d.try_normalize().unwrap_or(Vec3::Y) };
    Some(dir * strength)
}

/// Original: 0x00930150 (per body): the given impulse for every body within
/// `radius` (inclusive) of `point`.
pub fn within(point: Vec3, radius: f32, centre: Vec3) -> bool {
    centre.distance(point) <= radius
}

impl PiecePhysics {
    /// Original: 0x0092FD20 (radial impulse; caller the bullet ray step
    /// `0x00AD1E00` with distance × `+0xBF8`): every dynamic body (the world's
    /// two entity lists `+0x28` / `+0x34`, entries added to the world) is
    /// pushed at `point` (`0x009190D0`, `applyPointImpulse`).
    pub fn radial_push(&mut self, point: Vec3, radius: f32, strength: f32) {
        for (_, b) in self.world.bodies.iter_mut() {
            if !b.is_dynamic() {
                continue;
            }
            if let Some(i) = radial_impulse(point, radius, strength, b.center_of_mass()) {
                b.apply_impulse_at_point(i, point, true);
            }
        }
    }

    /// Original: 0x00930150 (the same loop with one `impulse` for every body,
    /// the bullet step's velocity mode `+0xBF4`).
    pub fn push_within(&mut self, point: Vec3, radius: f32, impulse: Vec3) {
        for (_, b) in self.world.bodies.iter_mut() {
            if b.is_dynamic() && within(point, radius, b.center_of_mass()) {
                b.apply_impulse_at_point(impulse, point, true);
            }
        }
    }
}

/// One 16-byte entry of a key table (`+8` count, `+0xC` data).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyEntry {
    pub key: u32,
    pub value: u32,
    pub extra: [u32; 2],
}

/// Original: 0x0092F970 (key table lookup): the value of the first entry
/// with `key`.
pub fn key_lookup(table: &[KeyEntry], key: u32) -> Option<u32> {
    table.iter().find(|e| e.key == key).map(|e| e.value)
}

/// One 0x30-byte rigid attribute record (`RigidAttrTypes`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RigidAttr {
    pub key: u32,
    pub mass: f32,
    pub gravity_factor: f32,
    pub restitution: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub max_linear_velocity: f32,
    pub max_angular_velocity: f32,
}

/// The `hkpRigidBodyCinfo` fields a record sets (inferred names from the
/// Havok 2010 layout: `+0x90` mass, `+0x94` / `+0x98` damping, `+0x9C` time
/// factor, `+0xA0` gravity factor, `+0xA8` restitution, `+0xAC` / `+0xB0`
/// velocity limits).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CinfoAttr {
    pub mass: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub time_factor: f32,
    pub gravity_factor: f32,
    pub restitution: f32,
    pub max_linear_velocity: f32,
    pub max_angular_velocity: f32,
}

/// Original: 0x00930610 (rigid attribute lookup, caller `0x009FDB60`): the
/// record with `key` copied into the cinfo, the mass × `scale`, the time
/// factor 1.
pub fn rigid_attr(table: &[RigidAttr], key: u32, scale: f32) -> Option<CinfoAttr> {
    let r = table.iter().find(|r| r.key == key)?;
    Some(CinfoAttr {
        mass: r.mass * scale,
        linear_damping: r.linear_damping,
        angular_damping: r.angular_damping,
        time_factor: 1.0,
        gravity_factor: r.gravity_factor,
        restitution: r.restitution,
        max_linear_velocity: r.max_linear_velocity,
        max_angular_velocity: r.max_angular_velocity,
    })
}

/// One side of a contact (`0x0092F1C0`): the body's user data (`+0xC`)
/// flags `+8`, and its owning object id (`0x008F7780` → `+0x4B4`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContactSide {
    pub flags: u32,
    pub owner: Option<u32>,
    /// `+0x88`: the material effect already played for this body.
    pub effect_done: bool,
}

/// What `0x0092F1C0` reports for a contact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContactReport {
    /// Goes to the collision sound / effect table (`0x009CC2E0`).
    pub table: bool,
    /// Ask the material effect lookup (`0x008FE990`) for side A; on a hit
    /// the body is marked (`+4` bit 0, `+0x88` = 1) and the effect starts
    /// at the contact point (`0x00E01020`).
    pub material_effect: bool,
}

/// Original: 0x0092F1C0 (contact callback gate, caller `0x00919470`): no
/// report for a TOI contact, either body flagged 0x100 or 0x10, or both
/// owned by the same object id; the material effect only while the
/// AR-mode flag (`0x00416910(0x19)`) is clear, for an owned side A against
/// an unowned side B, once per body.
pub fn contact_report(a: ContactSide, b: ContactSide, toi: bool, ar_mode: bool) -> ContactReport {
    let blocked = |s: &ContactSide| s.flags & 0x110 != 0;
    if toi || blocked(&a) || blocked(&b) {
        return ContactReport::default();
    }
    if a.owner.is_some() && b.owner.is_some() && a.owner == b.owner {
        return ContactReport::default();
    }
    ContactReport { table: true, material_effect: !ar_mode && !a.effect_done && a.owner.is_some() && b.owner.is_none() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn contact_gate() {
        let a = ContactSide { flags: 0, owner: Some(1), effect_done: false };
        let b = ContactSide::default();
        assert_eq!(contact_report(a, b, false, false), ContactReport { table: true, material_effect: true });
        assert_eq!(contact_report(a, b, true, false), ContactReport::default());
        assert!(!contact_report(a, ContactSide { flags: 0x10, ..b }, false, false).table);
        assert!(!contact_report(a, a, false, false).table);
        assert!(!contact_report(a, b, false, true).material_effect);
    }

    use super::*;

    #[test]
    fn radial() {
        assert_eq!(radial_impulse(Vec3::ZERO, 2.0, 3.0, Vec3::new(0.0, 0.0, 2.0)), Some(Vec3::new(0.0, 0.0, 3.0)));
        assert_eq!(radial_impulse(Vec3::ZERO, 2.0, 3.0, Vec3::new(0.0, 0.0, 2.1)), None);
        assert!(within(Vec3::ZERO, 1.0, Vec3::X));
    }

    #[test]
    fn tables() {
        let t = [KeyEntry { key: 4, value: 9, extra: [0; 2] }];
        assert_eq!(key_lookup(&t, 4), Some(9));
        assert_eq!(key_lookup(&t, 5), None);
        let r = [RigidAttr { key: 2, mass: 3.0, restitution: 0.5, ..Default::default() }];
        let c = rigid_attr(&r, 2, 2.0).unwrap();
        assert_eq!((c.mass, c.time_factor, c.restitution), (6.0, 1.0, 0.5));
    }
}
