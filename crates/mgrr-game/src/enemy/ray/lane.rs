//! The roof body's lane height `+0x20E8` (`docs/re/ray_followups.md` §4): a y
//! that the roof's actions ease RAY toward, in place of a ground follow.

use super::*;

impl Ray {
    /// `0x0054A4F0` (action 2, the wait): y = lane − 4 at once.
    /// Original: 0x0054A4F0
    pub(super) fn lane_drop(&mut self) {
        self.body.pos.y = self.lane_y - 4.0;
    }

    /// The per-frame y ease of the roof's actions (`+0x20E8` is stored by the
    /// settle `0x00547760`, the move's start `0x0054FF60` and the run
    /// `0x0054B430`; here at spawn, in the move and the run):
    /// * the move (`0x0054FF60`), after frame 100: y → lane − 4 by 0.3^dt, eps
    ///   0.1, at most 0.3·dt m;
    /// * the laser `0x005552E0`, side steps `0x00555980`, salvo `0x00556010`,
    ///   arm shots `0x00557130`: y → lane by 0.2^dt, eps 0.01, at most 0.3·dt m.
    /// Original: 0x00A981B0
    pub(super) fn lane_ease(&mut self, dt: f32) {
        let y = self.body.pos.y;
        match self.action {
            action::R2_MOVE if self.step >= 1 && self.frame() >= 100.0 => {
                self.body.pos.y = approach(y, self.lane_y - 4.0, 0.3f32.powf(dt), 0.1, 0.3 * dt);
            }
            action::R2_LASER | action::R2_STEP | action::R2_STEP_MID | action::R2_SALVO | action::R2_ARM_SHOTS => {
                self.body.pos.y = approach(y, self.lane_y, 0.2f32.powf(dt), 0.01, 0.3 * dt);
            }
            _ => {}
        }
    }
}
