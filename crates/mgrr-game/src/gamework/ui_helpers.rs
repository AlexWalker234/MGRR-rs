//! Small game work UI helpers (`0x00CAC330`..`0x00CAE0A0`): screen-space
//! scale, input checks and the panel close. The engine queries (window
//! size, pad state, system metrics) are the caller's; the ports take
//! their results.

/// `1 / 1280`: the UI's virtual width.
pub const UI_SCALE_X: f32 = 0.00078125;
/// `1 / 720`: the UI's virtual height.
pub const UI_SCALE_Y: f32 = 0.0013888889;

/// Maps a menu mode: 0 stays 0, 2..6 become 3..7, the rest 1.
///
/// Original: 0x00CAD030
pub fn map_mode(mode: u32) -> u32 {
    match mode {
        0 => 0,
        2..=6 => mode + 1,
        _ => 1,
    }
}

/// The window width in UI units (`width` is `0x00F98A90`'s).
///
/// Original: 0x00CAD4B0 (the size query is the caller's)
pub fn ui_width(width: i32) -> f32 {
    width as f32 * UI_SCALE_X
}

/// The window height in UI units (`height` is `0x00F98AA0`'s).
///
/// Original: 0x00CAD4D0 (the size query is the caller's)
pub fn ui_height(height: i32) -> f32 {
    height as f32 * UI_SCALE_Y
}

/// The window state these conversions read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorSpace {
    /// `0x00DF8520`: nonzero when windowed.
    pub windowed: bool,
    /// `DAT_01B7B7A8` / `DAT_01B7B7AC`: the cursor.
    pub cursor_x: f32,
    pub cursor_y: f32,
    /// `GetSystemMetrics(0)` / `(1)`: the screen size.
    pub screen_w: i32,
    pub screen_h: i32,
    /// `0x00F98A90` / `0x00F98AA0`: the window size.
    pub window_w: i32,
    pub window_h: i32,
    /// Word `+0x58` of the display settings copy at `0x01F20668`: the
    /// margin around the picture in full screen (x).
    pub margin: f32,
    /// Word `+0x5C` of the same copy: the margin `0x00CAD560` uses (y).
    pub margin_y: f32,
}

impl CursorSpace {
    /// The cursor x in UI units.
    ///
    /// Original: 0x00CAD4F0 (the window queries are the caller's)
    pub fn ui_x(&self) -> f32 {
        if !self.windowed {
            (self.cursor_x - self.margin) / ((self.screen_w as f32 - 2.0 * self.margin) * UI_SCALE_X)
        } else {
            self.cursor_x / ui_width(self.window_w)
        }
    }

    /// The cursor y in UI units.
    ///
    /// Original: 0x00CAD560 (the window queries are the caller's)
    pub fn ui_y(&self) -> f32 {
        if !self.windowed {
            (self.cursor_y - self.margin_y) / ((self.screen_h as f32 - 2.0 * self.margin_y) * UI_SCALE_Y)
        } else {
            self.cursor_y / ui_height(self.window_h)
        }
    }
}

/// Sets the word at `+0xD50` to 1 with an interlocked exchange and returns
/// what it held (a test-and-set: 0 means this caller took it).
///
/// Original: 0x00CAD2A0
pub fn take_flag_d50(word: &std::sync::atomic::AtomicU32) -> u32 {
    word.swap(1, std::sync::atomic::Ordering::SeqCst)
}

/// True when the menu check (`0x00C1CF50` / `0x00C1CFD0`) passes and the
/// owner's `+0x664` is 5.
///
/// Original: 0x00CAC330 (the menu check is the caller's)
pub fn menu_in_state_5(menu_ok: bool, state_664: i32) -> bool {
    menu_ok && state_664 == 5
}

/// Any input: one of the 0x6B keys at `0x018B5D80` is down (`0x00DD93A0`),
/// one of the 3 masks at `0x018B5D74` meets the pad bits `DAT_01B7B798`,
/// or either of the owner's first two bytes is set.
///
/// Original: 0x00CAC9D0 (the key query is the caller's)
pub fn any_input(keys: &[u32], key_down: impl Fn(u32) -> bool, masks: &[u32; 3], pad: u32, bytes: [u8; 2]) -> bool {
    keys.iter().any(|&k| key_down(k)) || masks.iter().any(|&m| m & pad != 0) || bytes[0] != 0 || bytes[1] != 0
}

/// Whether the pause input may open: never while bit 31 of `DAT_01BEA090`
/// is set; otherwise when `0x00EB4340(DAT_01BE8E4C)` is 0, the owner's
/// `+0xD58` is 0, or bit 30 of `DAT_01BEA060` is set.
///
/// Original: 0x00CAD390 (the engine query is the caller's)
pub fn may_open(flags_090: u32, query: i32, field_d58: i32, flags_060: u32) -> bool {
    flags_090 & 0x8000_0000 == 0 && (query == 0 || field_d58 == 0 || flags_060 & 0x4000_0000 != 0)
}

/// A panel's close fields (`+0x1E8` state, `+0x1F8`, `+0x204`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    pub state: i32,
    pub word_1f8: u32,
    pub word_204: u32,
}

fn close(p: Option<&mut Panel>) {
    if let Some(p) = p {
        if p.state == 1 || p.state == 2 {
            p.state = 3;
            p.word_1f8 = 0;
            p.word_204 = 0;
        }
    }
}

/// Closes the panel at `+8` when it is opening or open.
///
/// Original: 0x00CAE000
pub fn close_first(p: Option<&mut Panel>) {
    close(p)
}

/// Closes the panel at `+0xC` when it is opening or open.
///
/// Original: 0x00CAE0A0
pub fn close_second(p: Option<&mut Panel>) {
    close(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_and_scale() {
        assert_eq!([0, 1, 2, 6, 7].map(map_mode), [0, 1, 3, 7, 1]);
        assert!((ui_width(1280) - 1.0).abs() < 1e-6);
        assert!((ui_height(720) - 1.0).abs() < 1e-6);
        let c = CursorSpace { windowed: false, cursor_x: 1060.0, screen_w: 2120, margin: 100.0, ..Default::default() };
        assert!((c.ui_x() - 640.0).abs() < 1e-3);
        // 0x00CAD560: full screen uses the second margin word (+0x5C).
        let f = CursorSpace { windowed: false, cursor_y: 410.0, screen_h: 820, margin: 999.0, margin_y: 50.0, ..Default::default() };
        assert!((f.ui_y() - 360.0 / 720.0 * 720.0).abs() < 1e-3);
        let w = std::sync::atomic::AtomicU32::new(0);
        assert_eq!(take_flag_d50(&w), 0);
        assert_eq!(take_flag_d50(&w), 1);
        let c = CursorSpace { windowed: true, cursor_y: 360.0, window_h: 720, ..Default::default() };
        assert!((c.ui_y() - 360.0).abs() < 1e-3);
    }

    #[test]
    fn checks() {
        assert!(menu_in_state_5(true, 5) && !menu_in_state_5(false, 5));
        assert!(any_input(&[1, 2], |k| k == 2, &[0; 3], 0, [0, 0]));
        assert!(any_input(&[], |_| false, &[0, 4, 0], 4, [0, 0]));
        assert!(any_input(&[], |_| false, &[0; 3], 0, [0, 1]));
        assert!(!any_input(&[], |_| false, &[0; 3], 0, [0, 0]));
        assert!(!may_open(0x8000_0000, 0, 0, 0));
        assert!(may_open(0, 1, 0, 0));
        assert!(!may_open(0, 1, 1, 0));
        assert!(may_open(0, 1, 1, 0x4000_0000));
        let mut p = Panel { state: 2, word_1f8: 5, word_204: 6 };
        close_first(Some(&mut p));
        assert_eq!(p, Panel { state: 3, word_1f8: 0, word_204: 0 });
        let mut q = Panel { state: 4, word_1f8: 5, word_204: 6 };
        close_second(Some(&mut q));
        assert_eq!(q.state, 4);
    }
}
