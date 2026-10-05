//! Which room effects a stage plays.
//!
//! A common room (`sta/ra00.dat` for R-00) carries the room effect pack
//! (`ra00.eff`), the effect areas `r<room>_EffectArea.bxm` (read by
//! `0x00D818E0`: `EffectAreaData` → `EffectAreaAtInfoData` `WorkNo` /
//! `AreaNo` / `CommonFlag` + a `PrimAt` volume) and `r<room>Sst.bxm` (read
//! by `0x00D814C0`: `EffectAreaScrPlayerData` `AreaNo` → `SstNo`, optional
//! `PhaseList`). While the player is inside an area, the `.sst` tables
//! mapped to its `AreaNo` play (the stage's fires, smoke columns, sparks,
//! steam); their records hold world positions.
//!
//! The area test (`0x00D80C30`) uses the camera, or the player for areas
//! with `CommonFlag` bit 31. DEVIATION / inferred: volumes
//! are spheres (`PrimAtType` 0: `Trans` + `Radius`) and vertical prisms
//! (2: the quad `Point0..3` in world XZ, y within `Trans.y + Bottom ..
//! Trans.y + Top`); `WorkNo` and `PhaseList` are not used. Phase scripts
//! switch areas on / off (`0x00D81E90`); `RoomEffects::forced` holds the
//! states the caller knows of.

use mgrr_formats::bxm::{Bxm, Node};

#[derive(Debug, Clone, PartialEq)]
pub enum Volume {
    Sphere { center: glam::Vec3, radius: f32 },
    Prism { points: [glam::Vec2; 4], bottom: f32, top: f32 },
}

impl Volume {
    pub fn contains(&self, p: glam::Vec3) -> bool {
        match self {
            Volume::Sphere { center, radius } => p.distance_squared(*center) <= radius * radius,
            Volume::Prism { points, bottom, top } => {
                if p.y < *bottom || p.y > *top {
                    return false;
                }
                // Inside the convex quad when on the same side of every edge.
                let q = glam::Vec2::new(p.x, p.z);
                let mut sign = 0.0f32;
                for i in 0..4 {
                    let (a, b) = (points[i], points[(i + 1) % 4]);
                    let c = (b - a).perp_dot(q - a);
                    if c.abs() < 1e-6 {
                        continue;
                    }
                    if sign == 0.0 {
                        sign = c.signum();
                    } else if c.signum() != sign {
                        return false;
                    }
                }
                true
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectArea {
    pub work: u32,
    pub area: u32,
    pub common_flag: u32,
    pub volume: Volume,
}

/// `r<room>_EffectArea.bxm` + `r<room>Sst.bxm`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomEffects {
    pub areas: Vec<EffectArea>,
    /// (AreaNo, SstNo).
    pub sst: Vec<(u32, u32)>,
    /// Areas switched by phase scripts (`0x00D81E90(room, area, on)`): such
    /// an area skips the volume test (state bit `0x08000000`) and stays on
    /// or off until released (`0x00D81F30`).
    pub forced: Vec<(u32, bool)>,
}

fn num(s: Option<&str>) -> u32 {
    s.and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) as u32
}

fn vec4(n: Option<&Node>) -> [f32; 4] {
    let f = n.map(Node::floats).unwrap_or_default();
    [f.first().copied().unwrap_or(0.0), f.get(1).copied().unwrap_or(0.0), f.get(2).copied().unwrap_or(0.0), f.get(3).copied().unwrap_or(1.0)]
}

impl RoomEffects {
    /// Parses the two BXMs (either may be missing).
    pub fn parse(effect_area: Option<&[u8]>, sst: Option<&[u8]>) -> RoomEffects {
        let mut out = RoomEffects::default();
        if let Some(b) = effect_area.and_then(|b| Bxm::parse(b).ok()) {
            if let Some(arr) = b.root.find("EffectAreaDataArray") {
                for d in arr.children_named("EffectAreaData") {
                    let Some(info) = d.child("EffectAreaAtInfoData") else { continue };
                    let Some(prim) = info.child("PrimAtData") else { continue };
                    let trans = vec4(prim.child("Trans"));
                    let volume = match num(prim.child_text("Type")) {
                        0 => Volume::Sphere {
                            center: glam::Vec3::new(trans[0], trans[1], trans[2]),
                            radius: prim.child_text("Radius").and_then(|r| r.trim().parse().ok()).unwrap_or(0.0),
                        },
                        2 => {
                            let pt = |n: &str| {
                                let f = prim.child(n).map(Node::floats).unwrap_or_default();
                                glam::Vec2::new(f.first().copied().unwrap_or(0.0), f.get(1).copied().unwrap_or(0.0))
                            };
                            let fl = |n: &str| prim.child_text(n).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
                            Volume::Prism { points: [pt("Point0"), pt("Point1"), pt("Point2"), pt("Point3")], bottom: trans[1] + fl("Bottom"), top: trans[1] + fl("Top") }
                        }
                        _ => continue,
                    };
                    out.areas.push(EffectArea {
                        work: num(info.attr("WorkNo")),
                        area: num(info.attr("AreaNo")),
                        common_flag: num(info.attr("CommonFlag")),
                        volume,
                    });
                }
            }
        }
        if let Some(b) = sst.and_then(|b| Bxm::parse(b).ok()) {
            fn walk(n: &Node, out: &mut Vec<(u32, u32)>) {
                if n.name == "EffectAreaScrPlayerData" {
                    out.push((num(n.attr("AreaNo")), num(n.attr("SstNo"))));
                }
                for c in &n.children {
                    walk(c, out);
                }
            }
            walk(&b.root, &mut out.sst);
        }
        out
    }

    /// The `.sst` ids that play (`0x00D80C30`): an area number is active
    /// while the camera — or the player, for areas with `CommonFlag` bit 31
    /// — is inside one of its volumes.
    pub fn active_ssts(&self, camera: glam::Vec3, player: glam::Vec3) -> Vec<u32> {
        let inside = |a: &EffectArea| a.volume.contains(if a.common_flag & 0x8000_0000 != 0 { player } else { camera });
        let active = |area: u32| match self.forced.iter().rev().find(|f| f.0 == area) {
            Some(&(_, on)) => on,
            None => self.areas.iter().any(|a| a.area == area && inside(a)),
        };
        let mut ids: Vec<u32> = self.sst.iter().filter(|(area, _)| active(*area)).map(|(_, sst)| *sst).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};

    #[test]
    fn prism_and_sphere() {
        let prism = Volume::Prism {
            points: [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)],
            bottom: -1.0,
            top: 5.0,
        };
        assert!(prism.contains(Vec3::new(5.0, 0.0, 5.0)));
        assert!(!prism.contains(Vec3::new(15.0, 0.0, 5.0)));
        assert!(!prism.contains(Vec3::new(5.0, 6.0, 5.0)));
        let s = Volume::Sphere { center: Vec3::ZERO, radius: 2.0 };
        assert!(s.contains(Vec3::new(1.0, 1.0, 1.0)) && !s.contains(Vec3::new(3.0, 0.0, 0.0)));
        let mut fx = RoomEffects { areas: vec![EffectArea { work: 0, area: 4, common_flag: 0, volume: prism }], sst: vec![(4, 7), (5, 9)], forced: Vec::new() };
        assert_eq!(fx.active_ssts(Vec3::new(1.0, 0.0, 1.0), Vec3::ZERO), vec![7]);
        assert!(fx.active_ssts(Vec3::new(-1.0, 0.0, 1.0), Vec3::ZERO).is_empty());
        // Forced areas ignore their volumes.
        fx.forced = vec![(4, false), (5, true)];
        assert_eq!(fx.active_ssts(Vec3::new(1.0, 0.0, 1.0), Vec3::ZERO), vec![9]);
    }
}
