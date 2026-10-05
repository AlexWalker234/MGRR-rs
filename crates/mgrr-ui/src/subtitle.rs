//! Radio / subtitle lines during gameplay (`cCkMsgDisp`, loader
//! `0x00D29A10`: `core0006.uid`, one message node at (640, 592) whose text
//! code sets from the phase's `ckmsg/ckmsg_<phase>.dat` MCD; state 0 fades
//! it in over 0.1 s).
//!
//! Two drivers: the radio (`set_line`: the codec manager's talk step shows a
//! line by its event id, `0x00CE3040` → `0x00CE2DB0`, and clears it at the
//! sequence end, `0x00CAE000`) and scripted cues (`--subtitle-at`, by
//! sequence number). A scripted cue wins while it runs.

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

/// One line of a scene event's subtitle timeline (`ev%04x_seq.bxm`:
/// `EventDataList` / `EventData`).
#[derive(Debug, Clone, PartialEq)]
pub struct EventLine {
    /// MCD event id of the line (`crc32(lowercase label) & 0x7FFFFFFF`).
    pub message: u32,
    /// Cut of the event the line belongs to.
    pub cut: u32,
    /// First frame and length in 60 Hz frames from the event's start —
    /// measured on ev0000: the lines start within 2–9 frames of the voice
    /// track's speech onsets at 60 Hz (not the movie's 29.97 frames).
    pub start: u32,
    pub frames: u32,
    /// `Auto` / `Terop` flags (not used yet).
    pub auto: u32,
    pub terop: u32,
}

impl EventLine {
    pub fn parse_seq(bytes: &[u8]) -> Result<Vec<EventLine>> {
        let b = mgrr_formats::bxm::Bxm::parse(bytes)?;
        let num = |n: &mgrr_formats::bxm::Node, k: &str| n.child_text(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) as u32;
        let mut out: Vec<EventLine> = b
            .root
            .children_named("EventData")
            .map(|e| EventLine {
                message: num(e, "MessageID"),
                cut: num(e, "CutNo"),
                start: num(e, "StartFrame"),
                frames: num(e, "DrawFrame"),
                auto: num(e, "Auto"),
                terop: num(e, "Terop"),
            })
            .collect();
        out.sort_by_key(|l| l.start);
        Ok(out)
    }

    /// The line shown at 60 Hz `frame` of the event, if any.
    pub fn at(lines: &[EventLine], frame: u32) -> Option<&EventLine> {
        lines.iter().rev().find(|l| frame >= l.start && frame < l.start + l.frames)
    }
}

pub struct Subtitles {
    pub layout: LayoutInstance,
    /// Message bank name (`ckmsg_pa10`).
    pub bank: String,
    pub cues: Vec<Cue>,
    /// The radio's current line (MCD event id).
    line: Option<u32>,
    time: f32,
    shown: Option<MessageSource>,
}

impl Subtitles {
    /// Needs `PACKAGES` and the bank (`UiLibrary::load_ckmsg`) loaded.
    pub fn new(lib: &UiLibrary, bank: &str) -> Result<Subtitles> {
        let mut layout = LayoutInstance::new(lib, "core", 0x6)?;
        if let Some(o) = layout.override_mut(lib, LINE_NODE) {
            o.visible = Some(false);
        }
        Ok(Subtitles { layout, bank: bank.to_string(), cues: Vec::new(), line: None, time: 0.0, shown: None })
    }

    pub fn add(&mut self, start: f32, duration: f32, seq: u32) {
        self.cues.push(Cue { start, duration, seq });
        self.cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    }

    /// The radio line to show (MCD event id of the bank), or none.
    pub fn set_line(&mut self, event: Option<u32>) {
        self.line = event;
    }

    pub fn line(&self) -> Option<u32> {
        self.line
    }

    /// Whether the bank has a message for `event`.
    pub fn has_line(&self, lib: &UiLibrary, event: u32) -> bool {
        lib.banks.get(&self.bank).is_some_and(|b| b.mcd.message_by_event(event).is_some())
    }

    /// Advances to `time` (seconds on the caller's clock).
    pub fn update(&mut self, lib: &UiLibrary, time: f32) {
        let dt = (time - self.time).max(0.0);
        self.time = time;
        let cue = self.cues.iter().find(|c| time >= c.start && time < c.start + c.duration);
        let source = match (cue, self.line) {
            (Some(c), _) => Some(MessageSource::Bank { bank: self.bank.clone(), seq: c.seq }),
            (None, Some(event)) => Some(MessageSource::BankEvent { bank: self.bank.clone(), event }),
            (None, None) => None,
        };
        if source != self.shown {
            let fade_in = source.is_some();
            self.shown = source.clone();
            if let Some(o) = self.layout.override_mut(lib, LINE_NODE) {
                o.visible = Some(source.is_some());
                o.message = source;
            }
            if fade_in {
                self.layout.play_state(lib, 0);
            }
        }
        self.layout.update(dt);
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
