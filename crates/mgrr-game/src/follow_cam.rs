//! The gameplay follow camera, driven by the game's camera factor data:
//! `CameraFactorStandard.bxm` (per-motion / phase entries), the
//! `<Common>` limits of `CameraFactorGeneral.bxm` and the sensitivity range
//! of `CameraFactorGranular.bxm` (loaded by `0x00DBA8F0` / `0x00DBA7C0` /
//! `0x00DBA700`; one entry is parsed by `CameraFactor_readData`
//! `0x00DB0EE0`).
//!
//! Each entry applies when the player's current motion number is in one of
//! its `IncMotion` ranges and in none of its `ExcMotion` ranges (and its
//! phase / area / situation conditions hold); the first match in file order
//! wins, the unnamed last entry is the default. `ValueFlag` bits 31..25
//! select the parameter groups an entry sets (fov, distance, follow rates,
//! pivot offset, pitch, yaw, …); the others keep the default's. When the
//! entry changes, every group eases to its new values over its `EaseFrame`.
//!
//! The camera (`Camera::StateNormal`, vtable `0x016C300C`, update
//! `0x00DD1F30`): a pivot 1.4 m above Raiden's feet followed with the
//! per-frame rates `ViewFollowH` / `ViewFollowV` (`0x00DB3540`); the look-at
//! point is the pivot plus `PivotOffset` in camera space (x = the
//! over-the-shoulder offset) with its height smoothed once more
//! (`0x00DB36C0`); the eye `Dist` behind it at the current yaw and pitch; the
//! mouse / right stick turn it; the pitch returns to `AngX` at `AngXFollow`
//! once there was no vertical input for `DelayAngXByControlFrame` frames,
//! within the `<Common>` limits; entries with `AngYType` 2 swing the yaw
//! toward `AngY` off Raiden's back at `AngYFollow`; walls pull the eye in.
//!
//! DEVIATION: the follow and look-at code is the exe's; the angle and
//! distance part (`0x00DBE570`, `0x00DC4950`) was not traced: the stick
//! speeds, the pitch return, the yaw types and the wall probe (a sphere cast)
//! are inferred. See `docs/player.md`.

use crate::collision::CollisionWorld;
use crate::input::PadState;
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_formats::bxm::{Bxm, Node};

/// Followed point above the feet before `PivotOffset` (`0x00DB3540`,
/// `DAT_0163C148`), the distance below which it does not move
/// (`DAT_0163CCE0`), and the extra smoothing of the look-at height
/// (`0x00DB36C0`: 0.2 a frame, clamped to 1.7 m).
pub const PIVOT_HEIGHT: f32 = 1.4;
pub const FOLLOW_DEADZONE: f32 = 0.01;
pub const LOOK_Y_RATE: f32 = 0.2;
pub const LOOK_Y_MAX_LAG: f32 = 1.7;
/// Full-stick turn rates (rad/s; inferred).
pub const YAW_SPEED: f32 = 3.0;
pub const PITCH_SPEED: f32 = 1.6;
/// Mouse: radians per pixel at sensitivity 1 (inferred).
pub const MOUSE_YAW: f32 = 0.0045;
pub const MOUSE_PITCH: f32 = 0.0035;
/// Wall-avoidance probe radius and margin (inferred).
pub const PROBE_RADIUS: f32 = 0.2;

/// The parameter groups of `EaseFrame` / `ValueFlag` (bits 31 down).
const GROUPS: usize = 7;

/// One camera parameter set (`0x00DB0EE0` layout `+0x10..+0x59`).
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
    /// `CameraFactorStandard.bxm`'s default (last) entry.
    fn default() -> Self {
        CamParams {
            fovy: 0.872665,
            dist: 3.0,
            follow_h: 0.18,
            follow_v: 0.15,
            pivot: Vec3::ZERO,
            ang_x: -0.122173,
            ang_x_range: 0.0,
            ang_x_follow: 1.0,
            ang_x_min: -1.39626,
            ang_x_max: 1.39626,
            ang_x_delay: 120.0,
            ang_y: 0.0,
            ang_y_range: 0.0,
            ang_y_follow: 1.0,
            ang_y_apply_min: 0.0,
            ang_y_apply_max: std::f32::consts::PI,
            ang_x_type: 0,
            ang_y_type: 0,
        }
    }
}

/// One `<Data>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct CamFactor {
    pub name: String,
    pub inc_motion: Vec<(u32, u32)>,
    pub exc_motion: Vec<(u32, u32)>,
    /// Requires a phase / area / situation this game state cannot meet yet.
    pub needs_context: bool,
    pub phases: Vec<(u32, u32)>,
    pub value_flag: u32,
    pub params: CamParams,
    pub ease: [f32; GROUPS],
    pub default_ease_in: f32,
}

/// `CameraFactorGeneral.bxm` `<Common>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamCommon {
    pub delay_ang_x_by_control: f32,
    /// Degrees.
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

/// One `CameraFactorEnemy.bxm` entry's lock-on values (read by
/// `0x00DAF390` into `Camera::StateLockOn`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockOnParams {
    pub height_base: f32,
    pub dist_min: f32,
    pub dist_max: f32,
    /// Camera elevation (radians, + = above, looking down).
    pub ang_x_base: f32,
    /// Angle window between the view and the Raiden → enemy line (radians).
    pub dir_y_min: f32,
    pub dir_y_max: f32,
}

impl Default for LockOnParams {
    /// The file's unnamed default entry.
    fn default() -> Self {
        // The file's 1.0472 is π / 3.
        LockOnParams { height_base: 0.0, dist_min: 3.5, dist_max: 4.5, ang_x_base: 0.174533, dir_y_min: 0.349066, dir_y_max: std::f32::consts::FRAC_PI_3 }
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
                height_base: attr_f(d, "LockOnHeightBase"),
                dist_min: attr_f(d, "LockOnDistMin"),
                dist_max: attr_f(d, "LockOnDistMax"),
                ang_x_base: attr_f(d, "LockOnAngXBase"),
                dir_y_min: attr_f(d, "LockOnDirYMin"),
                dir_y_max: attr_f(d, "LockOnDirYMax"),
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
        self.entries.iter().find(|(_, r, _)| r.iter().any(|&(a, b)| (a..=b).contains(&id))).map_or(self.default, |e| e.2)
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
            let ease_v = floats("EaseFrame");
            let mut ease = [15.0; GROUPS];
            for (i, e) in ease_v.iter().take(GROUPS).enumerate() {
                ease[i] = *e;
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
            let needs_context = attr_u(d, "IncAreaFlag") != 0 || attr_u(d, "IncSituationFlag") != 0;
            entries.push(CamFactor {
                name: d.attr("Name").unwrap_or_default().to_string(),
                inc_motion: ranges(d.child("IncMotion"), attr_u(d, "IncMotionFlag"), "MotNoMin", "MotNoMax"),
                exc_motion: ranges(d.child("ExcMotion"), attr_u(d, "ExcMotionFlag"), "MotNoMin", "MotNoMax"),
                needs_context,
                phases: ranges(d.child("IncPhase"), attr_u(d, "IncPhaseFlag"), "PhaseMin", "PhaseMax"),
                value_flag: attr_u(d, "ValueFlag"),
                params,
                ease,
                default_ease_in: attr_f(d, "DefaultEaseIn"),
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

    /// Index of the entry for motion `motion_no` in phase `phase`.
    pub fn select(&self, motion_no: u32, phase: u32) -> Option<usize> {
        self.entries.iter().position(|e| {
            if e.needs_context {
                return false;
            }
            if !e.phases.is_empty() && !e.phases.iter().any(|&(a, b)| (a..=b).contains(&phase)) {
                return false;
            }
            if e.inc_motion.is_empty() {
                // Only the default (last) entry has no motion condition and
                // no name; named phase entries without motions apply to the
                // whole phase.
                return e.name.is_empty() || !e.phases.is_empty();
            }
            e.inc_motion.iter().any(|&(a, b)| (a..=b).contains(&motion_no)) && !e.exc_motion.iter().any(|&(a, b)| (a..=b).contains(&motion_no))
        })
    }

    /// The default entry's parameters (the unnamed last one).
    pub fn base(&self) -> CamParams {
        self.entries.iter().rev().find(|e| e.name.is_empty()).map_or(CamParams::default(), |e| e.params)
    }

    /// Parameters of entry `i` over the default: `ValueFlag` bit `31 - g`
    /// set → group `g` comes from the entry.
    pub fn params(&self, i: Option<usize>) -> CamParams {
        let base = self.base();
        let Some(e) = i.and_then(|i| self.entries.get(i)) else { return base };
        let mut p = base;
        let on = |g: u32| e.value_flag >> (31 - g) & 1 != 0;
        if on(0) {
            p.fovy = e.params.fovy;
        }
        if on(1) {
            p.dist = e.params.dist;
        }
        if on(2) {
            p.follow_h = e.params.follow_h;
            p.follow_v = e.params.follow_v;
        }
        if on(3) {
            p.pivot = e.params.pivot;
        }
        if on(4) {
            p.ang_x = e.params.ang_x;
            p.ang_x_range = e.params.ang_x_range;
            p.ang_x_follow = e.params.ang_x_follow;
            p.ang_x_min = e.params.ang_x_min;
            p.ang_x_max = e.params.ang_x_max;
            p.ang_x_delay = e.params.ang_x_delay;
            p.ang_x_type = e.params.ang_x_type;
        }
        if on(5) {
            p.ang_y = e.params.ang_y;
            p.ang_y_range = e.params.ang_y_range;
            p.ang_y_follow = e.params.ang_y_follow;
            p.ang_y_apply_min = e.params.ang_y_apply_min;
            p.ang_y_apply_max = e.params.ang_y_apply_max;
            p.ang_y_type = e.params.ang_y_type;
        }
        p
    }
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a % t;
    if a > std::f32::consts::PI {
        a -= t;
    } else if a < -std::f32::consts::PI {
        a += t;
    }
    a
}

/// Follow camera state.
#[derive(Debug, Clone)]
pub struct FollowCam {
    pub factors: CamFactors,
    pub entry: Option<usize>,
    /// Eased values and the targets they move to.
    pub cur: CamParams,
    target: CamParams,
    from: CamParams,
    /// Per group: (elapsed, duration) frames of the running ease.
    ease: [(f32, f32); GROUPS],
    /// View yaw (`atan2(dx, dz)` of the view direction) and pitch (radians,
    /// + = looking up).
    pub yaw: f32,
    pub pitch: f32,
    /// Smoothed pivot (world).
    pub pivot: Vec3,
    /// Frames since the last vertical camera input.
    idle_v: f32,
    /// Sensitivity multipliers (`CameraFactorGranular` 0.5..2; 1 = default).
    pub sens_h: f32,
    pub sens_v: f32,
    pub eye: Vec3,
    pub target_point: Vec3,
    /// Fraction of `Dist` left after wall avoidance (smoothed outward).
    wall_ratio: f32,
    /// Smoothed look-at height.
    look_y: f32,
    initialised: bool,
    /// Blade Mode aim (`Camera::StateSlashing*`): blend 0..1 and the last
    /// aim eye / target.
    pub aim_w: f32,
    aim: (Vec3, Vec3),
    /// Lock-on (`Camera::StateLockOn`): the locked enemy's point and its
    /// `CameraFactorEnemy` values, set by the caller each tick; the blend.
    pub lock: Option<(Vec3, LockOnParams)>,
    lock_w: f32,
    lock_dist: f32,
    /// The Zandatsu close-up blend and Raiden's frame when it started.
    zan_w: f32,
    zan: (Vec3, f32),
    /// A scripted event's view (eye, target, fov) and its blend.
    event_w: f32,
    event: (Vec3, Vec3, f32),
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

impl FollowCam {
    pub fn new(factors: CamFactors, player_pos: Vec3, player_yaw: f32) -> FollowCam {
        let base = factors.base();
        let mut c = FollowCam {
            factors,
            entry: None,
            cur: base,
            target: base,
            from: base,
            ease: [(0.0, 0.0); GROUPS],
            yaw: player_yaw,
            pitch: base.ang_x,
            pivot: player_pos + Vec3::Y * PIVOT_HEIGHT,
            idle_v: 0.0,
            sens_h: 1.0,
            sens_v: 1.0,
            eye: Vec3::ZERO,
            target_point: Vec3::ZERO,
            wall_ratio: 1.0,
            look_y: 0.0,
            initialised: false,
            aim_w: 0.0,
            aim: (Vec3::ZERO, Vec3::Z),
            lock: None,
            lock_w: 0.0,
            lock_dist: 0.0,
            zan_w: 0.0,
            zan: (Vec3::ZERO, 0.0),
            event_w: 0.0,
            event: (Vec3::ZERO, Vec3::Z, 0.8),
        };
        c.pitch = c.cur.ang_x;
        c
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
        let fov = self.cur.fovy + (crate::player::blade::AIM_FOVY.to_radians() - self.cur.fovy) * w;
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

    fn lerp_group(&mut self, g: usize, w: f32) {
        let (f, t) = (self.from, self.target);
        let l = |a: f32, b: f32| a + (b - a) * w;
        let c = &mut self.cur;
        match g {
            0 => c.fovy = l(f.fovy, t.fovy),
            1 => c.dist = l(f.dist, t.dist),
            2 => {
                c.follow_h = l(f.follow_h, t.follow_h);
                c.follow_v = l(f.follow_v, t.follow_v);
            }
            3 => c.pivot = f.pivot.lerp(t.pivot, w),
            4 => {
                c.ang_x = l(f.ang_x, t.ang_x);
                c.ang_x_follow = l(f.ang_x_follow, t.ang_x_follow);
                c.ang_x_min = t.ang_x_min;
                c.ang_x_max = t.ang_x_max;
                c.ang_x_delay = t.ang_x_delay;
                c.ang_x_type = t.ang_x_type;
            }
            5 => {
                c.ang_y = l(f.ang_y, t.ang_y);
                c.ang_y_follow = l(f.ang_y_follow, t.ang_y_follow);
                c.ang_y_range = t.ang_y_range;
                c.ang_y_apply_min = t.ang_y_apply_min;
                c.ang_y_apply_max = t.ang_y_apply_max;
                c.ang_y_type = t.ang_y_type;
            }
            _ => {}
        }
    }

    /// One 60 Hz tick: selects the entry for the player's motion, eases,
    /// applies the input, follows the player and avoids walls.
    pub fn tick(&mut self, player_pos: Vec3, player_yaw: f32, motion_no: u32, phase: u32, pad: &PadState, world: Option<&CollisionWorld>) {
        let entry = self.factors.select(motion_no, phase);
        if entry != self.entry || !self.initialised {
            self.entry = entry;
            self.from = self.cur;
            self.target = self.factors.params(entry);
            let frames = entry.and_then(|i| self.factors.entries.get(i)).map(|e| e.ease).unwrap_or([15.0; GROUPS]);
            for (g, e) in self.ease.iter_mut().enumerate() {
                *e = (0.0, if self.initialised { frames[g] } else { 0.0 });
            }
        }
        for g in 0..GROUPS {
            let (el, dur) = self.ease[g];
            let w = if dur <= 0.0 { 1.0 } else { ((el + 1.0) / dur).min(1.0) };
            // Smoothstep easing (inferred).
            let w = w * w * (3.0 - 2.0 * w);
            self.lerp_group(g, w);
            self.ease[g].0 = el + 1.0;
        }
        let p = self.cur;
        let dt = 1.0 / 60.0;
        // Input: mouse pixels arrive as 100 stick units each.
        let (dyaw, dpitch) = if pad.mouse_camera {
            (pad.right.x / crate::input::MOUSE_TO_STICK * MOUSE_YAW * self.sens_h, pad.right.y / crate::input::MOUSE_TO_STICK * MOUSE_PITCH * self.sens_v)
        } else {
            (pad.right.x / 1000.0 * YAW_SPEED * dt * self.sens_h, pad.right.y / 1000.0 * PITCH_SPEED * dt * self.sens_v)
        };
        // Camera reset (R3 / middle mouse): behind the player.
        if pad.pressed(crate::input::action::CAMERA_RESET) {
            self.yaw = player_yaw;
            self.pitch = p.ang_x;
        }
        // Moving the stick right turns the view right (yaw toward -x... the
        // view direction rotates clockwise seen from above).
        self.yaw = wrap(self.yaw - dyaw);
        let common = self.factors.common;
        if dpitch.abs() > 1e-6 {
            self.pitch -= dpitch;
            self.idle_v = 0.0;
        } else {
            self.idle_v += 1.0;
        }
        let delay = if p.ang_x_delay > 0.0 { p.ang_x_delay } else { common.delay_ang_x_by_control };
        if self.idle_v >= delay {
            self.pitch += (p.ang_x - self.pitch) * p.ang_x_follow.min(1.0) * 0.1;
        }
        self.pitch = self.pitch.clamp(common.ang_x_min.to_radians(), common.ang_x_max.to_radians());
        // Lock-on (inferred from the `CameraFactorEnemy` values): without
        // camera input the view turns until the Raiden → enemy line is
        // `LockOnDirYMin..Max` off its axis (the enemy beside Raiden, never
        // hidden behind him), tilts to `LockOnAngXBase` and pulls back
        // between `LockOnDistMin..Max` with the distance to the enemy.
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
                self.pitch += (-lp.ang_x_base - self.pitch) * LOCK_RATE;
                self.idle_v = 0.0;
            }
            let k = ((sep - 2.0) / 8.0).clamp(0.0, 1.0);
            let want = lp.dist_min + (lp.dist_max - lp.dist_min) * k;
            self.lock_dist = if self.lock_dist <= 0.0 { want } else { self.lock_dist + (want - self.lock_dist) * LOCK_RATE };
        }
        // Attack entries (AngYType 2) swing behind Raiden at AngY.
        if p.ang_y_type == 2 && pad.right.length_squared() < 1.0 && self.lock.is_none() {
            let want = wrap(player_yaw + p.ang_y.copysign(wrap(self.yaw - player_yaw)));
            let diff = wrap(want - self.yaw);
            if diff.abs() >= p.ang_y_apply_min && diff.abs() <= p.ang_y_apply_max {
                self.yaw = wrap(self.yaw + diff * p.ang_y_follow.min(1.0));
            }
        }
        // Pivot follow (`0x00DB3540`): the point 1.4 m above the feet,
        // lerped per frame at ViewFollowH (x/z) and ViewFollowV (y) once it
        // is 1 cm away.
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let want = player_pos + Vec3::Y * PIVOT_HEIGHT;
        if !self.initialised {
            self.pivot = want;
        } else if want.distance(self.pivot) >= FOLLOW_DEADZONE {
            let d = want - self.pivot;
            let h = Vec3::new(d.x, 0.0, d.z) * p.follow_h.min(1.0);
            self.pivot += h + Vec3::Y * d.y * p.follow_v.min(1.0);
        }
        // Look-at = pivot + PivotOffset in camera space (`0x00DB36C0`); its
        // height is smoothed once more (0.2 a frame, at most 1.7 m behind).
        let look = self.pivot + right * p.pivot.x + Vec3::Y * p.pivot.y + fwd * p.pivot.z;
        if !self.initialised {
            self.look_y = look.y;
            self.initialised = true;
        } else {
            let y = self.look_y + (look.y - self.look_y) * LOOK_Y_RATE;
            self.look_y = y.clamp(look.y - LOOK_Y_MAX_LAG, look.y + LOOK_Y_MAX_LAG);
        }
        let look = Vec3::new(look.x, self.look_y, look.z);
        // Eye: Dist behind the pivot.
        let dir = Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
        let base_dist = if self.lock_dist > 0.0 { p.dist + (self.lock_dist - p.dist) * aim_blend(self.lock_w) } else { p.dist };
        let mut dist = base_dist;
        let mut pivot = look;
        if let Some(w) = world {
            // The shoulder offset must not push the look-at point through a
            // wall: probe from above Raiden's feet to it first, then from it
            // back to the eye (inferred).
            let head = Vec3::new(player_pos.x, look.y, player_pos.z);
            let side = pivot - head;
            if side.length_squared() > 1e-6 {
                if let Some(h) = w.sweep_sphere(head, PROBE_RADIUS, side) {
                    pivot = head + side * h.t;
                }
            }
            let back = -dir * dist;
            if let Some(h) = w.sweep_sphere(pivot, PROBE_RADIUS, back) {
                dist = (h.t * dist).max(0.3);
            }
        }
        // Walls pull the eye in at once; it moves back out smoothly.
        let ratio = if base_dist > 0.0 { dist / base_dist } else { 1.0 };
        self.wall_ratio = if ratio < self.wall_ratio { ratio } else { self.wall_ratio + (ratio - self.wall_ratio) * 0.1 };
        self.eye = pivot - dir * base_dist * self.wall_ratio;
        if self.lock_w <= 0.0 {
            self.lock_dist = 0.0;
        }
        self.target_point = pivot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> CamFactors {
        let mut base = CamFactor {
            name: String::new(),
            inc_motion: vec![],
            exc_motion: vec![],
            needs_context: false,
            phases: vec![],
            value_flag: 0,
            params: CamParams::default(),
            ease: [15.0; GROUPS],
            default_ease_in: 15.0,
        };
        let mut idle = base.clone();
        idle.name = "Taiki".into();
        idle.inc_motion = vec![(0, 0), (0x12, 0x13)];
        idle.value_flag = 0xF000_0000;
        idle.params.dist = 2.6;
        idle.params.ang_x = 0.5;
        let mut dash = base.clone();
        dash.name = "Dash".into();
        dash.inc_motion = vec![(0x20, 0x21)];
        dash.exc_motion = vec![(0x21, 0x21)];
        base.params.dist = 3.0;
        CamFactors { entries: vec![idle, dash, base], common: CamCommon::default(), lock_on: LockOnTable::default() }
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
        // Excluded motion falls through to the default.
        assert_eq!(t.select(0x0021, 0xA10), Some(2));
        let p = t.params(Some(0));
        assert_eq!(p.dist, 2.6);
        // AngX group (bit 27) not set: the default's pitch.
        assert_eq!(p.ang_x, CamParams::default().ang_x);
    }

    #[test]
    fn camera_follows_and_eases() {
        let mut cam = FollowCam::new(table(), Vec3::ZERO, 0.0);
        let pad = PadState::default();
        cam.tick(Vec3::ZERO, 0.0, 0x0000, 0xA10, &pad, None);
        assert!((cam.cur.dist - 2.6).abs() < 1e-5, "first tick snaps");
        // Behind (−Z) and at the pivot height.
        assert!(cam.eye.z < -2.0 && (cam.target_point.y - PIVOT_HEIGHT).abs() < 0.2, "{:?}", cam.eye);
        // Switch to the default entry: eases over 15 frames.
        cam.tick(Vec3::ZERO, 0.0, 0x0021, 0xA10, &pad, None);
        assert!(cam.cur.dist > 2.6 && cam.cur.dist < 3.0);
        for _ in 0..20 {
            cam.tick(Vec3::ZERO, 0.0, 0x0021, 0xA10, &pad, None);
        }
        assert!((cam.cur.dist - 3.0).abs() < 1e-5);
    }
}
