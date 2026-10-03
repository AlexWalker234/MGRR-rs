//! Stage lighting from a room's `.gad` ("graphic area data", binary XML with
//! the `XML\0` magic).
//!
//! The file holds several `<Work>` blocks (`<No>` 0, 1, 2, ... — areas or
//! states selected at runtime; how is not traced yet), each with:
//! `Filter` (tone/colour grading), `Fog` (16 `FogParam`: `fogColor`,
//! `fogNear`, `fogFar`, `scrColor`, `flag`), `light` (8 directional lights:
//! `m_DirAng` = elevation azimuth in degrees, `m_DirCol` = rgb + intensity,
//! `m_AmbCol`, apply flags/groups/scales, hemisphere colours, `m_ShadowDirIdx`,
//! `m_LightMapShadowPow`, ...), `Dof`, `Shadow` and `AirScattering`.
//!
//! First approximation (DEVIATION, `docs/stages.md`): Work 0, fog param 0,
//! directional light 0 as the key light, light 1 as fill, ambient colour 0.

use anyhow::{anyhow, Result};
use glam::Vec3;
use mgrr_formats::bxm::{Bxm, Node};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageLighting {
    /// Direction towards light 0.
    pub key_dir: Vec3,
    pub key_color: Vec3,
    pub fill_dir: Vec3,
    pub fill_color: Vec3,
    pub ambient: Vec3,
    /// Fog colour as stored (gamma space).
    pub fog_color: Vec3,
    pub fog_near: f32,
    pub fog_far: f32,
    /// Raw `m_DirAng[0]` (elevation, azimuth) in degrees.
    pub key_angles: [f32; 2],
}

/// Direction towards a light from `m_DirAng` (elevation, azimuth degrees).
/// Azimuth 0 = +Z, increasing towards +X (guess; see docs/stages.md).
pub fn dir_from_angles(elevation: f32, azimuth: f32) -> Vec3 {
    let (e, a) = (elevation.to_radians(), azimuth.to_radians());
    Vec3::new(e.cos() * a.sin(), e.sin(), e.cos() * a.cos()).normalize()
}

fn prop<'a>(light: &'a Node, name: &str) -> Option<&'a Node> {
    light.children.iter().find(|c| c.name == "prop" && c.attr("name") == Some(name))
}

/// `index`-th `<value>` of a prop as floats.
fn prop_values(light: &Node, name: &str, index: usize) -> Option<Vec<f32>> {
    let p = prop(light, name)?;
    let v = p.children_named("value").nth(index)?;
    Some(v.floats())
}

impl StageLighting {
    pub fn from_gad(data: &[u8]) -> Result<Self> {
        let bxm = Bxm::parse(data)?;
        let works: Vec<&Node> = bxm.root.children_named("Work").collect();
        let work = works
            .iter()
            .find(|w| w.child_text("No").map(str::trim) == Some("0"))
            .or(works.first())
            .ok_or_else(|| anyhow!("gad: no <Work>"))?;
        let light = work.child("light").ok_or_else(|| anyhow!("gad: no <light>"))?;
        let v3 = |v: &[f32]| Vec3::new(v[0], v[1], v[2]);
        let ang = |i: usize| prop_values(light, "m_DirAng", i).filter(|v| v.len() >= 2);
        let col = |name: &str, i: usize| {
            prop_values(light, name, i).filter(|v| v.len() >= 3).map(|v| v3(&v) * v.get(3).copied().unwrap_or(1.0))
        };
        let a0 = ang(0).unwrap_or(vec![45.0, 0.0]);
        let a1 = ang(1).unwrap_or(vec![30.0, 180.0]);
        let key_color = col("m_DirCol", 0).unwrap_or(Vec3::ONE);
        // Only lights whose apply flag is set contribute (`m_DirApplyFlag`).
        let applied = |i: usize| prop_values(light, "m_DirApplyFlag", i).and_then(|v| v.first().copied()).unwrap_or(0.0) != 0.0;
        let fill_color = if applied(1) { col("m_DirCol", 1).unwrap_or(Vec3::ZERO) * 0.35 } else { Vec3::ZERO };
        let ambient = col("m_AmbCol", 0).unwrap_or(Vec3::splat(0.4));
        let fog = work.child("Fog").and_then(|f| f.children_named("FogParam").next());
        let (fog_color, fog_near, fog_far) = match fog {
            Some(f) => {
                let c = f.child("fogColor").map(Node::floats).unwrap_or_default();
                let n = f.child("fogNear").map(Node::floats).and_then(|v| v.first().copied()).unwrap_or(0.0);
                let fa = f.child("fogFar").map(Node::floats).and_then(|v| v.first().copied()).unwrap_or(0.0);
                (if c.len() >= 3 { v3(&c) } else { Vec3::splat(0.5) }, n, fa)
            }
            None => (Vec3::splat(0.5), 0.0, 0.0),
        };
        Ok(StageLighting {
            key_dir: dir_from_angles(a0[0], a0[1]),
            key_color,
            fill_dir: dir_from_angles(a1[0], a1[1]),
            fill_color,
            ambient,
            fog_color,
            fog_near,
            fog_far,
            key_angles: [a0[0], a0[1]],
        })
    }

    /// The renderer's lighting rig for this stage.
    pub fn to_render(&self) -> mgrr_render::Lighting {
        let lin = |c: Vec3| Vec3::new(c.x.max(0.0).powf(2.2), c.y.max(0.0).powf(2.2), c.z.max(0.0).powf(2.2));
        let fog = lin(self.fog_color);
        // The game's ambient is applied on top of baked light maps we do not
        // load yet; scale it down so the key light still models the shapes.
        mgrr_render::Lighting {
            key_dir: self.key_dir,
            key_color: self.key_color,
            fill_dir: self.fill_dir,
            fill_color: self.fill_color,
            ambient_sky: self.ambient * 0.45,
            ambient_ground: self.ambient * 0.25,
            fog_color: fog,
            fog_near: self.fog_near.max(0.0),
            fog_far: self.fog_far,
            fog_max: 0.85,
            bg_top: fog * 0.9,
            bg_bottom: fog,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles() {
        assert!(dir_from_angles(90.0, 0.0).distance(Vec3::Y) < 1e-5);
        assert!(dir_from_angles(0.0, 90.0).distance(Vec3::X) < 1e-5);
    }
}
