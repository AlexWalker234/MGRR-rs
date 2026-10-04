//! Trigger areas (`cCondArea`, id = the prim's `eId`): the scenario-area
//! prims of `<phase>_psca.bxm` and `<phase>_sca.bxm` (`docs/radio.md`).
//!
//! * `PrimAtHexahedronHigh`: four XZ corners in the prim's frame
//!   (`WorldMatrixIm0..3` = the inverse world matrix, D3D rows), `|y| ≤
//!   HeightHalf` in that frame;
//! * `PrimAtHexahedron`: four world XZ corners, `Bottom ≤ y ≤ Top`;
//! * `PrimAtBgCube`: a box at `Trans` turned by `Rot` (quaternion), x in
//!   `[LEFT, RIGHT]`, z in `[FLONG, BEHIND]`, y in `[0, UP]` (*inferred*:
//!   the cube has no lower bound field).
//!
//! Several prims may share an id (an area made of pieces).

use bevy::prelude::*;
use mgrr_formats::bxm::{Bxm, Node};

#[derive(Debug, Clone)]
enum Shape {
    /// Inverse world matrix, corners, half height.
    High { inv: Mat4, corners: [Vec2; 4], half: f32 },
    /// World corners, y range.
    Hexa { corners: [Vec2; 4], bottom: f32, top: f32 },
    /// Center, inverse rotation, x / z / y ranges.
    Cube { at: Vec3, inv_rot: Quat, x: (f32, f32), z: (f32, f32), up: f32 },
}

#[derive(Debug, Clone)]
pub struct Prim {
    pub id: u32,
    shape: Shape,
}

#[derive(Debug, Clone, Default)]
pub struct Areas {
    pub prims: Vec<Prim>,
}

fn floats(n: &Node, name: &str) -> Vec<f32> {
    n.child(name).map(|c| c.floats()).unwrap_or_default()
}

fn v2(n: &Node, name: &str) -> Vec2 {
    let f = floats(n, name);
    Vec2::new(f.first().copied().unwrap_or(0.0), f.get(1).copied().unwrap_or(0.0))
}

fn num(n: &Node, name: &str) -> f32 {
    floats(n, name).first().copied().unwrap_or(0.0)
}

/// Point in a convex quad (either winding).
fn in_quad(c: &[Vec2; 4], p: Vec2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let cross = (b - a).perp_dot(p - a);
        if cross.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

impl Prim {
    fn from_node(n: &Node) -> Option<Prim> {
        let id = num(n, "eId") as u32;
        let corners = || [v2(n, "Point0"), v2(n, "Point1"), v2(n, "Point2"), v2(n, "Point3")];
        let shape = match n.attr("name")? {
            "PrimAtHexahedronHigh" => {
                let row = |k: &str| -> Option<Vec4> {
                    let f = floats(n, k);
                    (f.len() >= 4).then(|| Vec4::new(f[0], f[1], f[2], f[3]))
                };
                // D3D row vectors: p' = p · M, i.e. the rows are glam columns.
                let inv = match [row("WorldMatrixIm0"), row("WorldMatrixIm1"), row("WorldMatrixIm2"), row("WorldMatrixIm3")] {
                    [Some(a), Some(b), Some(c), Some(d)] => Mat4::from_cols(a, b, c, d),
                    _ => {
                        let t = floats(n, "Trans");
                        Mat4::from_translation(-Vec3::new(t.first().copied().unwrap_or(0.0), t.get(1).copied().unwrap_or(0.0), t.get(2).copied().unwrap_or(0.0)))
                    }
                };
                Shape::High { inv, corners: corners(), half: num(n, "HeightHalf") }
            }
            "PrimAtHexahedron" => Shape::Hexa { corners: corners(), bottom: num(n, "Bottom"), top: num(n, "Top") },
            "PrimAtBgCube" => {
                let t = floats(n, "Trans");
                let q = floats(n, "Rot");
                let rot = if q.len() >= 4 { Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize() } else { Quat::IDENTITY };
                Shape::Cube {
                    at: Vec3::new(t.first().copied().unwrap_or(0.0), t.get(1).copied().unwrap_or(0.0), t.get(2).copied().unwrap_or(0.0)),
                    inv_rot: rot.inverse(),
                    x: (num(n, "LEFT"), num(n, "RIGHT")),
                    z: (num(n, "FLONG"), num(n, "BEHIND")),
                    up: num(n, "UP"),
                }
            }
            _ => return None,
        };
        Some(Prim { id, shape })
    }

    pub fn contains(&self, p: Vec3) -> bool {
        match &self.shape {
            Shape::High { inv, corners, half } => {
                let l = inv.transform_point3(p);
                l.y.abs() <= *half && in_quad(corners, Vec2::new(l.x, l.z))
            }
            Shape::Hexa { corners, bottom, top } => p.y >= *bottom && p.y <= *top && in_quad(corners, Vec2::new(p.x, p.z)),
            Shape::Cube { at, inv_rot, x, z, up } => {
                let l = *inv_rot * (p - *at);
                l.x >= x.0.min(x.1) && l.x <= x.0.max(x.1) && l.z >= z.0.min(z.1) && l.z <= z.0.max(z.1) && l.y >= 0.0 && l.y <= *up
            }
        }
    }
}

impl Areas {
    /// Adds the prims of a `SCENARIOATROOT` BXM.
    pub fn add_bxm(&mut self, bytes: &[u8]) -> anyhow::Result<usize> {
        let bxm = Bxm::parse(bytes)?;
        let Some(list) = bxm.root.find("PRIM") else { return Ok(0) };
        let before = self.prims.len();
        self.prims.extend(list.children_named("AtPrim").filter_map(Prim::from_node));
        Ok(self.prims.len() - before)
    }

    /// The player at `p` is inside area `id`.
    pub fn contains(&self, id: u32, p: Vec3) -> bool {
        self.prims.iter().any(|a| a.id == id && a.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes() {
        let q = [Vec2::new(-7.2, -27.6), Vec2::new(7.2, -27.6), Vec2::new(7.2, 27.6), Vec2::new(-7.2, 27.6)];
        let high = Prim { id: 0, shape: Shape::High { inv: Mat4::from_translation(-Vec3::new(71.171, 21.3242, -122.472)), corners: q, half: 19.0 } };
        assert!(high.contains(Vec3::new(71.0, 10.0, -100.0)));
        assert!(!high.contains(Vec3::new(80.0, 10.0, -100.0)));
        assert!(!high.contains(Vec3::new(71.0, 45.0, -100.0)));
        let cube = Prim { id: 7, shape: Shape::Cube { at: Vec3::new(88.1, 5.1, -24.75), inv_rot: Quat::IDENTITY, x: (-62.2, 62.2), z: (-7.3, 7.3), up: 21.0 } };
        assert!(cube.contains(Vec3::new(100.0, 6.0, -20.0)));
        assert!(!cube.contains(Vec3::new(100.0, 6.0, -40.0)));
    }
}
