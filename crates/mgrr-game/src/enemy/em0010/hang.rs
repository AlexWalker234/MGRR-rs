//! The hang time at the top of a soldier's launch (`+0xA20` / `+0xA24` /
//! `+0xA28` in the vertical step `0x00AC41B0`).
//!
//! The launches (`0x6000C` `0x00B49D70` with parameter `0x47`, the dead
//! launches `0x6000D` / `0x6000E` `0x00B49F30` / `0x00B4A050` with `0x4B`,
//! the launched `0xA0012` `0x00B3D760` with `0x52`) arm it: `+0xA20` = 1,
//! `+0xA24` = the parameter (frames). In the exe's vertical step a rising
//! body (`+0x894` > 0) loses 0.9 x gravity x dt a frame; when that takes it
//! to 0 or below it stops (`+0x894` = 0) and an armed hang copies `+0xA24`
//! into the counter `+0xA28` (and disarms). A body that is not rising
//! counts the counter down by dt while it is at or above 0, then loses
//! gravity x dt x 0.05 while the counter is still at or above 0 (the hang)
//! and gravity x dt x 1.1 after it, damped by 0.99 ^ dt either way.
//!
//! DEVIATION: our bodies integrate the world gravity (`player::physics`),
//! not the exe's 0.01 m / frame^2 x {0.9, 1.1} with the 0.99 ^ dt damping,
//! so only the *ratio* of the hang's gravity to the falling gravity
//! (0.05 / 1.1) is applied, as a scale of our gravity.

/// Gravity factor of the exe's falling step during the hang (`0x0163D194`).
pub const HANG_FACTOR: f32 = 0.05;
/// Gravity factor of the exe's falling step after it (`0x0163DADC`).
pub const FALL_FACTOR: f32 = 1.1;

/// The hang's three fields.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hang {
    /// `+0xA20`: armed by a launch, cleared at the top.
    armed: bool,
    /// `+0xA24`: the parameter, in frames.
    frames: f32,
    /// `+0xA28`: frames left (>= 0 = hanging).
    left: f32,
}

impl Hang {
    /// A launch (`+0xA20` = 1, `+0xA24` = `frames`).
    pub fn arm(&mut self, frames: f32) {
        self.armed = true;
        self.frames = frames;
    }

    /// Whether the body is in the hang now.
    #[cfg(test)]
    pub fn hanging(&self) -> bool {
        self.left >= 0.0
    }

    /// One frame of `dt` frames before the body's vertical step, with its
    /// vertical speed `vel_y` (+ up) and the speed the plain gravity would
    /// leave (`next_y`): the factor to apply to this frame's gravity.
    pub fn step(&mut self, vel_y: f32, next_y: f32, dt: f32) -> f32 {
        if vel_y > 0.0 {
            // Rising: the top reached this frame starts the hang.
            if next_y < 0.0 && self.armed {
                self.armed = false;
                self.left = self.frames;
            }
            return 1.0;
        }
        if self.left >= 0.0 {
            self.left -= dt;
        }
        if self.left >= 0.0 {
            HANG_FACTOR / FALL_FACTOR
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_starts_the_hang() {
        let mut h = Hang::default();
        h.arm(20.0);
        // Rising: full gravity, nothing counts.
        assert_eq!(h.step(5.0, 4.0, 1.0), 1.0);
        // The frame that reaches the top arms the counter.
        assert_eq!(h.step(0.5, -0.5, 1.0), 1.0);
        assert!(h.hanging() && h.left == 20.0);
        // Then 20 frames of slow gravity (the counter reads 19 .. 0), and
        // the 21st frame falls normally.
        for _ in 0..20 {
            assert!((h.step(-0.1, -0.2, 1.0) - HANG_FACTOR / FALL_FACTOR).abs() < 1e-6);
        }
        assert_eq!(h.step(-0.1, -0.2, 1.0), 1.0);
        assert!(!h.hanging());
    }

    #[test]
    fn unarmed_bodies_fall_at_once() {
        let mut h = Hang::default();
        assert_eq!(h.step(-1.0, -2.0, 1.0), 1.0);
        // A launch that never rises (ceiling) keeps its arming for later.
        h.arm(10.0);
        assert_eq!(h.step(0.0, -1.0, 1.0), 1.0);
        assert!(!h.hanging());
        assert_eq!(h.step(3.0, -0.1, 1.0), 1.0);
        assert!(h.hanging());
    }
}
