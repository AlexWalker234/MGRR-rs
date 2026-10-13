//! `FrameCallBan` of `EffectAttr.bxm`: the minimum gap between two accepted
//! requests of one attribute call.
//!
//! Exe (`0x009DC650` reads `FrameCallBan` into the call's entry `+0x14`, its
//! timer `+0x18` starts at 0): every effect update (`0x009F2540` →
//! `0x009D1CA0`) adds the time manager's frame delta (`DAT_01DD9160 +0x7C`,
//! the real elapsed frames, 1 at the fixed 60 Hz and **not** scaled by the
//! slow motion) to the timer of each call that has a ban. A request
//! (`0x009E5FD0`, before it looks for the effect) is refused while the timer
//! is below the ban and otherwise resets the timer to 0. So one call is
//! accepted once per `ban` frames however many requests arrive: Blade Mode's
//! blade-on-body spray (call 0, ban 8) is a single spray per 8 frames.

use std::collections::HashMap;

/// The timers of the calls that have a ban.
#[derive(Debug, Clone, Default)]
pub struct CallBan {
    timers: HashMap<u32, f32>,
}

impl CallBan {
    /// `0x009D1CA0`: adds `frames` to every timer.
    ///
    /// Original: 0x009D1CA0
    pub fn advance(&mut self, frames: f32) {
        for t in self.timers.values_mut() {
            *t += frames;
        }
    }

    /// `0x009E5FD0`'s ban test for call `call` whose `FrameCallBan` is
    /// `ban` (0 = none): false while the timer is under the ban, else resets
    /// it and gives true.
    ///
    /// Original: 0x009E5FD0 (EffectAttr request)
    pub fn request(&mut self, call: u32, ban: f32) -> bool {
        if ban == 0.0 {
            return true;
        }
        let t = self.timers.entry(call).or_insert(0.0);
        if *t < ban {
            return false;
        }
        *t = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_per_ban_frames() {
        let mut b = CallBan::default();
        // The timer starts at 0: nothing is accepted before `ban` frames.
        assert!(!b.request(0, 8.0));
        for _ in 0..8 {
            b.advance(1.0);
        }
        // Many requests in one frame: only the first passes.
        assert!(b.request(0, 8.0));
        assert!(!b.request(0, 8.0));
        assert!(!b.request(0, 8.0));
        for _ in 0..7 {
            b.advance(1.0);
        }
        assert!(!b.request(0, 8.0));
        b.advance(1.0);
        assert!(b.request(0, 8.0));
        // A call without a ban always passes.
        assert!(b.request(256, 0.0) && b.request(256, 0.0));
    }
}
