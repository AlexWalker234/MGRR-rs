//! Sam's leap to the walkway (`0x10007`, exec `0x00431D40`).
//!
//! No requester of `0x10007` was found in the exe's code (no `PUSH 0x10007`
//! / compare in Sam's range `0x00417000..0x0043A000`) or in R-00's data, so
//! nothing in the port asks for it either; the handler is here so the
//! action runs as the exe's would if it were requested.

use super::{action, Sam, TickIn};
use crate::enemy::bezier_path::{sam_arc, BezierPath};
use bevy::prelude::*;

/// Where R-00's first fight leaps to (`(0, 7, −38.6)`, facing yaw 0);
/// after the finish (`+0x1200`) or outside R-00 the exe uses the origin.
const R00_WALKWAY: Vec3 = Vec3::new(0.0, 7.0, -38.6);

impl Sam {
    /// The path drives Sam's position (steps 4..6 of `0x10007`).
    pub(super) fn walkway_drives(&self) -> bool {
        self.action == action::WALKWAY_LEAP && (4..=6).contains(&self.step)
    }

    /// `0x00431D40`: units `0xD` (take-off; 10 invincible frames, the old
    /// path freed) → `0xE` → `0xF`, which builds the arc (`0x00422440`,
    /// max 3.0 / min 0.5) to the walkway and follows it: each frame the
    /// point `+0x894` metres past `t` (`0x00A581B0`, its returned parameter
    /// unused) and `t += rate / 15`. While airborne (step 5) `+0x894` loses
    /// 9.8 / (rate × 60) × 3 and is kept non-negative by flipping its sign,
    /// and Sam is Zandatsu-able (vt +0x1D4). Landing `0x10` (flag off,
    /// `+0x894` = 0) → the battle wait `0x20000`. All blends 0.2.
    /// DEVIATION (*inferred*): the character controller's own move during
    /// the path (root motion, `+0x894` as a fall speed) is not applied; the
    /// path point is the position.
    /// Original: 0x00431D40
    pub(super) fn walkway_leap(&mut self, input: &TickIn) {
        let rate = input.time;
        if self.step == 5 {
            let v = self.vel_up - 9.8 / (rate * 60.0) * 3.0;
            self.vel_up = if v < 0.0 { -v } else { v };
            self.zandatsu = true;
        }
        match self.step {
            0 => {
                self.play(0x0D, 0.2);
                self.step = 1;
                self.invuln = self.invuln.max(10.0);
                self.path = None;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x0E, 0.2);
                self.step = 3;
            }
            3 if self.finished() => self.step = 4,
            4 => {
                self.play(0x0F, 0.2);
                self.step = 5;
                // R-00 (Sam only appears there in this port) before the finish.
                let to = if !self.ending {
                    self.yaw = 0.0;
                    R00_WALKWAY
                } else {
                    Vec3::ZERO
                };
                self.vel_up = 0.0;
                self.path = Some(BezierPath::new(&sam_arc(self.body.pos, to, 3.0, 0.5)));
                self.path_t = 0.0;
                self.follow_path(rate);
            }
            5 => {
                self.follow_path(rate);
                if self.finished() {
                    self.step = 6;
                }
            }
            6 => {
                self.play(0x10, 0.2);
                self.step = 7;
                self.zandatsu = false;
                self.vel_up = 0.0;
            }
            7 if self.finished() => self.request(action::WAIT),
            _ => {}
        }
    }

    fn follow_path(&mut self, rate: f32) {
        if let Some(p) = &self.path {
            let (q, _) = p.point_at(self.vel_up, self.path_t);
            self.path_t += rate * 0.066_666_67;
            self.body.pos = q;
            self.body.vel_y = 0.0;
        }
    }
}
