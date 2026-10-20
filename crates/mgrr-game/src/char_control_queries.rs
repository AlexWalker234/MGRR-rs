//! CharacterControl creation and shape queries (0x008E29C0..0x008EC660,
//! "Engine: Physics wrappers").
//!
//! The Havok queries themselves (a temporary phantom of the proxy shape, its
//! closest points or a linear cast through the world) are middleware: the
//! caller hands the port's collision results in. The wrapper logic around
//! them (where the query starts, how contacts push the position, how the hit
//! fraction becomes an object position) is ported here.
#![allow(dead_code)]

use crate::char_control::{CharacterControl, Collector, Vec4, FLAG_REGISTERED, FLAG_RIGID_BODY};

/// One closest-point contact (`hkpAllCdPointCollector` hit, 0x30 bytes):
/// contact position, separating normal and distance (normal `w`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestPoint {
    pub position: Vec4,
    pub normal: [f32; 3],
    pub distance: f32,
}

/// The three collector slots the controller allocates (`0x008EB9C0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectorKind {
    /// `CharacterControlPointCollector` (+0x128 and +0x12C).
    CharacterPoints,
    /// `ContactPointCollector` (+0x130).
    ContactPoints,
}

/// Creation parameters of `0x008EBCD0` the wrapper itself keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreateParams {
    /// +0x110 sub-layer (low five bits go to the filter).
    pub layer: u32,
    /// +0x100 group (filter bits 16..).
    pub group: u32,
    /// Foot position (+0xA0).
    pub position: Vec4,
    /// World gravity y (`DAT_01885D20 + 0x14`).
    pub world_gravity_y: f32,
    /// Register in the controller list (`DAT_01B35D9C` vfunc +0x20).
    pub register: bool,
}

impl CharacterControl {
    /// Original: 0x008E29C0 (store a vector at the proxy data's +0x70).
    pub fn set_vec_70(&mut self, v: Vec4) {
        self.body.vec_70 = v;
    }

    /// Original: 0x008EB9C0 (allocate the two `CharacterControlPointCollector`s
    /// and the `ContactPointCollector`; when any allocation fails all three are
    /// released and the result is false).
    pub fn create_collectors(&mut self, mut make: impl FnMut(CollectorKind) -> Option<Box<dyn Collector>>) -> bool {
        self.collectors[0] = make(CollectorKind::CharacterPoints);
        self.collectors[1] = make(CollectorKind::CharacterPoints);
        self.collectors[2] = make(CollectorKind::ContactPoints);
        if self.collectors.iter().all(Option::is_some) {
            return true;
        }
        self.release_collectors();
        false
    }

    /// Original: 0x008EBCD0 (create). `body_ok` is the Havok proxy
    /// (`0x008E8420`) or rigid body (`0x008E90C0`, flag 4) creation result;
    /// on success: filter = layer & 0x1F | group << 16, gravity = world y × 5,
    /// velocity 0, up (0, 1, 0), position and its centre, collectors, the
    /// optional registration (flag 2) and +0x164 = 0.
    pub fn create(&mut self, p: CreateParams, body_ok: bool, make: impl FnMut(CollectorKind) -> Option<Box<dyn Collector>>) -> bool {
        self.sub_layer = p.layer;
        self.group = p.group;
        if !body_ok {
            return false;
        }
        self.body.filter = (p.layer & 0x1F) | (p.group << 16);
        self.gravity_y5 = p.world_gravity_y * 5.0;
        self.velocity = [0.0; 4];
        self.up = [0.0, 1.0, 0.0, 0.0];
        self.position = p.position;
        if let Some(c) = self.centre_from_position(p.position) {
            self.centre = c;
        }
        if !self.create_collectors(make) {
            return false;
        }
        if p.register {
            self.flags |= FLAG_REGISTERED;
        }
        self.field_164 = 0;
        true
    }

    /// Where `0x008EAC10` places its query phantom: the shape centre for the
    /// foot position, lowered by the keep distance when the caller asked for
    /// a fresh shape (proxy: `0x01269700`; rigid body: the shape's +0x3C).
    pub fn closest_points_origin(&self, pos: Vec4, with_shape: bool) -> Vec4 {
        let mut c = self.centre_from_position(pos).unwrap_or(pos);
        if with_shape {
            c[1] -= self.body.keep_distance;
        }
        c
    }

    /// Original: 0x008EAC10 ("CharacterControl::checkClosestPoints" /
    /// "checkSafeSpace"): every contact pushes the position out along its
    /// normal by its distance; `None` when there was no contact (the exe
    /// returns 0 and leaves the output alone).
    pub fn check_closest_points(&self, pos: Vec4, contacts: &[ClosestPoint]) -> Option<Vec4> {
        if contacts.is_empty() {
            return None;
        }
        let mut out = pos;
        for c in contacts {
            for i in 0..3 {
                out[i] += c.normal[i] * c.distance;
            }
        }
        Some(out)
    }

    /// Original: 0x008EAF70 ("CharacterControl::checkLinearCast"): the proxy
    /// shape is cast from its centre `centre` by `delta`; with a hit at
    /// `fraction` the reachable foot position (`0x008E4020`) of the hit
    /// point, else the foot position of the full target. The bool is the
    /// exe's return (1 on a hit).
    pub fn check_linear_cast(&self, centre: Vec4, delta: Vec4, fraction: Option<f32>) -> (bool, Vec4) {
        let target = [centre[0] + delta[0], centre[1] + delta[1], centre[2] + delta[2], centre[3]];
        let (hit, end) = match fraction {
            Some(f) => (true, [0, 1, 2, 3].map(|i| (target[i] - centre[i]) * f + centre[i])),
            None => (false, target),
        };
        (hit, self.position_from_centre(end).unwrap_or(end))
    }

    /// Whether the controller drives a rigid body instead of a proxy.
    pub fn uses_rigid_body(&self) -> bool {
        self.flags & FLAG_RIGID_BODY != 0
    }
}

/// Original: 0x008EC660 (create an object's controller at its position
/// `obj+0x50` with the room `0x009F8B40(room, 1)`; forwards to
/// `0x008EBEC0`). Returns the arguments it forwards.
pub fn create_for_object(obj_pos: Vec4, room_of: impl FnOnce() -> u32) -> (Vec4, u32) {
    (obj_pos, room_of())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::char_control::ShapeKind;

    struct C;
    impl Collector for C {
        fn release(&mut self) {}
    }

    #[test]
    fn closest_points_push_out() {
        let cc = CharacterControl::new(ShapeKind::Sphere, 1.0, 2.0);
        let p = [0.0, 1.0, 0.0, 1.0];
        assert_eq!(cc.check_closest_points(p, &[]), None);
        let c = ClosestPoint { position: [0.0; 4], normal: [1.0, 0.0, 0.0], distance: 0.5 };
        let d = ClosestPoint { position: [0.0; 4], normal: [0.0, 1.0, 0.0], distance: 0.25 };
        assert_eq!(cc.check_closest_points(p, &[c, d]), Some([0.5, 1.25, 0.0, 1.0]));
    }

    #[test]
    fn linear_cast_fraction() {
        let cc = CharacterControl::new(ShapeKind::Sphere, 1.0, 2.0);
        let (hit, _) = cc.check_linear_cast([0.0; 4], [0.0, -4.0, 0.0, 0.0], Some(0.25));
        assert!(hit);
        let (hit, _) = cc.check_linear_cast([0.0; 4], [0.0, -4.0, 0.0, 0.0], None);
        assert!(!hit);
    }

    #[test]
    fn create_sets_filter_and_collectors() {
        let mut cc = CharacterControl::new(ShapeKind::Sphere, 1.0, 2.0);
        let p = CreateParams { layer: 0x23, group: 5, position: [1.0, 2.0, 3.0, 1.0], world_gravity_y: -9.8, register: true };
        assert!(cc.create(p, true, |_| Some(Box::new(C) as Box<dyn Collector>)));
        assert_eq!(cc.body.filter, 0x3 | (5 << 16));
        assert_eq!(cc.gravity_y5, -49.0);
        assert_eq!(cc.up, [0.0, 1.0, 0.0, 0.0]);
        assert!(cc.flags & FLAG_REGISTERED != 0);
        let mut n = 0;
        assert!(!cc.create_collectors(|_| {
            n += 1;
            (n < 3).then(|| Box::new(C) as Box<dyn Collector>)
        }));
        assert!(cc.collectors.iter().all(Option::is_none));
    }
}
