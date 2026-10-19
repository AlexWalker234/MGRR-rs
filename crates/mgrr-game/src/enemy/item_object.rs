//! The item's world object (`cItemObj`, the entity a stage drop keeps at
//! `+0x50`): its wander start, the stored position, and the mesh tints set
//! from the item data.
//!
//! The engine parts (the vfuncs `+0x68` position, `+0x220` / `+0x320`
//! motion calls, `0x00A8CB50`, the mesh table at `+0x320`) are the caller's;
//! the functions here take their answers as arguments and return what to
//! write or call.

use super::item_possession::ID_ELECTROLYTE;
use super::item_possession::ID_REPAIR;

/// The mesh name the light tint looks for (string `0x01645164`).
pub const LIGHT_MESH: &str = "light_mesh";

/// `+0x4B0` of the item objects whose mesh 1 gets recoloured.
pub const OBJ_ID_TINTED: u32 = 0x70200;

/// The parts of `cItemObj` the ported functions touch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ItemObj {
    /// `+0x618`.
    pub x618: u32,
    /// `+0x874`: the item data (here its `+8` hash), `None` = null.
    pub data_id: Option<u32>,
    /// `+0x8C0`: wander heading (degrees).
    pub heading: f32,
    /// `+0x8C4`: `*(+0x870)+8` in radians.
    pub x8c4: f32,
    /// `+0x8C8`, `+0x8CC`, `+0x8D0`, `+0x8D4`.
    pub x8c8: f32,
    pub x8cc: f32,
    pub x8d0: f32,
    pub x8d4: f32,
    /// `+0x908` (u16).
    pub x908: u16,
    /// `+0x910`.
    pub x910: u32,
    /// `+0x91C`.
    pub x91c: u32,
    /// `+0x930..+0x93C`: the stored position.
    pub x930: [f32; 4],
    /// `+0x965` (byte), `+0x968`.
    pub x965: u8,
    pub x968: u32,
    /// `+0x26D4`, `+0x26D8`.
    pub x26d4: u32,
    pub x26d8: u32,
}

/// What the wander start reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WanderIn {
    /// `*(+0x920)` as four floats.
    pub p: [f32; 4],
    /// `+0x90C`.
    pub x90c: u32,
    /// `*(float *)(*(+0x870) + 8)` in degrees.
    pub angle: f32,
    /// vfunc `+0x68`.
    pub pos: [f32; 4],
    /// The player (`0x00C13920` vfunc `+0x28(−1)`) position (`0x00A7C8B0`).
    pub player: Option<[f32; 4]>,
}

/// An engine call asked for by a `cItemObj` function.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjCall {
    /// vfunc `+0x320(dt)`.
    Step(f32),
    /// vfunc `+0x220(v)`.
    Vf220(f32),
    /// `0x00A8CB50(n)`.
    A8cb50(u32),
}

/// A colour written into a mesh entry's `+0x10..+0x1C` (entries of stride
/// 0x70 in the table at `+0x320`; mesh 1's is `+0x80` from mesh 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshTint {
    pub mesh: usize,
    pub rgba: [f32; 4],
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const BROWN: [f32; 4] = [0.4, 0.266_666_68, 0.2, 1.0];

impl ItemObj {
    /// `+0x910 = v`.
    /// Original: 0x005E86C0
    pub fn set_x910(&mut self, v: u32) {
        self.x910 = v;
    }

    /// Start a wander: timers rolled from the `+0x920` ranges, the heading
    /// away from the player (or random without one). `rand(a, b)` is
    /// `0x00DDE300(a, b)`, called in the exe's order.
    /// Original: 0x005E88C0
    pub fn wander_start(&mut self, w: WanderIn, mut rand: impl FnMut(f32, f32) -> f32) {
        self.x8d0 = 0.0;
        self.x8c8 = rand(w.p[3], w.p[2]);
        self.x8cc = 0.0;
        if w.x90c == 0 {
            self.x8d0 = rand(w.p[1], w.p[0]);
        }
        self.heading = match w.player {
            None => rand(-180.0, 180.0),
            Some(pl) => (w.pos[0] - pl[0]).atan2(w.pos[2] - pl[2]) * 57.295_78,
        };
        self.x908 = 0x100;
        self.x91c = 0;
        self.x8d4 = 0.0;
        self.x8c4 = w.angle * 0.017_453_292;
        self.x618 = 0;
    }

    /// `0x00A8CB50(2)`, then store the position (vfunc `+0x68`).
    /// Original: 0x005E8A00
    pub fn store_pos(&mut self, pos: [f32; 4]) -> ObjCall {
        self.x930 = pos;
        ObjCall::A8cb50(2)
    }

    /// `+0x965 = 1`, `+0x968 = v`.
    /// Original: 0x005E8A40
    pub fn set_x968(&mut self, v: u32) {
        self.x965 = 1;
        self.x968 = v;
    }

    /// Step one frame and set `+0x26D8` = 1, `+0x26D4` = 0.
    /// Original: 0x005E8F90
    pub fn step(&mut self) -> [ObjCall; 1] {
        let c = ObjCall::Step(1.0 / 60.0);
        self.x26d8 = 1;
        self.x26d4 = 0;
        [c]
    }

    /// `+0x26D8` = 1, `+0x26D4` = 0, step one frame, then vfunc `+0x220(1)`.
    /// Three identical copies in the exe.
    /// Original: 0x00944D60 0x00944DA0 0x00944DE0
    pub fn step_220(&mut self) -> [ObjCall; 2] {
        self.x26d8 = 1;
        self.x26d4 = 0;
        [ObjCall::Step(1.0 / 60.0), ObjCall::Vf220(1.0)]
    }

    /// `+0x938` (the stored position's third word).
    /// Original: 0x005E9460
    pub fn x938(&self) -> f32 {
        self.x930[2]
    }

    /// Set the item data and tint the meshes: the electrolyte / 0x4CBFDA41
    /// items colour the first mesh named [`LIGHT_MESH`] (0.392, 1, 0.914),
    /// the repair / 0x3855170F items (0.98, 0.667, 0.235); on a 0x70200
    /// object with more than one mesh, 0x263B6DAE paints mesh 1 white and
    /// 0x513C5D38 brown. `meshes` are the mesh names (`None` = null name).
    /// Original: 0x005E9F50
    pub fn set_data(&mut self, data_id: Option<u32>, meshes: &[Option<&str>], obj_id: u32) -> Vec<MeshTint> {
        self.data_id = data_id;
        let mut v = Vec::new();
        let Some(id) = data_id else { return v };
        let light = if id == ID_ELECTROLYTE || id == 0x4CBF_DA41 {
            Some([0.392_156_87, 1.0, 0.913_725_5, 1.0])
        } else if id == ID_REPAIR || id == 0x3855_170F {
            Some([0.980_392_16, 0.666_666_7, 0.235_294_12, 1.0])
        } else {
            None
        };
        if let Some(rgba) = light {
            if let Some(mesh) = meshes.iter().position(|n| *n == Some(LIGHT_MESH)) {
                v.push(MeshTint { mesh, rgba });
            }
        }
        if obj_id == OBJ_ID_TINTED && meshes.len() > 1 {
            if id == 0x263B_6DAE {
                v.push(MeshTint { mesh: 1, rgba: WHITE });
            }
            if id == 0x513C_5D38 {
                v.push(MeshTint { mesh: 1, rgba: BROWN });
            }
        }
        v
    }
}

/// Mesh 1 of a 0x70200 object: white while `0x00D46780()`, else brown while
/// `0x00D467A0()`.
/// Original: 0x005EA350
pub fn tint_by_mode(obj_id: u32, mesh_count: usize, d46780: bool, d467a0: bool) -> Option<MeshTint> {
    if obj_id != OBJ_ID_TINTED || mesh_count <= 1 {
        return None;
    }
    if d46780 {
        Some(MeshTint { mesh: 1, rgba: WHITE })
    } else if d467a0 {
        Some(MeshTint { mesh: 1, rgba: BROWN })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wander_heads_away_from_player() {
        let mut o = ItemObj::default();
        let mut calls = Vec::new();
        let w = WanderIn { p: [1.0, 2.0, 3.0, 4.0], x90c: 0, angle: 180.0, pos: [1.0, 0.0, 0.0, 1.0], player: Some([0.0; 4]) };
        o.wander_start(w, |a, b| {
            calls.push((a, b));
            a
        });
        assert_eq!(calls, vec![(4.0, 3.0), (2.0, 1.0)]);
        assert!((o.heading - 90.0).abs() < 1e-4);
        assert_eq!(o.x908, 0x100);
        assert!((o.x8c4 - std::f32::consts::PI).abs() < 1e-5);
        let mut n = 0;
        o.wander_start(WanderIn { x90c: 1, player: None, ..w }, |a, _| {
            n += 1;
            a
        });
        assert_eq!(n, 2);
        assert_eq!(o.heading, -180.0);
        assert_eq!(o.x8d0, 0.0);
    }

    #[test]
    fn tints() {
        let mut o = ItemObj::default();
        let meshes = [None, Some("body"), Some("light_mesh"), Some("light_mesh")];
        let v = o.set_data(Some(ID_REPAIR), &meshes, 0);
        assert_eq!(v, vec![MeshTint { mesh: 2, rgba: [0.980_392_16, 0.666_666_7, 0.235_294_12, 1.0] }]);
        assert!(o.set_data(None, &meshes, 0).is_empty());
        assert_eq!(o.set_data(Some(0x513C_5D38), &meshes, OBJ_ID_TINTED), vec![MeshTint { mesh: 1, rgba: BROWN }]);
        assert!(o.set_data(Some(0x513C_5D38), &meshes[..1], OBJ_ID_TINTED).is_empty());
        assert_eq!(tint_by_mode(OBJ_ID_TINTED, 2, false, true), Some(MeshTint { mesh: 1, rgba: BROWN }));
        assert_eq!(tint_by_mode(OBJ_ID_TINTED, 2, true, true), Some(MeshTint { mesh: 1, rgba: WHITE }));
        assert_eq!(o.store_pos([1.0, 2.0, 3.0, 4.0]), ObjCall::A8cb50(2));
        assert_eq!(o.x938(), 3.0);
    }
}
