//! The short Zandatsu's walk onto the gut (`ZangekiDatsuShortStatePl0010`,
//! enter `0x00BB2F50`, execute `0x00BF0530`; `docs/player.md`).
//!
//! * The enter stores Raiden's position (`+0x60..+0x6C`), moved onto the
//!   floor a ray finds within 10 m below him ("zangekiDatsuJumpSafeCheck",
//!   `0x0090B130`), and the walk's frames `+0x3C` = 0, `+0x40` = 40.
//! * Each frame of the state's unit (`+0x34`) inside those frames
//!   (`0x00A94E10(unit, 0, 40)`) with the gut still the lock target:
//!   `k` = the unit's whole frame (`0x00A959F0`) / (40 − 0); `R` = Raiden's
//!   root, `L` = his locator `0xF00`, `T` = the gut (its bone `+0x980`,
//!   `0x00A12210`). The new root is `R + k·(G − R)` with
//!   `G` = (`T.x − (L.x − R.x)`, the stored y, `T.z − (L.z − R.z)`): the
//!   locator is drawn onto the gut and the feet onto the stored floor. The
//!   yaw goes `k` of the way to `atan2(T.x − R.x, T.z − R.z)` (from the
//!   root before the move; no wrap).
//! * *Not found* (2026-10-13): which object the target handle holds here
//!   and who writes its `+0x980` (no store into `+0x980` of a gut / zan
//!   target class in `0x00900000..0x00E00000`; `0x0093C1F0` only picks the
//!   `_ZanTargetWork` type). The port keeps the gut's position from the
//!   Blade Mode check (`Brain::datsu_target`'s bone at the enter).

use super::*;

/// `+0x3C` / `+0x40`: the walk's frames (`0x00BB2F50`).
pub const WALK_FROM: f32 = 0.0;
pub const WALK_TO: f32 = 40.0;
/// The enter's floor ray: 10 m below Raiden (`0x00BB2F50`).
pub const FLOOR_DOWN: f32 = 10.0;

/// Original: 0x00BB2F50 (the short Zandatsu's stored floor and gut)
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DatsuShort {
    /// The gut's position.
    pub gut: Vec3,
    /// Raiden's position at the enter (the ray's origin).
    pub from: Vec3,
    /// `+0x64`: the floor under him (his own y without a hit).
    pub ground_y: f32,
    /// The enter's ray was cast (on the first frame that has the world).
    pub checked: bool,
}

impl Controller {
    /// Original: 0x00BB2F50 (the walk's set-up)
    pub(super) fn start_datsu_short(&mut self, gut: Vec3) {
        self.datsu_short = DatsuShort { gut, from: self.body.pos, ground_y: self.body.pos.y, checked: false };
    }

    /// The walk, after the frame's movement.
    /// Original: 0x00BF0530 (the locator walk over frames `+0x3C..+0x40`)
    pub(super) fn datsu_short_walk(&mut self, world: &CollisionWorld) {
        if !self.datsu_short.checked {
            self.datsu_short.checked = true;
            // *inferred*: the ray's collision filter (`0xFFFF0006`, `0x60`)
            // is the port's plain world ray.
            let from = self.datsu_short.from;
            if let Some(h) = world.raycast(from, Vec3::NEG_Y, FLOOR_DOWN) {
                self.datsu_short.ground_y = h.point.y;
            }
        }
        let frame = self.player.frame();
        if !(frame > WALK_FROM && frame <= WALK_TO) {
            return;
        }
        let Some(loc) = self.model_bone(datsu_jump::LOCATOR_BONE) else { return };
        let l = Quat::from_rotation_y(self.yaw) * loc;
        let s = self.datsu_short;
        if let Some((pos, yaw)) = walk_step(self.body.pos, self.yaw, l, s.gut, s.ground_y, frame) {
            self.body.pos = pos;
            self.yaw = yaw;
        }
    }
}

/// One frame of the walk: root `r`, yaw, the locator's offset from the root
/// in the world `l` (= L − R), the gut, the stored floor and the unit's
/// frame. `None` outside the frames (`0x00A94E10` read as the jump's walk
/// reads it, `datsu_jump.rs`: (from, to]).
/// Original: 0x00BF0530 (the walk's arithmetic)
pub fn walk_step(r: Vec3, yaw: f32, l: Vec3, gut: Vec3, ground_y: f32, frame: f32) -> Option<(Vec3, f32)> {
    if !(frame > WALK_FROM && frame <= WALK_TO) {
        return None;
    }
    // `0x00A959F0`: the unit's whole frame.
    let k = frame.floor() / (WALK_TO - WALK_FROM);
    let goal = Vec3::new(gut.x - l.x, ground_y, gut.z - l.z);
    let face = (gut.x - r.x).atan2(gut.z - r.z);
    Some((r + (goal - r) * k, yaw + (face - yaw) * k))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At the walk's last frame the root sits where the locator lands on the
    /// gut, at the stored floor, facing the gut; halfway it is halfway;
    /// outside the frames nothing moves.
    #[test]
    fn walk_ends_on_the_gut() {
        let gut = Vec3::new(1.0, 1.2, 2.0);
        let l = Vec3::new(0.0, 1.0, 0.5);
        let (p, yaw) = walk_step(Vec3::new(0.0, 0.3, 0.0), 0.0, l, gut, 0.0, WALK_TO).unwrap();
        assert!((p - Vec3::new(1.0, 0.0, 1.5)).length() < 1e-6);
        assert!((yaw - 1.0f32.atan2(2.0)).abs() < 1e-6);
        let (p, _) = walk_step(Vec3::ZERO, 0.0, l, gut, 0.0, 20.5).unwrap();
        assert!((p - Vec3::new(0.5, 0.0, 0.75)).length() < 1e-6);
        assert_eq!(walk_step(Vec3::ZERO, 0.0, l, gut, 0.0, 0.0), None);
        assert_eq!(walk_step(Vec3::ZERO, 0.0, l, gut, 0.0, 41.0), None);
    }
}
