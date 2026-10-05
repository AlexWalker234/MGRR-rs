//! "CHECKPOINT" (`cCheckPointDispParts`, created by `0x00D2B180`, init
//! `0x00CEAF00`, update `0x00CEAF50`; layout `core0011`, bottom centre).
//!
//! Init plays state 3 and hides the parts. A request (a checkpoint saved
//! in a story phase: ids `0x100..0x700`, `0xAxx`, `0xCxx`, `0xDxx`, not
//! `0xC08` / `0xC09` / `0xD21`) shows them and plays state 2 (the root
//! fades in); when it has played, state 0 (the text's loop) for 180 frames
//! (`0x0163C7B4`), then state 1 (fade out); when that has played the parts
//! hide again.

use crate::layout::LayoutInstance;
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_render::ui::UiDrawList;

/// Frames "CHECKPOINT" stays (`0x0163C7B4`).
pub const HOLD_FRAMES: f32 = 180.0;

pub struct CheckpointDisp {
    pub layout: LayoutInstance,
    /// `+0x24`: 0 idle, 1 fading in, 2 holding, 3 fading out.
    step: u8,
    timer: f32,
    visible: bool,
}

impl CheckpointDisp {
    pub fn new(lib: &UiLibrary) -> Result<CheckpointDisp> {
        let mut layout = LayoutInstance::new(lib, "core", 0x11)?;
        layout.play_state(lib, 3);
        Ok(CheckpointDisp { layout, step: 0, timer: 0.0, visible: false })
    }

    /// Whether `phase` shows checkpoints (`0x00CEAF50` case 0).
    pub fn shows_in(phase: u32) -> bool {
        let p = phase & 0xF00;
        ((0x100..=0x700).contains(&p) || matches!(p, 0xA00 | 0xC00 | 0xD00)) && !matches!(phase, 0xC08 | 0xC09 | 0xD21)
    }

    /// `+0x28`: a checkpoint was saved.
    pub fn request(&mut self, lib: &UiLibrary, phase: u32) {
        if self.step == 0 && Self::shows_in(phase) {
            self.timer = 0.0;
            self.visible = true;
            self.layout.play_state(lib, 2);
            self.step = 1;
        }
    }

    /// One 60 Hz frame.
    pub fn update(&mut self, lib: &UiLibrary) {
        match self.step {
            1 if self.layout.state_done(lib, 2) => {
                self.layout.play_state(lib, 0);
                self.step = 2;
            }
            2 => {
                self.timer += 1.0;
                if self.timer > HOLD_FRAMES {
                    self.layout.play_state(lib, 1);
                    self.step = 3;
                }
            }
            3 if self.layout.state_done(lib, 1) => {
                self.visible = false;
                self.step = 0;
            }
            _ => {}
        }
        self.layout.update(1.0 / 60.0);
    }

    pub fn showing(&self) -> bool {
        self.visible
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if !self.visible {
            return 0;
        }
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
