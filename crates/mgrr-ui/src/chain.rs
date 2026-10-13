//! The combat log: "COMBAT LOG" with the chain's PARTS and KILLS
//! (`cChainCombo`, vtable `0x016B74CC`, created by `0x00CB5D80`, update
//! `0x00D2B040`; its parts `cChainComboParts`, vtable `0x016B7C70`, made by
//! `0x00D2A690`, setup `0x00D2A6E0`, update `0x00D2AC60`; layout `hud0039`
//! through `cChainComboBase` `0x00D20FD0`).
//!
//! **cChainCombo**: while the game work's chain runs (vtable `+0x80`,
//! `crate`-side `GameWork`) the parts exist; created with a 240-frame
//! close count (`+0x14` = 0xF0), the count set to 1 every running frame.
//! The frame the chain ends the close starts: the count runs out, the parts
//! play state 1 (the panel fades, `+0x164` closing), and are deleted when
//! that state has played. The layout sits at (1000, 280) of the 1280 × 720
//! screen (screen size × 1/1280 × 1000, × 1/720 × 280).
//!
//! **Parts setup** (`0x00D2A6E0`): the node table by id (`+0x86 + 2·id`);
//! hidden: ids 3 (kills), 4 (Zandatsus), 5 (bonus), 11 /
//! 21 / 31, 44 / 46 / 47 (the labels), 14 / 16 / 18 (the icons), 93 (the
//! panel) and 98; three intro effect parts (`0x00D29960` kinds 4, 5, 5);
//! state 0 plays.
//!
//! **Parts update** (`0x00D2AC60`), phase `+0x110`: 0 the intro parts
//! blink for 13 frames; 1 their alpha `+0x118` rises 0.1 a frame (13
//! frames); 2 at alpha 1: id 98 and the panel (93) show, the header (92)
//! types on; 3 waits 31 frames; 4 id 98 blinks (on when frame & 3 > 2) for
//! 13 frames; 5 stays. From phase 3 on (not closing) the numbers update
//! (`0x00D21060`): each shown count steps by 1 a frame toward the game
//! work's hits (`+0x74`), parts (`+0x78`) and kills (`+0x7C`), at most 9999.
//!
//! * hits (`0x00D13210`): once state 0 has played, ids 11 / 21 / 31 show;
//!   the number (`0x00CA84A0`) types on a character every 3 frames; id 11's
//!   box is scaled to the text, the label row (12 / 22 / 32) moved right by
//!   its width. The hits row (id 1, slot `+0x90`) is not in the setup's hidden
//!   slots (id 1 and 2 stay shown): hiding it hid the whole big counter
//!   (a hidden node hides its subtree, `0x00CF9000`), fixed 2026-10-12.
//! * parts (`0x00D13620`): from the first part, row 2 and label 44 show
//!   (44 types on); the number in 23 / 33, box 13 scaled to it (`(2 · cap +
//!   text width) / box width`), label 44 at box width × scale + 11.
//! * kills (`0x00D137D0`): from the first kill, row 3 and label 46; number
//!   in 25 / 35, box 15, label 46; row 3 moved up 33 when there are no parts
//!   (into the parts row's place).
//!
//! DEVIATION / *inferred*: the three intro parts (`0x00D29960` kinds 4 / 5:
//! effect sprites flown to the panel) are not drawn; the message type-on
//! (`0x00CCDF90`) shows the label at once; the number-change glitch burst
//! (`0x00CEAD40`: the strips of 11 / 12 / 13 / 15 / 17 / 25 / 27 / 81 / 82
//! for 7 frames) and `0x00CB33D0` on the root are not ported; the hidden-HUD
//! flag (`DAT_01BEA090` bit 0x40, `0x00CB5C60`) is never set here; code
//! positions are offsets from the file's (`+0x360` / `+0x364`), scales
//! replace (`+0x370`).

use crate::layout::LayoutInstance;
use crate::package::UiLibrary;
use crate::results::hud_number;
use crate::text::{layout_string, TextStyle};
use anyhow::Result;
use mgrr_formats::uid::UidDraw;
use mgrr_render::ui::UiDrawList;

pub const LAYOUT: u32 = 0x39;
/// The layout's place on the 1280 × 720 screen (`0x00D2B040`).
pub const ORIGIN: [f32; 2] = [1000.0, 280.0];
/// Frames the parts stay after creation if the chain ends at once.
pub const CLOSE_FRAMES: i32 = 0xF0;

/// `0x00D2A6E0`'s hidden ids.
const HIDDEN: [u32; 14] = [3, 4, 5, 11, 21, 31, 44, 46, 47, 14, 16, 18, 93, 98];

/// One number row: (row, label, box, strings, label message).
struct Row {
    row: u32,
    label: u32,
    boxed: u32,
    texts: [u32; 2],
}

const HITS: Row = Row { row: 1, label: 0, boxed: 11, texts: [21, 31] };
const PARTS: Row = Row { row: 2, label: 44, boxed: 13, texts: [23, 33] };
const KILLS: Row = Row { row: 3, label: 46, boxed: 15, texts: [25, 35] };

struct Parts {
    layout: LayoutInstance,
    /// `+0x110` / `+0x114` / `+0x118`.
    phase: u8,
    frames: i32,
    alpha: f32,
    /// `+0x164`.
    closing: bool,
    /// `+0x134` hits / `+0x138` parts / `+0x136` kills shown.
    shown: [i32; 3],
    /// `+0x12E` / `+0x132` / `+0x130`: last frame's.
    prev: [i32; 3],
    /// `+0x13A` / `+0x13C` / `+0x13E`.
    steps: [u8; 3],
    /// `+0x144` / `+0x148`: typed characters × 3.
    typed: f32,
    typed_max: f32,
}

impl Parts {
    fn new(lib: &UiLibrary) -> Result<Parts> {
        let mut layout = LayoutInstance::new(lib, "hud", LAYOUT)?;
        for id in HIDDEN {
            if let Some(o) = layout.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        layout.play_state(lib, 0);
        layout.transform = glam::Mat4::from_translation(glam::Vec3::new(ORIGIN[0], ORIGIN[1], 0.0));
        Ok(Parts { layout, phase: 0, frames: 0, alpha: 0.0, closing: false, shown: [0; 3], prev: [0; 3], steps: [0; 3], typed: 0.0, typed_max: 0.0 })
    }

    fn show(&mut self, lib: &UiLibrary, id: u32, on: bool) {
        if let Some(o) = self.layout.override_mut(lib, id) {
            o.visible = Some(on);
        }
    }

    fn set_text(&mut self, lib: &UiLibrary, ids: [u32; 2], text: &str) {
        for id in ids {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.text = Some(text.to_string());
            }
        }
    }

    /// Width of `text` in string node `id`'s font (`0x00CFE890`).
    fn text_width(&self, lib: &UiLibrary, id: u32, text: &str) -> f32 {
        let Some(i) = self.layout.node(lib, id) else { return 0.0 };
        let UidDraw::Text(t) = &self.layout.uid(lib).nodes[i].draw else { return 0.0 };
        layout_string(&lib.common, t.font, text, &TextStyle { spacing: t.spacing, line_spacing: 0.0, align: [0, 0] }).size[0]
    }

    /// A 3-grid's (size x, cap) (`0x00CB3240` / `0x00CB5B90`).
    fn grid(&self, lib: &UiLibrary, id: u32) -> Option<(f32, f32)> {
        let i = self.layout.node(lib, id)?;
        match &self.layout.uid(lib).nodes[i].draw {
            UidDraw::ThreeGrid(g) => Some((g.size[0], g.border[0])),
            _ => None,
        }
    }

    /// Scales box `boxed` to `width` of text (`0x00CB5B90` → `+0x370`) and
    /// returns its drawn width.
    fn fit_box(&mut self, lib: &UiLibrary, boxed: u32, width: f32) -> f32 {
        let Some((size, cap)) = self.grid(lib, boxed) else { return 0.0 };
        let s = if size > 0.0 { (2.0 * cap + width) / size } else { 1.0 };
        if let Some(o) = self.layout.override_mut(lib, boxed) {
            o.scale[0] = Some(s);
        }
        size * s
    }

    /// Moves node `id` by `dx` / `dy` from its file position.
    fn offset(&mut self, lib: &UiLibrary, id: u32, dx: Option<f32>, dy: Option<f32>) {
        let Some(i) = self.layout.node(lib, id) else { return };
        let base = self.layout.uid(lib).nodes[i].position;
        if let Some(o) = self.layout.override_mut(lib, id) {
            if let Some(dx) = dx {
                o.position[0] = Some(base[0] + dx);
            }
            if let Some(dy) = dy {
                o.position[1] = Some(base[1] + dy);
            }
        }
    }

    /// `0x00D2AC60`.
    fn update(&mut self, lib: &UiLibrary, target: [i32; 3]) {
        let mut next = false;
        match self.phase {
            0 => next = true,
            1 => {
                self.alpha = (self.alpha + 0.1).min(1.0);
                next = true;
            }
            2 => {
                self.alpha = (self.alpha + 0.1).min(1.0);
                if self.alpha >= 1.0 {
                    self.show(lib, 98, true);
                    self.show(lib, 93, true);
                    self.phase = 3;
                }
            }
            3 => {
                self.frames += 1;
                if self.frames > 30 {
                    self.frames = 0;
                    self.phase = 4;
                }
            }
            4 => {
                let on = (self.frames & 3) > 2;
                self.show(lib, 98, on);
                next = true;
            }
            _ => {}
        }
        if next {
            self.frames += 1;
            if self.frames > 12 {
                self.frames = 0;
                self.phase += 1;
            }
        }
        if self.phase > 2 && !self.closing {
            self.numbers(lib, target);
        }
        self.layout.update(1.0 / 60.0);
    }

    /// `0x00D21060`.
    fn numbers(&mut self, lib: &UiLibrary, target: [i32; 3]) {
        for (shown, t) in self.shown.iter_mut().zip(target) {
            if *shown < t {
                *shown = (*shown + 1).min(t);
            }
            *shown = (*shown).min(9999);
        }
        self.hits(lib);
        if target[1] != 0 {
            self.row(lib, 1, &PARTS, target[1]);
        }
        if target[2] != 0 {
            self.row(lib, 2, &KILLS, target[2]);
        }
        // Kills move up into the parts' row while there are none.
        let dy = if target[1] == 0 { -33.0 } else { 0.0 };
        self.offset(lib, KILLS.row, None, Some(dy));
        self.prev = self.shown;
    }

    /// `0x00D13210`.
    fn hits(&mut self, lib: &UiLibrary) {
        let text = hud_number(self.shown[0]);
        self.typed_max = text.len() as f32 * 3.0;
        match self.steps[0] {
            0 => {
                if !self.layout.state_done(lib, 0) {
                    self.set_text(lib, HITS.texts, &text);
                    return;
                }
                for id in [HITS.boxed, HITS.texts[0], HITS.texts[1]] {
                    self.show(lib, id, true);
                }
                self.steps[0] = 2;
            }
            _ => self.steps[0] = 2,
        }
        if self.typed < self.typed_max {
            self.typed = (self.typed + 1.0).min(self.typed_max);
        }
        let n = (self.typed / 3.0) as usize;
        let shown: String = text.chars().take(n).collect();
        self.set_text(lib, HITS.texts, &shown);
        let w = self.text_width(lib, HITS.texts[0], &shown);
        let bw = self.fit_box(lib, HITS.boxed, w);
        for id in [12, 22, 32] {
            self.offset(lib, id, Some(bw), None);
        }
    }

    /// `0x00D13620` / `0x00D137D0`.
    fn row(&mut self, lib: &UiLibrary, k: usize, r: &Row, _raw: i32) {
        if self.steps[k] == 0 {
            self.show(lib, r.row, true);
            self.show(lib, r.label, true);
            self.steps[k] = 1;
        }
        if self.steps[k] == 1 && self.layout.state_done(lib, 0) {
            self.steps[k] = 2;
        }
        let text = hud_number(self.shown[k]);
        self.set_text(lib, r.texts, &text);
        let w = self.text_width(lib, r.texts[0], &text);
        let bw = self.fit_box(lib, r.boxed, w);
        self.offset(lib, r.label, Some(bw + 11.0), None);
    }
}

/// `cChainCombo`.
#[derive(Default)]
pub struct ChainCombo {
    parts: Option<Parts>,
    /// `DAT_018B440C`: the chain ran last frame.
    running: bool,
    /// `+0x30` / `+0x14`.
    closing: bool,
    count: i32,
}

impl ChainCombo {
    pub fn new() -> ChainCombo {
        ChainCombo::default()
    }

    /// One 60 Hz frame (`0x00D2B040`): `running` = the game work's chain,
    /// `counts` its hits / parts / kills.
    pub fn update(&mut self, lib: &UiLibrary, running: bool, counts: [i32; 3]) -> Result<()> {
        let was = self.running;
        self.running = running;
        if !running || self.closing {
            if self.parts.as_ref().is_some_and(|p| p.closing && p.layout.state_done(lib, 1)) {
                self.parts = None;
                self.closing = false;
            }
        } else if self.parts.is_none() {
            self.parts = Some(Parts::new(lib)?);
            self.count = CLOSE_FRAMES;
            self.closing = false;
        } else {
            self.count = 1;
        }
        let Some(p) = self.parts.as_mut() else { return Ok(()) };
        if was && !running {
            self.closing = true;
        }
        if self.closing {
            self.count -= 1;
            if self.count == 0 {
                self.running = false;
                p.closing = true;
                p.layout.play_state(lib, 1);
            }
        }
        p.update(lib, counts);
        Ok(())
    }

    pub fn showing(&self) -> bool {
        self.parts.is_some()
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        match &self.parts {
            Some(p) => crate::draw::draw_layout(lib, &p.layout, list),
            None => 0,
        }
    }
}
