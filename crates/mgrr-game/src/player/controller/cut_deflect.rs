//! The Blade Mode slash's deflect window (`Pl0000` slot 245, `0x00BC44D0`,
//! from the pre-update `0x00BF2740`).
//!
//! Each slash enter (`ZangekiTate` `0x00BE5280`, `ZangekiYoko` `0x00BE5C40`,
//! `ZangekiCut` `0x00BE1500`) sets the timer `+0x2C04` to 10 frames
//! (`DAT_0163B618`). The window (`+0x2C08`) opens on the first frame the
//! timer is above 0 (Raiden's hit volumes of set 3 on, `0x00A93910(3)`)
//! and closes on the first frame it is below 0 (set 3 off,
//! `0x00A938C0(3)`); while open the timer runs down by the frame step
//! `+0x910` (only while above 0: a timer that lands on exactly 0 keeps the
//! window open until the next slash). While open, every hit record set 3
//! gathered (`0x00ABAEC0`, records `+0x2BE0`, `0x150` bytes each) whose
//! kind is not 0, 1, 2, `0x1B0` or `0x147` is answered to its attacker
//! with the result word `0x2000` (`vtable +0x198`). Nothing of it with
//! `DAT_01BEA060 & 0x2000000` (the event lock).
//!
//! In the port the rifle rounds (`enemy::gun`) read the window; the set-3
//! volumes' shapes (Raiden's hit data) are not ported.
//!
//! The answer goes through Raiden's `+0x198` (`0x00A8CDE0`) to the
//! attacker's `+0x1A4` (and its owner's). For the R-00 melee classes it
//! changes nothing: `Em0010` `0x00B45DC0` only clears its `+0xDD4` bit
//! `0x8000` (and `0x2000` for ids `0x20150` / `0x20152`); every reaction
//! there, in `Em0030` `0x00B6B850`, `Em0200` `0x00AE9670` and `Em020a`
//! `0x00547CB0` tests the word's low bits 1 / 2 / 4 / 8 only; `Em0020`
//! (`0x00431AE0`, in R-00's phases `0xA00..0xAFF` `0x00422E80`) returns
//! without bits 2 / 4 / 8. The pool round (`0x00AD1CE0`) is deflected by
//! it (`enemy::gun`).

use super::*;

/// `DAT_0163B618`: the window's length, frames.
pub const CUT_DEFLECT_FRAMES: f32 = 10.0;
/// `0x00BC4200`: the free-run deflect window, frames.
pub const FREE_RUN_WINDOW: f32 = 3.0;

impl Controller {
    /// The slash enters' `+0x2C04` = 10.
    /// Original: 0x00BE5280, 0x00BE5C40, 0x00BE1500 (the deflect timer part)
    pub(super) fn arm_cut_deflect(&mut self) {
        self.cut_deflect = CUT_DEFLECT_FRAMES;
    }

    /// One frame of the window (`frames` = `+0x910`).
    /// Original: 0x00BC44D0 (Pl0000_cutDeflectWindow)
    pub(super) fn cut_deflect_tick(&mut self, frames: f32) {
        (self.cut_deflect, self.cut_deflect_on) = cut_deflect_step(self.cut_deflect, self.cut_deflect_on, frames);
    }

    /// `0x00BC4200`'s window `+0x2BD0`: counted down by the frame step
    /// while above 0, then 3 while Raiden is in the free-run mode (action
    /// `0x47`, `vtable +0x330` `0x00B7E1F0`; the port's `Act::NinjaRun`).
    /// Not with `DAT_01BEA060 & 0x2000000` (the event lock: not modelled).
    /// Original: 0x00BC4200 (the window part)
    pub(super) fn free_run_window_tick(&mut self, frames: f32) {
        if self.free_run_window > 0.0 {
            self.free_run_window -= frames;
        }
        if self.act == Act::NinjaRun {
            self.free_run_window = FREE_RUN_WINDOW;
        }
    }

    /// The free-run deflect takes the hit records (`+0x2BD0` > 0): the
    /// attacker is answered with the word 2 (`vtable +0x198`).
    pub fn free_run_deflect_open(&self) -> bool {
        self.free_run_window > 0.0
    }

    /// The window is open (`+0x2C08`): attacks touching Raiden are
    /// answered with `0x2000` (deflected).
    pub fn cut_deflect_open(&self) -> bool {
        self.cut_deflect_on
    }
}

/// `0x00BC44D0`'s timer and flag.
pub fn cut_deflect_step(mut timer: f32, mut on: bool, frames: f32) -> (f32, bool) {
    if !on {
        if timer > 0.0 {
            on = true;
        }
    } else if timer < 0.0 {
        on = false;
    }
    if on && timer > 0.0 {
        timer -= frames;
    }
    (timer, on)
}

/// The record kinds the window lets through (`0x00BC44D0`).
pub fn cut_deflects_kind(kind: u32) -> bool {
    !matches!(kind, 0 | 1 | 2 | 0x1B0 | 0x147)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_ten_frames() {
        let (mut t, mut on) = (CUT_DEFLECT_FRAMES, false);
        let mut open = 0;
        for _ in 0..30 {
            (t, on) = cut_deflect_step(t, on, 1.5);
            if on {
                open += 1;
            }
        }
        // 10 → 8.5 .. 1.0 → -0.5 (7 frames down), closed on the 8th.
        assert_eq!(open, 7);
        assert!(!on);
        assert!(!cut_deflects_kind(0x147) && cut_deflects_kind(0x10));
    }
}
