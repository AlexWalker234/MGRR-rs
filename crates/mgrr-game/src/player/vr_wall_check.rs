//! Raiden's VR wall check (`0x00B93330`), called from the post-motion update
//! `0x00BF2CC0`. The sphere cast itself (`0x0090FB00`) and the result query
//! (`0x00907640`) have no Rust counterpart yet, so the cast goes out and the
//! hit comes back in as values (same split as `raiden_bm_helpers::contact_cast`).

/// Cast radius (`0.5`) and length (the front point × `10.0`).
pub const WALL_RADIUS: f32 = 0.5;
pub const WALL_LENGTH: f32 = 10.0;

/// The "vrWallCheck" sphere cast queued into the result slot `+0x26A8`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallCast {
    /// Bone 5's `+0x40` block (`0x00A12210(5)`).
    pub origin: [f32; 4],
    /// `+0x26B0..+0x26BC`.
    pub delta: [f32; 4],
    pub radius: f32,
    /// `(0x009F8B60() << 16) | 3`.
    pub filter: u32,
}

/// The cast half: `+0x26B0` is the front point (`0x00A925A0`) with y = 0,
/// all four lanes × 10; `+0x26C0` is cleared. No cast when `DAT_01BEA090`
/// bit 31 is set.
/// Original: 0x00B93330 (Raiden: VR wall check) -- cast half
pub fn wall_cast(bone5: [f32; 4], front: [f32; 4], group: u32, bit31: bool) -> ([f32; 4], Option<WallCast>) {
    let delta = [front[0] * WALL_LENGTH, 0.0, front[2] * WALL_LENGTH, front[3] * WALL_LENGTH];
    let cast = (!bit31).then_some(WallCast { origin: bone5, delta, radius: WALL_RADIUS, filter: (group << 16) | 3 });
    (delta, cast)
}

/// The first record `0x00907640` returns for `+0x26A8`: hit position
/// (record `+0x00`), normal (`+0x10`) and the body kind (`+0x2C` of the
/// body's owner).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHit {
    pub pos: [f32; 4],
    pub normal: [f32; 4],
    pub kind: u32,
}

/// Wall body kinds the check accepts.
pub fn is_wall_kind(kind: u32) -> bool {
    matches!(kind, 0x1A..=0x1C)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallFx {
    /// `0x005D7710(pos, (0, yaw, 0), kind)` (only with the VR controller).
    Start { pos: [f32; 4], yaw: f32, kind: u32 },
    /// `0x005D75A0` (latched `+0x26A4`, no bit 31, VR controller present).
    Stop,
}

/// What the result half writes: `+0x26C0` and the effect call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallOut {
    pub dist: f32,
    pub fx: Option<WallFx>,
}

/// The result half. `vr_ctrl`: `0x00A7C8A0()` is an object of class
/// `DAT_01B352C0` (`0x00B84510` / `0x00DD6D80`); `latched`: `+0x26A4`.
/// The wall's yaw is `atan2(nx, nz)` of the normal flattened to y = 0 and
/// normalised (a zero length gives (0, 1, 0) after the assert `0x00DD5650`,
/// so yaw 0); `dist` is the horizontal distance from Raiden's `+0x40`.
/// Original: 0x00B93330 (Raiden: VR wall check) -- result half
pub fn wall_result(hit: Option<WallHit>, root: [f32; 4], latched: bool, bit31: bool, vr_ctrl: bool) -> WallOut {
    if let Some(h) = hit.filter(|h| is_wall_kind(h.kind)) {
        let (mut x, mut z) = (h.normal[0], h.normal[2]);
        if x != 0.0 || z != 0.0 {
            let l2 = z * z + x * x;
            if l2 > 0.0 {
                let l = l2.sqrt();
                x /= l;
                z /= l;
            } else {
                x = 0.0;
                z = 0.0;
            }
        }
        let yaw = x.atan2(z);
        let fx = vr_ctrl.then_some(WallFx::Start { pos: h.pos, yaw, kind: h.kind });
        let dx = root[0] - h.pos[0];
        let dz = root[2] - h.pos[2];
        return WallOut { dist: (dz * dz + dx * dx).sqrt(), fx };
    }
    let fx = (latched && !bit31 && vr_ctrl).then_some(WallFx::Stop);
    WallOut { dist: 0.0, fx }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_flattens_and_scales() {
        let (d, c) = wall_cast([1.0, 2.0, 3.0, 1.0], [0.6, 0.5, 0.8, 1.0], 7, false);
        assert_eq!(d, [6.0, 0.0, 8.0, 10.0]);
        let c = c.unwrap();
        assert_eq!(c.filter, (7 << 16) | 3);
        assert_eq!(c.radius, 0.5);
        assert!(wall_cast([0.0; 4], [1.0; 4], 0, true).1.is_none());
    }

    #[test]
    fn result_yaw_and_distance() {
        let h = WallHit { pos: [3.0, 9.0, 4.0, 1.0], normal: [2.0, 5.0, 0.0, 0.0], kind: 0x1B };
        let o = wall_result(Some(h), [0.0; 4], false, false, true);
        assert!((o.dist - 5.0).abs() < 1e-6);
        assert_eq!(o.fx, Some(WallFx::Start { pos: h.pos, yaw: std::f32::consts::FRAC_PI_2, kind: 0x1B }));
        let o = wall_result(Some(WallHit { kind: 0x1D, ..h }), [0.0; 4], true, false, true);
        assert_eq!(o, WallOut { dist: 0.0, fx: Some(WallFx::Stop) });
        assert_eq!(wall_result(None, [0.0; 4], true, true, true).fx, None);
    }
}
