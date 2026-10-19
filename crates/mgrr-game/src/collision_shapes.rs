//! Shape-specific `Collision` pieces: the broad-phase extents (vfunc
//! `+0x1C` for the no-argument form), the "last centre" copies, the
//! type-data getters and the empty overrides (`docs/combat.md`, batch 10).
#![allow(dead_code)]

use bevy::prelude::Vec4;

/// Capsule: `max(length / 2, radius)` (`+0x594`, `+0x590`).
///
/// Original: 0x00D773D0 (CollisionCapsule extent)
pub fn capsule_extent(length: f32, radius: f32) -> f32 {
    let half = length * 0.5;
    if half < radius {
        radius
    } else {
        half
    }
}

/// Sphere: its radius (`+0x510`).
///
/// Original: 0x00D77400 (CollisionSphere extent)
pub fn sphere_extent(radius: f32) -> f32 {
    radius
}

/// Box: half the largest of the three sizes (`+0x510`, `+0x514`, `+0x518`).
///
/// Original: 0x00D774A0 (CollisionBox extent)
pub fn box_extent(a: f32, b: f32, c: f32) -> f32 {
    if a <= b {
        if c < b {
            b * 0.5
        } else {
            c * 0.5
        }
    } else if c < a {
        a * 0.5
    } else {
        c * 0.5
    }
}

/// Cylinder: `max(length / 2, radius)` (`+0x574`, `+0x570`).
///
/// Original: 0x00D77540 (CollisionCylinder extent)
pub fn cylinder_extent(length: f32, radius: f32) -> f32 {
    capsule_extent(length, radius)
}

/// Impact wave: `+0x53C`.
///
/// Original: 0x00D77570 (CollisionImpactWave extent)
pub fn impact_wave_extent(v: f32) -> f32 {
    v
}

/// Mesh: always 0.
///
/// Original: 0x00D776B0 (CollisionMesh extent)
pub fn mesh_extent() -> f32 {
    0.0
}

/// Base-class and shape overrides whose bodies are empty in the exe.
///
/// Original: 0x00D77290, 0x00D776C0, 0x00D7D050, 0x00D7D330 (empty)
pub fn empty_override() {}

/// The current centre (`+0x4C0`) and the slot it is saved into.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CentreHistory {
    pub current: Vec4,
    pub last: Vec4,
}

impl CentreHistory {
    /// Sphere / box form: `+0x4C0` to `+0x520`.
    ///
    /// Original: 0x00D78680
    /// Original: 0x00D78790 (capsule form: `+0x4C0` to `+0x550`)
    pub fn save(&mut self) {
        self.last = self.current;
    }
}

/// The type-data singletons the type getters return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeData {
    /// Original: 0x00D72650 (`DAT_01dc52fc`)
    Base52fc,
    /// Original: 0x00D73050 (`DAT_01dc526c`, CollisionAttackData)
    AttackData,
    /// Original: 0x00D730E0 (`DAT_01dc5268`, proxy)
    Proxy,
    /// Original: 0x00D7C2A0 (`DAT_01dc52f0`, Collision)
    Collision,
    /// Original: 0x00D7D040 (`DAT_01dc5310`)
    Capsule,
    /// Original: 0x00D7D140 (`DAT_01dc5314`)
    Sphere,
    /// Original: 0x00D7D230 (`DAT_01dc5318`)
    Box,
    /// Original: 0x00D7D320 (`DAT_01dc531c`)
    Cylinder,
    /// Original: 0x00D7D420 (`DAT_01dc5320`)
    ImpactWave,
    /// Original: 0x00D7D600 (`DAT_01dc5328`)
    Mesh,
}

impl TypeData {
    /// Address of the singleton in the exe.
    pub fn global(self) -> u32 {
        match self {
            TypeData::Base52fc => 0x01DC_52FC,
            TypeData::AttackData => 0x01DC_526C,
            TypeData::Proxy => 0x01DC_5268,
            TypeData::Collision => 0x01DC_52F0,
            TypeData::Capsule => 0x01DC_5310,
            TypeData::Sphere => 0x01DC_5314,
            TypeData::Box => 0x01DC_5318,
            TypeData::Cylinder => 0x01DC_531C,
            TypeData::ImpactWave => 0x01DC_5320,
            TypeData::Mesh => 0x01DC_5328,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extents() {
        assert_eq!(capsule_extent(4.0, 1.0), 2.0);
        assert_eq!(capsule_extent(1.0, 3.0), 3.0);
        assert_eq!(cylinder_extent(10.0, 1.0), 5.0);
        assert_eq!(box_extent(1.0, 4.0, 2.0), 2.0);
        assert_eq!(box_extent(1.0, 2.0, 6.0), 3.0);
        assert_eq!(box_extent(8.0, 2.0, 6.0), 4.0);
        assert_eq!(box_extent(8.0, 2.0, 8.0), 4.0);
        assert_eq!(mesh_extent(), 0.0);
        let mut c = CentreHistory { current: Vec4::ONE, last: Vec4::ZERO };
        c.save();
        assert_eq!(c.last, Vec4::ONE);
        assert_eq!(TypeData::Mesh.global(), 0x01DC5328);
    }
}
