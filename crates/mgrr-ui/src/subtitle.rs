//! Radio / subtitle lines during gameplay (`cCkMsgDisp`, loader
//! `0x00D29A10`: `core0006.uid`, one message node at (640, 592) whose text
//! code sets from the phase's `ckmsg/ckmsg_<phase>.dat` MCD; state 0 fades
//! it in over 0.1 s).

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_render::ui::UiDrawList;

pub const PACKAGES: [&str; 1] = ["core"];
const LINE_NODE: u32 = 1;

/// A scheduled line: shown from `start` for `duration` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f32,
    pub duration: f32,
    pub seq: u32,
}

pub struct Subtitles {
    pub layout: LayoutInstance,
    /// Message bank name (`ckmsg_pa10`).
    pub bank: String,
    pub cues: Vec<Cue>,
    time: f32,
    current: Option<usize>,
}

impl Subtitles {
    /// Needs `PACKAGES` and the bank (`UiLibrary::load_ckmsg`) loaded.
    pub fn new(lib: &UiLibrary, bank: &str) -> Result<Subtitles> {
        let mut layout = LayoutInstance::new(lib, "core", 0x6)?;
        if let Some(o) = layout.override_mut(lib, LINE_NODE) {
            o.visible = Some(false);
        }
        Ok(Subtitles { layout, bank: bank.to_string(), cues: Vec::new(), time: 0.0, current: None })
    }

    pub fn add(&mut self, start: f32, duration: f32, seq: u32) {
        self.cues.push(Cue { start, duration, seq });
        self.cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    }

    /// Advances to `time` (seconds on the caller's clock).
    pub fn update(&mut self, lib: &UiLibrary, time: f32) {
        let dt = (time - self.time).max(0.0);
        self.time = time;
        let active = self.cues.iter().position(|c| time >= c.start && time < c.start + c.duration);
        if active != self.current {
            self.current = active;
            let source = active.map(|i| MessageSource::Bank { bank: self.bank.clone(), seq: self.cues[i].seq });
            if let Some(o) = self.layout.override_mut(lib, LINE_NODE) {
                o.visible = Some(source.is_some());
                o.message = source;
            }
            if active.is_some() {
                self.layout.play_state(lib, 0);
            }
        }
        self.layout.update(dt);
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
