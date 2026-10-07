//! "COMBAT RESULTS" (`cResultDispParts`, created by `0x00D32E00` when the
//! results display flag goes up (`0x00D334C0`); init `0x00CF11C0`, update
//! `0x00D32E60` with its rows `0x00D15CF0`; layout `hud0040`).
//!
//! The update is an outer sequence (the panel's frame: 12 + 12 frames, a
//! 10-frame ramp, the title (node 98), a 5-frame blink of node 65, then the
//! panel holds) and, from its fourth step, the rows:
//! 1. the six counted rows (TIME, BP, ZANDATSU, LONGEST COMBO, KILLS, the
//!    sixth) fade in over 10 frames each after their own delays (0, −15, −5,
//!    −20, −10, −25 frames), their values written when a row is in
//!    (`0x00CD7670`: the time as `hh:mm:ss.cc`, the others as numbers or "-"
//!    when the record has no table for them);
//! 2. the bonus rows (NO DAMAGE, NO ALERT, NO KILLS) blink in one after the
//!    other over 11 frames each, the later ones moved up by 34 when an
//!    earlier one is absent;
//! 3. the rows' bonus counters (none in the prologue: its bonuses are 0);
//! 4. BATTLE POINTS with the total (node 9 shown when above 0);
//! 5. the rank: `HUD_COMB_RES_04` .. `08` (S .. D) and the rank stamp
//!    (node states 6 .. 3); then the panel is "in" and a press ends it.
//!
//! DEVIATION: the text reveal effects (`0x00CCDF90` / `0x00CCE0E0`), the
//! frame lines drawn from Raiden (sub-objects 4 / 5) and the counters'
//! slides are not ported; the texts appear whole.

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_render::ui::UiDrawList;

/// The scored record the panel shows (`cResultDispParts +0x320..`, the
/// bonuses `0x00CBE9D0`).
#[derive(Debug, Clone, Default)]
pub struct PanelData {
    /// Seconds (`+0x324`).
    pub time: f32,
    /// The counted rows' values (BP, Zandatsu, combo, kills, the sixth)
    /// with whether the record scores them (`+0x4C0` ..).
    pub counts: [(i32, bool); 5],
    pub time_scored: bool,
    /// NO DAMAGE / NO ALERT / NO KILLS awarded (`+0x388` / `+0x38C` /
    /// `+0x390` ≠ −1).
    pub bonus_rows: [bool; 3],
    /// BATTLE POINTS (`+0x394`).
    pub total: i32,
    /// 0 (S) .. 4 (D) (`+0x3B0`; −1 = none).
    pub rank: i32,
}

/// `0x00CA84A0`: an integer as the HUD prints it — a leading 1 of 10 .. 1999999
/// is the narrow `#`.
pub fn hud_number(v: i32) -> String {
    let ranges: [(i32, usize); 6] = [(1_000_000, 6), (100_000, 5), (10_000, 4), (1_000, 3), (100, 2), (10, 1)];
    if v >= 1 {
        for (base, w) in ranges {
            if (base..2 * base).contains(&v) {
                return format!("#{:0w$}", v - base, w = w);
            }
        }
    } else {
        for (base, w) in ranges {
            if (-2 * base + 1..=-base).contains(&v) {
                return format!("-#{:0w$}", v + base, w = w);
            }
        }
    }
    v.to_string()
}

/// `0x00CD7670` row 0: `hh:mm:ss.cc`.
pub fn time_string(seconds: f32) -> String {
    let s = seconds as i32;
    let cs = ((seconds - s as f32) * 100.0) as i32;
    format!("{:02}:{:02}:{:02}.{:02}", (s / 3600).min(999), (s % 3600) / 60, (s % 3600) % 60, if cs > 999 { 0 } else { cs })
}

// Node ids (`0x00CF11C0` reads them through the layout's id table).
const ROWS: [u32; 6] = [1, 2, 3, 4, 5, 76];
const ROW_VALUES: [(u32, u32); 6] = [(14, 15), (24, 25), (34, 35), (44, 45), (54, 55), (74, 75)];
const BONUS_ROWS: [u32; 3] = [6, 7, 8];
/// Row delays (`0x00D15CF0` case 0: `+0x3CC` .. `+0x3E0`) and the fade
/// length (`0x018B8C1C`); the bonus rows' blink length (`0x018B8C18`).
const ROW_DELAYS: [f32; 6] = [0.0, -15.0, -5.0, -20.0, -10.0, -25.0];
const ROW_FADE: f32 = 10.0;
const BONUS_FADE: f32 = 11.0;
/// The bonus rows' shift when an earlier one is absent (`0x016A0588`), from
/// `0x016B9714` (−34).
const BONUS_SHIFT: f32 = 34.0;
const RANK_LABELS: [&str; 5] = ["HUD_COMB_RES_04", "HUD_COMB_RES_05", "HUD_COMB_RES_06", "HUD_COMB_RES_07", "HUD_COMB_RES_08"];

pub struct ResultPanel {
    pub layout: LayoutInstance,
    data: PanelData,
    /// The outer step (`+0x46C`) and its frame counter (`+0x470`).
    outer: u32,
    count: i32,
    ramp: f32,
    /// The rows' step (`+0x3B8`) and timers (`+0x3C8`, `+0x3CC..`).
    rows: u32,
    clock: f32,
    row_t: [f32; 6],
    row_shown: [bool; 6],
    bonus_t: [f32; 3],
    /// Skipped by a press (`+0x3C0`).
    skip: bool,
    /// The panel is in (`+0x3C4`): a press ends the display.
    pub done: bool,
    /// One-shot sounds for the game to post.
    pub sounds: Vec<&'static str>,
    origin: [f32; 2],
}

impl ResultPanel {
    /// `pos` is the record's `POS_X` / `POS_Y` (`battleresult.bxm`).
    pub fn new(lib: &UiLibrary, data: PanelData, pos: (f32, f32)) -> Result<ResultPanel> {
        let mut layout = LayoutInstance::new(lib, "hud", 0x40)?;
        // `0x00CF11C0`: the rows, bonus rows, total and rank start hidden.
        for id in ROWS.iter().chain(&BONUS_ROWS).chain(&[9, 10, 98, 65]) {
            if let Some(o) = layout.override_mut(lib, *id) {
                o.visible = Some(false);
            }
        }
        // DEVIATION: the panel follows Raiden (`0x00D334C0` eases it toward
        // anchors 6 / 5 / 0 / 9 of the UI's attention list, within x 300..820,
        // y 0..350); the port uses the exe's fixed position (660, 80), plus
        // the record's offset.
        let origin = [660.0 + pos.0, 80.0 + pos.1];
        layout.transform = glam::Mat4::from_translation(glam::Vec3::new(origin[0], origin[1], 0.0));
        Ok(ResultPanel {
            layout,
            data,
            outer: 0,
            count: 0,
            ramp: 0.0,
            rows: 0,
            clock: 0.0,
            row_t: ROW_DELAYS,
            row_shown: [false; 6],
            bonus_t: [0.0; 3],
            skip: false,
            done: false,
            sounds: Vec::new(),
            origin,
        })
    }

    fn show(&mut self, lib: &UiLibrary, id: u32, on: bool) {
        if let Some(o) = self.layout.override_mut(lib, id) {
            o.visible = Some(on);
        }
    }

    fn text(&mut self, lib: &UiLibrary, id: u32, s: &str) {
        if let Some(o) = self.layout.override_mut(lib, id) {
            o.text = Some(s.to_string());
        }
    }

    fn alpha(&mut self, lib: &UiLibrary, id: u32, a: f32) {
        if let Some(o) = self.layout.override_mut(lib, id) {
            o.tint = Some([1.0, 1.0, 1.0, a.clamp(0.0, 1.0)]);
        }
    }

    /// `0x00CD7670`: a counted row's value.
    fn row_value(&mut self, lib: &UiLibrary, i: usize) {
        let s = if i == 0 {
            if self.data.time_scored { time_string(self.data.time) } else { "--:--:--.--".to_string() }
        } else {
            let (v, scored) = self.data.counts[i - 1];
            if scored { hud_number(v) } else { "-".to_string() }
        };
        let (a, b) = ROW_VALUES[i];
        self.text(lib, a, &s);
        self.text(lib, b, &s);
    }

    /// One 60 Hz frame; `skip` is the press of `0x00CE12F0`.
    pub fn update(&mut self, lib: &UiLibrary, skip: bool) {
        // `0x00D32E60`: the outer sequence.
        match self.outer {
            0 => self.outer = 1,
            1 | 2 => {
                self.count += 1;
                if self.count > 12 {
                    self.count = 0;
                    self.outer += 1;
                }
            }
            3 => {
                self.ramp = (self.ramp + 0.1).min(1.0);
                if self.ramp >= 1.0 {
                    self.show(lib, 98, true);
                    self.outer = 4;
                }
            }
            4 => {
                let on = self.count % 2 < 1;
                self.show(lib, 65, on);
                self.count += 1;
                if self.count > 4 {
                    self.count = 0;
                    self.show(lib, 65, true);
                    self.outer = 5;
                }
            }
            _ => {}
        }
        if self.outer > 3 {
            self.rows_update(lib, skip);
        }
        self.layout.transform = glam::Mat4::from_translation(glam::Vec3::new(self.origin[0], self.origin[1], 0.0));
        self.layout.update(1.0 / 60.0);
    }

    /// `0x00D15CF0`.
    fn rows_update(&mut self, lib: &UiLibrary, skip: bool) {
        if skip {
            self.skip = true;
        }
        match self.rows {
            0 => {
                self.sounds.push("core_se_sys_result");
                self.rows = 1;
            }
            1 => {
                self.clock += 1.0;
                for i in 0..6 {
                    if self.clock > 0.0 {
                        let step = if self.skip { ROW_FADE } else { 1.0 };
                        self.row_t[i] = (self.row_t[i] + step).min(ROW_FADE);
                    }
                    if self.row_t[i] > 0.0 {
                        self.show(lib, ROWS[i], true);
                        let a = self.row_t[i] / ROW_FADE;
                        self.alpha(lib, ROWS[i], a);
                        if a >= 1.0 && !self.row_shown[i] {
                            self.row_value(lib, i);
                            self.row_shown[i] = true;
                        }
                    }
                }
                if self.row_t.iter().all(|t| *t >= ROW_FADE) {
                    self.clock = 0.0;
                    self.rows = 2;
                }
            }
            2 => {
                // The bonus rows, one after the other (each starts when the
                // clock passes 11 × the rows before it).
                self.clock += 1.0;
                let mut k = 0.0;
                for (i, t) in self.bonus_t.iter_mut().enumerate() {
                    if !self.data.bonus_rows[i] {
                        continue;
                    }
                    if self.skip {
                        *t = BONUS_FADE;
                    } else if self.clock > BONUS_FADE * k {
                        *t += 1.0;
                        k += 1.0;
                    }
                }
                for i in 0..3 {
                    if self.data.bonus_rows[i] && self.bonus_t[i] > 0.0 {
                        let blink = (self.bonus_t[i] as i32) & 3;
                        let on = blink > 1 || self.bonus_t[i] >= BONUS_FADE;
                        self.show(lib, BONUS_ROWS[i], on);
                    }
                }
                // Rows below an absent one move up (`0x00D15CF0` 7 / 8).
                let up7 = if self.data.bonus_rows[0] { 0.0 } else { BONUS_SHIFT };
                let up8 = up7 + if self.data.bonus_rows[1] { 0.0 } else { BONUS_SHIFT };
                for (id, up) in [(7u32, up7), (8u32, up8)] {
                    if let Some(i) = self.layout.node(lib, id) {
                        let y = self.layout.uid(lib).nodes[i].position[1];
                        if let Some(o) = self.layout.override_mut(lib, id) {
                            o.position[1] = Some(y - up);
                        }
                    }
                }
                if (0..3).all(|i| !self.data.bonus_rows[i] || self.bonus_t[i] >= BONUS_FADE) {
                    self.clock = 0.0;
                    self.rows = 3;
                }
            }
            3 => {
                // The rows' bonus counters: none in the prologue (0x00CBE9D0
                // zeroes the bonuses of phases 0xA00..0xAFF).
                self.rows = 4;
            }
            4 => {
                // BATTLE POINTS (`+0x394`).
                if self.data.total > 0 {
                    self.show(lib, 9, true);
                    let s = hud_number(self.data.total);
                    self.text(lib, 92, &s);
                    self.text(lib, 93, &s);
                }
                self.rows = 5;
            }
            5 => self.rows = 6,
            6 => {
                // The rank letter and its stamp.
                let label = if (0..5).contains(&self.data.rank) { RANK_LABELS[self.data.rank as usize] } else { "HUD_COMB_RES_09" };
                let ev = mgrr_formats::mcd::label_hash(label);
                for id in [85u32, 86, 96, 97] {
                    if let Some(o) = self.layout.override_mut(lib, id) {
                        o.message = Some(MessageSource::Event { package: "hud".into(), event: ev });
                    }
                }
                let state = match self.data.rank {
                    0 => 6,
                    1 => 5,
                    2 => 4,
                    _ => 3,
                };
                self.layout.play_state(lib, state);
                self.show(lib, 10, true);
                self.rows = 7;
                self.done = true;
            }
            _ => {}
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_time() {
        assert_eq!(hud_number(0), "0");
        assert_eq!(hud_number(7), "7");
        assert_eq!(hud_number(1000), "#000");
        assert_eq!(hud_number(1234), "#234");
        assert_eq!(hud_number(2000), "2000");
        assert_eq!(time_string(173.25), "00:02:53.25");
    }
}
