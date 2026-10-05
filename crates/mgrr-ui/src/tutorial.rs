//! The combat manual (`cTutorialDisp`, `hud0004`, loaded by `0x00D26E60`):
//! "COMBAT MANUAL" over up to four rows of [button | action] boxes.
//!
//! *(exe)* The tutorial manager (`0x00C50D40`) reads `TutorialSet.tsd`
//! (`0x00DE4500`; the full table ships in the DLC UI packs, `core`'s is
//! empty): 0x48-byte entries `{rows, id, key[4], key2[4], text[4], flags[4]}`
//! where `key` / `text` are message events of the phase's `ckmsg` bank
//! (`{8003:106}` = the X button icon, "Light Attack"). The shown set is the
//! phase trigger's `TutorialStart` id (`+0x04`; pa10: 0 = Light Attack /
//! Strong Attack / HOLD Blade Mode), replaced by set 0x10 (Horizontal Slice /
//! Vertical Slice / Free Blade Mode) in Blade Mode in R-00 (phases 0xA10 /
//! 0xA15). Each row lights while its key is held (`0x00C43620` → the parts'
//! `+0x14..`). The display (`0x00D35580`) shows the parts while a set is
//! requested and drops them once hidden.
//!
//! DEVIATION (*inferred*): the parts' update `0x00D3F050` (box sizes, text
//! placement) is not traced: the button box fits the icon, the action box
//! the text; the panel sits where gameplay footage shows it (89, 305); rows
//! light with the player's attack / Blade Mode inputs.

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use crate::text::{layout_paragraph_icons, TextStyle};
use anyhow::Result;
use mgrr_formats::uid::UidDraw;
use mgrr_render::ui::UiDrawList;

pub const LAYOUT: u32 = 0x04;
/// The set of R-00's Blade Mode (`0x00C50D40`).
pub const SET_BLADE_MODE: u32 = 0x10;
/// The panel's position in the 1280x720 layout space (footage).
pub const POSITION: [f32; 2] = [89.0, 305.0];

/// One `TutorialSet.tsd` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TutorialEntry {
    pub id: u32,
    /// (button message event, action message event) per row.
    pub rows: Vec<(u32, u32)>,
}

/// `TutorialSet.tsd`: `u32 count` + 0x48-byte entries.
pub fn parse_sets(bytes: &[u8]) -> Vec<TutorialEntry> {
    let u = |o: usize| bytes.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let n = u(0) as usize;
    (0..n)
        .filter_map(|i| {
            let o = 4 + i * 0x48;
            if o + 0x48 > bytes.len() {
                return None;
            }
            let rows = (u(o) as usize).min(4);
            Some(TutorialEntry { id: u(o + 4), rows: (0..rows).map(|k| (u(o + 8 + k * 4), u(o + 0x28 + k * 4))).collect() })
        })
        .collect()
}

/// Where `TutorialSet.tsd` lives (the newest DLC pack's copy first).
pub const SET_FILES: [(&str, &str); 4] = [
    ("ui/dlc3/ui_dlc3.dat", "TutorialSet.tsd"),
    ("ui/dlc2/ui_dlc2.dat", "TutorialSet.tsd"),
    ("ui/dlc1/ui_dlc1.dat", "TutorialSet.tsd"),
    ("core/coreui.dat", "TutorialSet.tsd"),
];

pub struct TutorialDisp {
    pub layout: LayoutInstance,
    sets: Vec<TutorialEntry>,
    /// The phase's message bank (`ckmsg_<phase>`).
    bank: String,
    /// The set shown (id) and whether the panel is in.
    shown: Option<u32>,
    visible: bool,
    /// Rows lit last frame.
    lit: [bool; 4],
}

impl TutorialDisp {
    pub fn new(lib: &UiLibrary, sets: Vec<TutorialEntry>, bank: &str) -> Result<TutorialDisp> {
        let mut layout = LayoutInstance::new(lib, "hud", LAYOUT)?;
        layout.transform = glam::Mat4::from_translation(glam::Vec3::new(POSITION[0], POSITION[1], 0.0));
        // Hidden until a set is requested (state 0 ends faded out).
        layout.play_state(lib, 0);
        layout.update(1.0);
        Ok(TutorialDisp { layout, sets, bank: bank.to_string(), shown: None, visible: false, lit: [false; 4] })
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// The set to show (`None` hides the panel) and the rows' keys held.
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, set: Option<u32>, held: [bool; 4]) {
        let entry = set.and_then(|id| self.sets.iter().find(|e| e.id == id).cloned());
        match (&entry, self.shown) {
            (Some(e), shown) if shown != Some(e.id) => {
                self.fill(lib, e);
                if shown.is_none() {
                    self.layout.play_state(lib, 1);
                }
                self.shown = Some(e.id);
                self.visible = true;
                self.lit = [false; 4];
            }
            (None, Some(_)) => {
                self.layout.play_state(lib, 0);
                self.shown = None;
            }
            _ => {}
        }
        if self.shown.is_some() {
            for (k, &h) in held.iter().enumerate() {
                if h != self.lit[k] {
                    let base = 11 + 10 * k as u32;
                    self.layout.play_state_where(lib, if h { 2 } else { 3 }, &|id| id == base + 1 || id == base + 2);
                    self.lit[k] = h;
                }
            }
        }
        self.layout.update(dt);
        if self.shown.is_none() && !self.layout.is_animating() {
            self.visible = false;
        }
    }

    /// Width of message `event` of the bank in node `id`'s font / spacing.
    fn text_width(&self, lib: &UiLibrary, id: u32, event: u32) -> f32 {
        let Some(i) = self.layout.node(lib, id) else { return 0.0 };
        let n = &self.layout.uid(lib).nodes[i];
        let UidDraw::Message(m) = &n.draw else { return 0.0 };
        let Some(bank) = lib.banks.get(&self.bank) else { return 0.0 };
        let Some(p) = bank.mcd.message_by_event(event).and_then(|msg| msg.paragraphs.first()) else { return 0.0 };
        let style = TextStyle { spacing: m.spacing, line_spacing: 0.0, align: [0, 0] };
        layout_paragraph_icons(&bank.mcd, &lib.common, p, &style, &|c| lib.button_icon(c)).size[0] * n.scale[0]
    }

    fn fill(&mut self, lib: &UiLibrary, e: &TutorialEntry) {
        for k in 0..4u32 {
            let base = 11 + 10 * k;
            let row = e.rows.get(k as usize).copied();
            if let Some(o) = self.layout.override_mut(lib, base) {
                o.visible = Some(row.is_some());
            }
            let Some((key, text)) = row else { continue };
            // Button: the box at -9 grows around the icon (3-grid caps 12
            // texels of 34); the action box follows it.
            let key_w = self.text_width(lib, base + 6, key);
            let key_box = (key_w + 18.0).max(34.0);
            let text_w = self.text_width(lib, base + 4, text);
            let text_x = -9.0 + key_box + 2.0;
            let text_box = text_w + 22.0;
            for (id, x, w) in [(base + 2, -9.0, key_box), (base + 1, text_x, text_box)] {
                if let Some(o) = self.layout.override_mut(lib, id) {
                    o.position[0] = Some(x);
                    o.scale[0] = Some(w / 34.0);
                }
            }
            for id in [base + 5, base + 6] {
                if let Some(o) = self.layout.override_mut(lib, id) {
                    o.message = Some(MessageSource::BankEvent { bank: self.bank.clone(), event: key });
                    o.position[0] = Some(-9.0 + (key_box - key_w) * 0.5);
                }
            }
            for id in [base + 3, base + 4] {
                if let Some(o) = self.layout.override_mut(lib, id) {
                    o.message = Some(MessageSource::BankEvent { bank: self.bank.clone(), event: text });
                    o.position[0] = Some(text_x + 11.0);
                }
            }
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if !self.visible {
            return 0;
        }
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tutorial_sets() {
        let mut b = vec![0u8; 4 + 0x48];
        b[0] = 1;
        let mut put = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
        put(4, 2);
        put(8, 0x10);
        put(12, 0x711B_AE0E);
        put(16, 0x061C_9E98);
        put(4 + 0x28, 0x004D_1CDB);
        put(4 + 0x2C, 0x774A_2C4D);
        let s = parse_sets(&b);
        assert_eq!(s, vec![TutorialEntry { id: 0x10, rows: vec![(0x711B_AE0E, 0x004D_1CDB), (0x061C_9E98, 0x774A_2C4D)] }]);
    }
}
