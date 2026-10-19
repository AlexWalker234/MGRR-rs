//! Raiden's per-frame weapon model fades (`0x00BE9130`): the main and the
//! second weapon model (both of class `DAT_01BE9DBC`) fade in by 0.125 a
//! frame while their button is held and out by 0.2 otherwise, and the weapon
//! slots 5 and 6 are re-attached when their wanted model changed.
//!
//! The glow calls are the [`GlowSwitch`](super::thrown_weapon::GlowSwitch)
//! ones: `0x00BDC060` (off) while fading in, `0x00BDBFD0` (on) while fading
//! out, as the exe calls them.

/// Fade-in per frame while the button is held.
pub const FADE_IN: f32 = 0.125;
/// Fade-out per frame.
pub const FADE_OUT: f32 = 0.2;
/// Below this alpha the model is not shown again (vt+0x1C needs ≥ 0.01).
pub const SHOW_MIN: f32 = 0.01;
/// The button ids `0x00A8C760` reads: the main weapon and the second model.
pub const BUTTON_MAIN: u32 = 0x13;
pub const BUTTON_SECOND: u32 = 0x14;
/// The button that hides the custom weapon in manager mode 3.
pub const BUTTON_HIDE_CUSTOM: u32 = 0x28;
/// `DAT_01BEA060` bits that hide the custom weapon in manager mode 3.
pub const CUSTOM_HIDE_060: u32 = 0x200_0000 | 0x4000_0000 | 0x800_0000 | 0x2000_0000 | 0x400;

/// What a model is told this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModelUpdate {
    /// Every part's alpha (`+0x1C` of each 0x70-byte part).
    pub alpha: Option<f32>,
    /// `Some(true)`: glow off (`0x00BDC060`); `Some(false)`: glow on (`0x00BDBFD0`).
    pub glow_off: Option<bool>,
    /// vt+0x20 (hide) / vt+0x1C (show).
    pub hide: bool,
    pub show: bool,
}

/// The fields `0x00BE9130` reads and writes (dword indices of Pl0000).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FadeState {
    /// `[0x508]` / `[0x509]`: slot 5's attached / wanted model.
    pub slot5: i32,
    pub slot5_want: i32,
    /// `[0x503]` / `[0x502]`: slot 6's attached / wanted model.
    pub slot6: i32,
    pub slot6_want: i32,
    /// `[0x50A]`: the main weapon's alpha; `[0x507]`: the second model's.
    pub alpha_main: f32,
    pub alpha_second: f32,
    /// `[0x9B5]`: the mode-2 hold latch; `[0x2DD]`: set when it latches.
    pub hold_9b5: u32,
    pub f2dd: u32,
}

/// The frame's inputs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FadeInput {
    /// The player manager's vt+0x68.
    pub manager_mode: i32,
    /// The weapon models exist (and are of class `DAT_01BE9DBC`).
    pub main_model: bool,
    pub second_model: bool,
    /// Buttons 0x13, 0x14, 0x28 (`0x00A8C760`).
    pub button_main: bool,
    pub button_second: bool,
    pub button_hide_custom: bool,
    /// `DAT_01BEA060`.
    pub flags_060: u32,
    /// `[0x9B6]`.
    pub f9b6: u32,
    /// Pl0000 vt+0x330 non-zero (mode 2 drops the hold latch).
    pub vt330: bool,
}

/// What the caller performs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FadeCalls {
    /// Slot 5 re-attached (`0x00A9E060(5)`, `0x00A8C5F0(5, .., [0x508], -1)`).
    pub attach5: Option<i32>,
    /// Slot 6 re-attached (`0x00A9E060(6)`, `0x00A8C5F0(6, .., [0x503], 0)`,
    /// `0x00B887D0`).
    pub attach6: Option<i32>,
    pub main: ModelUpdate,
    pub second: ModelUpdate,
}

fn fade_in(a: f32) -> f32 {
    let a = a + FADE_IN;
    if a >= 1.0 { 1.0 } else { a }
}

fn fade_out(a: f32) -> f32 {
    let a = a - FADE_OUT;
    if a <= 0.0 { 0.0 } else { a }
}

fn apply(alpha: f32, glow_off: bool) -> ModelUpdate {
    ModelUpdate { alpha: Some(alpha), glow_off: Some(glow_off), hide: alpha == 0.0, show: alpha >= SHOW_MIN }
}

/// Original: 0x00BE9130 (Raiden: weapon model fades) -- one frame.
pub fn update(s: &mut FadeState, i: &FadeInput) -> FadeCalls {
    let mut c = FadeCalls::default();
    if s.slot5_want != s.slot5 {
        s.slot5 = s.slot5_want;
        c.attach5 = Some(s.slot5);
    }
    if i.manager_mode == 3 {
        if i.main_model {
            let shown = !i.button_hide_custom && i.flags_060 & CUSTOM_HIDE_060 == 0 && i.f9b6 == 0;
            let a = if shown { 1.0 } else { 0.0 };
            c.main = ModelUpdate { alpha: Some(a), glow_off: None, hide: !shown, show: shown };
        }
    } else {
        // Mode 2 holds the alpha while the latch [0x9B5] is set.
        let mut fade_down = true;
        if i.manager_mode == 2 {
            if i.vt330 {
                s.hold_9b5 = 0;
            }
            if i.button_main {
                s.hold_9b5 = 1;
                s.f2dd = 1;
                s.alpha_main = fade_in(s.alpha_main);
            }
            fade_down = s.hold_9b5 == 0;
            if !fade_down && i.main_model {
                c.main = apply(s.alpha_main, true);
                c.main.glow_off = i.button_main.then_some(true);
            }
        } else if i.button_main {
            s.alpha_main = fade_in(s.alpha_main);
            fade_down = false;
            if i.main_model {
                c.main = apply(s.alpha_main, true);
            }
        }
        if fade_down {
            s.alpha_main = fade_out(s.alpha_main);
            if i.main_model {
                c.main = apply(s.alpha_main, false);
            }
        }
    }
    if s.slot6_want != s.slot6 {
        s.slot6 = s.slot6_want;
        c.attach6 = Some(s.slot6);
    }
    s.alpha_second = if i.button_second { fade_in(s.alpha_second) } else { fade_out(s.alpha_second) };
    if i.second_model {
        c.second = apply(s.alpha_second, i.button_second);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_steps_and_clamps() {
        let mut s = FadeState::default();
        let i = FadeInput { main_model: true, second_model: true, button_main: true, button_second: true, ..Default::default() };
        let c = update(&mut s, &i);
        assert_eq!((s.alpha_main, s.alpha_second), (0.125, 0.125));
        assert_eq!(c.main, ModelUpdate { alpha: Some(0.125), glow_off: Some(true), hide: false, show: true });
        for _ in 0..10 {
            update(&mut s, &i);
        }
        assert_eq!((s.alpha_main, s.alpha_second), (1.0, 1.0));
        let off = FadeInput { main_model: true, second_model: true, ..Default::default() };
        let c = update(&mut s, &off);
        assert!((s.alpha_main - 0.8).abs() < 1e-6);
        assert_eq!(c.second.glow_off, Some(false));
        for _ in 0..5 {
            update(&mut s, &off);
        }
        let c = update(&mut s, &off);
        assert_eq!(s.alpha_main, 0.0);
        assert!(c.main.hide && !c.main.show);
        // 0.005 is neither hidden (≠ 0) nor shown (< 0.01).
        assert_eq!(apply(0.005, false), ModelUpdate { alpha: Some(0.005), glow_off: Some(false), hide: false, show: false });
        assert!(apply(SHOW_MIN, false).show);
    }

    #[test]
    fn mode2_latch_and_mode3() {
        let mut s = FadeState::default();
        let press = FadeInput { manager_mode: 2, main_model: true, button_main: true, ..Default::default() };
        update(&mut s, &press);
        assert_eq!((s.hold_9b5, s.f2dd, s.alpha_main), (1, 1, 0.125));
        // Released: the latch keeps the alpha.
        let held = FadeInput { manager_mode: 2, main_model: true, ..Default::default() };
        let c = update(&mut s, &held);
        assert_eq!(s.alpha_main, 0.125);
        assert_eq!(c.main.glow_off, None);
        let drop = FadeInput { vt330: true, ..held };
        update(&mut s, &drop);
        assert_eq!(s.alpha_main, 0.0);

        let m3 = FadeInput { manager_mode: 3, main_model: true, ..Default::default() };
        assert_eq!(update(&mut s, &m3).main, ModelUpdate { alpha: Some(1.0), glow_off: None, hide: false, show: true });
        let c = update(&mut s, &FadeInput { flags_060: 0x400, ..m3 });
        assert!(c.main.hide && c.main.alpha == Some(0.0));
        assert!(update(&mut s, &FadeInput { button_hide_custom: true, ..m3 }).main.hide);
    }

    #[test]
    fn slots_reattach_on_change() {
        let mut s = FadeState { slot5_want: 0x701, slot6_want: 3, ..Default::default() };
        let c = update(&mut s, &FadeInput::default());
        assert_eq!((c.attach5, c.attach6), (Some(0x701), Some(3)));
        let c = update(&mut s, &FadeInput::default());
        assert_eq!((c.attach5, c.attach6), (None, None));
    }
}
