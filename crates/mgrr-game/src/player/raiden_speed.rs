//! Raiden's speed object: the `0x00E04A00` target of his vtable `+0x214`
//! (`0x00B87120`, the Blade Mode slashes' per-cut speed set), stepped by the
//! speed manager's per-object fade (`0x00E087F0`) and read as his rate.
//!
//! The object is the engine's 0x34-byte speed object
//! ([`crate::motion_tracks::SpeedObject`]): result `+0x18` = `+0x10` × `+0xC`
//! × the channel factor (`0x00E03BD0`). The channel factor (the manager's
//! group cascade) is the port's [`crate::blade::slow::Slow`] rate, so this
//! module keeps only the object's own part (`+0x10` × `+0xC`).
//! `0x00B87120` also sets the same target on the speed objects of his three
//! attached bodies (`0x00A81330` / `0x00A7C8A0` with `+0x4F0`); those bodies
//! run on Raiden's rate in the port.

use crate::motion_tracks::{speed_set_target, SpeedObject};
use crate::player::raiden_rows_b10::{node_step, LightGroups, LightNode};

/// Raiden's speed object (handle set, channel 3 and factors 1 as
/// `0x00E06230` creates it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaidenSpeed {
    pub obj: SpeedObject,
}

impl Default for RaidenSpeed {
    fn default() -> Self {
        Self {
            obj: SpeedObject { f04: 3, f08: 1, f0c: 1.0, f10: 1.0, f14: 1.0, f18: 1.0, f1c: 0, f20: 0, f24: 0 },
        }
    }
}

impl RaidenSpeed {
    /// Original: 0x00B87120 (the apply branch, `frames` 0) -- `0x00E04A00(b,
    /// a, 0)` (target `b`, `a` frames in, no hold) then `0x00E049A0` (the
    /// refresh `0x00E03BD0`). `a` / `b` are the words [`super::gates_b86::ColourSet::set`]
    /// returns: `a` an int, `b` a float.
    pub fn apply(&mut self, b: u32, a: u32) {
        speed_set_target(&mut self.obj, f32::from_bits(b), a as i32, 0);
        self.refresh();
    }

    /// Original: 0x00E03BD0 (the object part: `+0x18` = `+0x10` × `+0xC`;
    /// the channel factor is applied by the caller through `Slow`).
    fn refresh(&mut self) {
        self.obj.f18 = self.obj.f10 * self.obj.f0c;
    }

    /// Original: 0x00E087F0 (the per-object fade step, through
    /// [`node_step`]): with `+0x1C` set, a `+0x24` hold keeps `+0x10` at 1
    /// and counts down; then `+0x20` counts down with `+0x10` = `+0x14`
    /// until it runs out (`+0x14` back to 1, `+0x1C` cleared).
    pub fn step(&mut self) {
        let o = &mut self.obj;
        let mut n = LightNode { group: o.f04, life: o.f08 as f32, f0c: o.f0c, f10: o.f10, f14: o.f14, f18: o.f18, f1c: o.f1c, f20: o.f20 as f32, f24: o.f24 as f32 };
        node_step(&mut n, &LightGroups::default());
        o.f10 = n.f10;
        o.f14 = n.f14;
        o.f1c = n.f1c;
        o.f20 = n.f20 as i32;
        o.f24 = n.f24 as i32;
        self.refresh();
    }

    /// The object's part of Raiden's rate (`+0x18` before the channel factor).
    pub fn factor(&self) -> f32 {
        self.obj.f18
    }
}

impl super::controller::Controller {
    /// Raiden's rate: his speed object's result `+0x18` (`0x00E049B0`
    /// reads it): the object's part times the channel factor (the slow).
    pub fn player_rate(&self) -> f32 {
        self.slow.player_rate() * self.speed.factor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_stop_drops_for_the_in_frames() {
        // Retail record 0x100: `(3, 0.01, 0)`: speed 0.01, 3 frames in.
        let mut s = RaidenSpeed::default();
        s.apply(0.01f32.to_bits(), 3);
        assert_eq!(s.factor(), 0.01);
        s.step();
        assert_eq!(s.factor(), 0.01);
        s.step();
        assert_eq!(s.factor(), 0.01);
        s.step();
        assert_eq!(s.factor(), 1.0);
        assert_eq!(s.obj.f1c, 0);
        s.step();
        assert_eq!(s.factor(), 1.0);
    }

    #[test]
    fn zero_frames_resets_to_one() {
        let mut s = RaidenSpeed::default();
        s.apply(0.25f32.to_bits(), 0);
        assert_eq!((s.factor(), s.obj.f1c), (1.0, 0));
    }
}
