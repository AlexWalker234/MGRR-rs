//! The vertical part of `Pl0000`'s air integrator `0x00B7ADE0` (`vtable +0x31C`)
//! with its apex hang, as the knock-flying reactions `0xD1`..`0xD3` use it
//! (`0x00BF4070` / `0x00BF4280` / `0x00BF4480`).
//!
//! `0x00BF4070` arms the hang: `+0x3BC4` = 15 frames (22 after a launch, `+0x3BC0`),
//! `+0x3BBC` = 1. The integrator, while `+0x884` is 0, takes the fall `+0x8A8` × rate
//! off a rise; when the rise crosses 0 it stops at 0 and, with `+0x3BBC` set, clears it
//! and starts the countdown `+0x3BC8` = `+0x3BC4`. Not rising: the countdown runs down
//! by the rate while it is ≥ 0, and while it is still ≥ 0 the fall is only 0.05 of
//! `+0x8A8`; the speed is then damped (`0x00FDC1F0`, the port's `AIR_DAMP^rate`, as
//! the tower actions' share). Descending and standing (`0x008E2740` / the sweep
//! `0x008EB310`): `+0x8A0` = 1, speed 0; standing after the proxy step x / z × 0.7.

use super::controller::{AIR_DAMP, AIR_FALL};

/// `0x00BF4070`: the hang's frames (`DAT` 15.0, 22.0 after a launch).
pub const HANG_FRAMES: [f32; 2] = [15.0, 22.0];
/// The fall's share during the hang (`0x00B7ADE0`).
pub const HANG_FALL_SHARE: f32 = 0.05;
/// x / z kept a frame when standing after the step (`DAT_0163D2E8`).
pub const GROUND_KEEP: f32 = 0.7;

/// `+0x3BBC` / `+0x3BC4` / `+0x3BC8`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApexHang {
    /// `+0x3BBC`: the next apex hangs.
    pub armed: bool,
    /// `+0x3BC4`: the hang's length (frames).
    pub frames: f32,
    /// `+0x3BC8`: the countdown (negative: no hang).
    pub left: f32,
}

impl Default for ApexHang {
    /// inferred: no constructor store of `+0x3BC8` was traced; any value below 0 means
    /// no hang, and 0 itself goes below 0 on the first falling frame.
    fn default() -> Self {
        ApexHang { armed: false, frames: 0.0, left: -1.0 }
    }
}

impl ApexHang {
    /// Original: 0x00BF4070 (the hang it arms)
    pub fn arm(&mut self, launched: bool) {
        self.frames = HANG_FRAMES[launched as usize];
        self.armed = true;
    }
}

/// Original: 0x00B7ADE0 (the vertical speed `+0x894`, m a frame; `rate` is `+0x910`)
pub fn integrate_vy(vy: f32, hang: &mut ApexHang, rate: f32) -> f32 {
    if vy <= 0.0 {
        if hang.left >= 0.0 {
            hang.left -= rate;
        }
        let fall = if hang.left >= 0.0 { AIR_FALL * rate * HANG_FALL_SHARE } else { AIR_FALL * rate };
        (vy - fall) * AIR_DAMP.powf(rate)
    } else {
        let v = vy - AIR_FALL * rate;
        if v < 0.0 {
            if hang.armed {
                hang.armed = false;
                hang.left = hang.frames;
            }
            return 0.0;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rise_then_hang_then_fall() {
        let mut h = ApexHang::default();
        h.arm(false);
        let mut vy = 0.432;
        let mut frames = 0;
        while vy > 0.0 {
            vy = integrate_vy(vy, &mut h, 1.0);
            frames += 1;
        }
        // 0.432 / 0.01: the apex on the 44th frame, the hang armed.
        assert_eq!(frames, 44);
        assert!(!h.armed);
        assert_eq!(h.left, 15.0);
        // 16 frames of the slow fall (15 → −1), then the full one.
        for _ in 0..15 {
            vy = integrate_vy(vy, &mut h, 1.0);
        }
        assert!(vy < 0.0 && vy > -0.008);
        let before = vy;
        vy = integrate_vy(vy, &mut h, 1.0);
        assert!(h.left < 0.0);
        assert!((before - vy) > 0.009);
    }

    #[test]
    fn launched_hang_is_longer() {
        let mut h = ApexHang::default();
        h.arm(true);
        assert_eq!(h.frames, 22.0);
        let vy = integrate_vy(-0.3, &mut ApexHang::default(), 1.0);
        assert!((vy - (-0.31 * AIR_DAMP)).abs() < 1e-6);
    }
}
