//! `DashStatePl0010_execute` (`0x00BDD4E0`) in the exe's form: the gear-up count, the
//! release timer, the lean, the post-slash timer and the X slashes on layers 3..5. The
//! controller's `Act::NinjaRun` (`controller/tick.rs`) runs these each frame; the deflect
//! machine (`0x00B7D1B0`), the flick quick turn (`controller/jump.rs`) and the start's
//! vault search (`controller/avoid_vault.rs`) are its own ports of the same calls.

use super::raiden_body_states::{DashWork, RUN_16_DELAY};

/// `0x00BDD4E0`: the held run counts `+0x44` to 100 frames for the next gear.
pub const GEAR_UP_AFTER: f32 = 1.666_666_6;
/// `0x00BDD4E0`: the gear-up's wait `+0x48` (1 s) and the post-slash timer `+0x90`
/// (2 s).
pub const GEAR_UP_WAIT: f32 = 1.0;
pub const POST_SLASH: f32 = 2.0;
/// `0x00BDD4E0`: `+0xB4` counts the held run by 1/60 a frame; past 1 the release
/// latch (`+0x98` / `+0xB0`) clears.
pub const HELD_STEP: f32 = 1.0 / 60.0;
/// The slash units on layer 4, the helper on 3 (`0x00AA4080`).
pub const SLASH_A: u32 = 0x29A;
pub const SLASH_B: u32 = 0x29B;

/// Original: 0x00BDD4E0 (the gear-up) -- with `**(+0x5070)` 0 (`head_free`), `+0x50`,
/// the run button and the stick: `+0x48` running down to 0 (clamped), else under gear
/// 3 `+0x44` += dt and at 100 frames the next gear, `+0x48` = 1, `+0x50` / `+0x44`
/// cleared. True on the gear-up (the caller plays `0x3D` / `0x3E` by the foot phase
/// with EST 9 and 8).
pub fn gear_up(w: &mut DashWork, head_free: bool, run: bool, dt: f32) -> bool {
    if !(head_free && w.f50 && run) {
        return false;
    }
    if w.f48 <= 0.0 {
        if w.f4c < 3 {
            w.f44 += dt;
            if GEAR_UP_AFTER <= w.f44 {
                w.f4c += 1;
                w.f48 = GEAR_UP_WAIT;
                w.f50 = false;
                w.f44 = 0.0;
                return true;
            }
        }
    } else {
        w.f48 = (w.f48 - dt).max(0.0);
    }
    false
}

/// The release words of `DashStatePl0010` (`+0x38`, `+0x98`, `+0xB0`, `+0xB4`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DashRelease {
    pub f38: f32,
    pub f98: bool,
    pub fb0: bool,
    pub fb4: f32,
}

/// Original: 0x00BDD4E0 (the release) -- the run off: `+0x38` = 1/6 s when it is out,
/// `+0xB4` = 0; held: `+0x38` = 0, `+0xB4` += 1/60 (past 1 the latch clears). With
/// `+0x38`, `+0x98` or `+0xB0`: `+0xB0` = 1, `+0x38` −= dt, and at or under 0 (or
/// `hip`: the activity's `+0x4254` within the proxy's height) `0x00BB8D00(0x19, 0, 1)`:
/// true then; it asks for Idle (0x11) only with the run off (the Dash is this state).
pub fn release(r: &mut DashRelease, run: bool, dt: f32, hip: bool) -> bool {
    if !run {
        if r.f38 <= 0.0 {
            r.f38 = RUN_16_DELAY;
        }
        r.fb4 = 0.0;
    } else {
        r.f38 = 0.0;
        r.fb4 += HELD_STEP;
    }
    if r.fb4 > 1.0 {
        r.f98 = false;
        r.fb0 = false;
    }
    if 0.0 < r.f38 || r.f98 || r.fb0 {
        r.fb0 = true;
        r.f38 -= dt;
        return r.f38 <= 0.0 || hip;
    }
    false
}

/// Original: 0x00BDD4E0 (the lean) -- the remaining turn `+0x9F0` in degrees less
/// `kThresholdAngleOfRotation` outside ±it, clamped to ±`+0x54`, eased 0.2 × the time
/// rate `+0x910` from `+0x58`: the blend parameter of layer 0 (`0x00A947E0`).
pub fn lean(remaining_deg: f32, threshold: f32, range: f32, prev: f32, rate: f32) -> f32 {
    let mut a = remaining_deg;
    if a < threshold {
        if a <= -threshold {
            a += threshold;
        }
    } else {
        a -= threshold;
    }
    let a = a.clamp(-range, range);
    (a - prev) * 0.2 * rate + prev
}

/// Original: 0x00BDD4E0 (the post-slash timer) -- `+0x90` runs down unless the deflect
/// state `+0x1078` is 5; at 0 it goes to −1 and the blade sheathes; the deflect's end
/// `+0x2C00` sheathes at once. True: sheathe (`0x00BA9BF0(0)` unless `0x00BA9990`).
pub fn post_slash(f90: &mut f32, deflect5: bool, dt: f32, f2c00: bool) -> bool {
    let mut sheathe = false;
    if !deflect5 && 0.0 < *f90 {
        *f90 -= dt;
        if *f90 <= 0.0 {
            *f90 = -1.0;
            sheathe = true;
        }
    }
    if f2c00 {
        *f90 = -1.0;
        sheathe = true;
    }
    sheathe
}

/// Original: 0x00BDD4E0 (the slash press) -- the X bit of `+0xCFC`, not in the start
/// units `0x36` / `0x37`, not in manager mode 5 with `+0x1400`, not under
/// `DAT_01BEA094 & 0x80` (phase p740 only, `0x00D68EE0`), not while the event
/// (kind 2, id 0x444, phase 0: `0x00E678D0(2, 0x444, -1)`) plays (`0x00E7A6E0`).
pub fn slash_press(x_bit: bool, starting: bool, mode5_1400: bool, f094_80: bool, q444: bool) -> bool {
    x_bit && !starting && !mode5_1400 && !f094_80 && !q444
}

/// The slash part's inputs: the press, the slash units ended this frame
/// (`0x00A94DB0`), playing (`0x00A9F760`), the flag window `0x00A8C760(1)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlashIn {
    pub press: bool,
    pub a_ended: bool,
    pub b_ended: bool,
    pub a_plays: bool,
    pub b_plays: bool,
    pub window: bool,
}

/// What the slash part does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlashStep {
    /// Nothing; [`SlashStep::SheatheCheck`] tests the sheathe units `0x482` / `0x483`
    /// for their end (then `+0xB74` = 1, layers 2..5 off).
    SheatheCheck,
    /// A slash ended with no press: the blade stays drawn, `+0x90` = 2 s, layers 4 / 5
    /// fade.
    Timer,
    /// `unit` on layer 4 (blend 4 frames), `0x4D` on 5 and the hips (`0x00BA9A40`),
    /// with `helper`: `0x146` on layer 3 (blend 0); `+0x90` −1, the blade drawn, the
    /// sheathe stopped (`+0x78` 0).
    Slash { unit: u32, helper: bool },
}

/// Original: 0x00BDD4E0 (the slashes) -- an ended `0x29A` takes `0x29B` next (an
/// ended `0x29B` takes `0x29A`) on a press, else the timer; with neither ended a press
/// starts `0x29A` (helper) when it is not playing and the window is open or `0x29B`
/// is not playing, `0x29B` (helper) in the window of a playing `0x29A`; both playing
/// or no press: the sheathe check.
pub fn slash_step(i: SlashIn) -> SlashStep {
    if i.a_ended {
        return if i.press { SlashStep::Slash { unit: SLASH_B, helper: false } } else { SlashStep::Timer };
    }
    if i.b_ended {
        return if i.press { SlashStep::Slash { unit: SLASH_A, helper: false } } else { SlashStep::Timer };
    }
    if !i.press {
        return SlashStep::SheatheCheck;
    }
    if !i.a_plays {
        if i.window || !i.b_plays {
            return SlashStep::Slash { unit: SLASH_A, helper: true };
        }
        return SlashStep::SheatheCheck;
    }
    if i.b_plays {
        return SlashStep::SheatheCheck;
    }
    if i.window {
        return SlashStep::Slash { unit: SLASH_B, helper: true };
    }
    SlashStep::SheatheCheck
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_up_counts_and_waits() {
        let mut w = DashWork { f4c: 2, f50: true, ..Default::default() };
        let dt = 1.0 / 60.0;
        let mut n = 0;
        while !gear_up(&mut w, true, true, dt) {
            n += 1;
            assert!(n < 200);
        }
        assert_eq!((w.f4c, w.f48, w.f50, w.f44), (3, 1.0, false, 0.0));
        assert!((99..=100).contains(&n));
        // +0x50 off: nothing counts.
        assert!(!gear_up(&mut w, true, true, dt));
        assert_eq!(w.f48, 1.0);
        w.f50 = true;
        gear_up(&mut w, true, true, 0.5);
        assert_eq!(w.f48, 0.5);
        w.f48 = 0.0;
        for _ in 0..200 {
            assert!(!gear_up(&mut w, true, true, dt));
        }
    }

    #[test]
    fn release_after_ten_frames_and_latch() {
        let mut r = DashRelease::default();
        let dt = 1.0 / 60.0;
        assert!(!release(&mut r, true, dt, false));
        let mut frames = 0;
        while !release(&mut r, false, dt, false) {
            frames += 1;
            assert!(frames < 30);
        }
        assert!((9..=10).contains(&frames));
        // Re-held within 1 s: the latch calls each frame (a Dash request, no-op).
        assert!(release(&mut r, true, dt, false));
        for _ in 0..61 {
            release(&mut r, true, dt, false);
        }
        assert!(!r.fb0);
        assert!(!release(&mut r, true, dt, false));
    }

    #[test]
    fn lean_threshold_clamp_ease() {
        assert_eq!(lean(10.0, 5.0, 60.0, 0.0, 1.0), 1.0);
        assert_eq!(lean(-3.0, 5.0, 60.0, 0.0, 1.0), -0.6);
        assert_eq!(lean(200.0, 5.0, 60.0, 0.0, 1.0), 12.0);
    }

    #[test]
    fn post_slash_timer() {
        let mut t = 0.05;
        assert!(!post_slash(&mut t, true, 0.1, false));
        assert!(post_slash(&mut t, false, 0.1, false));
        assert_eq!(t, -1.0);
        assert!(!post_slash(&mut t, false, 0.1, false));
        assert!(post_slash(&mut t, false, 0.1, true));
    }

    #[test]
    fn slash_alternation() {
        let p = SlashIn { press: true, ..Default::default() };
        assert_eq!(slash_step(p), SlashStep::Slash { unit: SLASH_A, helper: true });
        assert_eq!(slash_step(SlashIn { a_plays: true, ..p }), SlashStep::SheatheCheck);
        assert_eq!(slash_step(SlashIn { a_plays: true, window: true, ..p }), SlashStep::Slash { unit: SLASH_B, helper: true });
        assert_eq!(slash_step(SlashIn { b_plays: true, ..p }), SlashStep::SheatheCheck);
        assert_eq!(slash_step(SlashIn { b_plays: true, window: true, ..p }), SlashStep::Slash { unit: SLASH_A, helper: true });
        assert_eq!(slash_step(SlashIn { a_ended: true, ..p }), SlashStep::Slash { unit: SLASH_B, helper: false });
        assert_eq!(slash_step(SlashIn { b_ended: true, ..Default::default() }), SlashStep::Timer);
        assert_eq!(slash_step(SlashIn::default()), SlashStep::SheatheCheck);
        assert!(!slash_press(true, true, false, false, false));
        assert!(slash_press(true, false, false, false, false));
    }
}
