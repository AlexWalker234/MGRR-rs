//! The debris manager's request fields (`+0x898..+0x8A4`) and the two
//! globals it drives (`DAT_01DC5560` / `DAT_01DC5568`), next to the owner
//! slots of [`super::debris::DebrisManager`].
//!
//! * `0x0093DB80` (Zangeki execute `0x00BD2570`, `kill_near` `0x00948180`,
//!   many object scripts): the clear request `+0x898` = 1. The manager's
//!   tick drops it once `DAT_01DC555C` + `DAT_01DC5564` < 1.
//! * `0x0093DC20(n)` (the cut request out of memory `0x00D8C1D0` with 3,
//!   `0x00D8B4E0`): unless `DAT_01BEA060 & 0x2000000`, the purge timer
//!   `+0x89C` = 1 and its count `+0x8A0` = max(`+0x8A0`, n). The manager
//!   update `0x00943660` makes the same request with n = 1 while
//!   `DAT_01BEA090 & 0x100000`.
//! * While `+0x89C` > 0 the tick calls `0x00C1C650()`'s vtable `+0x28`
//!   `+0x8A0` times a frame, then counts `+0x89C` down by the world rate
//!   (`0x00E049B0` on `0x01BE9448`); below 0 it ends (0, count back to 1).
//! * `0x0093DC50` (object scripts, the parts Blade Mode end `0x00BFFF20`):
//!   `+0x8A4` = 5 and both globals = 0x80; the tick counts `+0x8A4` down by
//!   1 a frame and at 0 sets it to −1 and both globals back to 100.
//!
//! The manager's reset (`0x00943500`) and construction (`0x00942C60`) leave
//! `+0x898` = 0, `+0x89C` = 0, `+0x8A4` = −1 and `+0x8A0` = a register
//! value (*inferred* 1, the value the tick restores).

/// `0x0093DC50`'s value of `DAT_01DC5560` / `DAT_01DC5568`.
pub const LIMIT_LOW: u32 = 0x80;
/// The tick's value once `+0x8A4` runs out.
pub const LIMIT_NORMAL: u32 = 100;
/// `0x0093DC50`'s frames (`DAT_0163B760`).
pub const LOW_FRAMES: f32 = 5.0;
/// `DAT_01BEA060` bit that refuses the purge request.
pub const NO_PURGE: u32 = 0x0200_0000;
/// `DAT_01BEA090` bit under which `0x00943660` requests a purge each frame.
pub const PURGE_ALWAYS: u32 = 0x0010_0000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebrisBudget {
    /// `+0x898`.
    pub clear: bool,
    /// `+0x89C`.
    pub purge_timer: f32,
    /// `+0x8A0`.
    pub purge_count: i32,
    /// `+0x8A4`.
    pub low_timer: f32,
    /// `DAT_01DC5560` / `DAT_01DC5568`. *unresolved*: their readers were
    /// not traced (the manager's tick only writes them).
    pub limits: (u32, u32),
}

impl Default for DebrisBudget {
    fn default() -> Self {
        DebrisBudget { clear: false, purge_timer: 0.0, purge_count: 1, low_timer: -1.0, limits: (LIMIT_NORMAL, LIMIT_NORMAL) }
    }
}

impl DebrisBudget {
    /// Original: 0x0093DB80 (the clear request)
    pub fn request_clear(&mut self) {
        self.clear = true;
    }

    /// Original: 0x0093DC20 (the purge request)
    pub fn request_purge(&mut self, n: i32, flags_060: u32) {
        if flags_060 & NO_PURGE != 0 {
            return;
        }
        self.purge_timer = 1.0;
        if self.purge_count < n {
            self.purge_count = n;
        }
    }

    /// Original: 0x0093DC50 (the low-limit request)
    pub fn request_low(&mut self) {
        self.low_timer = LOW_FRAMES;
        self.limits = (LIMIT_LOW, LIMIT_LOW);
    }

    /// Original: 0x00943660 (the manager update's own request, before the
    /// tick and the 12 slots `0x00943400`)
    pub fn update_request(&mut self, flags_090: u32, flags_060: u32) {
        if flags_090 & PURGE_ALWAYS != 0 {
            self.request_purge(1, flags_060);
        }
    }

    /// Original: 0x0093DA10 (the manager's tick). `pending` =
    /// `DAT_01DC555C` + `DAT_01DC5564`; `rate` = the world rate. Returns
    /// how many times `0x00C1C650()`'s vtable `+0x28` is called this frame
    /// (*unresolved* callee: the caller decides what that purge does).
    pub fn tick(&mut self, pending: i32, rate: f32) -> i32 {
        if self.clear && pending < 1 {
            self.clear = false;
        }
        let mut calls = 0;
        if self.purge_timer > 0.0 {
            calls = self.purge_count.max(0);
            self.purge_timer -= rate;
            if self.purge_timer < 0.0 {
                self.purge_timer = 0.0;
                self.purge_count = 1;
            }
        }
        if self.low_timer > 0.0 {
            self.low_timer -= 1.0;
            if self.low_timer <= 0.0 {
                self.low_timer = -1.0;
                self.limits = (LIMIT_NORMAL, LIMIT_NORMAL);
            }
        }
        calls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_waits_for_pending() {
        let mut b = DebrisBudget::default();
        b.request_clear();
        b.tick(2, 1.0);
        assert!(b.clear);
        b.tick(0, 1.0);
        assert!(!b.clear);
    }

    #[test]
    fn purge_runs_then_resets() {
        let mut b = DebrisBudget::default();
        b.request_purge(3, NO_PURGE);
        assert_eq!(b.purge_timer, 0.0);
        b.request_purge(3, 0);
        b.request_purge(2, 0);
        assert_eq!((b.purge_timer, b.purge_count), (1.0, 3));
        assert_eq!(b.tick(0, 0.5), 3);
        assert_eq!(b.tick(0, 0.5), 3);
        // At exactly 0 it still runs next frame (the test is `> 0`).
        assert_eq!(b.purge_timer, 0.0);
        assert_eq!(b.tick(0, 0.5), 0);
        b.purge_timer = 0.25;
        assert_eq!(b.tick(0, 0.5), 3);
        assert_eq!((b.purge_timer, b.purge_count), (0.0, 1));
        b.update_request(PURGE_ALWAYS, 0);
        assert_eq!((b.purge_timer, b.purge_count), (1.0, 1));
    }

    #[test]
    fn low_limits_for_five_frames() {
        let mut b = DebrisBudget::default();
        b.request_low();
        for _ in 0..4 {
            b.tick(0, 1.0);
            assert_eq!(b.limits, (LIMIT_LOW, LIMIT_LOW));
        }
        b.tick(0, 1.0);
        assert_eq!((b.low_timer, b.limits), (-1.0, (LIMIT_NORMAL, LIMIT_NORMAL)));
    }
}
