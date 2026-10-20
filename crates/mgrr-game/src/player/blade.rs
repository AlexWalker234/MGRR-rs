//! Blade Mode on Raiden (`docs/blademode.md`).
//!
//! The exe runs Blade Mode as the `Zangeki*StatePl0010` states of the
//! player state machine (ids 0x30–0x46, `StateMachineFactoryPl0010_create`
//! `0x00B91CC0`): `Zangeki` (0x44, enter `0x00BF1210`, execute `0x00BD2570`,
//! exit `0x00BD2F70`) around `ZangekiReady` (0x43, `0x00BE4C10` /
//! `0x00BE4D00`: map 237 = `8010`), `ZangekiIdle` (0x3D), the button cuts
//! `ZangekiYoko` (0x46, horizontal, light attack: `0x00BE5C40` / `0x00BE6000`)
//! and `ZangekiTate` (0x45, vertical, strong attack: `0x00BE5280` /
//! `0x00BE5640`), the free-angle `ZangekiCut` (0x31, right stick / mouse),
//! `ZangekiMove` (0x40), `ZangekiHold` (0x36) and the Zandatsu / chance /
//! event states (left to subsystem 13).
//!
//! From the exe and data:
//!
//! * entering (`0x00BF1210`) picks the slow mode from the running slow and
//!   the energy (`0x0085C0E0`: 0 in the prologue or without energy, 1 with
//!   energy, 2 in Ripper Mode): none, normal (`+0x528`), strong (`+0x530`) or
//!   chance (`+0x52C`, Blade Mode entered during a "chance" slow);
//! * the ready motion (`0x00BE4D00`) slows to `0xFD` (0.3) from frame
//!   `0xFE`.f0 (2) to f1 (12), then starts the Blade Mode slow
//!   (`0x00BBC0E0`: 180 frames, ease 0.1) with the rates of
//!   `pl0010_battleParameter.bin` `0xFB` (player 0.8) / `0xFC` (world 0.4;
//!   0.04 strong / chance); every cut re-arms it (`0x00BE6000`, ease 0.3);
//! * the button cuts cycle through fixed angle lists (filled at
//!   `0x00BF1210`, `+0x318` / `+0x31C`); `0x00B92AF0` turns an angle into the
//!   cut's screen line (±1000 rotated by angle + 90°, direction alternating),
//!   `0x00BD3AF0` picks the slash motion from the line's direction in 30°
//!   sectors (map ids 0xF2–0x107 = `81xx`);
//! * the energy drains every frame in Blade Mode (`0x00BF24F0` from the
//!   states' execute functions): `0xDC` (3.85 at Normal, 2.8875 … 6.93 by
//!   difficulty) × the equipment factor (`0x00BC4C20`, 1 without upgrades),
//!   never in the prologue (it has its own
//!   500-unit gauge, `+0x3830`) or Ripper Mode; `0x00BC3000` takes it from
//!   the fuel cells, last first (cells of `0xF0` = 400 and `0xEF` = 280);
//! * SFX `core_se_btl_zangeki_in` / `_out`, `core_se_btl_slow_in` / `_out`;
//!   music `bgm_Zangeki_Enter` / `bgm_Zangeki_Exit` (`0x00B92D70`).
//!
//! * the cut's plane (`0x00BD43F0`, called by the slash states at their
//!   frame `+0x70` and on `+0x3E0`): Raiden's root + 1.35 m up, rolled by
//!   the screen line's angle + π, tilted by the aim pitch `+0x374`, sent as
//!   the plane effect (kind 5, ×2); `0x00BD5700` sends effects `0x5F` /
//!   `0x60` on the same line (origin 1.35 × `0x00A926E0` + 3 × `0x00A925A0`
//!   of Raiden, rotated by π about Y and the camera angles `0x01BEA3B0..B8`).
//!
//! Inferred: the cut moment (end of the slash's `Flag0` 0x100 window), the
//! free-cut stick trigger, exit only outside a slash's cut window. The
//! cutter's reach is the request radius the states set on the blade
//! (`0x005EDC60`): 3 m from Zangeki enter, 5 m in the event QTE
//! (`blade::pieces::CUTTER_REACH` / `CUTTER_REACH_WIDE`).

use super::super::blade::slow::Slow;
use super::super::blade::pieces::CutCommand;
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;

/// Animation map ids.
pub mod anim {
    /// `ZangekiReady` (`0x00BE4C10`): `8010`.
    pub const READY: u32 = 237;
    /// Blade Mode stance loop: `8009` (map 235, loop).
    pub const IDLE: u32 = 235;
    /// The held blade's angle poses (`0x00BD6860`): `8032` (map `0x527`) and
    /// `8030` (`0xEF`), 361 frames, frame = the angle in degrees.
    pub const HOLD_NEAR: u32 = 0x527;
    pub const HOLD_FAR: u32 = 0xEF;
    /// The same in the air (`0x00BD6860` with `0x00BBC850` or the context's
    /// `+0x188` off the ground): `8732` (`0x528`) and `8730` (`0x119`).
    pub const AIR_HOLD_NEAR: u32 = 0x528;
    pub const AIR_HOLD_FAR: u32 = 0x119;
    /// In the air (context `+0x188`): the stance `0x13E` `8A02`
    /// (`0x00BD6370` / `0x00BD6680`) and the landing `0x13F` `8A03`
    /// (`ZangekiLanding` `0x00BB6C40`).
    pub const AIR_IDLE: u32 = 0x13E;
    pub const AIR_LANDING: u32 = 0x13F;
}

/// Horizontal cuts (light attack), `+0x318` (`0x00BF1210`), degrees.
pub const YOKO_ANGLES: [f32; 14] = [90.0, -67.5, 67.5, -90.0, 81.0, -112.5, 78.75, -85.5, 119.25, -101.25, 51.75, -108.0, 103.5, -96.75];
/// Vertical cuts (strong attack), `+0x31C`, degrees.
pub const TATE_ANGLES: [f32; 12] = [158.0, 5.4, -153.4, -9.0, 154.55, -13.5, -141.9, 14.2, 153.4, -4.5, -153.4, 1.0];

/// The cut stick's samples kept for the stroke tests (`+0x170`,
/// `StaticArray<Vec2, 20>`, pushed every frame by `0x00BD61B0`).
pub const HISTORY: usize = 20;
/// `0x00BBC9F0`: the cut stick's length cap (`|x| + |y|`).
pub const STICK_CAP: f32 = 1000.0;
/// `0x00BBB5E0`: a stroke's two samples at least this far apart ...
pub const STROKE_LENGTH: f32 = 1200.0;
/// ... within this many samples ...
pub const STROKE_SAMPLES: usize = 7;
/// ... with every sample between within this of their line.
pub const STROKE_WIDTH: f32 = 200.0;
/// `0x00BBB5E0`: samples at least this far out are "on the rim"; while
/// fewer than two stroke cuts were made (`+0x3F4`), a stroke entirely on
/// the rim (the stick swept round) does not cut.
pub const STROKE_RIM: f32 = 950.0;
/// `0x00BBBC20`: a flick: from at least this far out ...
pub const FLICK_LENGTH: f32 = 750.0;
/// ... back within this of the centre (each axis, three samples) ...
pub const FLICK_CENTRE: f32 = 50.0;
/// ... in fewer than this many samples.
pub const FLICK_SAMPLES: usize = 5;
/// `0x00BD5F40`: the aim stick's rate (radians a frame per stick unit,
/// `0x0164970C`) at camera sensitivity 5 (`0x00DA7500` / `0x00DA7570` = 1).
pub const AIM_RATE: f32 = 2.4e-5;
/// `0x00BD5F40` (called by `ZangekiNormal` with 35 / −40): the aim pitch's
/// limits, degrees.
pub const AIM_PITCH: (f32, f32) = (-40.0, 35.0);
/// `0x00BD6DD0`: the cut stick beyond this (`|x| + |y|`) holds the blade
/// at its angle (`ZangekiHold`, 0x36).
pub const HOLD_STICK: f32 = 200.0;

/// Ready's gate frame (`0x00BE4C10`: `+0x40` = 12; `0x00BE4D00` tests the
/// motion against it, and against a literal 12 with the slow mode).
pub const READY_GATE: f32 = 12.0;
/// `ZangekiHold`'s exit (`0x00BB5E40`): its motion slots stop with fade 10
/// (frames). In event kind 8 with event type 0xC the stance slot goes
/// through `0x00808650(10)` instead (not traced, not modelled).
pub const HOLD_EXIT_FADE: f32 = 10.0;
/// `0x00BE6000` / `0x00BE18E0`: frames the next cut waits after a cut
/// entered a target (`DAT_01D61AC4` from the `EntryCutTarget` slot → `+0x8C`).
pub const HIT_WAIT: f32 = 5.0;
/// `0x00BE1500` (`+0x44`): from this frame of `ZangekiCut` the off-centre
/// cut stick holds the blade (`0x00BE18E0`).
pub const CUT_HOLD_FRAME: f32 = 35.0;
/// `0x00BE6000` / `0x00BE5640` / `0x00BE18E0`: the slash frame at which a
/// hit slash re-arms a deep slow, for this many times its time left
/// (`0x01649784`).
pub const REARM_FRAME: f32 = 60.0;
pub const REARM_SCALE: f32 = 5.000_000_5;
/// `0x00BE1500`: the free cut's stroke window (motion frames).
pub const CUT_STROKE_WINDOW: (f32, f32) = (5.0, 30.0);
/// Slash motion frame of the cut (`ZangekiYoko` `+0x70` = 5, the
/// `0x00BD43F0` call in `0x00BE6000`).
pub const CUT_FRAME: f32 = 5.0;
/// Slash motion frame from which the next cut may start; presses before it
/// are kept (`+0x38` = 11, `+0x48` / `+0x4C` buffers).
pub const NEXT_CUT_FRAME: f32 = 11.0;

/// The Blade Mode camera (`CameraFactorGranular.bxm` `SlashAim*`, Raiden's
/// frame: +Z forward, +X to his left): eye, target, field of view.
pub const AIM_EYE: Vec3 = Vec3::new(-1.11, 1.45, -2.14);
pub const AIM_TARGET: Vec3 = Vec3::new(0.0, 1.26, 2.5);
pub const AIM_FOVY: f32 = 28.0;
/// Frames of the camera's ease into the aim (`SlashInterTime`).
pub const AIM_EASE_FRAMES: f32 = 40.0;

/// The slow the Blade Mode entry chose (`+0x528` / `+0x52C` / `+0x530`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlowMode {
    /// No slow (the prologue, no energy): real-time cuts.
    Off,
    /// `+0x528`: rates `0xFB`.f0 / `0xFC`.f0.
    Normal,
    /// `+0x530` (Ripper Mode): f1.
    Strong,
    /// `+0x52C` (entered during a chance slow): f2.
    Chance,
}

/// The retail `0x101` f0 (read by `retail_blade_rows`).
const HOLD_SNAP_DEFAULT: f32 = 2.0;

/// Blade Mode parameters from `pl0010_battleParameter.bin`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BladeParams {
    /// (player, world) rates per mode: normal, strong, chance.
    pub rates: [(f32, f32); 3],
    pub ready_rate: f32,
    pub ready_from: f32,
    pub ready_to: f32,
    /// Energy per frame.
    pub drain: f32,
    /// First fuel cell / other cells.
    pub cell_first: f32,
    pub cell_other: f32,
    /// The event-QTE window of an event action (record `0x104`, read into
    /// `+0x40A0` / `+0x40A8` / `+0x40AC` / `+0x40B0` by `0x00C02660`).
    pub event_window: EventWindow,
    /// Raiden's attack homing (`0x00C02660` → `0x00B7EDD0`: battle
    /// parameters `0x198` reach scale `+0x26C4`, `0x199` vertical scale
    /// `+0x26C8`, `0x19A` highest `+0x26D0`, `0x19B` lowest `+0x26CC`).
    pub homing: [f32; 4],
    /// `ZangekiHold` (`0x00BE2560`): the held angle `+0x3F8` jumps to the
    /// cut stick's angle when they differ by more than this (degrees;
    /// battle parameter `0x101` f0 → `+0x40B4`, `0x00C02660`).
    pub hold_snap: f32,
}

/// An event action's Blade Mode window (`pl0010_battleParameter.bin`
/// `0x104`; RAY's left-arm QTE, `0x00548800`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventWindow {
    /// f0: the slow's rate (player and world), and the target player rate
    /// at or below which the count runs (`+0x40A0`, 0.01).
    pub rate: f32,
    /// f1: the count's start (`+0x40A8`, 100 frames).
    pub count: f32,
    /// f2 / f3: a press counts while the count is in
    /// `(count − f3, count − f2)` (`+0x40AC` 10, `+0x40B0` 99).
    pub open_after: f32,
    pub close_after: f32,
}

impl Default for EventWindow {
    fn default() -> Self {
        EventWindow { rate: 0.01, count: 100.0, open_after: 10.0, close_after: 99.0 }
    }
}

/// The event QTE in Blade Mode (`ZangekiEventQte`, child 0x34 of `Zangeki`:
/// enter `0x00BCDBC0`, execute `0x00C05F10`, exit `0x00BCE980`, the event's
/// set-up `0x00BE2090`). An event action calls `0x00B89C20` (return action
/// `+0x3DF4` / step `+0x3DF8`, event `+0x3DF0`, target), which sets action
/// 0x46; its handler (`0x00B896F0`) sets Raiden's kind `+0x40C8` = 8 and asks
/// for `Zangeki`, whose entry (`0x00BF1210`) picks this child for kind 8.
pub mod event_qte {
    /// Raiden's kind `+0x40C8` in an event QTE.
    pub const KIND: u32 = 8;
    /// The left-arm QTE's event (`0x00548800` → `0x00B89C20(0xF8, 4, 0x24, …)`).
    pub const ARM: u32 = 0x24;
    /// The return action and step (`+0x3DF4` / `+0x3DF8`) of `ARM`.
    pub const ARM_RETURN: (u32, u32) = (0xF8, 4);
    /// The window's slow (`0x00B89DB0`: `0x01648544` = 140 frames, ease 0.3,
    /// with the 斬 display).
    pub const WINDOW_SLOW_FRAMES: f32 = 140.0;
    pub const WINDOW_SLOW_EASE: f32 = 0.3;
    /// The window keeps the slow's timer at 5 while its count runs, then
    /// sets it to 0 (`0x00B7AB30`, only while a slow runs).
    pub const WINDOW_KEEP: f32 = 5.0;
    /// The enter's Blade Mode slow for `ARM` (`0x00BBC0E0`: 180 frames, ease
    /// 0.3, the rates by the context's chance / strong flags).
    pub const ENTER_EASE: f32 = 0.3;
}

impl Default for BladeParams {
    /// The retail values (Normal difficulty).
    fn default() -> Self {
        BladeParams { rates: [(0.8, 0.4), (0.8, 0.04), (0.8, 0.04)], ready_rate: 0.3, ready_from: 2.0, ready_to: 12.0, drain: 3.85, cell_first: 400.0, cell_other: 280.0, event_window: EventWindow::default(), homing: [0.5, 1.0, 2.0, -0.5], hold_snap: HOLD_SNAP_DEFAULT }
    }
}

impl BladeParams {
    /// Reads the table (`difficulty` 1 = Normal).
    pub fn from_table(t: &BattleParams, difficulty: u32) -> BladeParams {
        let d = BladeParams::default();
        let f = |id: u32, col: usize, def: f32| t.float(id, col).unwrap_or(def);
        BladeParams {
            rates: [
                (f(0xFB, 0, d.rates[0].0), f(0xFC, 0, d.rates[0].1)),
                (f(0xFB, 1, d.rates[1].0), f(0xFC, 1, d.rates[1].1)),
                (f(0xFB, 2, d.rates[2].0), f(0xFC, 2, d.rates[2].1)),
            ],
            ready_rate: f(0xFD, 0, d.ready_rate),
            ready_from: f(0xFE, 0, d.ready_from),
            ready_to: f(0xFE, 1, d.ready_to),
            drain: t.float_for_difficulty(0xDC, difficulty).unwrap_or(d.drain),
            cell_first: f(0xF0, 0, d.cell_first),
            cell_other: f(0xEF, 0, d.cell_other),
            hold_snap: f(0x101, 0, d.hold_snap),
            homing: [f(0x198, 0, d.homing[0]), f(0x199, 0, d.homing[1]), f(0x19A, 0, d.homing[2]), f(0x19B, 0, d.homing[3])],
            event_window: EventWindow {
                rate: f(0x104, 0, d.event_window.rate),
                count: f(0x104, 1, d.event_window.count),
                open_after: f(0x104, 2, d.event_window.open_after),
                close_after: f(0x104, 3, d.event_window.close_after),
            },
        }
    }

    fn rates(&self, mode: SlowMode) -> (f32, f32) {
        match mode {
            SlowMode::Off | SlowMode::Normal => self.rates[0],
            SlowMode::Strong => self.rates[1],
            SlowMode::Chance => self.rates[2],
        }
    }
}

/// Raiden's Blade Mode energy (`+0x3820` fuel cells: current / max; the
/// prologue's single gauge `+0x3830` / `+0x3834` = 500).
#[derive(Debug, Clone, PartialEq)]
pub struct Energy {
    pub prologue: bool,
    /// (current, max) per fuel cell, first = the energy bar.
    pub cells: Vec<(f32, f32)>,
    pub prologue_value: f32,
    pub prologue_max: f32,
}

impl Energy {
    pub fn new(prologue: bool, params: &BladeParams, extra_cells: usize) -> Energy {
        let mut cells = vec![(params.cell_first, params.cell_first)];
        cells.extend((0..extra_cells).map(|_| (params.cell_other, params.cell_other)));
        Energy { prologue, cells, prologue_value: 500.0, prologue_max: 500.0 }
    }

    /// `0x00BDA020`: the total.
    pub fn total(&self) -> f32 {
        if self.prologue {
            self.prologue_value
        } else {
            self.cells.iter().map(|c| c.0).sum()
        }
    }

    /// `0x00BC3000`: takes `amount`, last cell first.
    pub fn consume(&mut self, amount: f32) {
        if self.prologue {
            self.prologue_value = (self.prologue_value - amount).max(0.0);
            return;
        }
        let mut left = amount;
        for c in self.cells.iter_mut().rev() {
            if c.0 <= 0.0 {
                continue;
            }
            c.0 -= left;
            if c.0 >= 0.0 {
                return;
            }
            left = -c.0;
            c.0 = 0.0;
        }
    }

    /// Zandatsu: every cell (and the prologue gauge) back to full.
    pub fn refill(&mut self) {
        self.prologue_value = self.prologue_max;
        for c in &mut self.cells {
            c.0 = c.1;
        }
    }

    /// The HUD's energy bar (first cell) 0..1 and full extra cells.
    pub fn hud(&self) -> (f32, u32) {
        if self.prologue {
            return ((self.prologue_value / self.prologue_max).clamp(0.0, 1.0), 0);
        }
        let bar = self.cells.first().map_or(0.0, |c| (c.0 / c.1.max(1.0)).clamp(0.0, 1.0));
        let full = self.cells.iter().skip(1).filter(|c| c.0 >= c.1 - 1e-3).count() as u32;
        (bar, full)
    }
}

/// `0x0085C0E0`: 0 in the prologue or without energy, 1 with energy (2 =
/// Ripper Mode, not implemented).
pub fn energy_state(e: &Energy) -> u32 {
    if e.prologue || e.total() <= 0.0 {
        0
    } else {
        1
    }
}

/// What Blade Mode is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// `ZangekiReady`: drawing into the stance (map 237).
    Ready,
    /// The stance loop (`ZangekiIdle`, 0x3D).
    Idle,
    /// The blade held at the cut stick's angle (`ZangekiHold`, 0x36).
    Hold,
    /// Walking in the stance with L3 (`ZangekiMove`, 0x40).
    Move,
    /// No cuts until Blade Mode ends (`ZangekiForbid`, 0x35: its functions
    /// are the base node's; the motion of the moment plays on).
    Forbid,
    /// Touching down from aerial Blade Mode (`ZangekiLanding`, 0x3F:
    /// `0x00BB6C40` / `0x00BB6D20` / `0x00BB6DA0`).
    Landing,
    /// A cut (`ZangekiYoko` 0x46 / `Tate` 0x45 / `Cut` 0x31) along the
    /// screen line.
    Slash { kind: SlashKind, line: (Vec2, Vec2), cut_done: bool },
}

/// The child `Zangeki` picks at entry (`0x00BF1210`): `ZangekiChance`
/// (0x30) whenever a slow is due (`+0x528`: energy, Ripper Mode, or a slow
/// already running — the perfect parry's, a chance slow), else
/// `ZangekiNormal` (0x41: the prologue, no energy). Not ported: Intercept
/// (0x3E, cuttable targets in range), OnParts (0x42, kind 0xC); the event
/// QTE (0x34, kind 8) is `Blade::event`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Child {
    /// `ZangekiChance` (enter `0x00BCD270`, execute `0x00BF89B0`, exit
    /// `0x00BCD2C0`): the Blade Mode slow started at once (`0x00BBC0E0`,
    /// 180 frames, ease 0.1) and its timer held at its start value
    /// (`0x00BBC2A0` → `+0x524`, `0x00BBC310` every frame); Blade Mode is
    /// left, forced (`0x00B92BE0` at 100), when the energy is gone (not in
    /// the prologue) or the slow is out.
    Chance { held: f32 },
    /// `ZangekiNormal` (`0x00BB7550` / `0x00BF1190` / `0x00BCFEC0`): the aim
    /// only; no slow, no drain, no forced exit.
    Normal,
    /// `ZangekiIntercept` (0x3E: init `0x00BCFB70`, execute `0x00BFF980`,
    /// exit `0x00BB6B30`): picked when the Intercept query finds a cuttable
    /// lock-on part (flag 0x10) or a lock-on target is held. R-00 registers
    /// none, so the port never reaches it; its context writers
    /// (`zangeki_writers`) run on its enter / no-target frames / exit.
    Intercept { s: super::zangeki_writers::InterceptState },
    /// `DeadStatePl0010` (work node 0xB, `0x00B812F0`): what `Chance` /
    /// `Intercept` become on their forced leave (`0x00B92BE0(ctx, this,
    /// 100, 1)`); it holds the work's `+0x2F0` until action 0x45's input
    /// leaves (`controller::work_dead`).
    Dead,
}

/// Which slash state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashKind {
    Yoko,
    Tate,
    /// The free cut (strokes, flicks and the stance's button cuts).
    Cut,
}

/// Blade Mode state on the controller.
#[derive(Debug, Clone, PartialEq)]
pub struct Blade {
    pub phase: Phase,
    /// Entered in the air (context `+0x188`, set by `ZangekiReady`'s enter
    /// `0x00BB8000` when the proxy is off the ground; cleared by the
    /// landing's exit).
    pub air: bool,
    /// The landing test of this frame (`+0x3C4`, `0x00BBB500` →
    /// `0x00BBB3A0` → `0x00B86EA0`).
    pub landed: bool,
    pub mode: SlowMode,
    /// `ZangekiChance` / `ZangekiNormal`.
    pub child: Child,
    /// Next entries of the angle lists (`+0x308` / `+0x310`).
    pub yoko: usize,
    pub tate: usize,
    /// The last free cut was a stroke (`+0x568`, set by `ZangekiCut`'s
    /// stroke chain `0x00BE18E0`, cleared by a flick or the button cut
    /// `0x00BBAD20`): the next `ZangekiCut` samples the stick all along.
    pub last_stroke: bool,
    /// The current slash hit something (`SlashFirstHitSlot` → `+0x3E0`,
    /// kept in Yoko `+0x88` / Tate `+0x80` / Cut `+0x1DC`): at slash frame
    /// 60 a running deep slow is re-armed (`0x00BE6000`).
    pub first_hit: bool,
    /// The slash's buffered presses (Yoko / Tate `+0x4C` light, `+0x48`
    /// strong), kept until the chain gate opens.
    pub buf_light: bool,
    pub buf_strong: bool,
    /// Ready's tick counter (`+0x30`, `0x00BE4D00`): counted up each tick;
    /// on the first tick (`<= 1`) Ready asks nothing but the landing.
    pub ready_ticks: u32,
    /// The held blade angle (`+0x3F8`, degrees, 0..360; the button cut out
    /// of the stance runs along it): 90 at entry, each cut's line after it,
    /// eased toward the cut stick while it is held (`ZangekiHold`).
    pub angle: f32,
    /// The ready motion's long slow is due (`+0x88`).
    pub ready_slow_due: bool,
    /// Ready's `+0x34`: the Blade Mode button was pressed during Ready
    /// (`0x00BE4D00`; cleared by the enter `0x00BE4C10`).
    pub ready_press: bool,
    /// Ready's `+0x44`: the motion passed [`READY_GATE`] (`0x00BE4D00`).
    pub ready_past12: bool,
    /// Ready's `+0x84`: the Blade Mode button release timer
    /// ([`super::blade_hold::ready_release`]).
    pub ready_release: f32,
    /// Ticks in Blade Mode.
    pub ticks: u32,
    /// The cut stick's last samples (`+0x170`, oldest first).
    pub history: Vec<Vec2>,
    /// Cuts made by strokes so far (`+0x564`; `+0x3F4` = fewer than 2).
    pub stroke_cuts: u32,
    /// Cuts made in this Blade Mode (`+0x570`).
    pub cut_count: u32,
    /// `ZangekiHold`'s stick amount (`+0x78`) and its target / rate
    /// (`+0x7C` / `+0x80`).
    pub hold: f32,
    hold_target: f32,
    hold_rate: f32,
    /// `ZangekiHold`'s stick of the previous frame (`+0x60` / `+0x68`).
    hold_stick: Vec2,
    /// The current slash's post-hit wait (`+0x8C`, frames) and whether it
    /// is over (`+0x90`).
    pub hit_wait: f32,
    pub hit_gate: bool,
    /// The current slash's next action (`+0x54` of `ZangekiCut`, `+0x48` /
    /// `+0x4C` of Yoko / Tate): decided once, done when the gate opens.
    pub next: Option<Next>,
    /// The aim yaw (`+0x378`): Raiden faces it (`0x00BD2570`).
    pub aim_yaw: f32,
    /// The aim pitch `+0x374` of the state context (radians, ±84°): set
    /// by the Blade Mode aim stick (`0x00BD5F40` → `0x00B8BB40`), not
    /// (`aim`).
    pub pitch: f32,
    /// The spine lean's controllers (`0x00A83330`, `super::spine_aim`);
    /// dropped with the state (released by `0x00BD2F70`).
    pub spine: super::spine_aim::SpineAim,
    /// `ZangekiHold`'s hand-IK fade-in countdown (`+0x84` / `+0x88`).
    pub hold_fade: super::hand_ik::HoldFade,
    /// `ZangekiMove`: the move node's frame, the direction latch
    /// (`+0x5C` / `+0x60`, degrees) and the step to apply this frame.
    pub move_frame: f32,
    pub move_latch: Option<f32>,
    pub move_delta: Vec3,
    /// `DAT_01D618E0` / `DAT_01D61920`: the guide plane `ZangekiMove`
    /// published ([`move_plane`]) and its remaining life.
    pub guide_plane: Option<(Mat4, f32)>,
    /// The context's forbid request `+0x56C` (cleared at Zangeki enter,
    /// `0x00BF1210`; set by `ZangekiOnParts` at its end, `0x00BFFF20`).
    pub forbid: bool,
    /// An event QTE (Raiden's kind `+0x40C8` = 8, `event_qte`): its event
    /// `+0x3DF0`. Blade Mode then ends when the event ends it, not on LT.
    pub event: Option<u32>,
    /// Blade Mode on a boss part (`ZangekiOnParts`, `start_part_blade`):
    /// Raiden's kind `+0x40C8` = 0xF (`0x00BB75F0`, `0x00BFFF20`).
    pub on_parts: bool,
    /// The current slash's Zandatsu window / rumble counter / late re-arm
    /// (`blade_states::SlashExec`), reset by every slash enter.
    pub exec: super::blade_states::SlashExec,
}

/// `ZangekiMove` (`0x00BB6E70` enter, `0x00BE4030` execute).
pub mod moving {
    /// The node "ZangekiMove": (angle°, row, map unit). The row is the cut
    /// stick's x / 1000 (−1..1); `x` is 0 for every child.
    pub const UNITS: [(f32, f32, u32); 18] = [
        (0.0, 0.0, 0x51A),
        (90.0, 0.0, 0x51C),
        (135.0, 0.0, 0x51F),
        (180.0, 0.0, 0x51B),
        (-45.0, 0.0, 0x51E),
        (-90.0, 0.0, 0x51D),
        (0.0, 1.0, 0x50C),
        (90.0, 1.0, 0x50E),
        (135.0, 1.0, 0x511),
        (180.0, 1.0, 0x50D),
        (-45.0, 1.0, 0x510),
        (-90.0, 1.0, 0x50F),
        (0.0, -1.0, 0x513),
        (90.0, -1.0, 0x515),
        (135.0, -1.0, 0x518),
        (180.0, -1.0, 0x514),
        (-45.0, -1.0, 0x517),
        (-90.0, -1.0, 0x516),
    ];
    /// The node "ZangekiMoveCircle" (the whole body walking with the blade
    /// held): (x, angle°, map unit); its parameters are `1 − |cut stick|`
    /// and the held angle `|180 − atan2(x, y − 1)|`.
    pub const CIRCLE: [(f32, f32, u32); 11] = [
        (1.0, 0.0, 0x109),
        (0.0, 0.0, 0x10A),
        (0.0, 45.0, 0x10B),
        (0.0, 90.0, 0x10C),
        (0.0, 135.0, 0x10D),
        (0.0, 160.0, 0x10E),
        (0.0, 170.0, 0x10F),
        (0.0, -160.0, 0x110),
        (0.0, -135.0, 0x111),
        (0.0, -90.0, 0x112),
        (0.0, -45.0, 0x113),
    ];
    /// `|cut stick| / 1000` below this counts as 0 (`0x0163B728`).
    pub const CIRCLE_MIN: f32 = 0.1;
    /// Leave the move when `|x + y|` of the aim stick is below this
    /// (`0x0163B764`); the Idle / Hold states enter it above it.
    pub const STICK_MIN: f32 = 100.0;
    /// Metres a frame per stick unit (`0x016497A8`), times `1 + near`.
    pub const SPEED: f32 = 6.0e-5;
    /// `near = clamp(1 − (|stick|/1000 − 0.2) · 1.25, 0, 1)`.
    pub const NEAR_START: f32 = 0.2;
    pub const NEAR_SCALE: f32 = 1.25;
    /// The node's rate `1.2 − 0.5 · near` (`0x0163B568`, `0x0163B5E4`).
    pub const RATE_BASE: f32 = 1.2;
    pub const RATE_NEAR: f32 = 0.5;
    /// Directions inside these ranges snap to one edge (the exe compares
    /// `−90 − d` with `−45 − d` and `135 − d` with `90 − d`, which always
    /// picks −81° and 99°): (low, high, snapped), degrees.
    pub const SNAP: [(f32, f32, f32); 2] = [(-81.0, -54.0, -81.0), (99.0, 126.0, 99.0)];
    /// While the move node's frame is in (2, 31] (`0x00A94E10`) a snapped
    /// direction is latched.
    pub const LATCH_FRAMES: (f32, f32) = (2.0, 31.0);
}

impl Blade {
    /// Original: 0x00BF1210 (the child pick, `event_qte_state::zangeki_enter_child`)
    /// with Raiden's kind 0 (the plain entry): `intercept_hits` (`+0x5C4`
    /// from the query `0x00C58E90`) or a lock-on target `locked` give
    /// `ZangekiIntercept`, a slow mode (`+0x528`) `ZangekiChance`, else
    /// `ZangekiNormal`. `0x00416DB0()` is taken as 0 (*unresolved*). The
    /// lock-on child 0x42 has no port state and stays `Normal`. Returns the
    /// exe's child id.
    pub fn pick_child(&mut self, intercept_hits: i32, locked: bool) -> u32 {
        let id = crate::player::event_qte_state::zangeki_enter_child(0, intercept_hits, locked, false, self.mode != SlowMode::Off);
        self.child = match id {
            0x30 => Child::Chance { held: 0.0 },
            0x3E => Child::Intercept { s: Default::default() },
            _ => Child::Normal,
        };
        id
    }

    /// `0x00BF1210`: the slow mode at entry.
    pub fn enter(slow: &Slow, energy: &Energy) -> Blade {
        let x = energy_state(energy);
        let mode = if slow.timer > 0.0 && slow.flag {
            SlowMode::Chance
        } else if x == 2 || (slow.timer > 0.0 && !slow.flag) {
            SlowMode::Strong
        } else if x == 1 {
            SlowMode::Normal
        } else {
            SlowMode::Off
        };
        let child = if mode == SlowMode::Off { Child::Normal } else { Child::Chance { held: 0.0 } };
        Blade {
            phase: Phase::Ready,
            mode,
            child,
            yoko: 0,
            tate: 0,
            last_stroke: false,
            first_hit: false,
            buf_light: false,
            buf_strong: false,
            ready_ticks: 0,
            angle: 90.0,
            ready_slow_due: false,
            ready_press: false,
            ready_past12: false,
            ready_release: 0.0,
            ticks: 0,
            history: Vec::with_capacity(HISTORY),
            stroke_cuts: 0,
            cut_count: 0,
            hold: 0.0,
            hold_target: 0.0,
            hold_rate: 0.0,
            hold_stick: Vec2::ZERO,
            hit_wait: 0.0,
            hit_gate: true,
            next: None,
            aim_yaw: 0.0,
            pitch: 0.0,
            spine: Default::default(),
            hold_fade: Default::default(),
            move_frame: 0.0,
            move_latch: None,
            move_delta: Vec3::ZERO,
            guide_plane: None,
            forbid: false,
            event: None,
            on_parts: false,
            air: false,
            landed: false,
            exec: Default::default(),
        }
    }

    /// `0x00BD61B0`: pushes this frame's cut stick (the oldest dropped at
    /// 20).
    pub fn push_stick(&mut self, s: Vec2) {
        if self.history.len() >= HISTORY {
            self.history.remove(0);
        }
        self.history.push(cut_stick(s));
    }

    /// `0x00BBB5E0` then `0x00BBBC20` (`0x00BD6EB0`): a stroke or a flick
    /// in the stick's history makes a free cut: its screen line, the
    /// history cleared, and whether it was a stroke (`+0x568`).
    pub fn stroke_cut(&mut self) -> Option<((Vec2, Vec2), bool)> {
        if let Some(l) = stroke_line(&self.history, self.stroke_cuts < 2, self.cut_count == 0) {
            self.history.clear();
            return Some((l, true));
        }
        if let Some(l) = flick_line(&self.history) {
            self.history.clear();
            return Some((l, false));
        }
        None
    }

    /// Original: 0x00BB5FA0 (the hold amount): the stick's length `m`
    /// (/1000) gives the target `+0x7C` = clamp((m + 1) / 2, 0.5, 1) (0 under
    /// 0.1), the rate `+0x80` = target² (0.4 when 0), and the amount `+0x78`
    /// eases toward the target by rate².
    fn hold_amount(&mut self, s: Vec2) {
        let m = (s * 0.001).length();
        self.hold_target = if m >= 0.1 { ((m + 1.0) * 0.5).clamp(0.5, 1.0) } else { 0.0 };
        self.hold_rate = self.hold_target * self.hold_target;
        if self.hold_rate == 0.0 {
            self.hold_rate = 0.4;
        }
        self.hold += (self.hold_target - self.hold) * self.hold_rate * self.hold_rate;
    }

    /// Original: 0x00BE2410 (ZangekiHold enter): the amount / target / rate
    /// cleared, the stick of this frame kept (`+0x60` / `+0x68`).
    pub fn hold_enter(&mut self, s: Vec2) {
        self.hold = 0.0;
        self.hold_target = 0.0;
        self.hold_rate = 0.0;
        self.hold_stick = cut_stick(s);
    }

    /// Original: 0x00BE2560 (ZangekiHold execute, the angle part).
    /// Returns the pose's angle, or None once the stick is back and the
    /// amount has faded (→ Idle at 25).
    ///
    /// Outside an event QTE (`+0xF0` = 0): the pose takes the angle of the
    /// **previous** frame's stick (`+0x60` / `+0x68`; the held angle
    /// `+0x3F8` while the target is 0); with fewer than two stroke cuts
    /// (`+0x3F4`) the held angle jumps to it when they differ by more than
    /// `snap` degrees (`+0x40B4`); no easing. An amount above 0.1 clears the
    /// stroke / cut counters (`+0x564` / `+0x570`, `+0x3F4` = 1).
    ///
    /// In an event QTE (`+0xF0` set; *inferred* for event `0x24`: its set-up
    /// in `0x00BCDBC0` was not traced) the held angle eases toward the
    /// pose's angle by rate², the pose taken from the previous frame's
    /// stick; a centred stick is replaced by the event's own stick
    /// ([`super::blade_hold::event_centre_stick`]), which the amount reads
    /// and the next frame keeps. No return to Idle in this branch.
    /// The event kind 0xF (`+0x330`) mirrors the stick in both branches.
    ///
    /// An amount above 0.1 counts `+0x4C` up against `+0x50`; the enter
    /// (`0x00BE2410`) leaves `+0x50` = 0 and nothing else writes it, so the
    /// counters clear on the first such frame.
    pub fn hold_tick(&mut self, s: Vec2, snap: f32, h: &super::blade_hold::HoldInputs) -> Option<f32> {
        let s = super::blade_hold::hold_stick_in(cut_stick(s), h.f330);
        let prev = self.hold_stick;
        let pose = if self.event.is_none() {
            self.hold_amount(s);
            if self.hold_target == 0.0 && self.hold < 0.01 {
                return None;
            }
            self.hold_stick = s;
            let want = if self.hold_target == 0.0 { self.angle } else { hold_angle(prev) };
            if self.stroke_cuts < 2 {
                let d = angle_diff(want, self.angle);
                if d.abs() > snap {
                    self.angle = (self.angle + d).rem_euclid(360.0);
                }
            }
            want
        } else {
            let (s, src) = match super::blade_hold::event_centre_stick(s, h) {
                Some((v, true)) => (v, v),
                Some((v, false)) => (v, prev),
                None => (s, prev),
            };
            self.hold_amount(s);
            self.hold_stick = s;
            let want = if self.hold_target == 0.0 { self.angle } else { hold_angle(src) };
            if self.hold_target != 0.0 || self.hold >= 0.01 {
                let d = angle_diff(want, self.angle);
                self.angle = (self.angle + self.hold_rate * d * self.hold_rate).rem_euclid(360.0);
                want
            } else {
                self.angle
            }
        };
        if self.hold > 0.1 {
            self.stroke_cuts = 0;
            self.cut_count = 0;
        }
        Some(pose)
    }

    /// The ready motion's slows at its frames (`0x00BE4D00`); `frame_before`
    /// / `frame` = the ready motion's frame before / after this tick.
    pub fn ready_slows(&mut self, params: &BladeParams, slow: &mut Slow, frame_before: f32, frame: f32) {
        if self.mode == SlowMode::Off {
            return;
        }
        let crossed = |at: f32| frame_before < at && frame >= at;
        if crossed(params.ready_from) {
            slow.timer = 1.0;
            let world = slow.world_rate();
            slow.start(params.ready_to - params.ready_from, params.ready_rate, params.ready_rate * world, false, 0.1);
            self.ready_slow_due = true;
        }
        if self.ready_slow_due && crossed(params.ready_to) {
            self.ready_slow_due = false;
            self.arm_slow(params, slow, 0.1);
        }
    }

    /// `0x00BBC0E0`: the Blade Mode slow, 180 frames (not with no slow mode).
    pub fn arm_slow(&self, params: &BladeParams, slow: &mut Slow, ease: f32) {
        if self.mode == SlowMode::Off {
            return;
        }
        self.slow_for(params, slow, ease, 180.0);
    }

    /// Original: 0x00BBC0E0 (Zangeki_startBladeModeSlow): the timer set to
    /// 1 so the start always replaces the running slow, then `frames` at
    /// the rates of the context's mode (`+0x52C` chance `+0x4070`, `+0x530`
    /// strong `+0x4068`, else normal `+0x4060`; strong's 1 / 1 with
    /// `DAT_01BEA094` bit 0x800 is not ported: no writer of that bit), the
    /// running slow's chance flag kept.
    pub fn slow_for(&self, params: &BladeParams, slow: &mut Slow, ease: f32, frames: f32) {
        slow.timer = 1.0;
        let (player, world) = params.rates(self.mode);
        let flag = slow.flag;
        slow.start(frames, player, world, flag, ease);
    }

    /// `0x00BD5F40`: the aim stick (the left stick; the right one when the
    /// sticks are swapped, `DAT_01B77E30` 1 / 3) turns the aim: yaw −= x · k,
    /// pitch += y · k, the pitch held within −40°..35°. Skipped while L3 is
    /// held (that moves Raiden, `ZangekiMove`) or a cut's slot is busy
    /// (`+0x2F4`).
    pub fn aim(&mut self, stick: Vec2) {
        let k = AIM_RATE;
        self.aim_yaw = wrap_angle(self.aim_yaw - stick.x * k);
        let p = wrap_angle(self.pitch + stick.y * k);
        let (lo, hi) = (AIM_PITCH.0.to_radians(), AIM_PITCH.1.to_radians());
        self.pitch = p.clamp(lo, hi).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Original: 0x00BE5C40 (ZangekiYoko enter, the line part): the next
    /// horizontal angle (`+0x318`, index `+0x308`) and its screen line. The
    /// index starts over (0) unless this Yoko follows a Yoko directly
    /// (`+0x30C`: 1 from Yoko's exit `0x00BB88D0`, counted down by Zangeki's
    /// execute `0x00BD2570` the next frame) or once past 100. The line's
    /// direction (`0x00B92AF0`) alternates with bit 0 of the **vertical**
    /// list's index `+0x310` (an exe quirk: consecutive Yoko cuts keep one
    /// direction).
    pub fn next_yoko(&mut self, chained: bool) -> (f32, (Vec2, Vec2)) {
        if !chained || self.yoko > 100 {
            self.yoko = 0;
        }
        let a = YOKO_ANGLES[self.yoko % YOKO_ANGLES.len()];
        self.yoko += 1;
        (a, screen_line(a, self.tate % 2 == 0))
    }

    /// Original: 0x00BE5280 (ZangekiTate enter, the line part): the next
    /// vertical angle (`+0x31C`, index `+0x310`; reset as Yoko's with
    /// `+0x314` from Tate's exit `0x00BB8640`) and its line `0x00B92A30`:
    /// (0, 1000) → (0, −1000) rotated by the angle, always in that order.
    /// Original: 0x00B92A30
    pub fn next_tate(&mut self, chained: bool) -> (f32, (Vec2, Vec2)) {
        if !chained || self.tate > 100 {
            self.tate = 0;
        }
        let a = TATE_ANGLES[self.tate % TATE_ANGLES.len()];
        self.tate += 1;
        (a, screen_line(a, true))
    }

    /// Original: 0x00BBAD20 (the stance's button cut): the line (0, −1000)
    /// → (0, 1000) rotated by the held angle `+0x3F8`, no alternation;
    /// `+0x568` (the last cut was a stroke) cleared. Requested at 50.
    pub fn held_line(&self) -> (Vec2, Vec2) {
        screen_line(self.angle, false)
    }
}

/// What a slash does next once its gate opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    /// A free cut (stroke or flick) along this screen line.
    Cut((Vec2, Vec2), bool),
    Yoko,
    Tate,
}

/// `0x00DDBA30`: an angle wrapped into −π..π.
fn wrap_angle(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a % t;
    if a > std::f32::consts::PI {
        a -= t;
    } else if a < -std::f32::consts::PI {
        a += t;
    }
    a
}

/// `want − have` in degrees, brought into (−180, 180] by one turn.
fn angle_diff(want: f32, have: f32) -> f32 {
    let mut d = want - have;
    if d > 180.0 {
        d = want - (have + 360.0);
    }
    if d < -180.0 {
        d = want - (have - 360.0);
    }
    d
}

/// `0x00BBC9F0`: the cut stick along its direction with its length
/// `|x| + |y|` capped at 1000 (straight down when centred).
pub fn cut_stick(s: Vec2) -> Vec2 {
    let dir = if s != Vec2::ZERO { s.normalize() } else { Vec2::new(0.0, 1.0) };
    dir * (s.x.abs() + s.y.abs()).min(STICK_CAP)
}

/// `0x00BE2560`: the held angle a cut stick points (degrees, 0..360):
/// `|180 − atan2(x, y − 1)|`.
pub fn hold_angle(s: Vec2) -> f32 {
    (180.0 - s.x.atan2(s.y - 1.0).to_degrees()).abs()
}

/// `0x00BBB5E0`: a stroke in the stick history: two samples more than
/// 1200 apart within 7 samples, every sample between within 200 of their
/// line; with `rim_rule`, not one whose samples are all on the rim. The
/// first cut of a Blade Mode (`first`) moves the line through the screen
/// centre (its ends pushed 100× out from its middle and clipped to the
/// 1000 circle round the middle, `0x00B83EE0`).
pub fn stroke_line(h: &[Vec2], rim_rule: bool, first: bool) -> Option<(Vec2, Vec2)> {
    let n = h.len();
    if n <= 2 {
        return None;
    }
    'outer: for i in 0..n - 1 {
        let pi = h[i];
        for j in i + 1..n {
            if j - i > STROKE_SAMPLES {
                break;
            }
            let pj = h[j];
            if pj.distance(pi) <= STROKE_LENGTH {
                continue;
            }
            let mut rim = true;
            let mut ok = true;
            let (dx, dy) = (pj.x - pi.x, pj.y - pi.y);
            for &pk in &h[i..=j] {
                if rim && pk.length() < STROKE_RIM {
                    rim = false;
                }
                let off = if dx * dx <= dy * dy {
                    pk.x - (pi.x + (pk.y - pi.y) * dx / dy)
                } else {
                    pk.y - (pi.y + (pk.x - pi.x) * dy / dx)
                };
                if off.abs() > STROKE_WIDTH {
                    ok = false;
                    break;
                }
            }
            if rim_rule && rim {
                continue 'outer;
            }
            if ok {
                if !first {
                    return Some((pi, pj));
                }
                let mid = (pi + pj) * 0.5;
                let clip = |p: Vec2| {
                    let far = (p - mid) * 101.0;
                    let toward = if far != Vec2::ZERO { (-far).normalize() } else { Vec2::Y };
                    ray_circle(far, toward, Vec2::ZERO, STICK_CAP).unwrap_or(far)
                };
                return Some((clip(pi), clip(pj)));
            }
        }
    }
    None
}

/// `0x00BBBC20`: a flick released: a sample more than 750 out, then
/// within 5 samples one more than 750 from it that, with the two before
/// it, is back within 50 of the centre: the line from it to the start's
/// opposite.
pub fn flick_line(h: &[Vec2]) -> Option<(Vec2, Vec2)> {
    let n = h.len();
    if n <= 2 {
        return None;
    }
    let near = |p: Vec2| p.x.abs() < FLICK_CENTRE && p.y.abs() < FLICK_CENTRE;
    let (mut cur, mut prev, mut prev2) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO);
    for i in 0..n - 1 {
        let pi = h[i];
        for (j, &pj) in h.iter().enumerate().skip(i + 1) {
            if j > 1 {
                prev2 = prev;
            }
            prev = cur;
            cur = pj;
            if j - i < FLICK_SAMPLES && cur.distance(pi) > FLICK_LENGTH && pi.length() > FLICK_LENGTH && near(cur) && near(prev) && near(prev2) {
                return Some((cur, -pi));
            }
        }
    }
    None
}

/// `0x00B92AF0`: the cut's line on the screen for `angle` degrees: the
/// points (±1000, 0) rotated by angle + 90°, in `swap` order.
pub fn screen_line(angle: f32, swap: bool) -> (Vec2, Vec2) {
    let r = (angle + 90.0).to_radians();
    let (s, c) = r.sin_cos();
    let rot = |x: f32| Vec2::new(c * x, s * x);
    let (a, b) = (rot(-1000.0), rot(1000.0));
    if swap {
        (b, a)
    } else {
        (a, b)
    }
}

/// `0x00BD3AF0` clips the line to this circle (`0x00B83EE0`, `DAT_0163D158`).
const SLASH_CLIP: f32 = 1000.0;
/// `0x00BD3AF0`: a line whose (clipped) middle is nearer the screen centre
/// than this plays the blend set alone (`DAT_0163B764`).
const SLASH_CENTRE: f32 = 100.0;
/// `0x00BD3AF0`: the sector motion's weight is the middle's distance / 900
/// (`DAT_01649564`), at most 1; the blend set has the rest.
const SLASH_MIX: f32 = 1.0 / 900.0;
/// `0x00BD3AF0`: the blend set's weight when it plays alone (`DAT_01640850`).
const SLASH_ALONE: f32 = 0.99;

/// `0x00BB9B10`: the slash blend sets (`0x00A9F560`, ring blend nodes
/// `0x00E36450`; children `0x00A9F600` at (0, angle°, 0)): "GroundSlash"
/// and "AirSlash", (angle, map id).
pub const GROUND_SLASH: [(f32, u32); 10] = [
    (1.0, 0xFA), (0.0, 0xF2), (45.0, 0xF7), (90.0, 0xF4), (135.0, 0xF5),
    (180.0, 0xF9), (-179.0, 0xF1), (-135.0, 0xF8), (-90.0, 0xF3), (-45.0, 0xF6),
];
pub const AIR_SLASH: [(f32, u32); 10] = [
    (1.0, 0x124), (0.0, 0x11C), (45.0, 0x121), (90.0, 0x11E), (135.0, 0x11F),
    (180.0, 0x123), (-179.0, 0x11B), (-135.0, 0x122), (-90.0, 0x11D), (-45.0, 0x120),
];

/// What `0x00BD3AF0` plays for a slash: a sector motion (or none) and the
/// blend set's units with their weights (already times the set's own weight).
#[derive(Debug, Clone, PartialEq)]
pub struct SlashMotion {
    /// The sector motion (`0x00AA4080` on the second slot), weight
    /// `sector_weight`.
    pub sector: Option<u32>,
    pub sector_weight: f32,
    /// The blend set's units (map ids) and weights (`ring_blend_weights` at
    /// the set's parameter, times the set's slot weight).
    pub units: Vec<(u32, f32)>,
}

impl SlashMotion {
    /// The unit that leads the slash's timing: the sector motion, else the
    /// heaviest unit (*inferred*: the states' frame tests read one slot).
    pub fn lead(&self) -> u32 {
        if let Some(id) = self.sector {
            return id;
        }
        self.units.iter().copied().fold((0xF2, -1.0), |a, u| if u.1 > a.1 { u } else { a }).0
    }
}

/// `0x00BB9B10`: the blend set's parameter for `deg` = the line's angle
/// + 90° (wrapped to ±180): nudged off 0..1 to 1 and, near the seam,
/// to −179 / −179.9 / 180.
pub fn slash_blend_param(deg: f32) -> f32 {
    if (0.0..=1.0).contains(&deg) {
        1.0
    } else if deg >= 180.0 || deg <= -179.0 {
        -179.0
    } else if deg < -160.0 {
        -179.9
    } else if deg > 160.0 {
        180.0
    } else {
        deg
    }
}

/// Original: 0x00BD3AF0 (Zangeki_playSlashMotion), 0x00BB9B10 (slash blend)
///
/// The slash motion for a screen line from `p0` to `p1`. The ends are
/// pushed 100× out and clipped to a 1000 circle; the angle is `acos` of the
/// half's direction against +x (negative when it runs up the screen), + 90°.
/// The blend set ("GroundSlash", or "AirSlash" when not `ground`) is always
/// set up at that angle. With the clipped middle nearer the centre than 100
/// it plays alone at weight 0.99; else the sector motion of the angle
/// (±30° windows round 0 / 180 / ±90 / 45 / −135 / −45 / 135, the half of the
/// screen picks the variant; in the air `0xFC..0x107` become `0x126..0x131`)
/// plays at weight distance / 900 (at most 1) and the set at the rest. An
/// angle outside every window plays the set alone, its parameter the
/// unwrapped angle. Raiden's kind `+0x40C8` = 0x13 halves both nodes' speed
/// (`0x00A96030(…, 0.5)`), but 0x13 (a RAY QTE area's kind, `0x00B7E090`)
/// does not last to a slash on the traced paths: Zangeki's enter
/// (`0x00BF1210`) gives it the child OnParts (with a handle) or Normal, whose
/// enters set the kind to 0xF (`0x00BB75F0`) / 1 (`0x00BB7550`), so it is
/// not ported. `0x00E25500(1/30)` fades out Raiden's `Animation::HandIk`
/// post-control (`+0x3BF0`; faded in by `ZangekiMove`'s enter `0x00BB6E70`,
/// out at once by the Zangeki exit `0x00BD2F70`), which the port does not
/// have. Not ported: `0x00A95FB0(0)`.
pub fn slash_motion(p0: Vec2, p1: Vec2, ground: bool) -> SlashMotion {
    let (a, b) = clipped_line_r(p0, p1, SLASH_CLIP);
    let mid = (a + b) * 0.5;
    let d = b - mid;
    let len = d.length().max(1e-6);
    let mut ang = (d.x / len).clamp(-1.0, 1.0).acos();
    if b.y < a.y {
        ang = -ang;
    }
    let raw = (ang + std::f32::consts::FRAC_PI_2).to_degrees();
    let mut deg = raw;
    if deg > 180.0 {
        deg -= 360.0;
    }
    let set: &[(f32, u32); 10] = if ground { &GROUND_SLASH } else { &AIR_SLASH };
    let children: Vec<(f32, f32, f32)> = set.iter().map(|u| (0.0, u.0, 0.0)).collect();
    let units = |param: f32, w: f32| -> Vec<(u32, f32)> {
        let ws = crate::player::motion::ring_blend_weights(&children, 0.0, param, 0.0);
        set.iter().zip(ws).map(|(u, x)| (u.1, x * w)).collect()
    };
    let dist = mid.length();
    if dist < SLASH_CENTRE {
        return SlashMotion { sector: None, sector_weight: 0.0, units: units(slash_blend_param(deg), SLASH_ALONE) };
    }
    let near = |at: f32| (deg - at).abs() < 30.0;
    let id = if deg.abs() < 30.0 {
        if mid.x >= 0.0 { 0xF2 } else { 0x106 }
    } else if near(180.0) {
        if mid.x >= 0.0 { 0xF9 } else { 0x107 }
    } else if near(90.0) {
        if mid.y >= 0.0 { 0x105 } else { 0x103 }
    } else if near(-90.0) {
        if mid.y >= 0.0 { 0x104 } else { 0x102 }
    } else if near(45.0) {
        if mid.y <= 0.0 { 0x100 } else { 0xFF }
    } else if near(-135.0) {
        if mid.y <= 0.0 { 0x101 } else { 0xFE }
    } else if near(-45.0) {
        if mid.x <= 0.0 { 0xF6 } else { 0xFD }
    } else if near(135.0) {
        0xF5
    } else {
        return SlashMotion { sector: None, sector_weight: 0.0, units: units(raw, SLASH_ALONE) };
    };
    let id = if ground || !(0xFC..=0x107).contains(&id) { id } else { id - 0xFC + 0x126 };
    let w = (dist * SLASH_MIX).min(1.0);
    SlashMotion { sector: Some(id), sector_weight: w, units: units(slash_blend_param(deg), 1.0 - w) }
}

/// The Blade Mode camera's eye and target for Raiden at `pos` facing `yaw`.
pub fn aim_view(pos: Vec3, yaw: f32) -> (Vec3, Vec3) {
    let r = Quat::from_rotation_y(yaw);
    (pos + r * AIM_EYE, pos + r * AIM_TARGET)
}

/// `0x00BD43F0`: height of the cut plane's origin along Raiden's up axis
/// (`0x016420F8`, from his root).
pub const PLANE_HEIGHT: f32 = 1.35;
/// `0x00BD43F0` sends the plane's effect (request kind 5) scaled by this
/// (`0x00DFFB90(2.0)`).
pub const PLANE_EFFECT_SCALE: f32 = 2.0;
/// The aim pitch `+0x374` limits (`0x00B8BB40`: ±`0x016A22B0` = ±84°).
pub const PITCH_LIMIT: f32 = 1.466_077;
/// The screen-line pre-processing radii of `0x00BD43F0`: both ends are
/// pushed out 100× from the middle, then clipped to a circle of 10000
/// round the screen's origin (`0x00B83EE0`); a line passing within 200 of
/// the screen centre (`0x00B83FB0`) moves the origin by the line's middle
/// / 900 along Raiden's right / up axes.
const LINE_CLIP: f32 = 10000.0;
const CENTRE_RADIUS: f32 = 200.0;
const CENTRE_SHIFT: f32 = 1.0 / 900.0;

/// `0x00B83EE0`: the first point at distance `r` from `c` on the ray from
/// `o` along unit `d` (the start itself when inside), if the ray meets it.
fn ray_circle(o: Vec2, d: Vec2, c: Vec2, r: f32) -> Option<Vec2> {
    let m = o - c;
    let b = d.dot(m);
    let k = m.length_squared() - r * r;
    if k > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - k;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()).max(0.0);
    Some(o + d * t)
}

/// `0x00B83FB0`: the ray from `o` along `d` (not normalised) passes within
/// `r` of `c` (or starts inside).
fn ray_near(o: Vec2, d: Vec2, c: Vec2, r: f32) -> bool {
    let m = o - c;
    let k = m.length_squared() - r * r;
    if k <= 0.0 {
        return true;
    }
    let b = d.dot(m);
    b <= 0.0 && b * b - k >= 0.0
}

/// `0x00BD43F0` (the line part): the clipped ends of a screen line.
fn clipped_line(p0: Vec2, p1: Vec2) -> (Vec2, Vec2) {
    clipped_line_r(p0, p1, LINE_CLIP)
}

/// The ends pushed 100× out from the middle, then clipped to a circle of
/// radius `r` round the screen's origin (`0x00B83EE0`; `0x00BD43F0` 10000,
/// `0x00BD3AF0` 1000).
fn clipped_line_r(p0: Vec2, p1: Vec2, r: f32) -> (Vec2, Vec2) {
    let mid = (p0 + p1) * 0.5;
    let far0 = p0 + (p0 - mid) * 100.0;
    let far1 = p1 + (p1 - mid) * 100.0;
    let toward = |far: Vec2| {
        let d = mid - far;
        if d.length_squared() > 0.0 {
            d.normalize()
        } else {
            Vec2::Y
        }
    };
    let a = ray_circle(far0, toward(far0), Vec2::ZERO, r).unwrap_or(p0);
    let b = ray_circle(far1, toward(far1), Vec2::ZERO, r).unwrap_or(p1);
    (a, b)
}

/// `0x00BD43F0` / `0x00BD5700`: the screen line's angle: `acos` of its
/// half's direction against +x, negative when the line runs up the screen
/// (`p1.y < p0.y`).
pub fn line_angle(p0: Vec2, p1: Vec2) -> f32 {
    let mid = (p0 + p1) * 0.5;
    let d = p1 - mid;
    let len = d.length();
    // `0x00DDBB50`: acos clamped (≤ −1 → π, ≥ 1 → 0).
    let c = if len > 0.0 { d.x * 300.0 / (300.0 * len) } else { 1.0 };
    let a = if c <= -1.0 {
        std::f32::consts::PI
    } else if c >= 1.0 {
        0.0
    } else {
        c.acos()
    };
    if p1.y < p0.y {
        -a
    } else {
        a
    }
}

/// `0x00BD43F0`: the cut plane's frame for Raiden at `pos` facing `yaw`,
/// the screen line `p0` → `p1` (`0x00B92AF0`'s units, centred on the
/// screen) and the aim pitch `+0x374`: origin = root + 1.35 m along his up
/// axis (shifted by the line's middle / 900 along his right / up axes when
/// the line passes within 200 of the screen centre), rotation (row-vector
/// order) roll `angle + π` about Z, the pitch about X, then Raiden's own
/// rotation. The plane is the frame's XZ plane (normal = its Y axis): a
/// horizontal line cuts horizontally. Returns the world matrix.
pub fn plane_frame(pos: Vec3, yaw: f32, p0: Vec2, p1: Vec2, pitch: f32) -> Mat4 {
    let (a, b) = clipped_line(p0, p1);
    let roll = line_angle(a, b);
    let raiden = Quat::from_rotation_y(yaw);
    let up = raiden * Vec3::Y;
    let right = raiden * Vec3::X;
    let mut origin = pos + up * PLANE_HEIGHT;
    // The screen centre in the same units (the exe tests against half the
    // screen size; our lines are centred, so the centre is the origin).
    if ray_near(a, b - a, Vec2::ZERO, CENTRE_RADIUS) {
        let mid = (a + b) * 0.5;
        origin -= up * (mid.y * CENTRE_SHIFT) + right * (mid.x * CENTRE_SHIFT);
    }
    let pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    let rot = raiden * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll + std::f32::consts::PI);
    Mat4::from_rotation_translation(rot, origin)
}

/// Original: 0x00BE4030 (`ZangekiMove`'s plane, the tail of the state)
///
/// The guide plane `ZangekiMove` publishes every frame in `DAT_01D618E0`
/// with a 10-frame life in `DAT_01D61920` (`PLANE_LIFE`): Raiden's root
/// frame (`0x00A12210(-1)`, decomposed into Euler angles and rebuilt), turned
/// about X by the aim pitch `+0x374` and about Z by `wrap((angle + 90°))`
/// (`+0x3F8`, `0x00DDBA30`), its origin 1.35 m (`PLANE_HEIGHT`) up his up
/// axis. The same frame `Et0006`'s refresh builds (`0x00BBB050`).
pub fn move_plane(root: Mat4, aim_pitch: f32, angle_deg: f32) -> Mat4 {
    let (_, rot, pos) = root.to_scale_rotation_translation();
    let up = rot * Vec3::Y;
    let roll = crate::boss::lookat::wrap((angle_deg + 90.0).to_radians());
    let r = rot * Quat::from_rotation_x(aim_pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(r, pos + up * PLANE_HEIGHT)
}

/// `DAT_01D61920`: the frames a published guide plane stays valid (`0x00BE4030`
/// and the other writers set 10, `DAT_0163B618`).
/// `DAT_01D61920`. Readers: the cut-object handler `0x008C3C70` takes its
/// cut origin from the plane while this is above 0, else from the camera
/// (`0x00A12210(0)`); `0x00C450D0` reads the plane's normal.
pub const PLANE_LIFE: f32 = 10.0;

/// Original: 0x00BB9F50 (the slash set-up, its `DAT_01D618B4` / `B8` part)
///
/// The values every slash enter (Yoko / Tate / Cut) leaves in
/// `DAT_01D618B4` / `DAT_01D618B8`: the middle of the clipped screen line
/// (the ends pushed 100× out, clipped to the 10000 circle, as in
/// [`plane_frame`]) times 1/900 (`DAT_01649564`), x then y. Written
/// unconditionally, whether or not the line passes near the centre; `Et0006`'s
/// refresh reads them after a stroke (`0x00BBB050`, context `+0x568`).
pub fn setup_offset(p0: Vec2, p1: Vec2) -> (f32, f32) {
    let (a, b) = clipped_line(p0, p1);
    let mid = (a + b) * 0.5;
    (mid.x * CENTRE_SHIFT, mid.y * CENTRE_SHIFT)
}

/// The cutter's cut matrix during a slash, rebuilt every frame of the
/// slash states (Yoko `0x00BE6000`, Tate `0x00BE5640`, Cut `0x00BE18E0`
/// call it last) and sent to the cutter `Pl001c` (`0x005EE3D0`: its
/// `+0x880`, read by the cut request its sweep writes): Raiden's root
/// frame turned about X by the aim pitch `+0x374` plus `+0x3B0` and about Z
/// by the angle the slash's set-up (`0x00BB9F50`) stored on the cutter
/// (`+0x8D8`), its origin 1.35 m + `+0x3A4` up Raiden's up axis.
/// `+0x3A4` / `+0x3B0` are non-zero only in the event QTE set-up `0x1D`
/// (`0x00BB4D80`: 1.0 and −5°), not R-00's, so they are left out. Unlike
/// the set-up's and the plane effect's frame ([`plane_frame`]) there is no
/// shift by the line's middle, and the first execute overwrites the
/// set-up's matrix, so the cut is made in this frame.
/// The exe's roll is the line angle itself (`0x00BB9F50`); `roll` here is
/// the line angle + π as in [`plane_frame`]: the same plane with the normal
/// reversed, kept so the pieces' push sides stay as before.
/// Original: 0x00BBC390 (Zangeki_updateCutterMatrix)
pub fn cutter_frame(pos: Vec3, yaw: f32, roll: f32, pitch: f32) -> Mat4 {
    let raiden = Quat::from_rotation_y(yaw);
    let origin = pos + raiden * Vec3::Y * PLANE_HEIGHT;
    let pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    let rot = raiden * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(rot, origin)
}

/// The world cut of `angle` for Raiden at `pos` / `yaw` with the aim
/// `pitch`: the cutter's frame ([`cutter_frame`], the line's angle as in
/// `0x00BD43F0`) with Zangeki enter's request radius
/// (`CUTTER_REACH`, `0x00BF1210`).
pub fn cut_command(pos: Vec3, yaw: f32, angle: f32, swap: bool, pitch: f32) -> CutCommand {
    let (p0, p1) = screen_line(angle, swap);
    cut_command_line(pos, yaw, (p0, p1), pitch, crate::blade::pieces::CUTTER_REACH)
}

/// [`cut_command`] for a screen line and the blade's request radius
/// `reach` (`0x005EDC60`: 3 m from Zangeki enter `0x00BF1210`; 5 m in the
/// states `0x00BF90C0`, `0x00BF9C40`, `0x00BFDF60`, `0x00BFE2D0` and the
/// event QTE `0x00BFDBD0`; `ZangekiIntercept` `0x00BCFC90` 5 m, then 0.9 ×
/// the distance to `0x20020`, not ported).
pub fn cut_command_line(pos: Vec3, yaw: f32, (p0, p1): (Vec2, Vec2), pitch: f32, reach: f32) -> CutCommand {
    let (a, b) = clipped_line(p0, p1);
    let m = cutter_frame(pos, yaw, line_angle(a, b) + std::f32::consts::PI, pitch);
    let origin = m.w_axis.truncate();
    let normal = m.y_axis.truncate().normalize();
    let swing = m.x_axis.truncate().normalize();
    CutCommand {
        plane: mgrr_cut::Plane::from_point_normal(origin, normal),
        origin,
        reach,
        swing,
        forward: Vec3::new(yaw.sin(), 0.0, yaw.cos()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The retail rows Blade Mode reads (`0x101` hold snap, `0xFB`..`0xFE`).
    #[test]
    fn setup_offset_is_the_clipped_middle_over_900() {
        // A level line 300 below the centre: its clipped middle stays (0, 300).
        let (x, y) = setup_offset(Vec2::new(-100.0, 300.0), Vec2::new(100.0, 300.0));
        assert!(x.abs() < 1e-3 && (y - 300.0 / 900.0).abs() < 1e-3, "{x} {y}");
    }

    #[test]
    #[ignore]
    fn retail_blade_rows() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        let bytes = vfs.read("pl/pl0010.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let t = mgrr_formats::battle_param::BattleParams::parse(dat.get("pl0010_battleParameter.bin").unwrap()).unwrap();
        for id in [0x101u32, 0xFB, 0xFC, 0xFD, 0xFE] {
            println!("{id:#x}: {:?}", (0..4).map(|c| t.float(id, c)).collect::<Vec<_>>());
        }
        let p = BladeParams::from_table(&t, 1);
        assert_eq!(p.hold_snap, t.float(0x101, 0).unwrap());
    }

    #[test]
    fn slash_sectors() {
        // A cut through the screen centre (the button cuts): the blend set
        // alone at 0.99; a vertical cut (±90°, + 90° = ±180) is the −179 / 180 unit.
        let (a, b) = screen_line(0.0, false);
        let m = slash_motion(a, b, true);
        assert_eq!(m.sector, None);
        let total: f32 = m.units.iter().map(|u| u.1).sum();
        assert!((total - 0.99).abs() < 1e-4, "{total}");
        assert!(matches!(m.lead(), 0xF1 | 0xF9), "{:#x}", m.lead());
        // Between two units (Yoko's 67.5°): two units share the weight.
        let (a, b) = screen_line(67.5, false);
        let m = slash_motion(a, b, true);
        assert_eq!(m.units.iter().filter(|u| u.1 > 1e-4).count(), 2, "{:?}", m.units);
        // Off centre: the sector motion at distance / 900, the set the rest.
        let off = Vec2::new(0.0, 450.0);
        let m = slash_motion(Vec2::new(-1000.0, 0.0) + off, Vec2::new(1000.0, 0.0) + off, true);
        assert!(m.sector.is_some());
        assert!((m.sector_weight - 0.5).abs() < 1e-3, "{}", m.sector_weight);
        let total: f32 = m.units.iter().map(|u| u.1).sum();
        assert!((total - 0.5).abs() < 1e-3, "{total}");
        // Swapping the direction picks the opposite sector.
        let r = slash_motion(Vec2::new(1000.0, 0.0) + off, Vec2::new(-1000.0, 0.0) + off, true);
        assert_ne!(m.sector, r.sector);
        // In the air the half-screen variants move to `0x126..`.
        let side = Vec2::new(450.0, 0.0);
        let air = slash_motion(Vec2::new(0.0, -1000.0) + side, Vec2::new(0.0, 1000.0) + side, false);
        let gr = slash_motion(Vec2::new(0.0, -1000.0) + side, Vec2::new(0.0, 1000.0) + side, true);
        let (a, g) = (air.sector.unwrap(), gr.sector.unwrap());
        if (0xFC..=0x107).contains(&g) {
            assert_eq!(a, g - 0xFC + 0x126);
        } else {
            assert_eq!(a, g);
        }
        // The parameter's nudges (`0x00BB9B10`).
        assert_eq!(slash_blend_param(0.5), 1.0);
        assert_eq!(slash_blend_param(170.0), 180.0);
        assert_eq!(slash_blend_param(-170.0), -179.9);
        assert_eq!(slash_blend_param(-179.5), -179.0);
        assert_eq!(slash_blend_param(30.0), 30.0);
    }

    #[test]
    fn hold_angles() {
        // `0x00BB5FA0`: |180 − atan2(x, y − 1)|: stick up 180°, down 0°,
        // sideways ~90°.
        assert!((hold_angle(Vec2::new(0.0, 1000.0)) - 180.0).abs() < 1e-3);
        assert!(hold_angle(Vec2::new(0.0, -1000.0)).abs() < 1e-3);
        assert!((hold_angle(Vec2::new(1000.0, 0.0)) - 90.0).abs() < 0.1);
    }

    #[test]
    fn button_lists_and_lines() {
        let p = BladeParams::default();
        let mut b = Blade::enter(&Slow::default(), &Energy::new(true, &p, 0));
        // Yoko chained keeps the list and one direction (Tate index even).
        let (a0, l0) = b.next_yoko(false);
        let (a1, l1) = b.next_yoko(true);
        assert_eq!((a0, a1), (YOKO_ANGLES[0], YOKO_ANGLES[1]));
        assert_eq!(l0, screen_line(a0, true));
        assert_eq!(l1, screen_line(a1, true));
        // Not chained: from the start again.
        assert_eq!(b.next_yoko(false).0, YOKO_ANGLES[0]);
        // One Tate makes the Tate index odd: Yoko's line turns round.
        b.next_tate(false);
        assert_eq!(b.next_yoko(false).1, screen_line(YOKO_ANGLES[0], false));
    }

    #[test]
    fn hold_snaps_outside_events() {
        let p = BladeParams::default();
        let mut b = Blade::enter(&Slow::default(), &Energy::new(true, &p, 0));
        b.angle = 90.0;
        let s = Vec2::new(0.0, -1000.0);
        b.hold_enter(s);
        // The pose uses the previous frame's stick; the held angle jumps.
        let pose = b.hold_tick(s, p.hold_snap, &Default::default()).unwrap();
        assert_eq!(pose, hold_angle(cut_stick(s)));
        assert!((b.angle - pose.rem_euclid(360.0)).abs() < 1e-3);
        // Back to centre: the amount fades, then None (-> Idle).
        let mut n = 0;
        while b.hold_tick(Vec2::ZERO, p.hold_snap, &Default::default()).is_some() {
            n += 1;
            assert!(n < 200);
        }
    }

    #[test]
    fn energy_drains_last_cell_first() {
        let p = BladeParams::default();
        let mut e = Energy::new(false, &p, 2);
        e.consume(300.0);
        assert_eq!(e.cells[2].0, 0.0);
        assert_eq!(e.cells[1].0, 260.0);
        assert_eq!(e.hud(), (1.0, 0));
        let mut pro = Energy::new(true, &p, 0);
        pro.consume(100.0);
        assert_eq!(pro.total(), 400.0);
        assert_eq!(energy_state(&pro), 0);
    }

    #[test]
    fn cut_planes_from_the_screen_line() {
        let pos = Vec3::new(3.0, 1.0, -2.0);
        // A horizontal line (Yoko 90°): a horizontal plane at 1.35 m.
        let c = cut_command(pos, 0.3, 90.0, false, 0.0);
        assert!((c.origin - (pos + Vec3::Y * PLANE_HEIGHT)).length() < 1e-4, "{:?}", c.origin);
        assert!(c.plane.normal.y.abs() > 0.999, "{:?}", c.plane.normal);
        // A vertical line: the plane holds Raiden's forward and up.
        let v = cut_command(pos, 0.3, 0.0, false, 0.0);
        let fwd = Vec3::new(0.3f32.sin(), 0.0, 0.3f32.cos());
        assert!(v.plane.normal.dot(fwd).abs() < 1e-4 && v.plane.normal.y.abs() < 1e-4, "{:?}", v.plane.normal);
        // The pitch tilts the horizontal plane about Raiden's right axis.
        let p = cut_command(pos, 0.0, 90.0, false, 0.5);
        assert!((p.plane.normal.y.abs() - 0.5f32.cos()).abs() < 1e-4, "{:?}", p.plane.normal);
        // And is clamped to ±84°.
        let q = cut_command(pos, 0.0, 90.0, false, 3.0);
        assert!((q.plane.normal.y.abs() - PITCH_LIMIT.cos()).abs() < 1e-4);
    }

    #[test]
    fn cutter_frame_has_no_centre_shift() {
        let pos = Vec3::new(1.0, 0.0, 2.0);
        // A line passing near the screen centre but not through it: the
        // effect's frame moves by its middle / 900, the cutter's does not.
        let line = (Vec2::new(-1000.0, 150.0), Vec2::new(1000.0, 150.0));
        let effect = plane_frame(pos, 0.4, line.0, line.1, 0.2);
        let cut = cut_command_line(pos, 0.4, line, 0.2, 3.0);
        let raised = pos + Vec3::Y * PLANE_HEIGHT;
        assert!((cut.origin - raised).length() < 1e-4, "{:?}", cut.origin);
        assert!((effect.w_axis.truncate() - raised).length() > 0.1);
        // Same orientation as the effect's frame.
        assert!(cut.plane.normal.dot(effect.y_axis.truncate()) > 0.9999);
    }

    #[test]
    fn line_angles() {
        assert!(line_angle(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0)).abs() < 1e-6);
        assert!((line_angle(Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0)) - std::f32::consts::PI).abs() < 1e-6);
        assert!((line_angle(Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)) + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
