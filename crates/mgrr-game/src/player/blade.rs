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
//! cutter's reach (the object that slices, the sword's sweep, was not
//! located; the plane of `0x00BD43F0` is used), the free-cut stick trigger,
//! exit only outside a slash's cut window.

use super::super::blade::slow::Slow;
use super::super::blade::pieces::CutCommand;
use crate::input::{action, PadState};
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;

/// Animation map ids.
pub mod anim {
    /// `ZangekiReady` (`0x00BE4C10`): `8010`.
    pub const READY: u32 = 237;
    /// Blade Mode stance loop: `8009` (map 235, loop).
    pub const IDLE: u32 = 235;
}

/// Horizontal cuts (light attack), `+0x318` (`0x00BF1210`), degrees.
pub const YOKO_ANGLES: [f32; 14] = [90.0, -67.5, 67.5, -90.0, 81.0, -112.5, 78.75, -85.5, 119.25, -101.25, 51.75, -108.0, 103.5, -96.75];
/// Vertical cuts (strong attack), `+0x31C`, degrees.
pub const TATE_ANGLES: [f32; 12] = [158.0, 5.4, -153.4, -9.0, 154.55, -13.5, -141.9, 14.2, 153.4, -4.5, -153.4, 1.0];

/// Stick units above which a stick flick cuts (the pad block's digital
/// threshold, 600; inferred use).
pub const FREE_CUT_THRESHOLD: f32 = 600.0;
/// Stick back under this (the radial dead zone, 200) re-arms the free cut.
pub const FREE_CUT_REARM: f32 = 200.0;
/// How far a Blade Mode cut reaches from Raiden's chest (m, inferred).
pub const REACH: f32 = 4.5;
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
}

impl Default for BladeParams {
    /// The retail values (Normal difficulty).
    fn default() -> Self {
        BladeParams { rates: [(0.8, 0.4), (0.8, 0.04), (0.8, 0.04)], ready_rate: 0.3, ready_from: 2.0, ready_to: 12.0, drain: 3.85, cell_first: 400.0, cell_other: 280.0 }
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
    /// The stance loop.
    Idle,
    /// A cut (`ZangekiYoko` / `Tate` / `Cut`) at `angle` degrees.
    Slash { angle: f32, cut_done: bool },
}

/// Blade Mode state on the controller.
#[derive(Debug, Clone, PartialEq)]
pub struct Blade {
    pub phase: Phase,
    pub mode: SlowMode,
    /// Next entries of the angle lists (`+0x308` / `+0x30C`).
    pub yoko: usize,
    pub tate: usize,
    /// Alternating screen-line direction (`+0x310` bit 0).
    pub swap: bool,
    /// Current blade angle (degrees) for the aim line.
    pub angle: f32,
    /// The ready motion's long slow is due (`+0x88`).
    ready_slow_due: bool,
    /// The free cut waits for the stick to come back.
    stick_used: bool,
    /// Ticks in Blade Mode.
    pub ticks: u32,
    /// A cut requested before the current slash allowed the next one.
    pub buffered: Option<f32>,
    /// The aim pitch `+0x374` of the state context (radians, ±84°): set
    /// by the Blade Mode aim stick (`0x00BD5F40` → `0x00B8BB40`), not
    /// ported (stays 0).
    pub pitch: f32,
}

impl Blade {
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
        Blade { phase: Phase::Ready, mode, yoko: 0, tate: 0, swap: false, angle: 90.0, ready_slow_due: false, stick_used: false, ticks: 0, buffered: None, pitch: 0.0 }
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

    /// `0x00BBC0E0`: the Blade Mode slow, 180 frames.
    pub fn arm_slow(&self, params: &BladeParams, slow: &mut Slow, ease: f32) {
        if self.mode == SlowMode::Off {
            return;
        }
        slow.timer = 1.0;
        let (player, world) = params.rates(self.mode);
        let flag = slow.flag;
        slow.start(180.0, player, world, flag, ease);
    }

    /// A cut requested this tick: the next button angle or the stick's.
    pub fn wanted_cut(&mut self, pad: &PadState) -> Option<f32> {
        if pad.pressed(action::LIGHT_ATTACK) {
            let a = YOKO_ANGLES[self.yoko % YOKO_ANGLES.len()];
            self.yoko += 1;
            return Some(a);
        }
        if pad.pressed(action::STRONG_ATTACK) {
            let a = TATE_ANGLES[self.tate % TATE_ANGLES.len()];
            self.tate += 1;
            return Some(a);
        }
        let s = pad.right;
        if s.length() < FREE_CUT_REARM {
            self.stick_used = false;
        } else if !self.stick_used && s.length() >= FREE_CUT_THRESHOLD {
            self.stick_used = true;
            return Some(stick_angle(s));
        }
        None
    }
}

/// Cut angle (degrees, 0 = vertical, ±90 = horizontal) of a stick flick
/// (±1000, +y down): the cut line runs along the flick.
pub fn stick_angle(s: Vec2) -> f32 {
    let dir = s.x.atan2(-s.y).to_degrees(); // 0 = up
    let mut a = -dir;
    while a > 180.0 {
        a -= 360.0;
    }
    while a < -180.0 {
        a += 360.0;
    }
    a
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

/// `0x00BD3AF0`: the slash motion for a screen line from `p0` to `p1`
/// (sector of its direction, ±30°; map ids, `81xx`).
pub fn slash_map_id(p0: Vec2, p1: Vec2) -> u32 {
    let mid = (p0 + p1) * 0.5;
    let d = p1 - mid;
    let len = d.length().max(1e-6);
    let mut ang = (d.x / len).clamp(-1.0, 1.0).acos();
    if p1.y < p0.y {
        ang = -ang;
    }
    let mut deg = (ang + std::f32::consts::FRAC_PI_2).to_degrees();
    if deg > 180.0 {
        deg -= 360.0;
    }
    let near = |a: f32| (deg - a).abs() < 30.0;
    if deg.abs() < 30.0 {
        return if mid.x >= 0.0 { 0xF2 } else { 0x106 };
    }
    if near(180.0) {
        return if mid.x >= 0.0 { 0xF9 } else { 0x107 };
    }
    if near(90.0) {
        return if mid.y >= 0.0 { 0x105 } else { 0x103 };
    }
    if near(-90.0) {
        return if mid.y >= 0.0 { 0x104 } else { 0x102 };
    }
    if near(45.0) {
        return if mid.y <= 0.0 { 0x100 } else { 0xFF };
    }
    if near(-135.0) {
        return if mid.y <= 0.0 { 0x101 } else { 0xFE };
    }
    if near(-45.0) {
        return if mid.x <= 0.0 { 0xF6 } else { 0xFD };
    }
    // 135° (and anything the windows above leave out: the exe blends two
    // motions there, `0x00BB9B10`; DEVIATION: the nearest sector).
    0xF5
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
    let a = ray_circle(far0, toward(far0), Vec2::ZERO, LINE_CLIP).unwrap_or(p0);
    let b = ray_circle(far1, toward(far1), Vec2::ZERO, LINE_CLIP).unwrap_or(p1);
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

/// The world cut of `angle` for Raiden at `pos` / `yaw` with the aim
/// `pitch`: the plane of `0x00BD43F0` (the cut's plane effect, request
/// kind 5 at ×2). The cutter object that slices (the sword's sweep) was
/// not located: the reach stays *inferred* ([`REACH`]).
pub fn cut_command(pos: Vec3, yaw: f32, angle: f32, swap: bool, pitch: f32) -> CutCommand {
    let (p0, p1) = screen_line(angle, swap);
    let m = plane_frame(pos, yaw, p0, p1, pitch);
    let origin = m.w_axis.truncate();
    let normal = m.y_axis.truncate().normalize();
    let swing = m.x_axis.truncate().normalize();
    CutCommand {
        plane: mgrr_cut::Plane::from_point_normal(origin, normal),
        origin,
        reach: REACH,
        swing,
        forward: Vec3::new(yaw.sin(), 0.0, yaw.cos()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_sectors() {
        // Horizontal cuts: the angle list's ±90° give left / right swings.
        let (a, b) = screen_line(90.0, false);
        assert!((a.y).abs() < 1e-3 && (b.y).abs() < 1e-3);
        let id = slash_map_id(a, b);
        assert!((0xF2..=0x107).contains(&id), "{id:#x}");
        // A vertical cut (0°) is in the 0 / 180 sectors.
        let (a, b) = screen_line(0.0, false);
        assert!(matches!(slash_map_id(a, b), 0xF2 | 0x106 | 0xF9 | 0x107), "{:#x}", slash_map_id(a, b));
        // Swapping the direction picks the opposite sector.
        assert_ne!(slash_map_id(a, b), slash_map_id(b, a));
    }

    #[test]
    fn stick_angles() {
        // Flick up: vertical (0°); flick right: horizontal (±90°).
        assert!(stick_angle(Vec2::new(0.0, -1000.0)).abs() < 1e-3);
        assert!((stick_angle(Vec2::new(1000.0, 0.0)).abs() - 90.0).abs() < 1e-3);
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
    fn line_angles() {
        assert!(line_angle(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0)).abs() < 1e-6);
        assert!((line_angle(Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0)) - std::f32::consts::PI).abs() < 1e-6);
        assert!((line_angle(Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)) + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
