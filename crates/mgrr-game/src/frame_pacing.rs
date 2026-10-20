//! Frame pacing of the D3D9 device wrapper (`0x00F98000`, `0x00F98070`,
//! `0x00F98AD0`) and the wrapper's empty / constant hooks in
//! `0x00F95E50`..`0x00F98F20` (functions.md engine pass).
//!
//! The exe counts time in *ticks* of 1/3 ms: `0x00DF8110` stores
//! `1000 / QPF` as an f32 (`DAT_01DD4F14`, ms per counter step, the 1000 is
//! the double `DAT_016C5358`), and `0x00F98000` multiplies the counter (since
//! start-up, `0x00DF8230`) by it and by the double `DAT_016B6980` = 3.0. The
//! frame interval `DAT_01F206EC` is 1/60 s (or 1/30 s in mode 1) in the same
//! ticks: 50 / 100. At frame end (`0x00F98070`) the wrapper presents, then
//! sleeps `remaining / 3` ms (ticks to ms) until the interval has passed
//! since the previous frame end.
//!
//! DEVIATION: the port's frame loop is Bevy's (`Time::<Fixed>` at
//! `GameClock::HZ` drives the logic, wgpu's present mode the display), so this
//! pacer is not wired into the app; it is the exe's logic, kept for an
//! optional cap and for tests.

#![allow(dead_code)]

/// `DAT_016C5358`: milliseconds per second (the double 1000.0).
pub const MS_PER_SECOND: f64 = 1000.0;
/// `DAT_016B6980`: ticks per millisecond (the double 3.0).
pub const TICKS_PER_MS: f64 = 3.0;

/// The x87 store with the rounding control forced to chop (`OR 0xC00`):
/// truncation toward zero, low 32 bits kept.
fn chop(v: f64) -> u32 {
    (v as i64) as u32
}

/// `0x00DF8110`: ms per counter step as the f32 the exe keeps.
pub fn ms_per_count(qpf: u64) -> f32 {
    ((1.0 / qpf as f64) * MS_PER_SECOND) as f32
}

/// Original: 0x00F98000 (current time in ticks). `counts` is the
/// performance counter since start-up (`0x00DF8230`), `ms_per_count` the
/// f32 from [`ms_per_count`] (`0x00DF8260`).
pub fn ticks(counts: u64, ms_per_count: f32) -> u32 {
    chop(ms_per_count as f64 * counts as f64 * TICKS_PER_MS)
}

/// Original: 0x00F98AD0 (frame interval). Mode 1 is 1/30 s, any other mode
/// 1/60 s, converted to ticks (the f32 constant times the two doubles).
pub fn interval_ticks(mode: i32) -> u32 {
    let secs: f32 = if mode == 1 { 0.033_333_335 } else { 0.016_666_668 };
    chop(secs as f64 * MS_PER_SECOND * TICKS_PER_MS)
}

/// The device side the pacer drives.
pub trait PaceClock {
    /// `0x00F97F90` (`Present`).
    fn present(&mut self);
    /// `0x00F98000`.
    fn now_ticks(&mut self) -> u32;
    /// `Sleep(ms)`.
    fn sleep_ms(&mut self, ms: u32);
}

/// The pacer globals of the device wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePacer {
    /// `DAT_01F206D0`: the mode given to `0x00F98AD0`.
    pub mode: i32,
    /// `DAT_01F206EC`: frame interval in ticks.
    pub interval: u32,
    /// `DAT_01F206F0`: tick count at the previous frame end.
    pub last: u32,
}

impl Default for FramePacer {
    fn default() -> Self {
        Self { mode: 0, interval: interval_ticks(0), last: 0 }
    }
}

impl FramePacer {
    /// Original: 0x00F98AD0 (set the frame rate mode).
    pub fn set_mode(&mut self, mode: i32) {
        self.mode = mode;
        self.interval = interval_ticks(mode);
    }

    /// Original: 0x00F98070 (frame end). Present, then wait until
    /// `interval` ticks have passed since the previous frame end, sleeping
    /// the remaining ticks / 3 (ms) per try; the elapsed time is unsigned, so
    /// a wrapped counter ends the wait. The new frame start is read again
    /// after the wait.
    pub fn frame_end(&mut self, c: &mut impl PaceClock) {
        c.present();
        let mut elapsed = c.now_ticks().wrapping_sub(self.last);
        while elapsed < self.interval {
            let ms = (self.interval - elapsed) / 3;
            if ms != 0 {
                c.sleep_ms(ms);
            }
            elapsed = c.now_ticks().wrapping_sub(self.last);
        }
        self.last = c.now_ticks();
    }
}

/// The device wrapper globals the constant getters return.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HwGlobals {
    /// `DAT_01F204DC`.
    pub w204dc: u32,
    /// `DAT_01F20580`.
    pub w20580: u32,
    /// `DAT_01F20584`.
    pub w20584: u32,
    /// `DAT_01F206DC`: back-buffer width.
    pub width: u32,
    /// `DAT_01F206E0`: back-buffer height.
    pub height: u32,
}

impl HwGlobals {
    /// Original: 0x00F98A40
    pub fn get_204dc(&self) -> u32 {
        self.w204dc
    }
    /// Original: 0x00F98A70
    pub fn get_20584(&self) -> u32 {
        self.w20584
    }
    /// Original: 0x00F98A80
    pub fn get_20580(&self) -> u32 {
        self.w20580
    }
    /// Original: 0x00F98A90 (back-buffer width).
    pub fn width(&self) -> u32 {
        self.width
    }
    /// Original: 0x00F98AA0 (back-buffer height).
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// The wrapper's hooks with an empty body or a constant result (debug and
/// platform hooks compiled out of the PC build).
pub mod stubs {
    /// Original: 0x00F95E50, 0x00F95E80, 0x00F95E90, 0x00F95EB0,
    /// 0x00F95F40, 0x00F95F60, 0x00F95FA0, 0x00F96060, 0x00F96100,
    /// 0x00F96110, 0x00F961D0, 0x00F96220, 0x00F96230, 0x00F962E0,
    /// 0x00F96550, 0x00F96580, 0x00F98B40, 0x00F98B50, 0x00F98F20 (empty).
    pub fn empty() {}
    /// Original: 0x00F96420, 0x00F96440 (`XOR EAX,EAX`: 0).
    pub fn zero() -> u32 {
        0
    }
    /// Original: 0x00F97DD0, 0x00F98C30, 0x00F98C40, 0x00F98CD0,
    /// 0x00F98E50 (`MOV EAX,1`: 1).
    pub fn one() -> u32 {
        1
    }
    /// Original: 0x00F96E50, 0x00F96F20 (the object's first word).
    pub fn first_word(this: &[u32]) -> u32 {
        this[0]
    }
    /// Original: 0x00F97DE0 (clear a pointer slot).
    pub fn clear_slot<T>(slot: &mut Option<T>) {
        *slot = None;
    }
    /// Original: 0x00F97DF0 (set a pointer slot).
    pub fn set_slot<T>(slot: &mut Option<T>, v: T) {
        *slot = Some(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_are_50_and_100_ticks() {
        assert_eq!(interval_ticks(0), 50);
        assert_eq!(interval_ticks(2), 50);
        assert_eq!(interval_ticks(1), 100);
    }

    #[test]
    fn ticks_are_thirds_of_a_millisecond() {
        let mpc = ms_per_count(10_000_000);
        // One second of a 10 MHz counter: 3000 ticks (f32 rounding may chop one).
        let t = ticks(10_000_000, mpc);
        assert!((2999..=3000).contains(&t), "{t}");
    }

    struct Fake {
        t: u32,
        slept: Vec<u32>,
        presents: u32,
    }
    impl PaceClock for Fake {
        fn present(&mut self) {
            self.presents += 1;
        }
        fn now_ticks(&mut self) -> u32 {
            self.t
        }
        fn sleep_ms(&mut self, ms: u32) {
            self.slept.push(ms);
            self.t += ms * 3;
        }
    }

    #[test]
    fn frame_end_sleeps_remaining_ms() {
        let mut p = FramePacer::default();
        p.last = 1000;
        let mut c = Fake { t: 1020, slept: vec![], presents: 0 };
        p.frame_end(&mut c);
        // 30 ticks left: sleep 10 ms (30 ticks), then done.
        assert_eq!(c.slept, vec![10]);
        assert_eq!(c.presents, 1);
        assert_eq!(p.last, 1050);
    }

    #[test]
    fn frame_end_late_frame_does_not_sleep() {
        let mut p = FramePacer::default();
        p.set_mode(1);
        let mut c = Fake { t: 500, slept: vec![], presents: 0 };
        p.frame_end(&mut c);
        assert!(c.slept.is_empty());
        assert_eq!(p.last, 500);
    }
}
