//! The gameplay camera: `cCameraGame` (vtable `0x016A6BC4`, update
//! `0x00DC7BC0`) in its `Camera::StateNormal` state (vtable `0x016C300C`,
//! enter `0x00DC4700`, update `0x00DD1F30`), translated from the exe, driven
//! by the game's camera factor data: `CameraFactorStandard.bxm` (per-motion /
//! phase entries, one entry read by `CameraFactor_readData` `0x00DB0EE0`), the
//! `<Common>` values of `CameraFactorGeneral.bxm` and the sensitivity range of
//! `CameraFactorGranular.bxm`.
//!
//! Per 60 Hz tick, in the exe's order (`docs/player.md` "Camera"):
//!
//! 1. the factor work (`0x00DC25C0`): the entry for the player's motion
//!    (`0x00DAEB80`); on a change the current values become the "from"
//!    block, the entry (over the built-in defaults `0x00DA3530`, by
//!    `ValueFlag` group, `0x00DAE980`) the target, and each of the 7 groups
//!    (fov, distance, pivot offset, pitch, yaw, follow rates, pitch delay)
//!    eases over its `EaseFrame` after its `DelayFrame`; the current values
//!    are lerped with the ease curve `0x00DB51C0` / `0x00DA58C0`
//!    (`0x00DBAFD0`);
//! 2. the angular smoothing rate: 0.15 while Raiden moves, else 0.35;
//!    the "camera handled" flag (`0x00DB82C0`) and R3 (`0x00DA0D70`);
//! 3. `Camera::StateNormal`: field of view; the automatic pitch / yaw
//!    (`0x00DD0E40`: the entry's `AngX` / `AngY` follow, else, while Raiden
//!    runs, the pitch back to 7° and the yaw toward his back); the target
//!    point follow (`0x00DB3540`); the stick / mouse (`0x00DB9880`); the
//!    distance (`0x00DBD4B0`); the angles (`0x00DC4950`: velocity smoothed,
//!    pitch limits); the eye (`0x00DB36C0`);
//! 4. the view (`0x00DD03E0`): the view slide (`0x00DCA7C0`), the wall
//!    test (`0x00DCAD20`), the `+0x928` latch, the pivot offset in camera
//!    space (`0x00DB9090`), the sway (`0x00DBE1B0`, [`FollowCam::end_sway`]).
//!
//! Angles: the exe's pitch (`+0x360`) is positive with the camera above the
//! target looking down; `pitch` here keeps the old convention (+ = looking
//! up) for the callers and is `-ax`. The yaw (`+0x364`) is `atan2(dx, dz)` of
//! the view direction in both.
//!
//! The hand-held sway (`0x00DBE1B0` → [`Sway`]) is wired but its switch
//! (trigger act `CamFlag` "HANDSHAKE") is never set in R-00. DEVIATION: the
//! end step's slide / wall test run before the state blend
//! (`crate::camera_blend` lerps finished views, the exe records).

use crate::collision::CollisionWorld;
use crate::input::PadState;
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_formats::bxm::{Bxm, Node};
use std::f32::consts::{FRAC_PI_2, PI};

/// Height of the followed target point above the feet (`0x00DB3540`,
/// `DAT_0163C148`) and the distance below which it does not move
/// (`DAT_0163CCE0`).
pub const PIVOT_HEIGHT: f32 = 1.4;
pub const FOLLOW_DEADZONE: f32 = 0.01;
/// Eye height smoothing (`0x00DB36C0`: 0.2 a frame, at most 1.7 m off).
pub const EYE_Y_RATE: f32 = 0.2;
pub const EYE_Y_MAX_LAG: f32 = 1.7;
/// Frames the eye height smoothing and the pitch return stay off after
/// camera input (`DAT_0163CB98`).
pub const CONTROL_FRAMES: f32 = 120.0;
/// Stick → angle (`0x00DB9880`): stick units × (1/255) × 0.1, dead zones
/// 0.1 (yaw) / 0.2 (pitch), squared response × 0.4 rad per frame, capped at
/// 8° a frame (`0x00DB89B0` / `0x00DB8A40`).
pub const STICK_SCALE: f32 = 0.1 / 255.0;
pub const YAW_DEADZONE: f32 = 0.1;
pub const PITCH_DEADZONE: f32 = 0.2;
pub const INPUT_GAIN: f32 = 0.4;
pub const INPUT_MAX: f32 = 8.0 * PI / 180.0;
/// Automatic pitch / yaw at most 4° a frame (`0x00DA9380` / `0x00DA93F0`).
pub const AUTO_MAX: f32 = 4.0 * PI / 180.0;
/// Pitch the running camera returns to (`DAT_0164071C`, 7°, exe sign).
pub const RUN_PITCH: f32 = 0.122_173;
/// Angular velocity smoothing step limit (`DAT_0163D8FC`, 3°) and the
/// applied pitch cap (`DAT_0163D308`, 4°).
pub const VEL_STEP_MAX: f32 = 3.0 * PI / 180.0;
pub const PITCH_VEL_MAX: f32 = 4.0 * PI / 180.0;
/// Smoothing rate of the angular velocity (`+0x6E0`): `DAT_0163DAD0`
/// while the player moves, `DAT_0163DEC0` otherwise.
pub const VEL_RATE_MOVING: f32 = 0.15;
pub const VEL_RATE_STILL: f32 = 0.35;
/// `kLowerLimitOfWalk` (the camera's "player moves" test `0x00B95E30`).
pub const MOVE_LIMIT: f32 = 300.0;
/// Wall test (`0x00DCAD20`): sphere radius `DAT_0163DAD0` and the
/// extension past the eye.
pub const WALL_RADIUS: f32 = 0.15;
pub const WALL_EXTEND: f32 = 0.5;

/// `ValueFlag` / `EaseFlag` / `DelayFlag` group bits (`0x00DAE980`): group
/// `g` is bit `31 - g`.
pub const G_FOV: u32 = 0x8000_0000;
pub const G_DIST: u32 = 0x4000_0000;
pub const G_PIVOT: u32 = 0x2000_0000;
pub const G_ANGX: u32 = 0x1000_0000;
pub const G_ANGY: u32 = 0x0800_0000;
pub const G_FOLLOW: u32 = 0x0400_0000;
pub const G_ANGX_DELAY: u32 = 0x0200_0000;
const GROUPS: usize = 7;
/// Group indices (ease states `+0x178 + 0x10·g` of the factor work).
const E_FOV: usize = 0;
const E_DIST: usize = 1;
const E_PIVOT: usize = 2;
const E_ANGX: usize = 3;
const E_ANGY: usize = 4;
const E_FOLLOW: usize = 5;

/// Wraps an angle into [-π, π] (`0x00DDBA30`).
pub fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a;
    while a < -PI {
        a += t;
    }
    while a > PI {
        a -= t;
    }
    a
}

/// `Math_approachAngle` (`0x00DDE210`): `cur + clamp(wrap(target − cur) ·
/// rate, ±max)`, wrapped.
pub fn approach_angle(cur: f32, target: f32, rate: f32, max: f32) -> f32 {
    let d = (wrap(target - cur) * rate).clamp(-max, max);
    wrap(d + cur)
}

/// The S curve `0x00DA58C0`: a blend (`s` < 1) of a linear and a half
/// cosine / sine ramp around 0.5, or a power (`s` ≥ 1).
pub fn s_curve(x: f32, s: f32) -> f32 {
    if x < 0.5 {
        let c = (FRAC_PI_2 * (x + x) + PI).cos() + 1.0;
        if s < 1.0 {
            (s * c + (1.0 - s) * (x + x)) * 0.5
        } else {
            0.5 * c.powf(s)
        }
    } else if x <= 0.5 {
        0.5
    } else {
        let y = (x - 0.5) * 2.0;
        let sn = (FRAC_PI_2 * y).sin();
        if s < 1.0 {
            (s * sn + (1.0 - s) * y) * 0.5 + 0.5
        } else {
            0.5 * sn.powf(1.0 / s) + 0.5
        }
    }
}

/// One ease state (`[duration, elapsed, s, a]`, evaluated by `0x00DB51C0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ease {
    pub dur: f32,
    pub elapsed: f32,
    pub s: f32,
    pub a: f32,
}

impl Ease {
    /// The groups' states (`0x00DC2D20`: s = 0.2, a = 1).
    pub fn group(dur: f32) -> Ease {
        Ease { dur, elapsed: 0.0, s: 0.2, a: 1.0 }
    }

    /// 0..1: `a` > 0 bends the time with a quarter sine (`a` ≥ 1:
    /// `sin^(1/a)`), `a` < 0 with a quarter cosine, then the S curve.
    pub fn value(&self) -> f32 {
        if self.dur == 0.0 {
            return 1.0;
        }
        let t = self.elapsed / self.dur;
        let x = if self.a < 0.0 {
            let a = -self.a;
            let c = (t * FRAC_PI_2 + PI).cos() + 1.0;
            if a < 1.0 {
                a * c + (1.0 - a) * t
            } else {
                c.powf(a)
            }
        } else if self.a == 0.0 {
            t
        } else {
            let sn = (t * FRAC_PI_2).sin();
            if self.a < 1.0 {
                self.a * sn + (1.0 - self.a) * t
            } else {
                sn.powf(1.0 / self.a)
            }
        };
        s_curve(x, self.s)
    }

    /// Steps of the exe's group values (`1 / ((1 − e)·dur + 1)`): the share
    /// of the remaining distance a value moves this frame.
    pub fn step(&self) -> f32 {
        1.0 / ((1.0 - self.value()) * self.dur + 1.0)
    }
}

/// One parameter set in the exe's entry layout (`0x00DB0EE0` offsets
/// `+0x10..+0x59`; defaults `0x00DA3530`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamParams {
    pub fovy: f32,
    pub dist: f32,
    pub follow_h: f32,
    pub follow_v: f32,
    pub pivot: Vec3,
    pub ang_x: f32,
    pub ang_x_range: f32,
    pub ang_x_follow: f32,
    pub ang_x_min: f32,
    pub ang_x_max: f32,
    pub ang_x_delay: f32,
    pub ang_y: f32,
    pub ang_y_range: f32,
    pub ang_y_follow: f32,
    pub ang_y_apply_min: f32,
    pub ang_y_apply_max: f32,
    pub ang_x_type: u8,
    pub ang_y_type: u8,
}

impl Default for CamParams {
    /// The built-in defaults every entry starts from (`0x00DA3530`).
    fn default() -> Self {
        CamParams {
            fovy: 0.872_665,
            dist: 3.0,
            follow_h: 0.18,
            follow_v: 0.15,
            pivot: Vec3::ZERO,
            ang_x: -0.122_173,
            ang_x_range: 0.0,
            ang_x_follow: 1.0,
            ang_x_min: -1.396_26,
            ang_x_max: 1.396_26,
            ang_x_delay: 120.0,
            ang_y: 0.0,
            ang_y_range: 0.0,
            ang_y_follow: 1.0,
            ang_y_apply_min: 0.0,
            ang_y_apply_max: PI,
            ang_x_type: 0,
            ang_y_type: 0,
        }
    }
}

/// An `IncMotion` / `ExcMotion` row: the object (`ObjId`) and a motion number range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionRange {
    pub obj: u32,
    pub min: u32,
    pub max: u32,
}

/// An `IncPhase` row (`0x00DAF120`): phase numbers and, at the boundary phases, sub-phase
/// name hashes (0 = unbounded at that end).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseRange {
    pub min: i16,
    pub max: i16,
    pub sub_min: u32,
    pub sub_max: u32,
}

/// What the entry selection (`0x00DAEB80`) looks at.
#[derive(Clone)]
pub struct SelectCtx<'a> {
    /// The playing motion's object (`0x00DA2880`: the part of its name before `_`; 0x10010
    /// without one) and number.
    pub obj: u32,
    pub motion: u32,
    pub phase: u32,
    /// The running phase's sub-phases and the running one (`0x00D45980` / `0x00D45910`).
    pub subs: &'a crate::phase_order::SubPhaseTable,
    /// The camera's situation bits (`+0x8B8`, MSB first). *Inferred*: nothing in the port sets
    /// them (their writers are not traced), so entries asking for one never apply.
    pub situations: [u32; 8],
    /// Whether an area is on (`0x00DA3440`: the area manager's `vtable +0x24` with kinds 1 / 2;
    /// not traced). *Inferred*: none is, so entries asking for an area never apply.
    pub area_on: &'a dyn Fn(u16) -> bool,
}

/// The object id of Raiden's motions (`pl0010`).
pub const OBJ_RAIDEN: u32 = 0x10010;

/// `0x00DA2880`: splits a motion name `<object>_<hex number>` (the object by `resolve`,
/// `0x009FDE60`); a name without `_` is the number alone on object 0x10010.
pub fn parse_motion_name(name: &str, resolve: impl Fn(&str) -> u32) -> (u32, u32) {
    let hex = |t: &str| u32::from_str_radix(t.trim_start_matches("0x"), 16).unwrap_or(0);
    match name.split_once('_') {
        Some((obj, num)) => (resolve(obj), hex(num)),
        None => (OBJ_RAIDEN, hex(name)),
    }
}

/// One `<Data>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct CamFactor {
    pub name: String,
    /// `Flag` bit 31: the entry takes part in the selection (`0x00DAEB80`).
    pub enabled: bool,
    /// `IncMotion` rows (`0x00DA32D0`): the enabled ones; none = holds always.
    pub inc_motion: Vec<MotionRange>,
    /// `ExcMotion` rows (`0x00DA3330`).
    pub exc_motion: Vec<MotionRange>,
    /// `IncPhase` rows (`0x00DA3390`): the enabled ones; none = holds always.
    pub phases: Vec<PhaseRange>,
    /// `IncAreaFlag` / the first `AreaId` (`0x00DA3440` looks at slot 0 only).
    pub area_flag: u32,
    pub area_id: u16,
    /// `IncSituationFlag` and the four situation bit numbers (`0x00DA34C0`).
    pub situation_flag: u32,
    pub situation_bits: [u8; 4],
    pub value_flag: u32,
    pub ease_flag: u32,
    pub delay_flag: u32,
    pub control_flag: u32,
    pub params: CamParams,
    pub ease: [f32; GROUPS],
    pub delay: [f32; GROUPS],
    pub default_ease_in: f32,
    pub default_ease_out: f32,
}

/// `CameraFactorGeneral.bxm` `<Common>` (+ `<Battle>`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamCommon {
    pub delay_ang_x_by_control: f32,
    /// Degrees, exe sign (pitch limits of `+0x7B0` / `+0x7A0`).
    pub ang_x_min: f32,
    pub ang_x_max: f32,
}

impl Default for CamCommon {
    fn default() -> Self {
        CamCommon { delay_ang_x_by_control: 120.0, ang_x_min: -60.0, ang_x_max: 65.0 }
    }
}

/// The camera factor tables.
#[derive(Debug, Clone, Default)]
pub struct CamFactors {
    pub entries: Vec<CamFactor>,
    pub common: CamCommon,
    pub lock_on: LockOnTable,
}

/// One `CameraFactorEnemy.bxm` entry's lock-on values
/// (`CameraFactorEnemy_readLockOn` `0x00DAF390`: a 0x68-byte record, the
/// runtime table at `PTR_018BC3A0 + 0xD1FC + 0xD8·n`, default record at
/// `+0x107FC`). `ValueFlag` bit `31 − k` enables group `k` of the record,
/// else the default record's values are used (`0x00DA2980`): group 2 the
/// distances (`+0x24` / `+0x28`), 4 the turn-in / direction (`+0x34..+0x40`),
/// 5 the upper look (`+0x44..+0x4C`), 6 the lower look (`+0x50..+0x58`),
/// 8 the overlap escape (`+0x0C` / `+0x10`), 9 the move prediction (`+0x5C`),
/// 11 the pull-back (`+0x60` / `+0x64`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LockOnParams {
    /// `+0x00` / `+0x04`.
    pub value_flag: u32,
    pub control_flag: u32,
    /// `+0x08` `BoundRateY`, `+0x0C` `EscapeOverlapRange`, `+0x10`
    /// `EscapeOverlapYAng`.
    pub bound_rate_y: f32,
    pub escape_overlap_range: f32,
    pub escape_overlap_y_ang: f32,
    /// `+0x14..+0x1C`: `BattleOffsetY`, `BattlePullBackLineY`,
    /// `BattlePullBackDistOffset`.
    pub battle_offset_y: f32,
    pub battle_pull_back_line_y: f32,
    pub battle_pull_back_dist_offset: f32,
    /// `+0x20..+0x30`.
    pub height_base: f32,
    pub dist_min: f32,
    pub dist_max: f32,
    /// Camera elevation (radians, + = above, looking down).
    pub ang_x_base: f32,
    pub ang_x_min: f32,
    /// `+0x34` / `+0x38`: `LockOnIntoTurnYAng`, `LockOnIntoTurnYMargin`.
    pub into_turn_y_ang: f32,
    pub into_turn_y_margin: f32,
    /// `+0x3C` / `+0x40`: angle window between the view and the Raiden →
    /// enemy line (radians).
    pub dir_y_min: f32,
    pub dir_y_max: f32,
    /// `+0x44..+0x58`: the upper / lower look limits (screen fractions).
    pub upper_look_up_begin: f32,
    pub upper_look_up_end: f32,
    pub upper_look_down: f32,
    pub lower_look_down_begin: f32,
    pub lower_look_down_end: f32,
    pub lower_look_up: f32,
    /// `+0x5C..+0x64`.
    pub move_predictive_rate: f32,
    pub pull_back_line_y: f32,
    pub pull_back_dist_offset: f32,
}

impl LockOnParams {
    /// Group `k`'s enable bit (`0x80000000 >> k`, `0x00DA2980`).
    pub fn has(&self, group: u32) -> bool {
        self.value_flag & (0x8000_0000 >> group) != 0
    }

    /// The record the exe reads group `k` from: this one when its bit is
    /// set, else the default record.
    pub fn group<'a>(&'a self, group: u32, default: &'a LockOnParams) -> &'a LockOnParams {
        if self.has(group) {
            self
        } else {
            default
        }
    }
}

/// `CameraFactorEnemy.bxm`: per enemy object id ranges (`IncObj`); entries
/// tied to a phase (`IncPhaseFlag`) are left out.
#[derive(Debug, Clone, Default)]
pub struct LockOnTable {
    pub entries: Vec<LockOnEntry>,
    pub default: LockOnParams,
}

/// (name, object id ranges, values).
pub type LockOnEntry = (String, Vec<(u32, u32)>, LockOnParams);

impl LockOnTable {
    pub fn parse(bytes: &[u8]) -> Result<LockOnTable> {
        let bxm = Bxm::parse(bytes)?;
        let mut t = LockOnTable::default();
        for d in bxm.root.children_named("Data") {
            let p = LockOnParams {
                value_flag: attr_u(d, "ValueFlag"),
                control_flag: attr_u(d, "ControlFlag"),
                bound_rate_y: attr_f(d, "BoundRateY"),
                escape_overlap_range: attr_f(d, "EscapeOverlapRange"),
                escape_overlap_y_ang: attr_f(d, "EscapeOverlapYAng"),
                battle_offset_y: attr_f(d, "BattleOffsetY"),
                battle_pull_back_line_y: attr_f(d, "BattlePullBackLineY"),
                battle_pull_back_dist_offset: attr_f(d, "BattlePullBackDistOffset"),
                height_base: attr_f(d, "LockOnHeightBase"),
                dist_min: attr_f(d, "LockOnDistMin"),
                dist_max: attr_f(d, "LockOnDistMax"),
                ang_x_base: attr_f(d, "LockOnAngXBase"),
                ang_x_min: attr_f(d, "LockOnAngXMin"),
                into_turn_y_ang: attr_f(d, "LockOnIntoTurnYAng"),
                into_turn_y_margin: attr_f(d, "LockOnIntoTurnYMargin"),
                dir_y_min: attr_f(d, "LockOnDirYMin"),
                dir_y_max: attr_f(d, "LockOnDirYMax"),
                upper_look_up_begin: attr_f(d, "LockOnUpperLookUpBegin"),
                upper_look_up_end: attr_f(d, "LockOnUpperLookUpEnd"),
                upper_look_down: attr_f(d, "LockOnUpperLookDown"),
                lower_look_down_begin: attr_f(d, "LockOnLowerLookDownBegin"),
                lower_look_down_end: attr_f(d, "LockOnLowerLookDownEnd"),
                lower_look_up: attr_f(d, "LockOnLowerLookUp"),
                move_predictive_rate: attr_f(d, "LockOnMovePredictiveRate"),
                pull_back_line_y: attr_f(d, "LockOnPullBackLineY"),
                pull_back_dist_offset: attr_f(d, "LockOnPullBackDistOffset"),
            };
            if attr_u(d, "Flag") == 0 {
                t.default = p;
                continue;
            }
            if attr_u(d, "IncPhaseFlag") != 0 {
                continue;
            }
            let objs = ranges(d.child("IncObj"), attr_u(d, "IncObjFlag"), "ObjIdMin", "ObjIdMax");
            t.entries.push((d.attr("Name").unwrap_or_default().to_string(), objs, p));
        }
        Ok(t)
    }

    /// The entry for enemy object `id` (first match), else the default.
    pub fn for_object(&self, id: u32) -> LockOnParams {
        let e = self.entries.iter().find(|(_, r, _)| r.iter().any(|&(a, b)| (a..=b).contains(&id))).map_or(self.default, |e| e.2);
        // Each group comes from the entry only with its `ValueFlag` bit
        // (`0x00DA2980`).
        let d = &self.default;
        let mut p = *d;
        p.value_flag = e.value_flag;
        p.control_flag = e.control_flag;
        if e.has(2) {
            p.dist_min = e.dist_min;
            p.dist_max = e.dist_max;
        }
        if e.has(4) {
            p.into_turn_y_ang = e.into_turn_y_ang;
            p.into_turn_y_margin = e.into_turn_y_margin;
            p.dir_y_min = e.dir_y_min;
            p.dir_y_max = e.dir_y_max;
        }
        if e.has(5) {
            p.upper_look_up_begin = e.upper_look_up_begin;
            p.upper_look_up_end = e.upper_look_up_end;
            p.upper_look_down = e.upper_look_down;
        }
        if e.has(6) {
            p.lower_look_down_begin = e.lower_look_down_begin;
            p.lower_look_down_end = e.lower_look_down_end;
            p.lower_look_up = e.lower_look_up;
        }
        if e.has(8) {
            p.escape_overlap_range = e.escape_overlap_range;
            p.escape_overlap_y_ang = e.escape_overlap_y_ang;
        }
        if e.has(9) {
            p.move_predictive_rate = e.move_predictive_rate;
        }
        if e.has(11) {
            p.pull_back_line_y = e.pull_back_line_y;
            p.pull_back_dist_offset = e.pull_back_dist_offset;
        }
        // `0x00DC3840`: group 7 the height, group 3 the pitch; `0x00DB5960`:
        // group 0 the bound rate.
        if e.has(7) {
            p.height_base = e.height_base;
        }
        if e.has(3) {
            p.ang_x_base = e.ang_x_base;
            p.ang_x_min = e.ang_x_min;
        }
        if e.has(0) {
            p.bound_rate_y = e.bound_rate_y;
        }
        // The battle values' users were not traced: the entry's.
        p.battle_offset_y = e.battle_offset_y;
        p.battle_pull_back_line_y = e.battle_pull_back_line_y;
        p.battle_pull_back_dist_offset = e.battle_pull_back_dist_offset;
        p
    }
}

/// Per-frame rate the lock-on camera turns / tilts / pulls back at
/// (inferred: `Camera::StateLockOn`'s update was not traced).
pub const LOCK_RATE: f32 = 0.08;

fn attr_f(n: &Node, k: &str) -> f32 {
    n.attr(k).and_then(|v| v.trim().parse().ok()).unwrap_or(0.0)
}

fn attr_u(n: &Node, k: &str) -> u32 {
    n.attr(k).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0) as u32
}

/// `0x00DA3390` for one row: the phase is inside `min..=max`; at the row's boundary phase the
/// running sub-phase must not precede / follow the named bound (an unnamed bound, 0, is open;
/// a name the table lacks is index −1).
fn phase_row_holds(r: &PhaseRange, c: &SelectCtx) -> bool {
    let phase = c.phase as i64;
    let cur = c.subs.index_of_exact();
    if (r.min as i64) > phase || (r.min as i64 == phase && r.sub_min != 0 && c.subs.index_of_hash(r.sub_min) > cur) {
        return false;
    }
    (r.max as i64) >= phase && !((r.max as i64) == phase && r.sub_max != 0 && cur > c.subs.index_of_hash(r.sub_max))
}

fn motion_rows(n: Option<&Node>, mask: u32) -> Vec<MotionRange> {
    let Some(n) = n else { return Vec::new() };
    n.children_named("Data")
        .enumerate()
        .filter(|(i, _)| mask >> i & 1 != 0)
        .map(|(_, d)| MotionRange { obj: attr_u(d, "ObjId"), min: attr_u(d, "MotNoMin"), max: attr_u(d, "MotNoMax") })
        .collect()
}

fn phase_rows(n: Option<&Node>, mask: u32) -> Vec<PhaseRange> {
    let Some(n) = n else { return Vec::new() };
    n.children_named("Data")
        .enumerate()
        .filter(|(i, _)| mask >> i & 1 != 0)
        .map(|(_, d)| PhaseRange { min: attr_u(d, "PhaseMin") as i16, max: attr_u(d, "PhaseMax") as i16, sub_min: attr_u(d, "SubPhaseMin"), sub_max: attr_u(d, "SubPhaseMax") })
        .collect()
}

fn ranges(n: Option<&Node>, mask: u32, lo: &str, hi: &str) -> Vec<(u32, u32)> {
    let Some(n) = n else { return Vec::new() };
    n.children_named("Data").enumerate().filter(|(i, _)| mask >> i & 1 != 0).map(|(_, d)| (attr_u(d, lo), attr_u(d, hi))).collect()
}

impl CamFactors {
    pub fn parse(standard: &[u8], general: Option<&[u8]>) -> Result<CamFactors> {
        let bxm = Bxm::parse(standard)?;
        let mut entries = Vec::new();
        for d in bxm.root.children_named("Data") {
            let floats = |k: &str| -> Vec<f32> { d.attr(k).map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() };
            let mut ease = [15.0; GROUPS];
            for (i, e) in floats("EaseFrame").iter().take(GROUPS).enumerate() {
                ease[i] = *e;
            }
            let mut delay = [0.0; GROUPS];
            for (i, e) in floats("DelayFrame").iter().take(GROUPS).enumerate() {
                delay[i] = *e;
            }
            let params = CamParams {
                fovy: attr_f(d, "Fovy"),
                dist: attr_f(d, "Dist"),
                follow_h: attr_f(d, "ViewFollowH"),
                follow_v: attr_f(d, "ViewFollowV"),
                pivot: Vec3::new(attr_f(d, "PivotOffsetX"), attr_f(d, "PivotOffsetY"), attr_f(d, "PivotOffsetZ")),
                ang_x: attr_f(d, "AngX"),
                ang_x_range: attr_f(d, "AngXRange"),
                ang_x_follow: attr_f(d, "AngXFollow"),
                ang_x_min: attr_f(d, "AngXMin"),
                ang_x_max: attr_f(d, "AngXMax"),
                ang_x_delay: attr_f(d, "AngXDelayByControl"),
                ang_y: attr_f(d, "AngY"),
                ang_y_range: attr_f(d, "AngYRange"),
                ang_y_follow: attr_f(d, "AngYFollow"),
                ang_y_apply_min: attr_f(d, "AngYApplyMin"),
                ang_y_apply_max: attr_f(d, "AngYApplyMax"),
                ang_x_type: attr_u(d, "AngXType") as u8,
                ang_y_type: attr_u(d, "AngYType") as u8,
            };
            entries.push(CamFactor {
                name: d.attr("Name").unwrap_or_default().to_string(),
                enabled: d.attr("Flag").is_none() || attr_u(d, "Flag") & 0x8000_0000 != 0,
                inc_motion: motion_rows(d.child("IncMotion"), attr_u(d, "IncMotionFlag")),
                exc_motion: motion_rows(d.child("ExcMotion"), attr_u(d, "ExcMotionFlag")),
                phases: phase_rows(d.child("IncPhase"), attr_u(d, "IncPhaseFlag")),
                area_flag: attr_u(d, "IncAreaFlag"),
                area_id: d.child("IncArea").and_then(|a| a.children_named("Data").next()).map_or(0, |r| attr_u(r, "AreaId") as u16),
                situation_flag: attr_u(d, "IncSituationFlag"),
                situation_bits: {
                    let v: Vec<u8> = d.attr("IncSituation").map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
                    std::array::from_fn(|i| v.get(i).copied().unwrap_or(0))
                },
                value_flag: attr_u(d, "ValueFlag"),
                ease_flag: attr_u(d, "EaseFlag"),
                delay_flag: attr_u(d, "DelayFlag"),
                control_flag: attr_u(d, "ControlFlag"),
                params,
                ease,
                delay,
                default_ease_in: d.attr("DefaultEaseIn").map_or(15.0, |_| attr_f(d, "DefaultEaseIn")),
                default_ease_out: d.attr("DefaultEaseOut").map_or(15.0, |_| attr_f(d, "DefaultEaseOut")),
            });
        }
        let mut common = CamCommon::default();
        if let Some(g) = general {
            let gb = Bxm::parse(g)?;
            if let Some(c) = gb.root.find("Common") {
                common = CamCommon { delay_ang_x_by_control: attr_f(c, "DelayAngXByControlFrame"), ang_x_min: attr_f(c, "DefaultAngXMin"), ang_x_max: attr_f(c, "DefaultAngXMax") };
            }
        }
        Ok(CamFactors { entries, common, lock_on: LockOnTable::default() })
    }

    pub fn load(vfs: &mgrr_vfs::Vfs) -> Result<CamFactors> {
        let s = vfs.read("CameraFactorStandard.bxm").context("CameraFactorStandard.bxm")?;
        let g = vfs.read("CameraFactorGeneral.bxm").ok();
        let mut f = CamFactors::parse(&s, g.as_deref())?;
        match vfs.read("CameraFactorEnemy.bxm").map_err(anyhow::Error::from).and_then(|b| LockOnTable::parse(&b)) {
            Ok(t) => f.lock_on = t,
            Err(e) => warn!("CameraFactorEnemy.bxm: {e:#}"),
        }
        Ok(f)
    }

    /// Index of the entry for the playing motion (`0x00DAEB80`): the first entry with `Flag`
    /// bit 31 whose conditions all hold. The exe's order: `IncMotion` (`0x00DA32D0`: object and
    /// number inside a row), not `ExcMotion` (`0x00DA3330`), `IncPhase` (`0x00DA3390`), `IncArea`
    /// (`0x00DA3440`), `IncSituation` (`0x00DA34C0`); a list with no enabled row holds always
    /// (its flag is 0). The exe returns −1 first when no player object exists.
    pub fn select_ctx(&self, c: &SelectCtx) -> Option<usize> {
        let in_row = |r: &MotionRange| r.obj == c.obj && (r.min..=r.max).contains(&c.motion);
        self.entries.iter().position(|e| {
            if !e.enabled {
                return false;
            }
            if !e.inc_motion.is_empty() && !e.inc_motion.iter().any(in_row) {
                return false;
            }
            if e.exc_motion.iter().any(in_row) {
                return false;
            }
            if !e.phases.is_empty() && !e.phases.iter().any(|r| phase_row_holds(r, c)) {
                return false;
            }
            if e.area_flag != 0 && !(e.area_flag & 1 != 0 && (c.area_on)(e.area_id)) {
                return false;
            }
            e.situation_flag == 0
                || (0..4).any(|i| {
                    let b = e.situation_bits[i] as usize;
                    e.situation_flag >> i & 1 != 0 && c.situations[b >> 5] & (0x8000_0000 >> (b & 31)) != 0
                })
        })
    }

    /// [`select_ctx`](Self::select_ctx) for Raiden's motion `motion_no` with no sub-phase table,
    /// area or situation (tests, tools).
    pub fn select(&self, motion_no: u32, phase: u32) -> Option<usize> {
        let subs = crate::phase_order::SubPhaseTable::default();
        self.select_ctx(&SelectCtx { obj: OBJ_RAIDEN, motion: motion_no, phase, subs: &subs, situations: [0; 8], area_on: &|_| false })
    }

    /// The target block of entry `i` (`0x00DAE980`): the built-in defaults,
    /// the entry's groups by `ValueFlag`, its flags (no `DelayFlag`).
    pub fn target(&self, i: Option<usize>) -> Block {
        let mut b = Block::default();
        let Some(e) = i.and_then(|i| self.entries.get(i)) else { return b };
        b.value_flag = e.value_flag;
        b.ease_flag = e.ease_flag;
        b.control_flag = e.control_flag;
        let (p, s) = (&mut b.params, &e.params);
        if e.value_flag & G_FOV != 0 {
            p.fovy = s.fovy;
        }
        if e.value_flag & G_DIST != 0 {
            p.dist = s.dist;
        }
        if e.value_flag & G_FOLLOW != 0 {
            p.follow_h = s.follow_h;
            p.follow_v = s.follow_v;
        }
        if e.value_flag & G_PIVOT != 0 {
            p.pivot = s.pivot;
        }
        if e.value_flag & G_ANGX != 0 {
            p.ang_x_type = s.ang_x_type;
            p.ang_x = s.ang_x;
            p.ang_x_range = s.ang_x_range;
            p.ang_x_follow = s.ang_x_follow;
            p.ang_x_min = s.ang_x_min;
            p.ang_x_max = s.ang_x_max;
        }
        if e.value_flag & G_ANGX_DELAY != 0 {
            p.ang_x_delay = s.ang_x_delay;
        }
        if e.value_flag & G_ANGY != 0 {
            p.ang_y_type = s.ang_y_type;
            p.ang_y = s.ang_y;
            p.ang_y_range = s.ang_y_range;
            p.ang_y_follow = s.ang_y_follow;
            p.ang_y_apply_min = s.ang_y_apply_min;
            p.ang_y_apply_max = s.ang_y_apply_max;
        }
        b
    }

    /// The parameters entry `i` asks for (the target block's values).
    pub fn params(&self, i: Option<usize>) -> CamParams {
        self.target(i).params
    }

    /// The built-in defaults (`0x00DA3530`).
    pub fn base(&self) -> CamParams {
        CamParams::default()
    }
}

/// One block of the factor work (`+0x04` current, `+0x80` from, `+0xFC`
/// target): flags + values.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Block {
    pub value_flag: u32,
    pub ease_flag: u32,
    pub delay_flag: u32,
    pub control_flag: u32,
    pub params: CamParams,
}

/// The factor work object (`cCameraGame +0x6E8`, init `0x00DB17F0`).
#[derive(Debug, Clone)]
pub struct FactorWork {
    /// Selected entry (`+0x00`, −1 = none).
    pub entry: Option<usize>,
    pub cur: Block,
    pub from: Block,
    pub target: Block,
    /// Per group: ease state (`+0x178`) and (delay, counter) (`+0x1E8`).
    pub ease: [Ease; GROUPS],
    pub delay: [(f32, f32); GROUPS],
    /// Pitch auto-return hold after vertical input (`+0x220` / `+0x224`).
    pub ctrl_delay: (f32, f32),
    /// Lock-on shoulder collapse (`+0x228`, 60 frames, s 1.4, linear).
    pub collapse: Ease,
    /// Pitch limits: current (`+0x23C`), from, to and their ease (`+0x254`).
    pub lim: (f32, f32),
    pub lim_from: (f32, f32),
    pub lim_to: (f32, f32),
    pub lim_ease: Ease,
    /// The first update resets every ease (`+0x238` = 1 at init).
    pub reset: bool,
}

impl FactorWork {
    pub fn new(common: &CamCommon) -> FactorWork {
        let lim = (common.ang_x_min.to_radians(), common.ang_x_max.to_radians());
        FactorWork {
            entry: None,
            cur: Block::default(),
            from: Block::default(),
            target: Block::default(),
            ease: [Ease::group(0.0); GROUPS],
            delay: [(0.0, 0.0); GROUPS],
            ctrl_delay: (0.0, 0.0),
            collapse: Ease { dur: 60.0, elapsed: 0.0, s: 1.4, a: 0.0 },
            lim,
            lim_from: lim,
            lim_to: lim,
            lim_ease: Ease { dur: 0.0, elapsed: 0.0, s: 1.4, a: 0.0 },
            reset: true,
        }
    }

    /// `0x00DC25C0`: entry change, delays and ease clocks, then the current
    /// values (`0x00DBAFD0`).
    pub fn update(&mut self, factors: &CamFactors, entry: Option<usize>) {
        if entry != self.entry {
            self.from = self.cur;
            self.target = factors.target(entry);
            let leaving = entry.is_none();
            let src = entry.or(self.entry).and_then(|i| factors.entries.get(i));
            let default = src.map_or(15.0, |e| if leaving { e.default_ease_out } else { e.default_ease_in });
            for g in 0..GROUPS {
                let bit = 0x8000_0000u32 >> g;
                let dur = match src {
                    Some(e) if !leaving && e.ease_flag & bit != 0 => e.ease[g],
                    _ => default,
                };
                self.ease[g] = Ease::group(dur);
            }
            let bit26 = |f: u32| f >> 26 & 1;
            if bit26(self.target.control_flag) != bit26(self.from.control_flag) {
                self.lim_from = self.lim;
                let on = bit26(self.target.control_flag) != 0;
                self.lim_to = if on { (-1.396_26, 1.396_26) } else { (factors.common.ang_x_min.to_radians(), factors.common.ang_x_max.to_radians()) };
                self.lim_ease = Ease { dur: if on { 0.0 } else { 60.0 }, elapsed: 0.0, s: 1.4, a: 0.0 };
            }
            for g in 0..GROUPS {
                let bit = 0x8000_0000u32 >> g;
                let d = match src {
                    Some(e) if !leaving && e.delay_flag & bit != 0 => e.delay[g],
                    _ => 0.0,
                };
                self.delay[g] = (d, 0.0);
            }
            if self.target.value_flag & G_ANGX_DELAY != 0 && self.target.params.ang_x_delay < self.ctrl_delay.0 - self.ctrl_delay.1 {
                self.ctrl_delay = (self.target.params.ang_x_delay, 0.0);
            }
            self.entry = entry;
        }
        if self.reset {
            for e in &mut self.ease {
                *e = Ease::group(0.0);
            }
            self.delay = [(0.0, 0.0); GROUPS];
            self.reset = false;
        }
        for g in 0..GROUPS {
            if self.delay[g].0 <= self.delay[g].1 {
                let e = &mut self.ease[g];
                e.elapsed = (e.elapsed + 1.0).clamp(0.0, e.dur.max(0.0));
            }
        }
        if self.delay[E_ANGX].0 <= self.delay[E_ANGX].1 {
            let e = &mut self.lim_ease;
            e.elapsed = (e.elapsed + 1.0).clamp(0.0, e.dur.max(0.0));
        }
        for d in &mut self.delay {
            d.1 = (d.1 + 1.0).clamp(0.0, d.0.max(0.0));
        }
        self.ctrl_delay.1 = (self.ctrl_delay.1 + 1.0).clamp(0.0, self.ctrl_delay.0.max(0.0));
        if self.ctrl_delay.0 > self.ctrl_delay.1 {
            self.ease[E_ANGX].elapsed = 0.0;
            self.delay[E_ANGX].1 = 0.0;
            self.from.value_flag &= !G_ANGX;
        }
        // The shoulder collapse runs only in the lock-on modes (`+0x6F0`).
        self.collapse.elapsed = (self.collapse.elapsed - 1.0).clamp(0.0, self.collapse.dur);
        self.compute();
    }

    /// `0x00DBAFD0`: flags of the groups whose delay passed, then every value
    /// lerped from the from block to the target by its group's ease.
    fn compute(&mut self) {
        for g in 0..GROUPS {
            let bit = 0x8000_0000u32 >> g;
            let set = |f: &mut u32, on: bool| if on { *f |= bit } else { *f &= !bit };
            if self.delay[g].0 > self.delay[g].1 {
                set(&mut self.from.value_flag, self.target.value_flag & bit != 0);
                set(&mut self.from.ease_flag, self.target.ease_flag & bit != 0);
            } else {
                set(&mut self.cur.value_flag, self.target.value_flag & bit != 0);
                set(&mut self.cur.ease_flag, self.target.ease_flag & bit != 0);
            }
        }
        if self.ctrl_delay.0 > self.ctrl_delay.1 {
            self.cur.value_flag &= !G_ANGX;
            self.cur.ease_flag &= !G_ANGX;
        }
        self.cur.delay_flag = self.target.delay_flag;
        self.cur.control_flag = self.target.control_flag;
        let (f, t) = (self.from.params, self.target.params);
        let l = |a: f32, b: f32, e: f32| (1.0 - e) * a + b * e;
        let c = &mut self.cur.params;
        let e = self.ease[E_FOV].value();
        c.fovy = l(f.fovy, t.fovy, e);
        let e = self.ease[E_DIST].value();
        c.dist = l(f.dist, t.dist, e);
        let e = self.ease[E_FOLLOW].value();
        c.follow_h = l(f.follow_h, t.follow_h, e);
        c.follow_v = l(f.follow_v, t.follow_v, e);
        let e = self.ease[E_PIVOT].value();
        c.pivot = f.pivot + (t.pivot - f.pivot) * e;
        c.pivot.x *= 1.0 - self.collapse.value();
        let e = self.ease[E_ANGX].value();
        c.ang_x = l(f.ang_x, t.ang_x, e);
        c.ang_x_range = l(f.ang_x_range, t.ang_x_range, e);
        c.ang_x_min = l(f.ang_x_min, t.ang_x_min, e);
        c.ang_x_max = l(f.ang_x_max, t.ang_x_max, e);
        c.ang_x_follow = l(f.ang_x_follow, t.ang_x_follow, e);
        let e = self.ease[E_ANGY].value();
        c.ang_y = l(f.ang_y, t.ang_y, e);
        c.ang_y_range = l(f.ang_y_range, t.ang_y_range, e);
        c.ang_y_follow = l(f.ang_y_follow, t.ang_y_follow, e);
        c.ang_y_apply_min = t.ang_y_apply_min;
        c.ang_y_apply_max = t.ang_y_apply_max;
        let e = self.lim_ease.value();
        self.lim = (l(self.lim_from.0, self.lim_to.0, e), l(self.lim_from.1, self.lim_to.1, e));
    }
}

/// What the camera reads from the player each tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct CamPlayer {
    pub pos: Vec3,
    pub yaw: f32,
    pub motion_no: u32,
    /// Living enemies within 12 m (the player's `+0x11A0`, `0x00C4D9A0`).
    pub enemies_near: u32,
}

/// The game camera (`cCameraGame` + `Camera::StateNormal`).
#[derive(Debug, Clone)]
pub struct FollowCam {
    pub factors: CamFactors,
    /// The running phase's sub-phases and the running one, for the entry selection
    /// (`crate::phase_order`); the caller keeps `subs.current` up to date.
    pub subs: crate::phase_order::SubPhaseTable,
    /// The situation bits (`+0x8B8`); nothing sets them yet.
    pub situations: [u32; 8],
    pub work: FactorWork,
    /// The selected entry (for logs).
    pub entry: Option<usize>,
    /// The work's current values (callers read the fov).
    pub cur: CamParams,
    /// Exe pitch (`+0x360`, + = above looking down) and yaw (`+0x364`).
    pub ax: f32,
    pub yaw: f32,
    /// −`ax` (+ = looking up), for the callers.
    pub pitch: f32,
    /// Followed target point (`+0x4C0`), eye (`+0x4B0`), pivot offset
    /// (`+0x4D0`), distance (`+0x4F4`), field of view (`+0x4F8` / `+0x94`).
    pub target: Vec3,
    pub cam_eye: Vec3,
    pub offset: Vec3,
    pub dist: f32,
    pub fov: f32,
    /// The view's distance after the wall test (`+0x4A4`).
    pub view_dist: f32,
    /// Input (`+0x780` pitch / `+0x784` yaw), reset turn (`+0x778` /
    /// `+0x77C`), automatic (`+0x788` / `+0x78C`) and smoothed (`+0x790` /
    /// `+0x794`) angular velocities.
    pub in_pitch: f32,
    pub in_yaw: f32,
    pub reset_pitch: f32,
    pub reset_yaw: f32,
    pub auto_pitch: f32,
    pub auto_yaw: f32,
    pub vel_pitch: f32,
    pub vel_yaw: f32,
    /// R3 reset running (`+0x774`) and its frames (`+0x798`).
    pub resetting: bool,
    pub reset_frames: f32,
    /// Frames since camera input, counting down from 120 (`+0x7C0`).
    pub ctrl_timer: f32,
    /// Angular velocity smoothing rate (`+0x6E0`).
    pub vel_rate: f32,
    /// Weight of the running yaw / pitch follow (`+0x8E4`).
    pub run_weight: f32,
    /// Wall steering (`0x00DCC900`, `crate::camera_steer`): its state, Raiden's
    /// last position (`+0x900`), the steered flag (`+0x924`) and the slide's
    /// distance (`+0x4A4`) and its end-step latch (`+0x928`: `+0x4A4` when
    /// the wall test is on, else −1; read by the next frame's slide).
    pub wall: crate::camera_steer::WallSteer,
    prev_pos: Option<Vec3>,
    steered: bool,
    slide_dist: f32,
    dist_928: f32,
    /// The hand-held sway (`cCameraGame +0x530`, `0x00DBE1B0`): its switch
    /// (`*this`, set by the trigger act `CamFlag` "HANDSHAKE", which R-00
    /// has none of) and its state.
    pub sway_on: bool,
    pub sway: Sway,
    /// "Camera handled while standing" (`+0x8EC`) and its release timer
    /// (`+0x8E8`).
    pub manual: bool,
    pub manual_timer: f32,
    /// Sensitivity option indices 0..=10 (default 5) and inversion
    /// (`0x00DA7500` / `0x00DA7570`).
    pub sens_v_option: i32,
    pub sens_h_option: i32,
    pub invert_v: bool,
    pub invert_h: bool,
    /// Sensitivity range (`CameraFactorGranular.bxm`).
    pub sens_range: [f32; 4],
    /// Wall test on (`+0x920`).
    pub collide: bool,
    /// The final view.
    pub eye: Vec3,
    pub target_point: Vec3,
    initialised: bool,
    /// The camera override slots (`+0x6E8` → `+0x270`), their ramps and
    /// this frame's requests.
    pub slots: [OverrideSlot; 3],
    pub slot_state: [SlotState; 3],
    pub slot_req: [SlotRequest; 3],
    /// Blade Mode aim (`Camera::StateSlashing*`): blend 0..1 and the last
    /// aim eye / target.
    pub aim_w: f32,
    aim: (Vec3, Vec3),
    /// Lock-on (`Camera::StateLockOn`): the locked enemy's point and its
    /// `CameraFactorEnemy` values, set by the caller each tick; the blend.
    pub lock: Option<(Vec3, LockOnParams)>,
    /// `Camera::StateLockOn` (`crate::lockon_cam`) while locked on.
    pub lock_cam: Option<crate::lockon_cam::LockOnCam>,
    /// Raiden's (grounded, vertical velocity) for the lock-on pull-back.
    pub subject_ground: (bool, f32),
    /// Raiden `+0x265C` (`0x00DB57D0`; set by the walk action `0x00BBEF10`, cleared per frame).
    pub walk_flag: bool,
    lock_w: f32,
    lock_dist: f32,
    /// The Zandatsu close-up blend and Raiden's frame when it started.
    zan_w: f32,
    zan: (Vec3, f32),
    /// A scripted event's view (eye, target, fov) and its blend.
    event_w: f32,
    event: (Vec3, Vec3, f32),
    /// Enemies within 12 m of the player, set by the caller.
    pub enemies_near: u32,
    /// The state blend `+0x37C` (`0x00DA8810`, `crate::camera_blend`).
    pub state_blend: crate::camera_blend::StateBlend,
    /// The direct-view slot's entry blend (`+0x580`, `0x00DB3E80`).
    pub direct_blend: crate::camera_blend::DirectBlend,
    /// The last final view (`+0x460`), the blends' start.
    pub last_view: Option<crate::camera_blend::View>,
    /// The timed override (`+0x8C0` / `+0x8C4` / `+0x8C8`, `0x00DC1270` /
    /// `0x00DC1410`) and its end frames (`+0x770`).
    pub timer: crate::camera_state::OverrideTimer,
    pub timer_end: f32,
    /// The direct view runs (`+0x570`).
    pub direct_on: bool,
    /// The player moved this tick (`0x00B95E30`; set by `tick`).
    pub moving: bool,
}

/// The Zandatsu close-up (*inferred*: the exe's camera for
/// `ZangekiDatsu*` was not traced): in front of Raiden's left side, low,
/// looking at his left hand, 40° field of view, eased over 12 frames.
pub const ZANDATSU_EYE: Vec3 = Vec3::new(1.1, 1.45, 1.9);
pub const ZANDATSU_TARGET: Vec3 = Vec3::new(0.15, 1.3, 0.35);
pub const ZANDATSU_FOVY: f32 = 40.0;

/// The Blade Mode camera blend: `SlashInterTime` frames, eased with
/// smoothstep (DEVIATION: the `SlashInterAccRate0/1` curve is not traced).
pub fn aim_blend(w: f32) -> f32 {
    let w = w.clamp(0.0, 1.0);
    w * w * (3.0 - 2.0 * w)
}

/// `0x00DA6B30`: the camera's eased blend curve for `t` in 0..1 with
/// sharpness `k` (< 10): a mix, weight `k` × 0.1, of a half-cosine S curve
/// and the straight line, in two halves around 0.5. The state change blend
/// (`0x00DB8AD0`) uses it with `k` = 1.4 when `+0x8C8` is 2, else the
/// straight line. (`k` ≥ 10 takes a `_CIpow` branch, not translated.)
pub fn state_blend_curve(t: f32, k: f32) -> f32 {
    // The same curve as `0x00DA58C0` with its mix at k / 10.
    s_curve(t, k * 0.1)
}

/// `0x00DB8AD0` / `0x00DA0060`: the blend from the previous state's view to
/// the new one over `frames` (`+0x37C`); `elapsed` (`+0x380`) counts up by
/// the frame; the weight is linear, or eased by [`state_blend_curve`] (1.4)
/// in mode 2. Every field of the view (eye, target, up, the rest of the
/// 0x40-byte block, distance `+0x4A4`, field of view `+0x4A8`) is lerped.
pub fn state_blend_weight(elapsed: f32, frames: f32, eased: bool) -> Option<f32> {
    if elapsed >= frames || frames <= 0.0 {
        return None;
    }
    let t = elapsed / frames;
    Some(if eased { state_blend_curve(t.clamp(0.0, 1.0), 1.4) } else { t })
}

/// `0x00DBE1B0`: the hand-held sway of the final view. Every 18 frames new
/// goals (random −1..1 × the amplitude `+0x30`, 0.25° while
/// `0x00DB5740` holds) for the pitch / yaw; each frame the angles move
/// 5 % of the way (`a = a × 0.95 + goal × 0.05`); the target is turned by
/// them about the eye (X, then Y, then Z, in the view's frame) at its
/// distance. Its switch (`*this`) is set by no state the port runs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sway {
    pub amplitude: f32,
    pub timer: f32,
    pub goal: [f32; 3],
    pub angles: [f32; 3],
}

impl Sway {
    /// One frame; `rand` draws −1..1. Returns the swayed target.
    pub fn apply(&mut self, eye: Vec3, target: Vec3, frames: f32, small: bool, mut rand: impl FnMut() -> f32) -> Vec3 {
        let amp = if small { 0.004_363_32 } else { self.amplitude };
        self.timer -= frames;
        if self.timer <= 0.0 {
            self.timer = 18.0;
            self.goal[0] = rand() * amp;
            self.goal[1] = rand() * amp;
        }
        for i in 0..3 {
            self.angles[i] = self.goal[i] * 0.05 + self.angles[i] * 0.95;
        }
        let d = target - eye;
        let dist = d.length();
        if dist <= 0.0 {
            return target;
        }
        let view = Quat::from_rotation_arc(Vec3::Z, d / dist);
        let r = Quat::from_rotation_z(self.angles[2]) * Quat::from_rotation_y(self.angles[1]) * Quat::from_rotation_x(self.angles[0]);
        eye + (view * (r * Vec3::Z)).normalize() * dist
    }
}

/// One of the three camera override slots (0x40 bytes each): pitch goal
/// `+0x28` / rate `+0x2C`, a point `+0x10` the yaw turns to at rate
/// `+0x24`, distance goal `+0x30` / rate `+0x34`. Rate 0 = slot off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OverrideSlot {
    pub point: Vec3,
    pub yaw_rate: f32,
    pub pitch: f32,
    pub pitch_rate: f32,
    pub dist: f32,
    pub dist_rate: f32,
}

/// A frame's requests to a slot (`+0x00` flags: 1 point `0x00DA9660`, 2
/// pitch `0x00DA9760`, 4 distance `0x00DA9790`; `+0x04` the second flags
/// `0x00DA9630`), cleared by `0x00DA5990` after use.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SlotRequest {
    pub flags: u32,
    pub flags2: u32,
    pub point: Vec3,
    pub pitch: f32,
    pub dist: f32,
}

/// Original: 0x00DA0690: the camera's forward point: (0, 0, 1) turned by the
/// order-5 Euler angles `+0x1E0`, then by the frame `+0x390` (rotation only),
/// plus the frame's translation `+0x3C0`, all four words times `scale`.
pub fn forward_point(angles: Vec3, frame: &crate::camera_core::Mat, scale: f32) -> Vec3 {
    use crate::camera_core::{euler5, transform_normal, translation};
    let v = transform_normal(transform_normal(Vec3::Z, &euler5(angles)), frame);
    (v + translation(frame)) * scale
}

impl SlotRequest {
    /// Original: 0x00DA9660: ask the slot to look at `point`. With `gate > 0`
    /// the request is dropped when the angle (clamped acos, `0x00DDBB50`)
    /// between `fwd` ([`forward_point`] with scale 1) and `point - eye` (the
    /// view record `+0x460`) is above `gate`.
    pub fn point_at(&mut self, point: Vec3, gate: f32, eye: Vec3, fwd: Vec3) -> bool {
        if gate > 0.0 {
            let d = point - eye;
            let c = fwd.dot(d) / (fwd.length() * d.length());
            let a = if c > 1.0 { 0.0 } else if c < -1.0 { PI } else { c.acos() };
            if gate < a.abs() {
                return false;
            }
        }
        self.flags |= 1;
        self.point = point;
        true
    }
}

/// `0x00DA5990`'s per-slot ramps (step, maximum): the second flags' weight
/// `+0x0C` (`0x018BC3AC`), the point's two rates `+0x20` (`0x018BC3D0`) and
/// `+0x24`, the pitch rate `+0x2C` (both `0x018BC3F4`), the distance rate
/// `+0x34` (`0x018BC418`); a weight without its request decays ×0.97 (zero
/// below 0.01), the rates without theirs drop to 0.
pub const SLOT_RAMP_W: [(f32, f32); 3] = [(1.0, 1.0), (0.025, 1.0), (0.005, 0.1)];
pub const SLOT_RAMP_POINT: [(f32, f32); 3] = [(1.0, 1.0), (0.025, 1.0), (0.005, 0.1)];
pub const SLOT_RAMP_ANGLE: [(f32, f32); 3] = [(1.0, 1.0), (0.025, 1.0), (0.0001, 0.05)];
pub const SLOT_RAMP_DIST: [(f32, f32); 3] = [(1.0, 1.0), (0.025, 1.0), (0.02, 0.03)];

/// The slots' live state (`+0x0C` weight, `+0x20` point rate) beside the
/// rates in [`OverrideSlot`], and the `+0x38` hold timer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SlotState {
    pub weight: f32,
    pub point_rate: f32,
    pub hold: f32,
}

/// `0x00DA5990`: one frame of the three slots. A lower slot's requests mask
/// the same requests of the slots after it; each requested rate climbs by
/// its step to its maximum, an unrequested one is 0; the requests are then
/// cleared (callers repeat them every frame).
pub fn tick_slots(req: &mut [SlotRequest; 3], slots: &mut [OverrideSlot; 3], state: &mut [SlotState; 3]) {
    let (mut mask, mut mask2) = (0u32, 0u32);
    for i in 0..3 {
        let r = req[i];
        let (s, st) = (&mut slots[i], &mut state[i]);
        if !mask2 & r.flags2 & 1 != 0 {
            st.weight = (st.weight + SLOT_RAMP_W[i].0).min(SLOT_RAMP_W[i].1);
        } else {
            st.weight *= 0.97;
            if st.weight < 0.01 {
                st.weight = 0.0;
            }
        }
        let f = !mask & r.flags;
        if f & 1 != 0 {
            s.point = r.point;
            st.point_rate = (st.point_rate + SLOT_RAMP_POINT[i].0).min(SLOT_RAMP_POINT[i].1);
            s.yaw_rate = (s.yaw_rate + SLOT_RAMP_ANGLE[i].0).min(SLOT_RAMP_ANGLE[i].1);
        } else {
            st.point_rate = 0.0;
            s.yaw_rate = 0.0;
        }
        if f & 2 != 0 {
            s.pitch = r.pitch;
            s.pitch_rate = (s.pitch_rate + SLOT_RAMP_ANGLE[i].0).min(SLOT_RAMP_ANGLE[i].1);
        } else {
            s.pitch_rate = 0.0;
        }
        if f & 4 != 0 {
            s.dist = r.dist;
            s.dist_rate = (s.dist_rate + SLOT_RAMP_DIST[i].0).min(SLOT_RAMP_DIST[i].1);
        } else {
            s.dist_rate = 0.0;
        }
        mask |= r.flags;
        mask2 |= r.flags2;
        req[i] = SlotRequest::default();
        if st.hold > 0.0 {
            s.pitch_rate = 0.0;
            s.yaw_rate = 0.0;
            st.hold = (st.hold - 1.0).max(0.0);
        }
    }
}

/// The slots' step limits (`0x018BC3FC` pitch / yaw, stride 12;
/// `0x018BC420` distance): 30°, 30°, 2° a frame; distance unlimited.
pub const OVERRIDE_MAX_ANGLE: [f32; 3] = [std::f32::consts::FRAC_PI_6, std::f32::consts::FRAC_PI_6, 0.034_906_6];

/// `0x00DBE570` (angles, from `0x00DC4950` / `0x00DC0FF0` / `0x00DCEE20`)
/// / `0x00DA5CD0` (distance): the first slot with a pitch rate pulls the
/// pitch (`approach_angle`), the first with a yaw rate turns the yaw
/// toward halfway to the direction of its point (and the pitch toward it
/// when that slot has no pitch rate, not below −80°), the first with a
/// distance rate lerps the distance. The rates come from
/// [`tick_slots`] (`0x00DA5990`); the triggers' `CameraAngle` drives slot 2.
pub fn apply_overrides(slots: &[OverrideSlot; 3], eye: Vec3, pitch: &mut f32, yaw: &mut f32, dist: &mut f32) {
    if let Some((i, s)) = slots.iter().enumerate().find(|(_, s)| s.pitch_rate != 0.0) {
        *pitch = approach_angle(*pitch, s.pitch, s.pitch_rate, OVERRIDE_MAX_ANGLE[i]);
    }
    if let Some((i, s)) = slots.iter().enumerate().find(|(_, s)| s.yaw_rate != 0.0) {
        let d = s.point - eye;
        let want_yaw = d.x.atan2(d.z);
        let want_pitch = -(d.y.atan2(Vec3::new(d.x, 0.0, d.z).length()));
        let mid = wrap(wrap(want_yaw - *yaw) * 0.5 + *yaw);
        let max = OVERRIDE_MAX_ANGLE[i];
        *yaw = approach_angle(*yaw, mid, s.yaw_rate, max);
        if s.pitch_rate == 0.0 {
            *pitch = approach_angle(*pitch, want_pitch, s.yaw_rate, max).max(-1.396_263);
        }
    }
    if let Some(s) = slots.iter().find(|s| s.dist_rate != 0.0) {
        *dist = s.dist * s.dist_rate + (1.0 - s.dist_rate) * *dist;
    }
}

/// The eye offset at exe pitch `ax`, yaw `yaw` and distance `d`
/// (`(0, 0, −d)` rotated about X then Y, `0x00DDC1D0` order 5).
pub fn eye_offset(ax: f32, yaw: f32, d: f32) -> Vec3 {
    Vec3::new(-d * ax.cos() * yaw.sin(), d * ax.sin(), -d * ax.cos() * yaw.cos())
}

/// The pivot offset in world space for a view from `eye` to `target`
/// (`0x00DB9090`): forward = the horizontal view direction, side =
/// up × forward; `off.x` along −side, `off.z` along −forward, `off.y` up.
pub fn offset_world(eye: Vec3, target: Vec3, off: Vec3) -> Vec3 {
    let f = Vec3::new(target.x - eye.x, 0.0, target.z - eye.z);
    if f.x == 0.0 && f.z == 0.0 {
        return Vec3::ZERO;
    }
    let f = f.normalize();
    let r = Vec3::Y.cross(f).normalize_or(Vec3::X);
    r * -off.x + f * -off.z + Vec3::Y * off.y
}

impl FollowCam {
    pub fn new(factors: CamFactors, player_pos: Vec3, player_yaw: f32) -> FollowCam {
        let work = FactorWork::new(&factors.common);
        let base = CamParams::default();
        FollowCam {
            work,
            factors,
            subs: Default::default(),
            situations: [0; 8],
            entry: None,
            cur: base,
            ax: RUN_PITCH,
            yaw: player_yaw,
            pitch: -RUN_PITCH,
            target: player_pos + Vec3::Y * PIVOT_HEIGHT,
            cam_eye: Vec3::ZERO,
            offset: Vec3::ZERO,
            dist: base.dist,
            fov: base.fovy,
            view_dist: base.dist,
            in_pitch: 0.0,
            in_yaw: 0.0,
            reset_pitch: 0.0,
            reset_yaw: 0.0,
            auto_pitch: 0.0,
            auto_yaw: 0.0,
            vel_pitch: 0.0,
            vel_yaw: 0.0,
            walk_flag: false,
            resetting: false,
            reset_frames: 0.0,
            ctrl_timer: 0.0,
            vel_rate: 0.1,
            run_weight: 0.1,
            wall: Default::default(),
            prev_pos: None,
            steered: false,
            slide_dist: -1.0,
            dist_928: -1.0,
            sway_on: false,
            sway: Sway::default(),
            manual: false,
            manual_timer: 30.0,
            sens_v_option: 5,
            sens_h_option: 5,
            invert_v: false,
            invert_h: false,
            sens_range: [0.5, 2.0, 0.5, 2.0],
            collide: false,
            eye: Vec3::ZERO,
            target_point: Vec3::ZERO,
            initialised: false,
            aim_w: 0.0,
            aim: (Vec3::ZERO, Vec3::Z),
            lock: None,
            slots: [OverrideSlot::default(); 3],
            slot_state: [SlotState::default(); 3],
            slot_req: [SlotRequest::default(); 3],
            lock_cam: None,
            subject_ground: (true, 0.0),
            lock_w: 0.0,
            lock_dist: 0.0,
            zan_w: 0.0,
            zan: (Vec3::ZERO, 0.0),
            event_w: 0.0,
            event: (Vec3::ZERO, Vec3::Z, 0.8),
            enemies_near: 0,
            state_blend: Default::default(),
            direct_blend: Default::default(),
            last_view: None,
            timer: Default::default(),
            timer_end: crate::camera_state::OVERRIDE_END_DEFAULT,
            direct_on: false,
            moving: false,
        }
    }

    /// Blade Mode: eases towards the aim camera (`CameraFactorGranular`
    /// `SlashAim*`: eye / target in Raiden's frame, 28° field of view) over
    /// `SlashInterTime` frames, and back. Returns (eye, target, fov radians).
    pub fn aim_view(&mut self, aim: Option<(Vec3, Vec3)>) -> (Vec3, Vec3, f32) {
        let step = 1.0 / crate::player::blade::AIM_EASE_FRAMES;
        self.aim_w = if aim.is_some() { (self.aim_w + step).min(1.0) } else { (self.aim_w - step).max(0.0) };
        if let Some(a) = aim {
            self.aim = a;
        }
        let w = aim_blend(self.aim_w);
        let (eye, target) = self.aim;
        let fov = self.fov + (crate::player::blade::AIM_FOVY.to_radians() - self.fov) * w;
        (self.eye.lerp(eye, w), self.target_point.lerp(target, w), fov)
    }

    /// The Zandatsu close-up over `view` (eye, target, fov) while `on` holds
    /// Raiden's feet and yaw (kept from the grab on).
    pub fn zandatsu_view(&mut self, on: Option<(Vec3, f32)>, view: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
        let step = 1.0 / 12.0;
        if let Some(z) = on {
            if self.zan_w <= 0.0 {
                self.zan = z;
            } else {
                // Follows Raiden as the Zandatsu motion turns him, so the
                // crush (the red eye, `pl000f` 155 frame 183) faces the camera
                // (*inferred* rate).
                let d = (z.1 - self.zan.1 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                self.zan = (self.zan.0.lerp(z.0, 0.1), self.zan.1 + d * 0.1);
            }
            self.zan_w = (self.zan_w + step).min(1.0);
        } else {
            self.zan_w = (self.zan_w - step).max(0.0);
        }
        if self.zan_w <= 0.0 {
            return view;
        }
        let w = aim_blend(self.zan_w);
        let r = Quat::from_rotation_y(self.zan.1);
        let (eye, target) = (self.zan.0 + r * ZANDATSU_EYE, self.zan.0 + r * ZANDATSU_TARGET);
        (view.0.lerp(eye, w), view.1.lerp(target, w), view.2 + (ZANDATSU_FOVY.to_radians() - view.2) * w)
    }

    /// A scripted event's view (a boss's paired event, `crate::boss`) over
    /// `view`, eased in / out over 20 frames. The follow camera keeps
    /// running underneath and takes over again.
    pub fn event_view(&mut self, on: Option<(Vec3, Vec3, f32)>, view: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
        let step = 1.0 / 20.0;
        if let Some(e) = on {
            self.event = e;
            self.event_w = (self.event_w + step).min(1.0);
        } else {
            self.event_w = (self.event_w - step).max(0.0);
        }
        if self.event_w <= 0.0 {
            return view;
        }
        let w = aim_blend(self.event_w);
        let (eye, target, fov) = self.event;
        (view.0.lerp(eye, w), view.1.lerp(target, w), view.2 + (fov - view.2) * w)
    }

    /// Sensitivity factor of option `v` (0..=10, `0x00DA7500`).
    fn sensitivity(v: i32, min: f32, max: f32, invert: bool) -> f32 {
        let f = if v < 6 { 1.0 - (1.0 - min) * (5 - v) as f32 * 0.25 } else { (v - 5) as f32 * (max - 1.0) * 0.2 + 1.0 };
        if invert {
            -f
        } else {
            f
        }
    }

    /// `0x00DA9380`: the automatic pitch velocity, only without pitch input.
    fn set_auto_pitch(&mut self, v: f32) {
        self.auto_pitch = if self.in_pitch == 0.0 { v.clamp(-AUTO_MAX, AUTO_MAX) } else { 0.0 };
    }

    /// `0x00DA93F0`: the automatic yaw velocity, only without yaw input.
    fn set_auto_yaw(&mut self, v: f32) {
        self.auto_yaw = if self.in_yaw == 0.0 { v.clamp(-AUTO_MAX, AUTO_MAX) } else { 0.0 };
    }

    /// `0x00DB1AB0`: the pitch change the entry's `AngX` asks for (types 0 /
    /// 4: toward −`AngX`; 3: none; 1 / 2 are lock-on types), outside
    /// `AngXRange`, the result kept within `AngXMin..AngXMax` (exe sign).
    fn ang_x_delta(&self) -> f32 {
        let t = &self.work.target;
        if t.value_flag & G_ANGX == 0 {
            return 0.0;
        }
        let p = &t.params;
        let d = match p.ang_x_type {
            0 | 4 => -p.ang_x - self.ax,
            3 => 0.0,
            _ => return 0.0,
        };
        let d = if d > p.ang_x_range {
            d - p.ang_x_range
        } else if d < -p.ang_x_range {
            d + p.ang_x_range
        } else {
            0.0
        };
        (d + self.ax).clamp(p.ang_x_min, p.ang_x_max) - self.ax
    }

    /// `0x00DBB350`: the entry's pitch follow (none while the control delay
    /// runs): the delta at the group's ease step × `AngXFollow`.
    fn ang_x_follow(&self) -> f32 {
        let w = &self.work;
        if w.ctrl_delay.0 > w.ctrl_delay.1 {
            return 0.0;
        }
        let k = w.ease[E_ANGX].step();
        approach_angle(0.0, self.ang_x_delta(), k, PI) * w.cur.params.ang_x_follow
    }

    /// `0x00DBB3D0`: the yaw change the entry's `AngY` asks for (type 0 / 3:
    /// Raiden's yaw ± `AngY`, the nearer one; 4: −`AngY` from 0; 1 / 2 are
    /// lock-on types), outside `AngYRange`.
    fn ang_y_delta(&self, player_yaw: f32) -> f32 {
        let t = &self.work.target;
        if t.value_flag & G_ANGY == 0 {
            return 0.0;
        }
        let p = &t.params;
        let base = match p.ang_y_type {
            0 | 3 => player_yaw,
            4 => 0.0,
            _ => return 0.0,
        };
        let d = if p.ang_y_type == 4 {
            wrap(base - p.ang_y - self.yaw)
        } else {
            let a = wrap(p.ang_y + base - self.yaw);
            let b = wrap(base - p.ang_y - self.yaw);
            if a.abs() < b.abs() {
                a
            } else {
                b
            }
        };
        if d > p.ang_y_range {
            d - p.ang_y_range
        } else if d < -p.ang_y_range {
            d + p.ang_y_range
        } else {
            0.0
        }
    }

    /// `0x00DC2D90`: the entry's yaw follow while the camera is
    /// `AngYApplyMin..Max` off Raiden's back.
    fn ang_y_follow(&self, player_yaw: f32) -> f32 {
        let d = wrap(player_yaw - self.yaw).abs();
        let p = &self.work.target.params;
        if d < p.ang_y_apply_min || d > p.ang_y_apply_max {
            return 0.0;
        }
        let k = self.work.ease[E_ANGY].step();
        approach_angle(0.0, self.ang_y_delta(player_yaw), k, PI) * self.work.cur.params.ang_y_follow
    }

    /// `0x00DD0E40`: the automatic pitch and yaw.
    fn auto_follow(&mut self, player_pos: Vec3, player_yaw: f32, moving: bool, pad: &PadState, world: Option<&CollisionWorld>) {
        let stick = pad.left;
        self.steered = false;
        self.set_auto_pitch(0.0);
        self.set_auto_yaw(0.0);
        let w = &self.work;
        let angx_entry = w.ctrl_delay.0 > w.ctrl_delay.1 || w.target.value_flag & G_ANGX != 0 || (w.from.value_flag & G_ANGX != 0 && w.ease[E_ANGX].dur > w.ease[E_ANGX].elapsed);
        if angx_entry {
            let v = self.ang_x_follow();
            self.set_auto_pitch(v);
        } else {
            let airborne = !self.subject_ground.0;
            let run_held = pad.held(crate::input::action::NINJA_RUN);
            let (py, ty) = (player_pos.y, self.target.y);
            // `0x00DD0E40`: the airborne run-button case needs no stick input.
            let air_run = crate::camera_steer::airborne_run_case(airborne, run_held, py, ty);
            if (!self.manual && moving) || air_run {
                // Toward 7° (or the view line when the target is more than 3 m
                // above Raiden), scaled down after camera input on the ground.
                let (goal, weight) = crate::camera_steer::pitch_goal(py, ty, self.cam_eye, self.target, self.run_weight);
                let d = wrap(goal - self.ax) * weight;
                let v = if airborne {
                    d
                } else if d.abs() <= 0.001 {
                    0.0
                } else {
                    (CONTROL_FRAMES - self.ctrl_timer) / CONTROL_FRAMES * 0.02 * d
                };
                self.set_auto_pitch(v);
                // `+0x788` is clamped only in the moving branch, not in the
                // airborne run-button case.
                if !self.manual && moving {
                    self.auto_pitch = self.auto_pitch.clamp(self.work.lim.0, self.work.lim.1);
                }
            }
        }
        if self.work.target.value_flag & G_ANGY != 0 {
            let v = wrap(self.ang_y_follow(player_yaw));
            self.set_auto_yaw(v);
        } else if !self.manual && moving {
            // `0x00DCC900` first: when it steers, its value is the yaw velocity
            // and the normal follow is skipped. DEVIATION: the work `+0x155` off switch are not translated.
            let prev = self.prev_pos.unwrap_or(player_pos);
            let steer = world.and_then(|wd| {
                self.wall.step(wd, player_pos, prev, self.cam_eye, self.target, self.offset, self.yaw, player_yaw, pad.held(crate::input::action::NINJA_RUN))
            });
            let d = player_yaw - self.yaw;
            if let Some(v) = steer {
                self.steered = true;
                self.auto_yaw = if self.in_yaw == 0.0 { v } else { 0.0 };
            } else if (stick.x + stick.y).abs() > 0.1 {
                self.run_weight = (self.run_weight + 0.05).min(self.vel_rate);
                let v = crate::camera_steer::walk_flag_yaw(self.run_weight * 0.2 * wrap(d), self.walk_flag);
                self.set_auto_yaw(v);
            }
        }
        // `0x00DD1F30`: the steering state decays on frames without steering.
        if !self.steered {
            self.wall.decay();
        }
    }

    /// `0x00DB9880`: right stick / mouse → input velocities; the R3 reset.
    pub(crate) fn input(&mut self, pad: &PadState, player_yaw: f32) {
        self.reset_pitch = 0.0;
        self.reset_yaw = 0.0;
        self.in_pitch = 0.0;
        self.in_yaw = 0.0;
        let rx = pad.right.x * STICK_SCALE;
        let ry = pad.right.y * STICK_SCALE;
        if rx.abs() > YAW_DEADZONE {
            self.in_yaw = (-(rx.abs() * rx) * INPUT_GAIN).clamp(-INPUT_MAX, INPUT_MAX);
            self.auto_yaw = 0.0;
            self.ctrl_timer = CONTROL_FRAMES;
            self.resetting = false;
        }
        if ry.abs() > PITCH_DEADZONE {
            self.in_pitch = (-(ry.abs() * ry) * -INPUT_GAIN).clamp(-INPUT_MAX, INPUT_MAX);
            self.auto_pitch = 0.0;
            self.ctrl_timer = CONTROL_FRAMES;
            self.resetting = false;
            let t = &self.work.target;
            let delay = if t.value_flag & G_ANGX_DELAY != 0 { t.params.ang_x_delay } else { self.factors.common.delay_ang_x_by_control };
            self.work.ctrl_delay = (delay, 0.0);
        }
        if self.resetting {
            self.reset_yaw = wrap(player_yaw - self.yaw) * 0.25;
            self.reset_pitch = wrap(RUN_PITCH - self.ax) * 0.25;
        }
        let one = PI / 180.0;
        let small = |v: f32| (-one..=one).contains(&v);
        if (small(self.reset_yaw) && small(self.reset_pitch)) || self.reset_frames > 10.0 {
            self.reset_frames = 0.0;
            self.resetting = false;
            self.reset_pitch = 0.0;
            self.reset_yaw = 0.0;
        } else {
            self.reset_frames += 1.0;
            self.auto_pitch = 0.0;
            self.auto_yaw = 0.0;
        }
        let [vmin, vmax, hmin, hmax] = self.sens_range;
        self.in_pitch *= Self::sensitivity(self.sens_v_option, vmin, vmax, self.invert_v);
        self.in_yaw *= Self::sensitivity(self.sens_h_option, hmin, hmax, self.invert_h);
        if self.in_yaw != 0.0 {
            self.auto_yaw = 0.0;
        }
    }

    /// `0x00DBD4B0`: the distance: `Dist` (3 m without the entry's group),
    /// +1 m with more than one enemy within 12 m, + up to 1 m running toward
    /// the camera; reached through the group's ease step, then 3 % a frame
    /// (at once while the group eases in).
    fn update_dist(&mut self, player_yaw: f32, moving: bool) {
        let mut extra = if self.enemies_near > 1 { 1.0 } else { 0.0 };
        if moving {
            let d = wrap(player_yaw - self.yaw);
            if !(-FRAC_PI_2..=FRAC_PI_2).contains(&d) {
                extra -= d.cos();
            }
        }
        let w = &self.work;
        let base = if w.target.value_flag & G_DIST != 0 { w.target.params.dist } else { 3.0 };
        let want = self.dist + (base + extra - self.dist) * w.ease[E_DIST].step();
        let easing = w.ease[E_DIST].dur > w.ease[E_DIST].elapsed && (w.target.value_flag & G_DIST != 0 || w.from.value_flag & G_DIST != 0);
        if easing {
            self.dist = want;
        } else {
            self.dist += (want - self.dist) * 0.03;
        }
    }

    /// `0x00DC4950` (+ `0x00DA90C0` / `0x00DA0E40`): sums the velocities,
    /// drops the automatic yaw when the camera faces Raiden's front (150°),
    /// scales by `atan(3 / distance)`, smooths at `+0x6E0` (at most 3° of
    /// change a frame), applies and clamps the pitch.
    fn apply_angles(&mut self, player_yaw: f32) {
        let pd = self.in_pitch + self.reset_pitch + self.auto_pitch;
        let mut yd = self.reset_yaw + self.in_yaw + self.auto_yaw;
        if !self.resetting && self.work.target.value_flag & G_ANGY == 0 {
            let d = wrap(self.yaw - player_yaw);
            if d.abs() >= 2.617_994 {
                yd = self.in_yaw;
            }
        }
        if !self.resetting {
            let s = if self.view_dist > 0.0 { (3.0 / self.view_dist).atan() } else { 1.0 };
            let v = (s * pd).clamp(-PITCH_VEL_MAX, PITCH_VEL_MAX);
            self.vel_pitch = approach_angle(self.vel_pitch, v, self.vel_rate, VEL_STEP_MAX);
            self.ax = wrap(self.ax + self.vel_pitch);
            if self.ax < self.work.lim.0 {
                self.ax = self.work.lim.0;
            }
            if self.work.lim.1 < self.ax {
                self.ax = self.work.lim.1;
            }
            self.vel_yaw = approach_angle(self.vel_yaw, s * yd, self.vel_rate, VEL_STEP_MAX);
            self.yaw = wrap(self.yaw + self.vel_yaw);
        } else {
            self.ax = wrap(self.ax + pd);
            self.yaw = wrap(self.yaw + yd);
        }
    }

    /// `0x00DB82C0`: the camera counts as handled while standing once the
    /// right stick passes 510; 30 frames of left stick past 425 clear it.
    fn update_manual(&mut self, pad: &PadState) {
        let l = pad.left * (0.3 / 255.0);
        let r = pad.right * (0.1 / 255.0);
        if l.x.abs() > 0.5 || l.y.abs() > 0.5 {
            if self.manual_timer > 0.0 {
                self.manual_timer -= 1.0;
            } else {
                self.manual = false;
            }
        } else if r.x.abs() > 0.2 || r.y.abs() > 0.2 {
            self.manual = true;
            self.manual_timer = 30.0;
        }
    }

    /// Original: 0x00DA0D70 (R3 reset start), asked by game code (the jump
    /// Zandatsu's exit `0x00BB2E30`) instead of the pad.
    pub fn request_reset(&mut self) {
        self.resetting = true;
        self.reset_frames = 0.0;
    }

    /// One 60 Hz tick: the factor work, the normal state, the view.
    pub fn tick(&mut self, player_pos: Vec3, player_yaw: f32, motion_no: u32, phase: u32, pad: &PadState, world: Option<&CollisionWorld>) {
        let ctx = SelectCtx { obj: OBJ_RAIDEN, motion: motion_no, phase, subs: &self.subs, situations: self.situations, area_on: &|_| false };
        let entry = self.factors.select_ctx(&ctx);
        self.work.update(&self.factors, entry);
        // `0x00DC7BC0`: the slots after the factor work.
        tick_slots(&mut self.slot_req, &mut self.slots, &mut self.slot_state);
        self.entry = self.work.entry;
        self.cur = self.work.cur.params;
        let moving = pad.left.length_squared() > MOVE_LIMIT * MOVE_LIMIT;
        self.moving = moving;
        self.vel_rate = if moving { VEL_RATE_MOVING } else { VEL_RATE_STILL };
        self.update_manual(pad);
        if pad.pressed(crate::input::action::CAMERA_RESET) {
            // `0x00DA0D70`.
            self.resetting = true;
            self.reset_frames = 0.0;
        }
        if !self.initialised {
            self.target = player_pos + Vec3::Y * PIVOT_HEIGHT;
            self.yaw = player_yaw;
            self.dist = self.work.target.params.dist;
            self.view_dist = self.dist;
            self.cam_eye = self.target + eye_offset(self.ax, self.yaw, self.dist);
        }
        // Camera::StateNormal (0x00DD1F30): field of view.
        let w = &self.work;
        let fov_target = if w.target.value_flag & G_FOV != 0 { w.target.params.fovy } else { 0.872_665 };
        self.fov += (fov_target - self.fov) * w.ease[E_FOV].step();
        self.auto_follow(player_pos, player_yaw, moving, pad, world);
        // Target point follow (0x00DB3540).
        let want = player_pos + Vec3::Y * PIVOT_HEIGHT;
        if want.distance(self.target) >= FOLLOW_DEADZONE {
            let (h, v) = (self.cur.follow_h, self.cur.follow_v);
            self.target = Vec3::new((1.0 - h) * self.target.x + h * want.x, want.y * v + (1.0 - v) * self.target.y, (1.0 - h) * self.target.z + want.z * h);
        }
        self.offset = self.cur.pivot;
        if self.work.cur.control_flag & 0x4000_0000 == 0 {
            self.input(pad, player_yaw);
        } else {
            self.reset_pitch = 0.0;
            self.reset_yaw = 0.0;
            self.in_pitch = 0.0;
            self.in_yaw = 0.0;
        }
        self.update_dist(player_yaw, moving);
        // `0x00DBD4B0` → `0x00DA5CD0`: the slots' distance.
        if let Some(s) = self.slots.iter().find(|s| s.dist_rate != 0.0) {
            self.dist = s.dist * s.dist_rate + (1.0 - s.dist_rate) * self.dist;
        }
        self.lock_on_overlay(player_pos, pad);
        self.apply_angles(player_yaw);
        // `0x00DC4950` → `0x00DBE570`: the slots' pitch / point.
        if self.slots.iter().any(|s| s.pitch_rate != 0.0 || s.yaw_rate != 0.0) {
            let mut d = self.dist;
            let slots = self.slots.map(|s| OverrideSlot { dist_rate: 0.0, ..s });
            apply_overrides(&slots, self.cam_eye, &mut self.ax, &mut self.yaw, &mut d);
        }
        // Eye (0x00DB36C0): Dist behind the target, its height smoothed
        // except right after camera input.
        let raw = self.target + eye_offset(self.ax, self.yaw, self.dist);
        let mut y = (raw.y - self.cam_eye.y) * EYE_Y_RATE + self.cam_eye.y;
        if y - raw.y > EYE_Y_MAX_LAG {
            y = raw.y + EYE_Y_MAX_LAG;
        } else if y - raw.y < -EYE_Y_MAX_LAG {
            y = raw.y - EYE_Y_MAX_LAG;
        }
        let f = if self.ctrl_timer > 0.0 { (CONTROL_FRAMES - self.ctrl_timer) / CONTROL_FRAMES } else { 1.0 };
        self.cam_eye = if self.initialised { Vec3::new(raw.x, (1.0 - f) * raw.y + f * y, raw.z) } else { raw };
        self.ctrl_timer = (self.ctrl_timer - 1.0).max(0.0);
        self.collide = self.work.cur.control_flag & 0x8000_0000 == 0;
        self.initialised = true;
        self.pitch = -self.ax;
        self.compose_view(player_pos, world);
        self.prev_pos = Some(player_pos);
    }

    /// `Camera::StateLockOn` (`crate::lockon_cam`): entered from the
    /// current view when a target is locked, stepped instead of the normal
    /// state, left (to `StateNormal` with its angles) when the lock ends.
    /// Returns the view (eye, target, fov) while locked.
    pub fn tick_lock(&mut self, player: crate::lockon_cam::Body, target: Option<crate::lockon_cam::Target>, pad: &PadState, world: Option<&CollisionWorld>) -> Option<(Vec3, Vec3, f32)> {
        let Some(t) = target else {
            self.lock_cam = None;
            return None;
        };
        if !self.initialised {
            return None;
        }
        let ang_x_max = self.factors.common.ang_x_max;
        let cam = self.lock_cam.get_or_insert_with(|| crate::lockon_cam::LockOnCam::enter(self.eye, self.target_point, self.fov, player, &t, ang_x_max));
        let moving = pad.left.length_squared() > MOVE_LIMIT * MOVE_LIMIT;
        let flip = pad.pressed(crate::input::action::CAMERA_RESET);
        cam.subject_ground = self.subject_ground;
        let pose = cam.step(player, &t, self.eye, self.yaw, moving, flip, world);
        // The normal state takes over from these angles (`+0x360` / `+0x364`).
        self.ax = pose.ax;
        self.yaw = pose.yaw;
        self.pitch = -pose.ax;
        self.fov = pose.fovy;
        self.eye = pose.eye;
        self.target_point = pose.target;
        self.target = player.pos + Vec3::Y * PIVOT_HEIGHT;
        self.dist = pose.eye.distance(pose.target);
        self.cam_eye = self.target + eye_offset(self.ax, self.yaw, self.dist);
        Some((pose.eye, pose.target, pose.fovy))
    }

    /// The lock-on view (*inferred*, `Camera::StateLockOn` not traced yet):
    /// without camera input the yaw turns until the Raiden → enemy line is
    /// `LockOnDirYMin..Max` off the view, the pitch tilts to
    /// `LockOnAngXBase`, the distance moves between `LockOnDistMin..Max`.
    fn lock_on_overlay(&mut self, player_pos: Vec3, pad: &PadState) {
        self.lock_w = if self.lock.is_some() { (self.lock_w + 1.0 / 15.0).min(1.0) } else { (self.lock_w - 1.0 / 15.0).max(0.0) };
        if let Some((target, lp)) = self.lock {
            let d = target - player_pos;
            let sep = Vec2::new(d.x, d.z).length();
            if pad.right.length_squared() < 1.0 && sep > 0.5 {
                let line = d.x.atan2(d.z);
                let rel = wrap(self.yaw - line);
                let side = if rel >= 0.0 { 1.0 } else { -1.0 };
                let want = wrap(line + side * rel.abs().clamp(lp.dir_y_min, lp.dir_y_max));
                self.yaw = wrap(self.yaw + wrap(want - self.yaw) * LOCK_RATE);
                self.ax += (lp.ang_x_base - self.ax) * LOCK_RATE;
            }
            let k = ((sep - 2.0) / 8.0).clamp(0.0, 1.0);
            let want = lp.dist_min + (lp.dist_max - lp.dist_min) * k;
            self.lock_dist = if self.lock_dist <= 0.0 { want } else { self.lock_dist + (want - self.lock_dist) * LOCK_RATE };
        }
        if self.lock_w > 0.0 && self.lock_dist > 0.0 {
            self.dist += (self.lock_dist - self.dist) * aim_blend(self.lock_w) * LOCK_RATE;
        } else if self.lock_w <= 0.0 {
            self.lock_dist = 0.0;
        }
    }

    /// `0x00DD03E0` after the state blend, in the exe's order: the view
    /// slide `0x00DCA7C0` (while steered; the record rebuilt from the slid
    /// eye by `0x00DB8F60`), the wall test `0x00DCAD20` (a 0.15 m sphere from
    /// Raiden's chest, lowered when his head is under a ceiling, to 0.5 m
    /// past the eye; a hit moves the eye to the sphere, the look-at onto the
    /// plane through the target and the chest line, and shrinks the offset
    /// to what fits), the `+0x928` latch, then the pivot offset in camera
    /// space (`0x00DB9090`).
    ///
    /// DEVIATION: the port runs this before the state blend
    /// (`crate::camera_blend`, which lerps finished views); the exe blends
    /// the records first. Not translated: the slide's work `+0x155` == 4
    /// off switch (its writer is not traced).
    fn compose_view(&mut self, player_pos: Vec3, world: Option<&CollisionWorld>) {
        let (mut eye, mut target, mut off) = (self.cam_eye, self.target, self.offset);
        self.view_dist = self.dist;
        if self.collide && self.steered {
            if let Some(world) = world {
                let ow = offset_world(eye, target, off);
                let t = target + ow;
                // `+0x4A4` = |target − eye| of the record before the slide.
                self.slide_dist = (target - eye).length();
                if let Some((e, yaw)) = crate::camera_steer::view_slide(world, player_pos, eye + ow, t, self.dist_928) {
                    let ow = offset_world(e, t, off);
                    eye = e - ow;
                    target = t - ow;
                    self.yaw = yaw;
                }
            }
        }
        if self.collide {
            if let Some(world) = world {
                if let Some((e, t, o)) = wall_test(world, player_pos, eye, target, off) {
                    eye = e;
                    target = t;
                    off = o;
                    self.view_dist = (t - e).length();
                }
            }
        }
        self.dist_928 = if self.collide { self.slide_dist } else { -1.0 };
        let ow = offset_world(eye, target, off);
        self.eye = eye + ow;
        self.target_point = target + ow;
    }

    /// `0x00DD03E0`'s tail on the final view: the sway `0x00DBE1B0` turns
    /// the target (switched off: its timer `+0x34` = 0). The shake sum
    /// (`0x00DB53C0` → `+0x510`, the strongest of the 16 shake slots
    /// `0x00DB1E20`, added to eye and target) is `crate::screen::CameraShake`;
    /// the view set-up `0x00DE5D10` (eye, target, up `+0x490`) is the
    /// caller's `Transform::looking_at`. `rand` draws −1..1 (`0x00DDE300`).
    ///
    /// Original: 0x00DD03E0 (sway step), 0x00DBE1B0
    pub fn end_sway(&mut self, view: (Vec3, Vec3, f32), rand: impl FnMut() -> f32) -> (Vec3, Vec3, f32) {
        if !self.sway_on {
            self.sway.timer = 0.0;
            return view;
        }
        // inferred: `0x00DB5740` (0.25° amplitude) holds while the sway's
        // `+0x538` is 0 (its writer is not traced) and no `0x00A8CAB0` object.
        let t = self.sway.apply(view.0, view.1, 1.0, true, rand);
        (view.0, t, view.2)
    }
}

/// A camera sphere cast (`0x00DC9770`, layer "CameraGame"): the sphere's
/// centre at the first contact. Invisible walls are Raiden's only.
fn camera_cast(world: &CollisionWorld, from: Vec3, to: Vec3) -> Option<Vec3> {
    let d = to - from;
    if d.length_squared() == 0.0 {
        return None;
    }
    world.sweep_sphere_except(from, WALL_RADIUS, d, CollisionWorld::invisible_wall).map(|h| from + d * h.t)
}

/// `0x00DCAD20` on the view (eye, target, offset). Returns the new view
/// (eye − rotated offset, target − rotated offset, offset) when the wall
/// test moves it.
pub fn wall_test(world: &CollisionWorld, player_pos: Vec3, eye: Vec3, target: Vec3, off: Vec3) -> Option<(Vec3, Vec3, Vec3)> {
    let head = player_pos + Vec3::Y * 1.8;
    let waist = player_pos + Vec3::Y * 0.5;
    let mut s = player_pos + Vec3::Y * PIVOT_HEIGHT;
    if let Some(h) = camera_cast(world, waist, head) {
        s += h - head;
    }
    let ow = offset_world(eye, target, off);
    let (e, t) = (eye + ow, target + ow);
    let d = e - s;
    if d == Vec3::ZERO {
        return None;
    }
    let len = d.length();
    if len <= 1.192_093e-7 {
        return None;
    }
    let dir = d / len;
    let h = camera_cast(world, s, e + dir * WALL_EXTEND)?;
    let th = (t - h).length();
    let te = (t - e).length();
    if te <= th && 1.0 <= th - 0.5 {
        return None;
    }
    let mut look = t;
    let mut off = off;
    let n = s - t;
    if n != Vec3::ZERO {
        let n = n.normalize();
        let m = Vec3::new(-n.z, 0.0, n.x).normalize_or(Vec3::Y);
        let v = t - e;
        let denom = m.dot(v);
        let k = (t.dot(m) - h.dot(m)) / denom;
        if k >= 0.0 && denom != 0.0 {
            let mut p = h + v * k;
            let a = p - s;
            let mut hd = Vec3::new(p.x - h.x, 0.0, p.z - h.z);
            if hd.x == 0.0 && hd.z == 0.0 {
                let e2 = (p - e).normalize_or(Vec3::Y);
                p += e2 * 0.1;
                hd = Vec3::new(e2.x, 0.0, e2.z);
            }
            let hd = hd.normalize_or(Vec3::Y);
            let k2 = Vec3::new(hd.z, 0.0, -hd.x).normalize_or(Vec3::Y);
            let want = Vec3::new(-k2.dot(a), a.y, -hd.dot(a));
            let clip = |o: f32, v: f32| if o * v > 0.0 { if v.abs() < o.abs() { v } else { o } } else { 0.0 };
            off = Vec3::new(clip(off.x, want.x), clip(off.y, want.y), clip(off.z, want.z));
            look = p;
        }
    }
    // The stored view keeps eye + offset = the hit, target + offset = look.
    let ow = offset_world(h, look, off);
    Some((h - ow, look - ow, off))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_request_angle_gate() {
        let fwd = forward_point(Vec3::ZERO, &crate::camera_core::IDENTITY, 1.0);
        assert_eq!(fwd, Vec3::Z);
        let mut r = SlotRequest::default();
        // 45 degrees off the forward axis: dropped by a 30 degree gate.
        assert!(!r.point_at(Vec3::new(1.0, 0.0, 1.0), 30f32.to_radians(), Vec3::ZERO, fwd));
        assert_eq!(r.flags, 0);
        assert!(r.point_at(Vec3::new(1.0, 0.0, 1.0), 60f32.to_radians(), Vec3::ZERO, fwd));
        assert_eq!((r.flags, r.point), (1, Vec3::new(1.0, 0.0, 1.0)));
        let mut r = SlotRequest::default();
        assert!(r.point_at(Vec3::new(0.0, 0.0, -5.0), 0.0, Vec3::ZERO, fwd));
    }

    #[test]
    fn state_blend_curve_ends_and_middle() {
        assert!(state_blend_curve(0.0, 1.4).abs() < 1e-6);
        assert!((state_blend_curve(0.5, 1.4) - 0.5).abs() < 1e-6);
        assert!((state_blend_curve(1.0, 1.4) - 1.0).abs() < 1e-5);
        // Slower than the line at the start (the S curve's part).
        assert!(state_blend_curve(0.1, 1.4) < 0.1);
        assert_eq!(state_blend_weight(10.0, 10.0, true), None);
        assert_eq!(state_blend_weight(5.0, 10.0, false), Some(0.5));
    }

    #[test]
    fn slot_ramps() {
        let mut req = [SlotRequest::default(); 3];
        let mut slots = [OverrideSlot::default(); 3];
        let mut st = [SlotState::default(); 3];
        // Slot 2's pitch climbs 1e-4 a frame to 0.05, while requested.
        for _ in 0..3 {
            req[2].flags = 2;
            req[2].pitch = -0.3;
            tick_slots(&mut req, &mut slots, &mut st);
        }
        assert!((slots[2].pitch_rate - 3e-4).abs() < 1e-7);
        assert_eq!(slots[2].pitch, -0.3);
        // A lower slot's request masks it.
        req[1].flags = 2;
        req[2].flags = 2;
        tick_slots(&mut req, &mut slots, &mut st);
        assert_eq!(slots[2].pitch_rate, 0.0);
        assert_eq!(slots[1].pitch_rate, 0.025);
        // Unrequested: 0.
        tick_slots(&mut req, &mut slots, &mut st);
        assert_eq!(slots[1].pitch_rate, 0.0);
    }

    #[test]
    fn override_slots() {
        let mut slots = [OverrideSlot::default(); 3];
        let (mut p, mut y, mut d) = (0.0, 0.0, 5.0);
        apply_overrides(&slots, Vec3::ZERO, &mut p, &mut y, &mut d);
        assert_eq!((p, y, d), (0.0, 0.0, 5.0));
        slots[2].pitch = 1.0;
        slots[2].pitch_rate = 1.0;
        slots[1].dist = 9.0;
        slots[1].dist_rate = 0.5;
        apply_overrides(&slots, Vec3::ZERO, &mut p, &mut y, &mut d);
        // Slot 2 steps at most 2° a frame.
        assert!((p - OVERRIDE_MAX_ANGLE[2]).abs() < 1e-6);
        assert!((d - 7.0).abs() < 1e-6);
    }

    #[test]
    fn sway_keeps_the_distance() {
        let mut s = Sway { amplitude: 0.05, ..Default::default() };
        let mut k = 0.7f32;
        let t = s.apply(Vec3::ZERO, Vec3::new(0.0, 0.0, 4.0), 1.0, false, || {
            k = -k;
            k
        });
        assert!((t.length() - 4.0).abs() < 1e-4);
        assert!(t != Vec3::new(0.0, 0.0, 4.0));
    }

    fn mr(min: u32, max: u32) -> MotionRange {
        MotionRange { obj: OBJ_RAIDEN, min, max }
    }

    fn table() -> CamFactors {
        let base = CamFactor {
            name: String::new(),
            enabled: true,
            inc_motion: vec![],
            exc_motion: vec![],
            phases: vec![],
            area_flag: 0,
            area_id: 0,
            situation_flag: 0,
            situation_bits: [0; 4],
            value_flag: 0,
            ease_flag: 0,
            delay_flag: 0,
            control_flag: 0,
            params: CamParams::default(),
            ease: [15.0; GROUPS],
            delay: [0.0; GROUPS],
            default_ease_in: 15.0,
            default_ease_out: 15.0,
        };
        let mut idle = base.clone();
        idle.name = "Taiki".into();
        idle.inc_motion = vec![mr(0, 0), mr(0x12, 0x13)];
        idle.value_flag = G_DIST;
        idle.params.dist = 2.6;
        idle.params.ang_x = 0.5;
        let mut dash = base.clone();
        dash.name = "Dash".into();
        dash.inc_motion = vec![mr(0x20, 0x21)];
        dash.exc_motion = vec![mr(0x21, 0x21)];
        CamFactors { entries: vec![idle, dash], common: CamCommon::default(), lock_on: LockOnTable::default() }
    }

    /// `CameraFactorEnemy.bxm`: the Gekko's lock-on entry, the default for
    /// the soldiers.
    #[test]
    #[ignore]
    fn lock_on_table() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let f = CamFactors::load(&vfs).unwrap();
        let g = f.lock_on.for_object(0x20030);
        assert_eq!((g.dist_min, g.dist_max), (3.5, 4.5));
        assert!((g.ang_x_base - 0.10472).abs() < 1e-4);
        assert!((g.dir_y_min - 0.2618).abs() < 1e-4);
        let s = f.lock_on.for_object(0x20142);
        assert!(s.dist_min > 0.0 && s.dir_y_max > s.dir_y_min);
    }

    #[test]
    fn selection_and_value_flags() {
        let t = table();
        assert_eq!(t.select(0x0000, 0xA10), Some(0));
        assert_eq!(t.select(0x0012, 0xA10), Some(0));
        assert_eq!(t.select(0x0020, 0xA10), Some(1));
        // Excluded motion: no entry.
        assert_eq!(t.select(0x0021, 0xA10), None);
        let p = t.params(Some(0));
        assert_eq!(p.dist, 2.6);
        // AngX group (bit 28) not set: the built-in default.
        assert_eq!(p.ang_x, CamParams::default().ang_x);
    }

    fn ctx<'a>(subs: &'a crate::phase_order::SubPhaseTable, obj: u32, motion: u32, phase: u32, sit: [u32; 8], area: &'a dyn Fn(u16) -> bool) -> SelectCtx<'a> {
        SelectCtx { obj, motion, phase, subs, situations: sit, area_on: area }
    }

    /// The retail table: in R-00's phases (0xA10..0xA17) Raiden's idle motion
    /// picks the plain `Taiki` entry (none of the area / situation / sub-phase entries covers them).
    #[test]
    #[ignore]
    fn retail_selection_in_r00() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let f = CamFactors::load(&vfs).unwrap();
        let subs = crate::phase_order::SubPhaseTable::default();
        for phase in 0xA10..=0xA17 {
            for (motion, name) in [(0, "Taiki")] {
                let c = SelectCtx { obj: OBJ_RAIDEN, motion, phase, subs: &subs, situations: [0; 8], area_on: &|_| false };
                let i = f.select_ctx(&c).unwrap_or_else(|| panic!("no entry for motion {motion} in {phase:#x}"));
                assert!(f.entries[i].name.starts_with(name), "{phase:#x} motion {motion}: {}", f.entries[i].name);
            }
        }
    }

    /// `0x00DAEB80`'s conditions: object of the motion, phase and sub-phase bounds, situations.
    #[test]
    fn selection_conditions() {
        use crate::phase_order::SubPhaseTable;
        let names: Vec<String> = ["start", "mid", "late"].iter().map(|s| s.to_string()).collect();
        let subs = SubPhaseTable::new(&names, "mid");
        let h = |n: &str| mgrr_formats::mcd::label_hash(n);
        let none = |_: u16| false;
        let mut t = table();
        // Another object's motion 0 does not match an IncMotion row of Raiden's.
        assert_eq!(t.select_ctx(&ctx(&subs, 0x20040, 0, 0xA10, [0; 8], &none)), None);
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), Some(0));
        // A phase row bounded by sub-phases at its first phase.
        t.entries[0].phases = vec![PhaseRange { min: 0xA10, max: 0xA10, sub_min: h("mid"), sub_max: h("mid") }];
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), Some(0));
        let late = SubPhaseTable::new(&names, "late");
        assert_eq!(t.select_ctx(&ctx(&late, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), None, "after SubPhaseMax");
        let start = SubPhaseTable::new(&names, "start");
        assert_eq!(t.select_ctx(&ctx(&start, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), None, "before SubPhaseMin");
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA11, [0; 8], &none)), None, "other phase");
        // Situation bit 5: word 0, MSB first.
        t.entries[0].phases.clear();
        t.entries[0].situation_flag = 1;
        t.entries[0].situation_bits = [5, 0, 0, 0];
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), None);
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0x8000_0000 >> 5, 0, 0, 0, 0, 0, 0, 0], &none)), Some(0));
        // Areas: only slot 0 is looked at.
        t.entries[0].situation_flag = 0;
        t.entries[0].area_flag = 1;
        t.entries[0].area_id = 110;
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &none)), None);
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &|a| a == 110)), Some(0));
        t.entries[0].area_flag = 2;
        assert_eq!(t.select_ctx(&ctx(&subs, OBJ_RAIDEN, 0, 0xA10, [0; 8], &|_| true)), None);
    }

    #[test]
    fn motion_names() {
        let id = |o: &str| if o == "em0040" { 0x20040 } else { 0 };
        assert_eq!(parse_motion_name("em0040_1a2", id), (0x20040, 0x1A2));
        assert_eq!(parse_motion_name("3c", id), (OBJ_RAIDEN, 0x3C));
    }

    /// The ease curve (`0x00DB51C0` / `0x00DA58C0`) runs 0 → 1, and the S
    /// curve is the blend of a linear and a cosine ramp.
    #[test]
    fn ease_curve() {
        let mut e = Ease::group(10.0);
        assert!(e.value().abs() < 1e-6);
        e.elapsed = 10.0;
        assert!((e.value() - 1.0).abs() < 1e-6);
        e.elapsed = 5.0;
        let mid = e.value();
        assert!(mid > 0.5 && mid < 1.0, "{mid}");
        assert!((s_curve(0.5, 0.2) - 0.5).abs() < 1e-6);
        assert!((s_curve(0.25, 0.0) - 0.25).abs() < 1e-6);
        assert_eq!(Ease::group(0.0).value(), 1.0);
    }

    #[test]
    fn end_sway_off_and_on() {
        let mut cam = FollowCam::new(table(), Vec3::ZERO, 0.0);
        let v = (Vec3::ZERO, Vec3::Z * 3.0, 1.0);
        cam.sway.timer = 5.0;
        assert_eq!(cam.end_sway(v, || 1.0), v);
        assert_eq!(cam.sway.timer, 0.0);
        cam.sway_on = true;
        let out = cam.end_sway(v, || 1.0);
        assert_eq!(cam.sway.timer, 18.0);
        assert!((out.1.length() - 3.0).abs() < 1e-4 && out.1 != v.1);
    }

    #[test]
    fn camera_follows_and_eases() {
        let mut cam = FollowCam::new(table(), Vec3::ZERO, 0.0);
        let pad = PadState::default();
        cam.tick(Vec3::ZERO, 0.0, 0x0000, 0xA10, &pad, None);
        assert!((cam.dist - 2.6).abs() < 1e-5, "first tick snaps: {}", cam.dist);
        // Behind (−Z), above the target (7° down).
        assert!(cam.eye.z < -2.0 && cam.eye.y > PIVOT_HEIGHT, "{:?}", cam.eye);
        // No entry: the distance eases back to 3 m.
        for _ in 0..200 {
            cam.tick(Vec3::ZERO, 0.0, 0x0021, 0xA10, &pad, None);
        }
        assert!((cam.dist - 3.0).abs() < 0.05, "{}", cam.dist);
    }

    /// Full right stick turns the view right (yaw decreases) at the exe's
    /// rate: 0.4 × (1000 / 2550)² rad a frame before the distance scale.
    #[test]
    fn stick_turns_camera() {
        let mut cam = FollowCam::new(table(), Vec3::ZERO, 0.0);
        let mut pad = PadState::default();
        cam.tick(Vec3::ZERO, 0.0, 0x0000, 0xA10, &pad, None);
        pad.right = Vec2::new(1000.0, 0.0);
        let y0 = cam.yaw;
        for _ in 0..60 {
            cam.tick(Vec3::ZERO, 0.0, 0x0000, 0xA10, &pad, None);
        }
        let per_frame = -(wrap(cam.yaw - y0)) / 60.0;
        let full = 0.4 * (1000.0f32 / 2550.0).powi(2) * (3.0f32 / 2.6).atan();
        assert!(per_frame > 0.5 * full && per_frame <= full * 1.01, "{per_frame} vs {full}");
    }
}
