//! The system message window (`cMessWindow`, layout `core0002`, created by
//! `cMessWindowCtrl::open` `0x009AAC10`): "Exit game?", "Play Tutorial?",
//! the New Game warning, ... with YES / NO, OK or YES / CANCEL.
//!
//! * **Window** (`0x009AA670`): setup (case 0) plays the layout-wide states
//!   of its kind (`0x00999D20`: yes/no 1 + 5, OK 2 + 5, yes/cancel 7 + 5),
//!   shows locator 50, sets the message `CORE_SYS_MES_xx` on nodes 52 / 53
//!   (table `0x0188EC60`) and widens the frame for long text: the widest
//!   line `w` over 360 px scales locator 51 by `(w / 360 − 1) · 0.5 + 1`,
//!   more than three lines by `(lines − 3) · 0.25 + 1` in y; the button bars
//!   (locators 11..19) take the x scale (× 0.99 when wider, except the OK
//!   bar 15) and the buttons (1, 2, 6, 7 left; 3, 4, 8, 9 right) move out
//!   with it. Then the whole layout fades in by 0.1 a frame (case 1), stays
//!   open (2), fades out by 0.1 a frame after a choice (3) and is closed (4).
//! * **Control** (`0x00999FA0`): left / right toggle the cursor
//!   (`0x00999DA0`: state 5, then 1 = YES / 0 = NO, or 7 / 6 for
//!   yes / cancel) with `core_se_sys_cursor`; decide closes with
//!   `core_se_sys_decide_l` on YES, `_decide_s` on NO; cancel first moves the
//!   cursor to NO, then closes as NO with `core_se_sys_cancel`. The result,
//!   once the fade-out is over: 2 = YES, 1 = NO (cursor + 1), −1 = closed
//!   without a choice. The cursor starts on YES except for messages 8 / 10
//!   (overwrite / delete save data).

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use crate::text::{layout_paragraph, TextStyle};
use anyhow::Result;
use mgrr_formats::mcd::label_hash;
use mgrr_formats::uid::UidDraw;
use mgrr_render::ui::UiDrawList;

/// The window's package and layout (`core0002`).
pub const PACKAGE: &str = "core";
const LAYOUT: u32 = 0x02;

/// `CORE_SYS_MES_xx` numbers of the window's message indices (`0x0188EC60`:
/// 0..35 then 42, 45..58, 61..89).
pub fn message_label(index: u32) -> String {
    let n = match index {
        0..=35 => index,
        36 => 42,
        37..=50 => index + 8,
        _ => index + 10,
    };
    format!("CORE_SYS_MES_{n:02}")
}

/// Message indices used by the front-end (`message_label`).
pub mod msg {
    /// "Play Tutorial?"
    pub const PLAY_TUTORIAL: u32 = 0x0C;
    /// "Exit game?"
    pub const EXIT_GAME: u32 = 0x0E;
    /// "Activate Easy Assist mode ...?"
    pub const EASY_ASSIST: u32 = 0x28;
    /// "Starting a New Game will reset your game progress ...?"
    pub const NEW_GAME_RESET: u32 = 0x2F;
    /// "You will lose all unsaved progress. Return to Title Screen?" (pause)
    pub const PAUSE_TITLE: u32 = 0x25;
    /// "You will lose all unsaved progress. Restart from last checkpoint?"
    pub const PAUSE_CHECKPOINT: u32 = 0x26;
    /// "... Restart mission?" (VR)
    pub const PAUSE_RESTART_VR: u32 = 0x27;
    /// "Return to Title Screen?" (game over)
    pub const RETURN_TO_TITLE: u32 = 0x35;
}

/// Buttons (`cMessWindow +0xA4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessKind {
    YesNo = 0,
    Ok = 1,
    YesCancel = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ctrl {
    /// Waiting for left / right / decide / cancel (YES / NO kinds).
    Choose,
    /// OK only: decide closes.
    Acknowledge,
    /// Decided: the result once the window has faded out.
    Decided,
    /// Closed without a choice.
    Cancelled,
    /// Result handed out.
    Done,
}

/// Input of one frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessInput {
    pub left: bool,
    pub right: bool,
    pub decide: bool,
    pub cancel: bool,
}

pub struct MessWindow {
    pub layout: LayoutInstance,
    pub message: u32,
    pub kind: MessKind,
    /// `+0xA0`: 0 setup, 1 fade in, 2 open, 3 fade out, 4 closed.
    phase: u8,
    alpha: f32,
    /// `ctrl +9`: true = YES.
    yes: bool,
    ctrl: Ctrl,
    /// Sounds to post (`take_sounds`).
    sounds: Vec<&'static str>,
}

impl MessWindow {
    /// Opens message `message` (`message_label`); needs `PACKAGE` loaded.
    pub fn open(lib: &UiLibrary, message: u32, kind: MessKind) -> Result<MessWindow> {
        let layout = LayoutInstance::new(lib, PACKAGE, LAYOUT)?;
        let yes = !matches!(message, 8 | 10);
        let ctrl = match kind {
            MessKind::Ok => Ctrl::Acknowledge,
            _ => Ctrl::Choose,
        };
        let mut w = MessWindow { layout, message, kind, phase: 0, alpha: 0.0, yes, ctrl, sounds: Vec::new() };
        w.setup(lib);
        if ctrl == Ctrl::Choose {
            w.show_cursor(lib);
        }
        Ok(w)
    }

    /// Case 0 of `0x009AA670`.
    fn setup(&mut self, lib: &UiLibrary) {
        let l = &mut self.layout;
        match self.kind {
            MessKind::YesNo => l.play_state(lib, 1),
            MessKind::Ok => l.play_state(lib, 2),
            MessKind::YesCancel => l.play_state(lib, 7),
        };
        l.play_state(lib, 5);
        if let Some(o) = l.override_mut(lib, 50) {
            o.visible = Some(true);
        }
        let event = label_hash(&message_label(self.message));
        for id in [52, 53] {
            if let Some(o) = l.override_mut(lib, id) {
                o.message = Some(MessageSource::Event { package: PACKAGE.into(), event });
            }
        }
        // The frame grows with the text.
        let (w, lines) = text_size(lib, l, 52, event);
        let sx = if w > 360.0 { (w / 360.0 - 1.0) * 0.5 + 1.0 } else { 1.0 };
        let sy = if lines > 3 { (lines - 3) as f32 * 0.25 + 1.0 } else { 1.0 };
        let base = |l: &LayoutInstance, id: u32| l.node(lib, id).map(|i| (l.uid(lib).nodes[i].position, l.uid(lib).nodes[i].scale));
        if let Some((_, s51)) = base(l, 51) {
            if let Some(o) = l.override_mut(lib, 51) {
                o.scale = [Some(s51[0] * sx), Some(s51[1] * sy)];
            }
        }
        for (k, id) in (11..=19).enumerate() {
            let s = if k == 4 || sx <= 1.0 { sx } else { sx * 0.99 };
            if let Some((_, sc)) = base(l, id) {
                if let Some(o) = l.override_mut(lib, id) {
                    o.scale[0] = Some(sc[0] * s);
                }
            }
        }
        let p51 = base(l, 51).map_or([0.0; 3], |b| b.0);
        let p1 = base(l, 1).map_or([0.0; 3], |b| b.0);
        let p3 = base(l, 3).map_or([0.0; 3], |b| b.0);
        let mut dl = (p1[0] - p51[0]) * sx - (p1[0] - p51[0]);
        let mut dr = (p3[0] - p51[0]) * sx - (p3[0] - p51[0]);
        if sx > 1.0 {
            dl -= 1.0;
            dr += 1.0;
        }
        let dy = if lines > 3 { sy * (p1[1] - p51[1]) - (p1[1] - p51[1]) } else { 0.0 };
        for (ids, dx) in [([1, 2, 6, 7], dl), ([3, 4, 8, 9], dr)] {
            for id in ids {
                if let Some((p, _)) = base(l, id) {
                    if let Some(o) = l.override_mut(lib, id) {
                        o.position = [Some(p[0] + dx), Some(p[1] + dy)];
                    }
                }
            }
        }
        if dy != 0.0 {
            if let Some((p, _)) = base(l, 5) {
                if let Some(o) = l.override_mut(lib, 5) {
                    o.position[1] = Some(p[1] + dy);
                }
            }
        }
        self.alpha = 0.0;
        self.layout.tint[3] = 0.0;
        self.phase = 1;
    }

    /// `0x00999DA0`: state 5, then the cursor's pose.
    fn show_cursor(&mut self, lib: &UiLibrary) {
        self.layout.play_state(lib, 5);
        let s = match (self.kind, self.yes) {
            (MessKind::YesCancel, true) => 7,
            (MessKind::YesCancel, false) => 6,
            (_, true) => 1,
            (_, false) => 0,
        };
        self.layout.play_state(lib, s);
    }

    /// Whether the window has faded in (`+0xA1`: input is read).
    pub fn opened(&self) -> bool {
        self.phase >= 2
    }

    /// One 60 Hz frame of the control (`0x00999FA0`) and the window
    /// (`0x009AA670`). Returns the result once: `Some(2)` YES, `Some(1)` NO
    /// (or OK), `Some(-1)` closed without a choice.
    pub fn update(&mut self, lib: &UiLibrary, input: MessInput) -> Option<i32> {
        let mut result = None;
        match self.ctrl {
            Ctrl::Choose if self.phase == 2 => {
                if input.left || input.right {
                    self.yes = !self.yes;
                    self.show_cursor(lib);
                    self.sounds.push("core_se_sys_cursor");
                } else if input.decide {
                    self.ctrl = Ctrl::Decided;
                    self.phase = 3;
                    self.sounds.push(if self.yes { "core_se_sys_decide_l" } else { "core_se_sys_decide_s" });
                } else if input.cancel {
                    if self.yes {
                        self.yes = false;
                        self.show_cursor(lib);
                        self.sounds.push("core_se_sys_cursor");
                    }
                    self.ctrl = Ctrl::Decided;
                    self.phase = 3;
                    self.sounds.push("core_se_sys_cancel");
                }
            }
            Ctrl::Acknowledge if self.phase == 2 && (input.decide || input.cancel) => {
                self.ctrl = Ctrl::Decided;
                self.yes = false;
                self.phase = 3;
                self.sounds.push("core_se_sys_decide_l");
            }
            Ctrl::Decided | Ctrl::Cancelled if self.phase == 4 => {
                result = Some(if self.ctrl == Ctrl::Cancelled { -1 } else { i32::from(self.yes) + 1 });
                self.ctrl = Ctrl::Done;
            }
            _ => {}
        }
        match self.phase {
            1 => {
                self.alpha += 0.1;
                if self.alpha >= 1.0 {
                    self.alpha = 1.0;
                    self.phase = 2;
                }
            }
            3 => {
                self.alpha -= 0.1;
                if self.alpha < 0.0 {
                    self.alpha = 0.0;
                    self.phase = 4;
                }
            }
            _ => {}
        }
        self.layout.tint[3] = self.alpha;
        self.layout.update(1.0 / 60.0);
        result
    }

    /// Whether the result has been handed out.
    pub fn finished(&self) -> bool {
        self.ctrl == Ctrl::Done
    }

    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sounds)
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if self.phase == 4 {
            return 0;
        }
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}

/// The widest line (unscaled px) and the line count of `event` in a
/// message node's font.
fn text_size(lib: &UiLibrary, l: &LayoutInstance, id: u32, event: u32) -> (f32, usize) {
    let Some(i) = l.node(lib, id) else { return (0.0, 1) };
    let n = &l.uid(lib).nodes[i];
    let UidDraw::Message(m) = &n.draw else { return (0.0, 1) };
    let Some(mcd) = lib.package(&m.layout).and_then(|p| p.mcd.as_ref()) else { return (0.0, 1) };
    let Some(p) = mcd.message_by_event(event).and_then(|msg| crate::draw::paragraph(msg, m)) else { return (0.0, 1) };
    let b = layout_paragraph(mcd, &lib.common, p, &TextStyle { spacing: m.spacing, line_spacing: m.line_spacing, align: [0, 0] });
    (b.size[0], p.lines.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_skip_the_gaps() {
        assert_eq!(message_label(0x0C), "CORE_SYS_MES_12");
        assert_eq!(message_label(0x28), "CORE_SYS_MES_48");
        assert_eq!(message_label(0x2F), "CORE_SYS_MES_55");
        assert_eq!(message_label(0x35), "CORE_SYS_MES_63");
        assert_eq!(message_label(0x49), "CORE_SYS_MES_83");
    }
}
