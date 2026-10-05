//! Raiden's gauge: life bar, energy (Blade Mode fuel) bar and fuel cells.
//!
//! Two classes draw it (`docs/ui.md`):
//!
//! * **`cEnergyGaugeWhiteRaiden`** (`hud_white0022.uid`, UI DAT 4 =
//!   `hud_white`, loader `0x00D23FA0`, init `0x00D3C4E0`, update
//!   `0x00D3C7D0` → `0x00D24020`): the **prologue** (R-00) gauge — a dark
//!   panel with cream scanlines, "RAIDEN", the life bar and "100.0%"; no
//!   energy meter. Life slides by `max(|shown − life| · 0.2, 0.5)` units per
//!   frame; the bar (node 14) is `0.009 + 0.991 · shown / max` wide; a hit
//!   shows the lost part (node 13: x = bar · 240 − 1.5, width = old − bar,
//!   state 12, then state 13 after 30 frames without damage); the
//!   percentage is two strings (`0x00D14440`): node 4 `"%d"`, node 5
//!   `".%d%"`, node 4 right-aligned against node 5's left edge.
//! * **`cDryCellGauge2`** (`hud_black0022.uid`, UI DAT 3 = `hud_black`,
//!   loader `0x00D22B70`, init `0x00D3AD30`, update `0x00D426F0`): every
//!   later chapter — orange life bar (locator 11 stretched), "93.7%" in the
//!   big digit font (nodes 6/7 integer, 8/9 decimal, `0x00D13D50`: the
//!   decimal's locator 5 at `(max ratio − 1) · 280 + 200`, the integer's
//!   locator 4 left of it), the cyan energy bar (21..23), five fuel cells
//!   (`hud_black0021` via locators 71..75), `>FC: <state>` (message 34:
//!   `HUD_PIECE_37` FULL / 38 MID / 39 LOW / 40 EMPTY, `0x00D2CFE0`) and
//!   `>BP: <points>` (string 44, font 8). States 0/1/2 recolour the energy
//!   parts (MID / LOW / EMPTY), 16 shakes the gauge on damage.
//!
//! Both are mostly drawn by `cUIEx0501` nodes (`strip.rs`): scanlines, red
//! offsets, row jitter. The values come from the caller. The white gauge
//! boots up with the exe's timing (`0x00D3C7D0`; DEVIATION: its body lines
//! `cBodyLine` are not drawn), the prologue boss gauge (`boss_prologue`,
//! `hud_white0023`) blinks in as `0x00D2E0D0`; the black gauge's batteries
//! show their value at once (`0x00D2CFE0`) and post their sounds
//! (`take_sounds`). The item row is hidden.

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use crate::text::{layout_paragraph, layout_string, TextStyle};
use anyhow::Result;
use mgrr_formats::uid::UidDraw;
use mgrr_render::ui::UiDrawList;

/// Packages both gauges need (`hud` lends its atlas parts).
pub const PACKAGES: [&str; 4] = ["hud", "hud_black", "hud_white", "core"];

/// Which class draws the gauge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudStyle {
    /// `cDryCellGauge2` (`hud_black0022`).
    Black,
    /// `cEnergyGaugeWhiteRaiden` (`hud_white0022`), the prologue's.
    White,
}

impl HudStyle {
    /// The gauge of player category `category` (`mgrr_stage::costume`): the
    /// prologue (1) has the white one.
    pub fn for_category(category: u32) -> HudStyle {
        if category == 1 {
            HudStyle::White
        } else {
            HudStyle::Black
        }
    }
}

/// Life units of a full bar (the slide's minimum step is 0.5 unit).
const MAX_LIFE: f32 = 1000.0;
/// Frames the lost-life segment stays after the last hit.
const DAMAGE_HOLD_FRAMES: u32 = 30;
/// The boss gauge's (`0x00D237C0`: 60 frames).
const BOSS_HOLD_FRAMES: u32 = 60;

// hud_white0022 node ids.
mod white {
    pub const LABEL: u32 = 1;
    pub const INTEGER: u32 = 4;
    pub const DECIMAL: u32 = 5;
    pub const DAMAGE: u32 = 13;
    pub const LIFE: u32 = 14;
    pub const ASSIST: u32 = 60;
    pub const PANEL: u32 = 97;
    pub const ICON: u32 = 98;
}

// hud_black0022 node ids.
mod black {
    pub const INTEGER_LOCATOR: u32 = 4;
    pub const DECIMAL_LOCATOR: u32 = 5;
    pub const INTEGER: [u32; 2] = [6, 7];
    pub const DECIMAL: [u32; 2] = [8, 9];
    pub const LIFE: u32 = 11;
    pub const ENERGY: [u32; 3] = [21, 22, 23];
    pub const FC_LABEL: u32 = 32;
    pub const FC_COLON: u32 = 33;
    pub const FC_STATE: u32 = 34;
    pub const FC_STATE_RED: u32 = 35;
    pub const BP_LABEL: u32 = 42;
    pub const BP_COLON: u32 = 43;
    pub const BP_VALUE: u32 = 44;
    pub const BP_GAIN: u32 = 46;
    pub const ITEM_ROW: u32 = 50;
    pub const ASSIST: u32 = 60;
    pub const CELLS: [u32; 5] = [71, 72, 73, 74, 75];
    pub const CELL_GLOW: u32 = 93;
    pub const ICON: u32 = 98;
}

/// The fuel cell's outline (`hud_black0021` node 26): state 3 flashes it.
const CELL_FLASH: u32 = 26;

/// `HUD_PIECE_37..40` (messhud): FULL, MID, LOW, EMPTY.
const FC_FULL: u32 = 0x3C02ADD4;
const FC_MID: u32 = 0x2CBDB045;
const FC_LOW: u32 = 0x5BBA80D3;
const FC_EMPTY: u32 = 0x6D27AEB0;

/// The player gauge with its displayed values.
pub struct PlayerHud {
    pub style: HudStyle,
    pub layout: LayoutInstance,
    /// 0..1
    pub life: f32,
    /// 0..1
    pub energy: f32,
    pub cells: u32,
    pub battle_points: u32,
    /// Life shown (slides towards `life`), in units of `MAX_LIFE`.
    shown_life: f32,
    shown_energy: f32,
    /// Lost-life segment: start ratio and frames since the last hit.
    damage: Option<(f32, u32)>,
    /// Frames not yet simulated (the gauges step at 60 Hz).
    pending: f32,
    /// Boot-up frames counted (`None` = done): the white gauge's sequence
    /// (`0x00D3C7D0` cases 0–6) and the boss gauge's blink-in (`0x00D2E0D0`).
    boot: Option<u32>,
    /// Life units of a full bar (1000 for Raiden, the boss's hit points).
    pub units: f32,
    /// The prologue boss gauge (`hud_white0023`, `cEnemyEnergyGaugePrologue`).
    boss: bool,
    /// Frames the lost-life part stays (30 Raiden, 60 the boss: `0x3C`).
    hold_frames: u32,
    /// Sound effects to post (`take_sounds`).
    sounds: Vec<&'static str>,
    /// Charged batteries / colour state of the last frame (black gauge).
    charged: Option<u32>,
    full: bool,
    /// Energy state shown (0 MID, 1 LOW, 2 EMPTY, 3 FULL).
    fc_state: u32,
    /// Full-scale x of the life locator (black).
    life_full: f32,
    energy_full: [f32; 3],
    decimal_x: f32,
    /// The white gauge's boot-up body lines (`cBodyLine` / `cBodyLineMark`).
    lines: Option<BodyLines>,
    /// Raiden's screen point (layout pixels) for the body lines; set by
    /// the game each frame (`0x00D3C7D0`: the player object's position
    /// projected, `0x00D9FA80`).
    pub body_point: Option<[f32; 2]>,
}

/// `cBodyLine` (`hud0009`, part 4 of the factory `0x018B5878`, load
/// `0x00D20D90`) and two `cBodyLineMark`s (`hud0008`, part 5, `0x00D20E70`)
/// driven by the white gauge's boot-up (`0x00D3C7D0` cases 1–8): after 25
/// frames the mark on Raiden blinks (12 frames, shown while `(f & 3) < 2`);
/// then the line and the end mark blink while the line grows by 0.1 a frame
/// from Raiden towards the gauge's node 98 (`0x00CB5540`: rotated to the
/// target, its end at `start + (target − start) · progress`); at full length
/// node 98 hides and the panel blinks in (state 5); 30 frames after state 5
/// has played all three blink out (shown while `(f & 3) > 2`, 12 frames).
pub struct BodyLines {
    pub line: LayoutInstance,
    pub marks: [LayoutInstance; 2],
    /// 1..8 = the update's cases, 9 = gone.
    case: u8,
    count: u32,
    progress: f32,
    show: [bool; 3],
}

impl BodyLines {
    fn new(lib: &UiLibrary) -> Result<BodyLines> {
        Ok(BodyLines {
            line: LayoutInstance::new(lib, "hud", 0x09)?,
            marks: [LayoutInstance::new(lib, "hud", 0x08)?, LayoutInstance::new(lib, "hud", 0x08)?],
            case: 1,
            count: 0,
            progress: 0.0,
            show: [false; 3],
        })
    }

    /// `0x00CA8620`: count a frame; true (and reset) on reaching `n`.
    fn tick(&mut self, n: u32) -> bool {
        self.count += 1;
        if self.count >= n {
            self.count = 0;
            true
        } else {
            false
        }
    }

    /// One frame; `panel_done` = state 5 has played. Returns true when node
    /// 98 hides (the line arrived).
    fn step(&mut self, panel_in: bool, panel_done: bool) -> bool {
        let f = self.count;
        let mut arrived = false;
        match self.case {
            1 => {
                if self.tick(25) {
                    self.case = 2;
                }
            }
            2 => {
                self.show = [false, f & 3 < 2, false];
                if self.tick(12) {
                    self.case = 3;
                }
            }
            3 => {
                self.show = [f & 3 < 2, true, f & 3 < 2];
                self.progress = (self.progress + 0.1).min(1.0);
                if self.tick(12) {
                    self.case = 4;
                }
            }
            4 => {
                self.progress = (self.progress + 0.1).min(1.0);
                self.show = [true; 3];
                if self.progress >= 1.0 {
                    arrived = true;
                    self.case = 5;
                }
            }
            5 | 6 => {
                self.show = [true; 3];
                if panel_in && panel_done {
                    self.case = 7;
                    self.count = 0;
                }
            }
            7 => {
                self.show = [true; 3];
                if self.tick(30) {
                    self.case = 8;
                }
            }
            8 => {
                self.show = [f & 3 > 2; 3];
                if self.tick(12) {
                    self.case = 9;
                    self.show = [false; 3];
                }
            }
            _ => {}
        }
        arrived
    }

    /// Places the parts between `start` (Raiden) and `target` (node 98).
    fn place(&mut self, start: [f32; 2], target: [f32; 2]) {
        let d = glam::Vec2::new(target[0] - start[0], target[1] - start[1]);
        let len = d.length() * self.progress;
        let angle = d.y.atan2(d.x);
        let end = glam::Vec2::from(start) + d * self.progress;
        self.line.transform = glam::Mat4::from_translation(glam::Vec3::new(start[0], start[1], 0.0)) * glam::Mat4::from_rotation_z(angle);
        // The 9-grid is 3 texels long at scale 1: stretch it to the length.
        for o in &mut self.line.overrides {
            o.scale[0] = Some((len / 3.0).max(0.0));
        }
        self.marks[0].transform = glam::Mat4::from_translation(glam::Vec3::new(start[0], start[1], 0.0));
        self.marks[1].transform = glam::Mat4::from_translation(end.extend(0.0));
    }

    fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut n = 0;
        if self.show[0] && self.progress > 0.0 {
            n += crate::draw::draw_layout(lib, &self.line, list);
        }
        for (k, m) in self.marks.iter().enumerate() {
            if self.show[k + 1] {
                n += crate::draw::draw_layout(lib, m, list);
            }
        }
        n
    }
}

impl PlayerHud {
    /// Needs `PACKAGES` loaded in `lib`.
    pub fn new(lib: &UiLibrary, style: HudStyle) -> Result<PlayerHud> {
        let (package, id) = match style {
            HudStyle::Black => ("hud_black", 0x22),
            HudStyle::White => ("hud_white", 0x22),
        };
        Self::build(lib, style, package, id, false)
    }

    /// The prologue's boss gauge (`cEnemyEnergyGaugePrologue`,
    /// `hud_white0023`, loaded by `0x00D23740`): the white gauge's panel,
    /// name, percentage and bar at the bottom right, fed with the boss's hit
    /// points (`0x00D2E1B0` from the boss's pre-update when the prologue flag
    /// `0x01BEA090` bit 31 is set; RAY: `Em0200_preUpdate` `0x00AEB132`).
    pub fn boss_prologue(lib: &UiLibrary, max_hp: f32) -> Result<PlayerHud> {
        let mut hud = Self::build(lib, HudStyle::White, "hud_white", 0x23, true)?;
        hud.units = max_hp.max(1.0);
        hud.shown_life = hud.units;
        Ok(hud)
    }

    fn build(lib: &UiLibrary, style: HudStyle, package: &str, id: u32, boss: bool) -> Result<PlayerHud> {
        let mut layout = LayoutInstance::new(lib, package, id)?;
        let scale_x = |l: &LayoutInstance, id: u32| l.node(lib, id).map_or(1.0, |i| l.uid(lib).nodes[i].scale[0]);
        let pos_x = |l: &LayoutInstance, id: u32| l.node(lib, id).map_or(0.0, |i| l.uid(lib).nodes[i].position[0]);
        let life_full = scale_x(&layout, black::LIFE);
        let energy_full = black::ENERGY.map(|id| scale_x(&layout, id));
        let decimal_x = match style {
            HudStyle::White => pos_x(&layout, white::DECIMAL),
            // `(max life ratio − 1) · 280 + 200` at the base maximum.
            HudStyle::Black => 200.0,
        };
        match style {
            HudStyle::Black => {
                for s in [29, 7, 0, 28] {
                    layout.play_state(lib, s);
                }
            }
            // Init (`0x00D3C4E0` / `0x00CEDC00`): state 7, the assist label
            // off; the panel comes in with the boot-up sequence.
            HudStyle::White => {
                for s in [7, 0] {
                    layout.play_state(lib, s);
                }
            }
        }
        let mut hud = PlayerHud {
            style,
            layout,
            life: 1.0,
            energy: 1.0,
            cells: 0,
            battle_points: 0,
            shown_life: MAX_LIFE,
            shown_energy: 1.0,
            damage: None,
            pending: 0.0,
            boot: (style == HudStyle::White).then_some(0),
            units: MAX_LIFE,
            boss,
            hold_frames: if boss { BOSS_HOLD_FRAMES } else { DAMAGE_HOLD_FRAMES },
            sounds: Vec::new(),
            charged: None,
            full: false,
            fc_state: u32::MAX,
            life_full,
            energy_full,
            decimal_x,
            lines: if style == HudStyle::White && !boss {
                match BodyLines::new(lib) {
                    Ok(l) => Some(l),
                    Err(e) => {
                        log::warn!("body lines: {e:#}");
                        None
                    }
                }
            } else {
                None
            },
            body_point: None,
        };
        hud.apply(lib);
        Ok(hud)
    }

    /// Advances the gauge by `dt` seconds (60 Hz steps) and the layout.
    pub fn update(&mut self, lib: &UiLibrary, dt: f32) {
        self.pending += dt * 60.0;
        while self.pending >= 1.0 - 1e-4 {
            self.pending -= 1.0;
            self.step(lib);
            let (panel_in, panel_done) = (self.boot.is_none(), self.layout.state_done(lib, 5));
            if let Some(l) = self.lines.as_mut() {
                l.step(panel_in, panel_done);
            }
        }
        self.layout.update(dt);
        self.apply(lib);
        // The lines run from Raiden to node 98 (`0x00CB8AD0`: its world
        // position).
        let target = self.layout.node(lib, white::ICON).map(|i| self.layout.evaluate(lib)[i].world.w_axis);
        if let (Some(l), Some(p), Some(t)) = (self.lines.as_mut(), self.body_point, target) {
            l.place(p, [t.x, t.y]);
            let a = self.layout.tint[3];
            for inst in std::iter::once(&mut l.line).chain(l.marks.iter_mut()) {
                inst.tint[3] = a;
            }
        }
    }

    /// Sound effects the gauge started since the last call (battery
    /// states, `0x00D2CFE0`).
    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sounds)
    }

    /// Whether the boot-up sequence has finished (the panel is in).
    pub fn booted(&self) -> bool {
        self.boot.is_none()
    }

    /// `cDryCellGauge2 +0x300` (`0x00D2CFE0`): set while the batteries'
    /// colour state is 0 (MID / FULL: at least two charged), cleared on LOW /
    /// EMPTY; the gauge's electricity (core EST 355) runs while it is set
    /// (`0x00D426F0`). Black gauge only.
    pub fn charged_state(&self) -> bool {
        self.style == HudStyle::Black && matches!(self.fc_state, 0 | 3)
    }

    /// Plays one of the layout's states (e.g. 16: damage shake).
    pub fn play(&mut self, lib: &UiLibrary, state: u32) {
        self.layout.play_state(lib, state);
    }

    /// One 60 Hz frame of the boot-up, the life slide (`0x00D24020` /
    /// `0x00D237C0`) and the energy (`0x00D2CFE0`: the batteries show
    /// value / maximum every frame, no slide).
    fn step(&mut self, lib: &UiLibrary) {
        if let Some(f) = self.boot {
            let panel = |l: &mut LayoutInstance, v: bool| {
                if let Some(o) = l.override_mut(lib, white::PANEL) {
                    o.visible = Some(v);
                }
            };
            if self.boss {
                // `0x00D2E0D0`: the panel shows on even frames for 5 frames,
                // then state 5.
                panel(&mut self.layout, f.is_multiple_of(2));
                if f >= 4 {
                    panel(&mut self.layout, true);
                    self.layout.play_state(lib, 5);
                    self.boot = None;
                } else {
                    self.boot = Some(f + 1);
                }
            } else {
                // `0x00D3C7D0`: case 1 waits 25 frames, cases 2–4 run the
                // body lines (12 + 12 frames, the 0.1 / frame ramp; DEVIATION:
                // `cBodyLine` / `cBodyLineMark` are not drawn), case 5 blinks
                // the panel 4 frames, then state 5 fades it in.
                const LINES_END: u32 = 25 + 12 + 12 + 1;
                if f >= LINES_END {
                    panel(&mut self.layout, (f - LINES_END).is_multiple_of(2));
                }
                if f >= LINES_END + 4 {
                    panel(&mut self.layout, true);
                    self.layout.play_state(lib, 5);
                    self.boot = None;
                } else {
                    self.boot = Some(f + 1);
                }
            }
        }
        let units = self.units;
        let target = self.life.clamp(0.0, 1.0) * units;
        let shown = self.shown_life;
        if (shown - target).abs() > 1e-4 {
            let step = ((shown - target).abs() * 0.2).max(0.5);
            if shown > target {
                // A hit: show the lost part from where the bar was.
                let old = self.bar(shown / units);
                match &mut self.damage {
                    Some((_, frames)) => *frames = 0,
                    None => {
                        self.damage = Some((old, 0));
                        if self.style == HudStyle::White {
                            self.layout.play_state_where(lib, 12, &|id| id == white::DAMAGE);
                        }
                    }
                }
                self.shown_life = (shown - step).max(target);
            } else {
                self.shown_life = (shown + step).min(target);
            }
        } else if let Some((_, frames)) = &mut self.damage {
            *frames += 1;
            if *frames == self.hold_frames && self.style == HudStyle::White {
                self.layout.play_state_where(lib, 13, &|id| id == white::DAMAGE);
            }
            if *frames > self.hold_frames + 12 {
                self.damage = None;
            }
        }
        self.shown_energy = self.energy.clamp(0.0, 1.0);
    }

    /// The white bar's width ratio: Raiden's `0.009 + 0.991 · ratio`, the
    /// boss's plain ratio (`0x00D237C0`).
    fn bar(&self, ratio: f32) -> f32 {
        if self.boss {
            ratio
        } else {
            bar_ratio(ratio)
        }
    }

    fn apply(&mut self, lib: &UiLibrary) {
        match self.style {
            HudStyle::White => self.apply_white(lib),
            HudStyle::Black => self.apply_black(lib),
        }
    }

    fn apply_white(&mut self, lib: &UiLibrary) {
        let ratio = self.shown_life / self.units;
        let bar = if ratio > 0.0 { self.bar(ratio) } else { 0.0 };
        let l = &mut self.layout;
        if let Some(o) = l.override_mut(lib, white::LIFE) {
            o.scale[0] = Some(bar);
        }
        let damage = self.damage;
        if let Some(o) = l.override_mut(lib, white::DAMAGE) {
            o.visible = Some(damage.is_some());
            if let Some((start, _)) = damage {
                o.scale[0] = Some((start - bar).max(0.0));
                o.position[0] = Some(bar * 240.0 - 1.5);
            }
        }
        if let Some(o) = l.override_mut(lib, white::ICON) {
            o.visible = Some(false);
        }
        let (int, dec) = percent(ratio);
        let dec_text = format!(".{dec}%");
        // The integer ends where the decimal's pen starts: its glyphs plus
        // one letter spacing (`+0xCC` = 260 = the decimal's 251 + 9).
        let dec_w = string_width(lib, l, white::DECIMAL, &dec_text) + node_spacing(lib, l, white::DECIMAL);
        let x = self.decimal_x - dec_w;
        if let Some(o) = l.override_mut(lib, white::DECIMAL) {
            o.text = Some(dec_text);
        }
        if let Some(o) = l.override_mut(lib, white::INTEGER) {
            o.text = Some(int.to_string());
            o.position[0] = Some(x);
        }
        let _ = (white::LABEL, white::ASSIST, white::PANEL);
    }

    fn apply_black(&mut self, lib: &UiLibrary) {
        let ratio = self.shown_life / self.units;
        let (life_full, energy_full, decimal_x) = (self.life_full, self.energy_full, self.decimal_x);
        let shown_energy = self.shown_energy;
        let cells = self.cells;
        // Energy state (`0x00D2CFE0`): with fewer than two charged batteries
        // (bar + cells) the colours go LOW / EMPTY (states 1 / 2), else MID
        // (0); every battery full reads FULL and lights the glow (node 93,
        // state 3).
        let charged = cells + u32::from(shown_energy > 0.0);
        let colours = if charged >= 2 || cells >= 1 {
            0
        } else if shown_energy <= 1e-4 {
            2
        } else if shown_energy < 0.999 {
            1
        } else {
            0
        };
        let full = shown_energy >= 0.999;
        let fc = if full { 3 } else { colours };
        let prev_colours = if self.fc_state == u32::MAX { None } else { Some(self.fc_state.min(2)) };
        if fc != self.fc_state {
            self.fc_state = fc;
            if prev_colours != Some(colours) {
                self.layout.play_state(lib, colours);
                // `0x00D2CFE0`: MID after LOW `battery_blue`, LOW after MID
                // (or at the start) `battery_yellow`.
                match (prev_colours, colours) {
                    (Some(1), 0) => self.sounds.push("core_se_btl_battery_blue"),
                    (None | Some(0), 1) => self.sounds.push("core_se_btl_battery_yellow"),
                    _ => {}
                }
            }
        }
        if let Some(c) = self.charged {
            if charged < c {
                self.sounds.push("core_se_btl_battery_lost");
            }
        }
        self.charged = Some(charged);
        // Every battery full: the glow (node 93) and each cell flash in
        // (state 3) with `core_se_btl_battery_max`; leaving full fades the
        // glow out (state 4).
        if full != self.full {
            if full {
                self.layout.play_state_where(lib, 3, &|id| id == black::CELL_GLOW || id == CELL_FLASH);
                self.sounds.push("core_se_btl_battery_max");
            } else {
                self.layout.play_state_where(lib, 4, &|id| id == black::CELL_GLOW);
            }
            self.full = full;
        }
        let glow = full || self.layout.node(lib, black::CELL_GLOW).is_some_and(|i| matches!(self.layout.clocks[i].window, Some((_, end, false)) if self.layout.clocks[i].time < end));
        let l = &mut self.layout;
        if let Some(o) = l.override_mut(lib, black::LIFE) {
            o.scale[0] = Some(life_full * ratio.max(0.0));
        }
        for (id, full) in black::ENERGY.into_iter().zip(energy_full) {
            if let Some(o) = l.override_mut(lib, id) {
                o.scale[0] = Some(full * shown_energy.max(0.0));
            }
        }
        for (k, id) in black::CELLS.into_iter().enumerate() {
            if let Some(o) = l.override_mut(lib, id) {
                o.visible = Some((k as u32) < cells);
            }
        }
        // Life percentage: the decimal right-aligned at its locator, the
        // integer right-aligned against the decimal's left edge.
        let (int, dec) = percent(ratio);
        let dec_text = format!(".{dec}%");
        let dec_scale = l.node(lib, black::DECIMAL_LOCATOR).map_or(1.0, |i| l.uid(lib).nodes[i].scale[0]);
        // The decimal's pen width (its glyphs plus one letter spacing).
        let dec_w = (string_width(lib, l, black::DECIMAL[0], &dec_text) + node_spacing(lib, l, black::DECIMAL[0])) * dec_scale;
        if let Some(o) = l.override_mut(lib, black::DECIMAL_LOCATOR) {
            o.position[0] = Some(decimal_x);
        }
        if let Some(o) = l.override_mut(lib, black::INTEGER_LOCATOR) {
            o.position[0] = Some(decimal_x - dec_w);
        }
        for id in black::INTEGER {
            if let Some(o) = l.override_mut(lib, id) {
                o.text = Some(int.to_string());
            }
        }
        for id in black::DECIMAL {
            if let Some(o) = l.override_mut(lib, id) {
                o.text = Some(dec_text.clone());
            }
        }
        // ">FC: <state>" and ">BP: <points>": each part where the previous
        // one's pen ends (its width plus its letter spacing), a space after
        // the colon.
        let fc_x = node_x(lib, l, black::FC_LABEL) + message_width(lib, l, black::FC_LABEL, None) + node_spacing(lib, l, black::FC_LABEL);
        let colon_end = fc_x + string_width(lib, l, black::FC_COLON, ":") + node_spacing(lib, l, black::FC_COLON);
        let bp_x = node_x(lib, l, black::BP_LABEL) + message_width(lib, l, black::BP_LABEL, None) + node_spacing(lib, l, black::BP_LABEL);
        let bp_colon_end = bp_x + string_width(lib, l, black::BP_COLON, ":") + node_spacing(lib, l, black::BP_COLON);
        let space = space_width(lib, 0);
        if let Some(o) = l.override_mut(lib, black::FC_COLON) {
            o.text = Some(":".into());
            o.position[0] = Some(fc_x);
        }
        let event = [FC_MID, FC_LOW, FC_EMPTY, FC_FULL][fc as usize];
        if let Some(o) = l.override_mut(lib, black::FC_STATE) {
            o.message = Some(MessageSource::Event { package: "hud".into(), event });
            o.position[0] = Some(colon_end + space);
        }
        if let Some(o) = l.override_mut(lib, black::FC_STATE_RED) {
            o.visible = Some(false);
        }
        if let Some(o) = l.override_mut(lib, black::BP_COLON) {
            o.text = Some(":".into());
            o.position[0] = Some(bp_x);
        }
        let bp = self.battle_points.to_string();
        if let Some(o) = l.override_mut(lib, black::BP_VALUE) {
            o.text = Some(bp);
            o.position[0] = Some(bp_colon_end + space);
        }
        for id in [black::BP_GAIN, black::ITEM_ROW, black::ASSIST, black::ICON] {
            if let Some(o) = l.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        if let Some(o) = l.override_mut(lib, black::CELL_GLOW) {
            o.visible = Some(glow);
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut n = crate::draw::draw_layout(lib, &self.layout, list);
        if let (Some(l), Some(_)) = (&self.lines, self.body_point) {
            n += l.draw(lib, list);
        }
        n
    }
}

/// The white bar's width ratio for a life ratio.
fn bar_ratio(life: f32) -> f32 {
    life * 0.991 + 0.009
}

/// Percentage digits (`0x00D14440` / `0x00D13D50`): the integer part and
/// one decimal, truncated; a sliver of life reads `0.1%`.
pub fn percent(ratio: f32) -> (u32, u32) {
    let r = ratio.clamp(0.0, 1.0);
    let int = (r * 100.0 + 1e-4) as u32;
    let mut dec = ((r * 1000.0 + 1e-3) as u32) % 10;
    if r > 0.0 && r < 0.001 {
        dec = 1;
    }
    (int, dec)
}

fn node_x(lib: &UiLibrary, l: &LayoutInstance, id: u32) -> f32 {
    l.node(lib, id).map_or(0.0, |i| l.overrides[i].position[0].unwrap_or(l.uid(lib).nodes[i].position[0]))
}

/// Letter spacing of a string / message node, in its parent's space.
fn node_spacing(lib: &UiLibrary, l: &LayoutInstance, id: u32) -> f32 {
    let Some(i) = l.node(lib, id) else { return 0.0 };
    let n = &l.uid(lib).nodes[i];
    match &n.draw {
        UidDraw::Text(t) => t.spacing * n.scale[0],
        UidDraw::Message(m) => m.spacing * n.scale[0],
        _ => 0.0,
    }
}

/// Half a MessCommon font cell: `layout_string`'s space.
fn space_width(lib: &UiLibrary, font: u32) -> f32 {
    lib.common.font(font).map_or(8.0, |f| f.width * 0.5)
}

/// Width of `text` in a string node's font and spacing (node space).
fn string_width(lib: &UiLibrary, l: &LayoutInstance, id: u32, text: &str) -> f32 {
    let Some(i) = l.node(lib, id) else { return 0.0 };
    let n = &l.uid(lib).nodes[i];
    let UidDraw::Text(t) = &n.draw else { return 0.0 };
    let b = layout_string(&lib.common, t.font, text, &TextStyle { spacing: t.spacing, line_spacing: 0.0, align: [0, 0] });
    b.size[0] * n.scale[0]
}

/// Width of a message node's text (its own message, or `event` of `hud`).
fn message_width(lib: &UiLibrary, l: &LayoutInstance, id: u32, event: Option<u32>) -> f32 {
    let Some(i) = l.node(lib, id) else { return 0.0 };
    let n = &l.uid(lib).nodes[i];
    let UidDraw::Message(m) = &n.draw else { return 0.0 };
    let Some(mcd) = lib.package(&m.layout).and_then(|p| p.mcd.as_ref()) else { return 0.0 };
    let msg = match event {
        Some(e) => mcd.message_by_event(e),
        None if m.by_event => mcd.message_by_event(m.message),
        None => mcd.message_by_seq(m.message),
    };
    let Some(p) = msg.and_then(|msg| crate::draw::paragraph(msg, m)) else { return 0.0 };
    layout_paragraph(mcd, &lib.common, p, &TextStyle { spacing: m.spacing, line_spacing: m.line_spacing, align: [0, 0] }).size[0] * n.scale[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_truncate() {
        assert_eq!(percent(1.0), (100, 0));
        assert_eq!(percent(0.937), (93, 7));
        assert_eq!(percent(0.0004), (0, 1));
        assert_eq!(percent(0.0), (0, 0));
        assert!((bar_ratio(1.0) - 1.0).abs() < 1e-6);
    }
}
