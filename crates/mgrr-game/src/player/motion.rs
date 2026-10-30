//! Raiden's motions as the controller plays them.
//!
//! * `pl0010_animationMap.bxm`: the animation map the code addresses motions
//!   by (`Behavior_playAnimationMap` `0x00AA3F60`, lookup `0x008D7D70`):
//!   id → motion (`name4`), loop, blend frames (`interpolate`), start frame,
//!   cancel window (`cancelStartFrame` / `cancelValidFrame`, tested by
//!   `0x00A9F7D0`), mirror.
//! * `<motion>_0_seq.bxm`: `SeTrack` sounds, `AttackTrack` hit volumes (the
//!   sword is `PartsNo` 1792 = bone `0x700`), `FlagsTrack` windows (`Flag0` /
//!   `Flag1` bits, read by `0x00E42180`), `SpeedTrack` playback rates.
//! * root motion (MOT bone −1) moves the character: translation in the
//!   character's frame (+Z forward), rotation about Y turns it.
//!
//! Mirrored map entries (`mirror` = 1, e.g. the ninja run's `0x3C` = `6001`
//! mirrored) play the motion reflected through the character's YZ plane
//! (`Skeleton::mirror_map`, `BoneTransform::mirrored`; root x / yaw negated;
//! the `SeTrack` foot flags 1 / 2 swap). A `Lean` layer is the exe's 1-D
//! blend node (`FUN_00BA9ED0`: the centre unit at 0, two side units at
//! ±60, the parameter set by `FUN_00A947E0`): the side motion plays in step
//! with the centre one and is blended in by |parameter| / 60.
//!
//! DEVIATION: the cross-fade blends the skeleton; root motion follows the
//! incoming motion unless `blend_root` (Raiden) blends it too (*inferred*:
//! the engine's root handling during a blend was not traced); the sampler is
//! the one of `mgrr-anim` (`docs/anim.md`).

use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_anim::{Motion, Pose, Skeleton, FRAMES_PER_SECOND};
use mgrr_formats::bxm::{Bxm, Node};
use mgrr_formats::dat::Dat;
use mgrr_formats::mot::Mot;
use std::collections::HashMap;
use std::sync::Arc;

/// One animation map unit.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimUnit {
    pub id: u32,
    /// Motion name, `pl0010_<name4>`.
    pub motion: String,
    pub looping: bool,
    /// Blend frames (`interpolate`; −1 / empty = the caller's default).
    pub interpolate: Option<f32>,
    pub start_frame: Option<f32>,
    /// First frame the motion may be cancelled (−1 = never).
    pub cancel_start: i32,
    pub cancel_valid: i32,
    pub mirror: bool,
    /// `YTranslateEaseOff` (record `+0x2C`, `0x008D7FD0`): play flag 0x10000.
    pub y_translate_ease_off: bool,
    /// `ZTranslateEaseOff` (record `+0x30`, `0x008D8010`): play flag 0x20000.
    pub z_translate_ease_off: bool,
    /// `cancelToLanding` (the map record's `[10]`, `FUN_008D7F90`): 0 = a
    /// landing keeps this motion (`LandingStatePl0010_enter`).
    pub cancel_to_landing: bool,
    /// `cancelToFreeFall` (`[9]`, `FUN_008D7F50`): 0 = a free fall waits
    /// for this motion to end (`FreeFallStatePl0010_enter`).
    pub cancel_to_free_fall: bool,
    /// The object whose motion this is (`other`, −1 = the map's own): a
    /// boss's map lists the paired motions of its partner, e.g. RAY's
    /// `0x10E` → `Pl0010_9060` for Raiden (`other` = `0x20010`).
    pub other: i32,
}

/// `pl0010_animationMap.bxm`.
#[derive(Debug, Clone, Default)]
pub struct AnimationMap {
    pub units: HashMap<u32, AnimUnit>,
}

fn child_f32(n: &Node, name: &str) -> Option<f32> {
    n.find(name)?.text().trim().parse().ok()
}

impl AnimationMap {
    pub fn parse(bytes: &[u8], prefix: &str) -> Result<AnimationMap> {
        let bxm = Bxm::parse(bytes)?;
        let map = bxm.root.find("animationMap").context("no <animationMap>")?;
        let mut units = HashMap::new();
        for u in map.children_named("unit") {
            let (Some(id), Some(name)) = (child_f32(u, "id"), u.find("name4").map(|n| n.text().trim().to_string())) else { continue };
            if name.is_empty() {
                continue;
            }
            let i = |k: &str, d: i32| child_f32(u, k).map_or(d, |v| v as i32);
            let other = i("other", -1);
            // A partner's motion: `Pl<low 16 bits>` (`0x20010` → `Pl0010`,
            // `0x20106` → `Pl0106`, as the DATs name them).
            // `other` naming the object itself (a Gekko's `0x20030`) is its
            // own motion.
            let own = prefix.get(2..).is_some_and(|d| d.eq_ignore_ascii_case(&format!("{:04x}", other & 0xFFFF)));
            let motion = if other > 0 && !own { format!("Pl{:04x}_{name}", other & 0xFFFF) } else { format!("{prefix}_{name}") };
            units.insert(
                id as u32,
                AnimUnit {
                    id: id as u32,
                    motion,
                    other,
                    looping: i("loop", 0) != 0,
                    interpolate: child_f32(u, "interpolate").filter(|v| *v >= 0.0),
                    start_frame: child_f32(u, "startFrame").filter(|v| *v >= 0.0),
                    cancel_start: i("cancelStartFrame", -1),
                    cancel_valid: i("cancelValidFrame", 0),
                    mirror: i("mirror", 0) != 0,
                    y_translate_ease_off: i("YTranslateEaseOff", 0) != 0,
                    z_translate_ease_off: i("ZTranslateEaseOff", 0) != 0,
                    cancel_to_landing: i("cancelToLanding", 1) != 0,
                    cancel_to_free_fall: i("cancelToFreeFall", 1) != 0,
                },
            );
        }
        Ok(AnimationMap { units })
    }

    pub fn get(&self, id: u32) -> Option<&AnimUnit> {
        self.units.get(&id)
    }
}

/// One `FlagsTrack` window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlagWindow {
    pub start: f32,
    pub end: f32,
    pub flag0: u32,
    pub flag1: u32,
}

/// `FlagsTrack` `Flag0` bits as the controller reads them (statistics over
/// all 549 player sequences; their readers in the exe are not traced yet).
pub mod flag0 {
    /// Ends every attack / landing / stop: input moves the character again
    /// (inferred: "move cancel").
    pub const MOVE_CANCEL: u32 = 0x1;
    /// Opens about 40 % into every attack until near its end: the next
    /// attack of a chain may start (inferred: "combo window").
    pub const COMBO: u32 = 0x2;
    /// Second half of attacks and landings (inferred: jump / evade cancel).
    pub const ACTION_CANCEL: u32 = 0x20000;
}

/// One `AttackTrack` entry (read by `0x00E42550` into a 0x40-byte record:
/// `LayerFlag`, times, `SeqFlag`, `No`, `Shape`, `Dir`, `Power`, `PartsNo`,
/// `Offset`, `Rot`, `Size`).
///
/// `No` is the battle parameter id of the hit (0 = no damage: the "attack
/// coming" area the target reacts to — parry / evade). `PartsNo` is the bone
/// id the volume follows (1792 = Raiden's blade helper `0x700`, 9 = a soldier's
/// right hand), −1 the character, 4094 / 3840 special frames. Shapes
/// (`0x00A9F960`, `player::attack_collision`): 0 sphere (radius `Size.x`),
/// 1 capsule (radius `Size.x`, ±`Size.y` along the rotated local Y around
/// `Offset`: Raiden's blade capsules run from 0.1 m to 0.9 / 1.5 / 2.9 m
/// along +Z), 2 box (half extents `Size`), 4 cylinder (radius `Size.x`, half
/// height `Size.y`), 3 no collision: Raiden's slash-record area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackSeq {
    pub start: f32,
    pub end: f32,
    pub no: u32,
    pub shape: u8,
    pub dir: u8,
    pub power: i32,
    pub parts: i32,
    pub offset: Vec3,
    pub rot: Vec3,
    pub size: Vec3,
}

/// One `EffectTrack` entry: an effect started at a time of the motion
/// (`EffDataType` 0: an EST of the effect pack of object `EffDataId`, e.g.
/// `0x20030` → `em0030.eff` in `em003f.dat`; `PartsNo` the bone, −1 the
/// character; `ControlType` 0 = left in the world, 1 / 9 = follows the
/// character — DEVIATION: every effect is left where it started).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSeq {
    pub start: f32,
    pub data_id: u32,
    pub eff_no: u32,
    pub parts: i32,
    pub control: i32,
    pub scale: f32,
    pub offset: Vec3,
}

/// Sequence data of one motion (`<motion>_0_seq.bxm`).
#[derive(Debug, Clone, Default)]
pub struct SeqData {
    /// (seconds, Wwise event).
    pub sounds: Vec<(f32, String)>,
    /// Footsteps: (seconds, foot) of the `SeTrack` footstep events whose
    /// `Flag` names a foot (bit 0 = foot 0, the left, `+0x5F0`; bit 1 = foot
    /// 1, the right, `+0x5F4`: the ground query `0x00AA0C30` the SE post
    /// `0x00932F40` makes for its `RigidAttrTypes` switch).
    pub steps: Vec<(f32, u8)>,
    /// Sword hit windows (seconds).
    pub sword: Vec<(f32, f32)>,
    pub flags: Vec<FlagWindow>,
    /// (start, end, playback rate).
    pub speeds: Vec<(f32, f32, f32)>,
    /// Every `AttackTrack` entry.
    pub attacks: Vec<AttackSeq>,
    /// `EffectTrack` entries (`EffDataType` 0 only).
    pub effects: Vec<EffectSeq>,
}

impl SeqData {
    pub fn parse(bytes: &[u8]) -> Result<SeqData> {
        let bxm = Bxm::parse(bytes)?;
        let f = |n: &Node, k: &str| -> Option<f32> { n.attr(k)?.trim().parse().ok() };
        let u = |n: &Node, k: &str| -> u32 { n.attr(k).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0) as u32 };
        let mut s = SeqData::default();
        if let Some(t) = bxm.root.find("SeTrack") {
            s.sounds = t.children_named("Seq").filter_map(|q| Some((f(q, "StartTime")?, q.attr("EventName")?.to_string()))).collect();
            s.sounds.sort_by(|a, b| a.0.total_cmp(&b.0));
            s.steps = t
                .children_named("Seq")
                .filter(|q| q.attr("EventName").is_some_and(|n| n.contains("footstep")))
                .filter_map(|q| {
                    let flag = u(q, "Flag") & 3;
                    let foot = if flag & 1 != 0 { 0 } else if flag & 2 != 0 { 1 } else { return None };
                    Some((f(q, "StartTime")?, foot))
                })
                .collect();
            s.steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        if let Some(t) = bxm.root.find("AttackTrack") {
            s.sword = t.children_named("Seq").filter(|q| q.attr("PartsNo") == Some("1792")).filter_map(|q| Some((f(q, "StartTime")?, f(q, "EndTime")?))).collect();
            s.sword.sort_by(|a, b| a.0.total_cmp(&b.0));
            s.sword.dedup();
            let v3 = |q: &Node, k: &str, d: Vec3| -> Vec3 {
                let v: Vec<f32> = q.attr(k).map(|s| s.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
                if v.len() == 3 {
                    Vec3::new(v[0], v[1], v[2])
                } else {
                    d
                }
            };
            let i = |q: &Node, k: &str, d: i32| -> i32 { q.attr(k).and_then(|v| v.trim().parse::<i64>().ok()).map_or(d, |v| v as i32) };
            s.attacks = t
                .children_named("Seq")
                .filter_map(|q| {
                    Some(AttackSeq {
                        start: f(q, "StartTime")?,
                        end: f(q, "EndTime")?,
                        no: i(q, "No", 0).max(0) as u32,
                        shape: i(q, "Shape", 0) as u8,
                        dir: i(q, "Dir", 0) as u8,
                        power: i(q, "Power", 0),
                        parts: i(q, "PartsNo", -1),
                        offset: v3(q, "Offset", Vec3::ZERO),
                        rot: v3(q, "Rot", Vec3::ZERO),
                        size: v3(q, "Size", Vec3::ONE),
                    })
                })
                .collect();
        }
        if let Some(t) = bxm.root.find("FlagsTrack") {
            s.flags = t
                .children_named("Seq")
                .filter_map(|q| Some(FlagWindow { start: f(q, "StartTime")?, end: f(q, "EndTime")?, flag0: u(q, "Flag0"), flag1: u(q, "Flag1") }))
                .collect();
        }
        if let Some(t) = bxm.root.find("SpeedTrack") {
            s.speeds = t.children_named("Seq").filter_map(|q| Some((f(q, "StartTime")?, f(q, "EndTime")?, f(q, "Speed")?))).collect();
        }
        if let Some(t) = bxm.root.find("EffectTrack") {
            let i = |q: &Node, k: &str, d: i64| -> i64 { q.attr(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(d) };
            s.effects = t
                .children_named("Seq")
                .filter(|q| i(q, "EffDataType", 0) == 0)
                .filter_map(|q| {
                    Some(EffectSeq {
                        start: f(q, "StartTime")?,
                        data_id: i(q, "EffDataId", 0) as u32,
                        eff_no: i(q, "EffNo", -1).try_into().ok()?,
                        parts: i(q, "PartsNo", -1) as i32,
                        control: i(q, "ControlType", 0) as i32,
                        scale: f(q, "Scale").unwrap_or(1.0),
                        offset: Vec3::new(f(q, "OffsetX").unwrap_or(0.0), f(q, "OffsetY").unwrap_or(0.0), f(q, "OffsetZ").unwrap_or(0.0)),
                    })
                })
                .collect();
            s.effects.sort_by(|a, b| a.start.total_cmp(&b.start));
        }
        Ok(s)
    }

    /// `Flag0` / `Flag1` bits of the windows containing `t` (seconds). The
    /// windows are whole frames stored as seconds: a 1e-4 s tolerance keeps
    /// a one-frame window (e.g. `8582`'s crush, 40 / 60 s against 0.666667)
    /// from being missed by rounding.
    pub fn flags_at(&self, t: f32) -> (u32, u32) {
        const EPS: f32 = 1e-4;
        self.flags.iter().filter(|w| t >= w.start - EPS && t <= w.end + EPS).fold((0, 0), |a, w| (a.0 | w.flag0, a.1 | w.flag1))
    }

    /// Playback rate at `t`.
    pub fn speed_at(&self, t: f32) -> f32 {
        self.speeds.iter().find(|s| t >= s.0 && t < s.1).map_or(1.0, |s| s.2)
    }

    pub fn sword_at(&self, t: f32) -> bool {
        self.sword.iter().any(|&(a, b)| t >= a && t <= b)
    }
}

/// `pl0010_constant.bxm` (read by `0x00BC9930` into the player's parameter
/// block at `+0x40D4`, fields `+0x14C..`).
#[derive(Debug, Clone, PartialEq)]
pub struct Constants {
    /// Stick length below which there is no movement input (pad units).
    pub lower_limit_of_walk: f32,
    pub limit_of_rotation: f32,
    /// Degrees.
    pub threshold_angle_of_rotation: f32,
    pub ease_in_angle_of_rotation: f32,
    /// Metres per frame at full stick (air control, `0x00B8AE90`).
    pub max_velocity_of_jump: f32,
    pub need_height_free_fall: f32,
    pub decline_rate_for_free_fall: f32,
    pub ninja_run_turn_rate: f32,
    /// Degrees.
    pub ninja_run_turn_max_angle: f32,
    pub parkour_turn_rate: f32,
    pub parkour_turn_max_angle: f32,
    /// `<freerun>` values by name.
    pub freerun: HashMap<String, f32>,
}

impl Default for Constants {
    /// The retail file's values.
    fn default() -> Self {
        Constants {
            lower_limit_of_walk: 300.0,
            limit_of_rotation: 300.0,
            threshold_angle_of_rotation: 7.0,
            ease_in_angle_of_rotation: 17.0,
            max_velocity_of_jump: 0.12,
            need_height_free_fall: 0.5,
            decline_rate_for_free_fall: 0.98,
            ninja_run_turn_rate: 0.075,
            ninja_run_turn_max_angle: 15.0,
            parkour_turn_rate: 0.05,
            parkour_turn_max_angle: 10.0,
            freerun: HashMap::new(),
        }
    }
}

impl Constants {
    pub fn parse(bytes: &[u8]) -> Result<Constants> {
        let bxm = Bxm::parse(bytes)?;
        let c = bxm.root.find("constant").context("no <constant>")?;
        let d = Constants::default();
        let g = |k: &str, v: f32| child_f32(c, k).unwrap_or(v);
        let mut freerun = HashMap::new();
        if let Some(fr) = c.find("freerun") {
            for n in &fr.children {
                if let Ok(v) = n.text().trim().parse::<f32>() {
                    freerun.insert(n.name.clone(), v);
                }
            }
        }
        Ok(Constants {
            lower_limit_of_walk: g("kLowerLimitOfWalk", d.lower_limit_of_walk),
            limit_of_rotation: g("kLimitOfRotation", d.limit_of_rotation),
            threshold_angle_of_rotation: g("kThresholdAngleOfRotation", d.threshold_angle_of_rotation),
            ease_in_angle_of_rotation: g("kEaseInAngleOfRotation", d.ease_in_angle_of_rotation),
            max_velocity_of_jump: g("kMaxVelocityOfJump", d.max_velocity_of_jump),
            need_height_free_fall: g("kNeedHeightFreeFall", d.need_height_free_fall),
            decline_rate_for_free_fall: g("kDeclineRateForFreeFall", d.decline_rate_for_free_fall),
            ninja_run_turn_rate: g("kNinjaRunInterpolateTurnRate", d.ninja_run_turn_rate),
            ninja_run_turn_max_angle: g("kNinjaRunInterpolateTurnMaxAngle", d.ninja_run_turn_max_angle),
            parkour_turn_rate: g("kParkourInterpolateTurnRate", d.parkour_turn_rate),
            parkour_turn_max_angle: g("kParkourInterpolateTurnMaxAngle", d.parkour_turn_max_angle),
            freerun,
        })
    }

    pub fn freerun(&self, key: &str, default: f32) -> f32 {
        self.freerun.get(key).copied().unwrap_or(default)
    }
}

/// Motions, sequences and the animation map of one character DAT, bound to
/// a skeleton on first use.
pub struct MotionLib {
    pub skeleton: Skeleton,
    pub map: AnimationMap,
    pub constants: Constants,
    bytes: Arc<Vec<u8>>,
    members: HashMap<String, std::ops::Range<usize>>,
    /// Members of DATs added with `add_dat`.
    extra: HashMap<String, Vec<u8>>,
    motions: HashMap<String, Option<Arc<Motion>>>,
    seqs: HashMap<String, Arc<SeqData>>,
    /// Camera 0 of each motion that has one (`crate::motion_cam`).
    cams: HashMap<String, Option<Arc<crate::motion_cam::CamTrack>>>,
}

impl MotionLib {
    /// `dat` = `pl/pl0010.dat`, `prefix` = `pl0010`.
    pub fn load(dat_bytes: Vec<u8>, prefix: &str, skeleton: Skeleton) -> Result<MotionLib> {
        Self::load_named(dat_bytes, prefix, prefix, skeleton)
    }

    /// The map `<map>_animationMap.bxm` naming motions `<motions>_<name4>`
    /// (RAY's second body `em020a` plays `Em0200_*`).
    pub fn load_named(dat_bytes: Vec<u8>, map: &str, prefix: &str, skeleton: Skeleton) -> Result<MotionLib> {
        let mut members = HashMap::new();
        {
            let dat = Dat::parse(&dat_bytes)?;
            let base = dat_bytes.as_ptr() as usize;
            for e in &dat.entries {
                if let Some(b) = dat.bytes(e) {
                    let off = b.as_ptr() as usize - base;
                    // Duplicate names (the DAT repeats some seqs): first wins.
                    members.entry(e.name.clone()).or_insert(off..off + b.len());
                }
            }
        }
        let get = |name: &str| members.get(name).map(|r| &dat_bytes[r.clone()]);
        let map = match get(&format!("{map}_animationMap.bxm")) {
            Some(b) => AnimationMap::parse(b, prefix)?,
            None => AnimationMap::default(),
        };
        let constants = match get(&format!("{prefix}_constant.bxm")) {
            Some(b) => Constants::parse(b)?,
            None => Constants::default(),
        };
        info!("{prefix}: animation map {} units, {} members", map.units.len(), members.len());
        Ok(MotionLib { skeleton, map, constants, bytes: Arc::new(dat_bytes), members, extra: HashMap::new(), motions: HashMap::new(), seqs: HashMap::new(), cams: HashMap::new() })
    }

    /// Adds the members of another DAT (an enemy's extra motion pack, e.g.
    /// `em014f.dat` next to `em0012.dat`); names already present win.
    pub fn add_dat(&mut self, dat_bytes: Vec<u8>) -> Result<()> {
        let dat = Dat::parse(&dat_bytes)?;
        let mut extra = HashMap::new();
        for e in &dat.entries {
            if let Some(b) = dat.bytes(e) {
                if !self.members.contains_key(&e.name) && !extra.contains_key(&e.name) {
                    extra.insert(e.name.clone(), b.to_vec());
                }
            }
        }
        self.extra.extend(extra);
        Ok(())
    }

    /// Raw bytes of a member (`name.ext`); DAT names are matched without
    /// regard to case (`em003f.dat` holds both `em0030_2021.mot` and
    /// `Em0030_3550.mot`).
    pub fn member(&self, name: &str) -> Option<&[u8]> {
        self.members
            .get(name)
            .map(|r| &self.bytes[r.clone()])
            .or_else(|| self.extra.get(name).map(Vec::as_slice))
            .or_else(|| self.members.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, r)| &self.bytes[r.clone()]))
            .or_else(|| self.extra.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_slice()))
    }

    /// `name` (without `.mot`) bound to the skeleton, cached.
    pub fn motion(&mut self, name: &str) -> Option<Arc<Motion>> {
        if let Some(m) = self.motions.get(name) {
            return m.clone();
        }
        let m = self.member(&format!("{name}.mot")).and_then(|b| Mot::parse(b).ok()).map(|mot| Arc::new(Motion::bind(&mot, &self.skeleton)));
        if m.is_none() {
            warn!("motion {name} not found");
        }
        self.motions.insert(name.to_string(), m.clone());
        m
    }

    /// Camera 0 of motion `name` (`0x00E30A10`), cached; `None` when the
    /// motion has no camera.
    pub fn camera(&mut self, name: &str) -> Option<Arc<crate::motion_cam::CamTrack>> {
        if let Some(c) = self.cams.get(name) {
            return c.clone();
        }
        let c = self
            .member(&format!("{name}.mot"))
            .and_then(|b| Mot::parse(b).ok())
            .and_then(|m| crate::motion_cam::CamTrack::from_mot(&m, 0))
            .map(Arc::new);
        self.cams.insert(name.to_string(), c.clone());
        c
    }

    pub fn seq(&mut self, name: &str) -> Arc<SeqData> {
        if let Some(s) = self.seqs.get(name) {
            return s.clone();
        }
        let s = self.member(&format!("{name}_0_seq.bxm")).and_then(|b| SeqData::parse(b).ok()).unwrap_or_default();
        let s = Arc::new(s);
        self.seqs.insert(name.to_string(), s.clone());
        s
    }
}

/// A motion being played.
#[derive(Clone)]
pub struct Track {
    pub name: String,
    pub motion: Arc<Motion>,
    pub seq: Arc<SeqData>,
    /// Current frame (60 per second of motion time).
    pub frame: f32,
    pub looping: bool,
    /// Times the motion wrapped (looping) since it started.
    pub loops: u32,
    /// Root motion scale (obstacle-fitted parkour motions).
    pub root_scale: Vec3,
    /// Played mirrored (animation-map `mirror` = 1).
    pub mirror: bool,
}

impl Track {
    pub fn seconds(&self) -> f32 {
        self.frame / FRAMES_PER_SECOND
    }

    pub fn last_frame(&self) -> f32 {
        self.motion.loop_frames()
    }

    pub fn finished(&self) -> bool {
        !self.looping && self.frame >= self.last_frame()
    }
}

/// Root motion of one step in the character's frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RootDelta {
    pub translation: Vec3,
    /// Change of the Y rotation (radians).
    pub yaw: f32,
}

/// The exe's 1-D blend node around the current motion (`FUN_00BA9ED0`):
/// `left` sits at −60, `right` at +60, the current motion at 0; `param` is
/// the node's parameter (`FUN_00A947E0`), clamped to ±60.
#[derive(Clone)]
pub struct Lean {
    pub left: Track,
    pub right: Track,
    pub param: f32,
    /// Which child is the node's first one: it gives the node its length
    /// (`0x00E2EAF0`). Every child is kept at the same fraction of its own
    /// length (`0x00E2E8D0` / `0x00E2E950`).
    pub first: LeanFirst,
    /// The children were played with the node flag 0x80000 (`0x00E3C4C0`):
    /// a child gives a bone's translation / rotation / scale only when it
    /// has the channel's first component (0 / 3 / 7); without it, a child
    /// gives all three whenever it has any record on the bone.
    pub per_channel: bool,
}

/// The node's first child (`Lean::first`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeanFirst {
    /// The motion in the middle (`MotionPlayer::cur`); inferred for the
    /// Em0010 leans.
    #[default]
    Centre,
    /// The `left` track (RAY's stomp node: unit 0x55 at position 0; Raiden's
    /// tower brake: `0x4AF` at -1, added first in `0x00BA48C0`).
    Left,
}

impl Lean {
    /// Original: 0x00E2EAF0 (node length from the first child), 0x00E2E8D0.
    pub fn new(left: Track, right: Track, param: f32) -> Self {
        Self { left, right, param, first: LeanFirst::Centre, per_channel: false }
    }

    /// Children played with flag 0x80000 (RAY's `RUNSLASH`: `0x00AEDDA0`
    /// plays both with 0x8080000); see [`Lean::per_channel`].
    pub fn with_per_channel(mut self) -> Self {
        self.per_channel = true;
        self
    }

    pub fn with_first(mut self, first: LeanFirst) -> Self {
        self.first = first;
        self
    }
}

/// [`Motion::channel_bits`] of a track as it is sampled (a mirrored track's
/// bones take their partners' bits, as `Pose::mirror_from`).
fn channel_bits_of(t: &Track, bones: usize, map: &[Option<usize>]) -> Vec<u8> {
    let bits = t.motion.channel_bits(bones);
    if !t.mirror {
        return bits;
    }
    (0..bones).map(|i| bits[map.get(i).copied().flatten().unwrap_or(i)]).collect()
}

/// The 1-D blend node's two weighed children merged bone by bone
/// (`0x00E3C4C0`, the per-bone sampler of a layer's leaves): for every
/// bone and channel (translation, rotation, scale) each child with a
/// weight and the channel (`per_channel`: its first component, else any
/// record on the bone) adds its sample to a weighted running average
/// (`lerp(acc, sample, weight / weights so far)`; rotations slerped,
/// `0x00DE21A0`); a channel no child gives is left as it was (`prev`, the
/// node's last pose; *inferred*: the bone record persists between frames,
/// the centre's sample is used when there is none). `centre` weighs
/// `1 - w`, `side` `w`; the root motion is blended as before.
/// Original: 0x00E3C4C0
#[allow(clippy::too_many_arguments)]
fn blend_children(out: &mut Pose, centre: &Pose, cb: &[u8], side: &Pose, sb: &[u8], w: f32, per_channel: bool, prev: Option<&Pose>) {
    use mgrr_anim::channel_bits as cbit;
    let w = w.clamp(0.0, 1.0);
    let wc = 1.0 - w;
    let has = |bits: u8, ch: u8| if per_channel { bits & ch != 0 } else { bits & cbit::ANY != 0 };
    out.root_motion = centre.root_motion.blend(&side.root_motion, w);
    for i in 0..out.bones.len().min(side.bones.len()) {
        let (c, s) = (centre.bones[i], side.bones[i]);
        let keep = prev.map_or(c, |p| p.bones[i]);
        let (cbits, sbits) = (cb.get(i).copied().unwrap_or(0), sb.get(i).copied().unwrap_or(0));
        // Which children give the channel, and the side's share of them.
        let pick = |ch: u8| -> Option<f32> {
            let a = wc > 0.0 && has(cbits, ch);
            let b = w > 0.0 && has(sbits, ch);
            match (a, b) {
                (true, true) => Some(w / (wc + w)),
                (true, false) => Some(0.0),
                (false, true) => Some(1.0),
                (false, false) => None,
            }
        };
        let o = &mut out.bones[i];
        o.translation = pick(cbit::TRANSLATE).map_or(keep.translation, |k| c.translation.lerp(s.translation, k));
        o.rotation = pick(cbit::ROTATE).map_or(keep.rotation, |k| c.blend(&s, k).rotation);
        o.scale = pick(cbit::SCALE).map_or(keep.scale, |k| c.scale.lerp(s.scale, k));
    }
}

/// Blend-node positions of the side motions (`(int)` of the Dash state's
/// `+0x54` = 60, `_DAT_0163B958`).
pub const LEAN_RANGE: f32 = 60.0;

/// Blade Mode's held-blade pose (`0x00BD6860`): two 361-frame motions
/// indexed by the blade angle (frame = degrees), `near` (`8032`, map
/// `0x527`) and `far` (`8030`, `0xEF`), held at `angle`. With the stick
/// `amount` (`ZangekiHold` `+0x78`) up to 0.5 the near pose weighs `amount`
/// against the stance's `1 − 2·amount`; above, the node "ZangekiHold"
/// blends near → far by `2·amount − 1`.
#[derive(Clone)]
pub struct AnglePose {
    pub near: Track,
    pub far: Track,
    pub angle: f32,
    pub amount: f32,
    /// The Hold's exit fade (`0x00BB5E40`: its slots stopped with fade 10
    /// through `0x00E35DE0`): (elapsed, length) in frames. The slot's fader
    /// (`0x00E230E0` state 5, stepped by `0x00E22FD0`) takes the weight
    /// linearly from its value to 0 over the length, counted in the motion
    /// step's frames like the cross-fades.
    pub fade: Option<(f32, f32)>,
}

impl AnglePose {
    /// The fader's weight (1 until the exit's fade starts).
    pub fn weight(&self) -> f32 {
        self.fade.map_or(1.0, |(e, d)| if d > 0.0 { (1.0 - e / d).clamp(0.0, 1.0) } else { 0.0 })
    }
}

/// `Animation::Motion::NodeRingBlend` (`0x00E2F750`): the weight of each
/// child `(x, angle°, y)` for the node's parameters. The cell is
/// `floor(x)`, `floor(y)`; a child outside it weighs 0. Each of the cell's
/// four corners (index `dx + 2·dy`) weighs bilinearly; inside a corner the
/// children are placed on a ring by their angle: with `d` the child's angle
/// minus the parameter (radians, wrapped to ±π, `0x00DDBA30`), the corner's
/// nearest child below (`d ≤ 0`) and above (`d > 0`) share its weight
/// linearly, `(|lo| + |hi| − |d|) / (|lo| + |hi|)`; a corner missing either
/// side gives each of its children the full corner weight.
pub fn ring_blend_weights(children: &[(f32, f32, f32)], x: f32, angle: f32, y: f32) -> Vec<f32> {
    let (fx, fy) = (x.floor(), y.floor());
    let wrap = |mut a: f32| {
        while a < -std::f32::consts::PI {
            a += std::f32::consts::TAU;
        }
        while a > std::f32::consts::PI {
            a -= std::f32::consts::TAU;
        }
        a
    };
    let corner = |c: &(f32, f32, f32)| {
        let (dx, dy) = (c.0 - fx, c.2 - fy);
        ((0.0..=1.0).contains(&dx) && (0.0..=1.0).contains(&dy)).then(|| dx as usize + 2 * dy as usize)
    };
    let diff = |c: &(f32, f32, f32)| wrap(c.1.to_radians() - angle.to_radians());
    // Per corner: (nearest below, nearest above).
    let mut bounds: [(Option<f32>, Option<f32>); 4] = [(None, None); 4];
    for c in children {
        if let Some(i) = corner(c) {
            let d = diff(c);
            if d > 0.0 {
                if bounds[i].1.is_none_or(|h| d < h) {
                    bounds[i].1 = Some(d);
                }
            } else if bounds[i].0.is_none_or(|l| l < d) {
                bounds[i].0 = Some(d);
            }
        }
    }
    let (tx, ty) = (x - fx, y - fy);
    let cw = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
    children
        .iter()
        .map(|c| {
            let Some(i) = corner(c) else { return 0.0 };
            let d = diff(c);
            let w = match bounds[i] {
                (Some(lo), Some(hi)) => {
                    if d < lo || d > hi {
                        0.0
                    } else {
                        let s = lo.abs() + hi.abs();
                        if s <= 0.0 { 1.0 } else { (s - d.abs()) / s }
                    }
                }
                _ => 1.0,
            };
            cw[i] * w
        })
        .collect()
}

/// A ring blend node playing over `cur` (Blade Mode's `ZangekiMove` /
/// `ZangekiMoveCircle`): its children share one frame; their weighted pose
/// is laid over what is below by the weights' sum. Partial motions (the
/// move's legs) keep the bones they do not animate from below.
#[derive(Clone)]
pub struct RingPose {
    pub tracks: Vec<Track>,
    pub weights: Vec<f32>,
    pub frame: f32,
}

/// Blade Mode's slash blend set over `cur` (`0x00BD3AF0` / `0x00BB9B10`:
/// the "GroundSlash" / "AirSlash" ring blend node on its own slot): its
/// units play from the start with `cur` (the sector motion, or the set's
/// heaviest unit) and their weighted pose is laid over `cur` by the weights'
/// sum. A new `play` drops it (the slashes' exits `0x00BB8640` / `0x00BB88D0`
/// stop both slots with fade 0.05). The root motion is the weighted mean of
/// the slots' (`slash_root`).
#[derive(Clone)]
pub struct SlashBlend {
    pub tracks: Vec<Track>,
    pub weights: Vec<f32>,
    /// The sector motion's slot weight when `cur` is the sector motion
    /// (`None`: `cur` is one of the set's units and adds no weight).
    pub lead_weight: Option<f32>,
}

/// Original: 0x00E2ED00, 0x00E2EB40 (blend node root motion)
///
/// A blend node's root motion: each child's root result times its weight,
/// summed and divided by the weights' sum (nothing when the sum is not
/// above `DAT_0164AFB0`). The slash's two slots (the sector motion and the
/// set's ring node, whose own result is its units' mean) are mixed the
/// same way: `(w_lead·d_lead + Σ wᵢ·dᵢ) / (w_lead + Σ wᵢ)`.
pub fn slash_root(lead: RootDelta, lead_weight: Option<f32>, units: &[(RootDelta, f32)]) -> RootDelta {
    let mut sum = 0.0;
    let mut t = Vec3::ZERO;
    let mut yaw = 0.0;
    let mut add = |d: RootDelta, w: f32| {
        if w > 0.0 {
            t += d.translation * w;
            yaw += d.yaw * w;
            sum += w;
        }
    };
    if let Some(w) = lead_weight {
        add(lead, w);
    }
    for &(d, w) in units {
        add(d, w);
    }
    if sum <= 1e-6 {
        return lead;
    }
    RootDelta { translation: t / sum, yaw: yaw / sum }
}

/// Plays motions with cross-fades and reports root motion, sounds and
/// windows per step.
#[derive(Default)]
pub struct MotionPlayer {
    pub cur: Option<Track>,
    fade: Option<(Track, f32, f32)>,
    scratch: Pose,
    side: Pose,
    /// The pose the blend node gave last: a bone channel no weighed child
    /// gives keeps it (`0x00E3C4C0` leaves the bone record unwritten).
    lean_prev: Pose,
    /// `EffectTrack` entries the last `step` crossed.
    pub effects_fired: Vec<EffectSeq>,
    /// Feet (0 left, 1 right) whose footstep events the last `step` crossed.
    pub steps_fired: Vec<u8>,
    /// The blend node around `cur` (ninja run leans); a new `play` drops it.
    pub lean: Option<Lean>,
    /// Blade Mode's held-blade pose over `cur` (set every tick while held).
    pub angle_pose: Option<AnglePose>,
    /// Blade Mode's move ring blends over `cur`, in order.
    pub rings: Vec<RingPose>,
    /// Blade Mode's slash blend set over `cur`; a new `play` drops it.
    pub slash: Option<SlashBlend>,
    /// Blend the root motion through cross-fades too (Raiden).
    pub blend_root: bool,
    /// `Skeleton::mirror_map` of the skeleton posed last.
    mirror_map: Vec<Option<usize>>,
    /// Explicit mirror partners by bone id (`0x00A95E20`, the model's
    /// `+0xD8` / `+0xDC` list); they replace the geometric partners.
    pub mirror_pairs: &'static [(i16, i16)],
    /// The full-body motion under a layer motion (`Motion::is_partial`):
    /// the bones the layer leaves alone keep this motion's pose. Without it
    /// they fell back to the bind pose (Raiden's sheathe raised his left arm
    /// into a T-pose).
    base: Option<Track>,
    /// An upper-body layer over whatever plays (the exe's motion layers
    /// 3..5, e.g. the ninja run's slashes `3F60` / `3F61` on layer 4): its
    /// bones replace the pose, it has no root motion and ends by itself.
    pub overlay: Option<Track>,
    /// The layers the exe starts beside the main one (`FUN_00AA4080(unit,
    /// layer, blend, ..)`: the ninja run's hip twist `3F62` / `3F63` /
    /// `3F66` on layer 5, the helper offset `0F01` on layer 2 / 3): they
    /// hold their last frame until faded (`FUN_00A94BC0(layer, time)`).
    pub aux: Vec<AuxLayer>,
    /// Blend-in frames of `overlay`.
    overlay_blend: f32,
    /// The exe layer `overlay` stands for (3 the sheathe, 4 the slashes):
    /// aux layers below it are applied before it.
    pub overlay_layer: u8,
}

/// A supplementary motion layer (`MotionPlayer::aux`).
#[derive(Clone)]
pub struct AuxLayer {
    /// The exe's layer number (applied in ascending order).
    pub layer: u8,
    pub track: Track,
    /// Frames played since it started (for the blend-in).
    age: f32,
    /// Blend-in frames (the third argument of `FUN_00AA4080`, × 60).
    blend_in: f32,
    /// Fading out: (elapsed, duration) in frames.
    fade: Option<(f32, f32)>,
}

impl AuxLayer {
    fn weight(&self) -> f32 {
        let w_in = if self.blend_in > 0.0 { (self.age / self.blend_in).min(1.0) } else { 1.0 };
        let w_out = self.fade.map_or(1.0, |(e, d)| if d > 0.0 { 1.0 - (e / d).min(1.0) } else { 0.0 });
        w_in * w_out
    }
}

impl MotionPlayer {
    /// Original: 0x00BB5E40 (ZangekiHold exit)
    ///
    /// The held-blade pose eases out over `frames` (`AnglePose::fade`);
    /// a fade already running goes on.
    pub fn fade_angle_pose(&mut self, frames: f32) {
        if frames <= 0.0 {
            self.angle_pose = None;
        } else if let Some(h) = self.angle_pose.as_mut() {
            h.fade.get_or_insert((0.0, frames));
        }
    }

    /// Starts an upper-body layer motion (replacing any running one),
    /// blended in over `blend_frames` (the blend argument of
    /// `FUN_00AA4080`; 0 = the inferred 2-frame ramp).
    pub fn play_overlay(&mut self, track: Track, blend_frames: f32) {
        self.overlay_blend = if blend_frames > 0.0 { blend_frames } else { 2.0 };
        self.overlay = Some(track);
    }

    /// The layer motion's name, if one plays.
    pub fn overlay_name(&self) -> Option<&str> {
        self.overlay.as_ref().map(|t| t.name.as_str())
    }

    /// Starts `track` on aux layer `layer` (replacing what it plays),
    /// blended in over `blend_frames`.
    pub fn play_aux(&mut self, layer: u8, track: Track, blend_frames: f32) {
        self.aux.retain(|a| a.layer != layer);
        let pos = self.aux.iter().position(|a| a.layer > layer).unwrap_or(self.aux.len());
        self.aux.insert(pos, AuxLayer { layer, track, age: 0.0, blend_in: blend_frames, fade: None });
    }

    /// Fades aux layer `layer` out over `frames` (`FUN_00A94BC0`; 0 = at
    /// once).
    pub fn fade_aux(&mut self, layer: u8, frames: f32) {
        if frames <= 0.0 {
            self.aux.retain(|a| a.layer != layer);
        } else if let Some(a) = self.aux.iter_mut().find(|a| a.layer == layer && a.fade.is_none()) {
            a.fade = Some((0.0, frames));
        }
    }

    /// Fades every aux layer out.
    pub fn fade_all_aux(&mut self, frames: f32) {
        let layers: Vec<u8> = self.aux.iter().map(|a| a.layer).collect();
        for l in layers {
            self.fade_aux(l, frames);
        }
    }

    /// Starts `track` (its frame may be preset), cross-fading over
    /// `fade_frames`. A layer motion keeps the motion it replaces running
    /// underneath (the bones it does not animate).
    pub fn play(&mut self, track: Track, fade_frames: f32) {
        let prev = self.cur.take();
        if track.motion.is_partial() {
            if let Some(p) = prev.as_ref().filter(|p| !p.motion.is_partial()) {
                self.base = Some(p.clone());
            }
        } else if !(fade_frames > 0.0 && prev.as_ref().is_some_and(|p| p.motion.is_partial())) {
            // (Kept while fading out of a layer motion: `pose` needs it.)
            self.base = None;
        }
        self.fade = match (prev, fade_frames > 0.0) {
            (Some(c), true) => Some((c, 0.0, fade_frames)),
            _ => None,
        };
        self.cur = Some(track);
        self.lean = None;
        self.slash = None;
    }

    /// Mirrored for the current track (sides swap in a mirrored blend node).
    pub fn mirrored(&self) -> bool {
        self.cur.as_ref().is_some_and(|t| t.mirror)
    }

    pub fn name(&self) -> &str {
        self.cur.as_ref().map_or("", |t| t.name.as_str())
    }

    pub fn is(&self, name: &str) -> bool {
        self.cur.as_ref().is_some_and(|t| t.name == name)
    }

    pub fn seconds(&self) -> f32 {
        self.cur.as_ref().map_or(0.0, Track::seconds)
    }

    pub fn frame(&self) -> f32 {
        self.cur.as_ref().map_or(0.0, |t| t.frame)
    }

    pub fn finished(&self) -> bool {
        self.cur.as_ref().is_none_or(Track::finished)
    }

    /// How far the current motion has played, 0..1.
    pub fn progress(&self) -> f32 {
        self.cur.as_ref().map_or(1.0, |t| if t.last_frame() > 0.0 { (t.frame / t.last_frame()).clamp(0.0, 1.0) } else { 1.0 })
    }

    /// Flag0 / Flag1 bits at the current time.
    pub fn flags(&self) -> (u32, u32) {
        self.cur.as_ref().map_or((0, 0), |t| t.seq.flags_at(t.seconds()))
    }

    /// The blade trail is on: a sword hit window, widened like the scripted
    /// trail (0.1 s before, 0.12 s after; the trail effect's own timing is not
    /// traced).
    pub fn sword_active(&self) -> bool {
        self.cur.as_ref().is_some_and(|t| {
            let s = t.seconds();
            t.seq.sword.iter().any(|&(a, b)| s >= a - 0.1 && s <= b + 0.12)
        }) || self.overlay.as_ref().is_some_and(|t| {
            // A layer slash has no sword track: its attack windows.
            let s = t.seconds();
            t.seq.attacks.iter().any(|a| a.no > 0 && s >= a.start - 0.05 && s <= a.end + 0.08)
        })
    }

    /// Advances one tick (`frames` = 1 at normal speed, scaled by the
    /// motion's `SpeedTrack`). Root motion of the current motion is
    /// returned; sound events crossed are appended with their offset into
    /// the tick (0..1).
    pub fn step(&mut self, frames: f32, sounds: &mut Vec<(f32, String)>) -> RootDelta {
        let mut delta = RootDelta::default();
        self.effects_fired.clear();
        self.steps_fired.clear();
        let mut fade_delta = None;
        let mut cur_from = 0.0;
        if let Some(b) = &mut self.base {
            advance_track(b, frames, None, None);
        }
        if let Some(o) = &mut self.overlay {
            let rate = o.seq.speed_at(o.seconds());
            advance_track(o, frames * rate, Some(sounds), None);
            if o.finished() {
                self.overlay = None;
            }
        }
        for a in &mut self.aux {
            let rate = a.track.seq.speed_at(a.track.seconds());
            advance_track(&mut a.track, frames * rate, None, None);
            a.age += frames;
            if let Some((e, _)) = &mut a.fade {
                *e += frames;
            }
        }
        self.aux.retain(|a| a.fade.is_none_or(|(e, d)| e < d));
        if let Some((e, d)) = self.angle_pose.as_mut().and_then(|h| h.fade.as_mut()) {
            *e += frames;
            if *e >= *d {
                self.angle_pose = None;
            }
        }
        if let Some((t, elapsed, dur)) = &mut self.fade {
            let d = advance_track(t, frames, None, None);
            *elapsed += frames;
            fade_delta = Some((d, (*elapsed / *dur).clamp(0.0, 1.0)));
            if *elapsed >= *dur {
                self.fade = None;
                if !self.cur.as_ref().is_some_and(|c| c.motion.is_partial()) {
                    self.base = None;
                }
            }
        }
        if let Some(t) = &mut self.cur {
            let rate = t.seq.speed_at(t.seconds());
            // The node runs on its first child's clock: the centre motion
            // advances by the node's frames scaled to its own length, and
            // every other child sits at the same fraction of its length.
            let scale = match &self.lean {
                Some(l) if l.first == LeanFirst::Left => t.last_frame().max(1.0) / l.left.last_frame().max(1.0),
                _ => 1.0,
            };
            let (f0, loops) = (t.frame, t.loops);
            cur_from = f0;
            delta = advance_track(t, frames * rate * scale, Some(sounds), Some((&mut self.effects_fired, &mut self.steps_fired)));
            if let Some(lean) = &mut self.lean {
                let w = (lean.param / LEAN_RANGE).clamp(-1.0, 1.0);
                let frac = t.frame / t.last_frame().max(1.0);
                for side in [&mut lean.left, &mut lean.right] {
                    side.frame = f0 / t.last_frame().max(1.0) * side.last_frame();
                    side.loops = loops;
                }
                let side = if w < 0.0 { &mut lean.left } else { &mut lean.right };
                let sl = side.last_frame().max(1.0);
                let d = advance_track(side, frames * rate * sl / t.last_frame().max(1.0) * scale, None, None);
                lean.left.frame = frac * lean.left.last_frame();
                lean.right.frame = frac * lean.right.last_frame();
                delta = blend_delta(delta, d, w.abs());
            }
        }
        // The slash set's units sit at `cur`'s frame: their root motion over
        // the same frames joins `cur`'s.
        if let (Some(s), Some(t)) = (&self.slash, &self.cur) {
            let (from, to) = (cur_from, t.frame);
            let units: Vec<(RootDelta, f32)> = s
                .tracks
                .iter()
                .zip(&s.weights)
                .map(|(u, &w)| {
                    let mut u = u.clone();
                    u.looping = false;
                    u.frame = from.min(u.last_frame());
                    let n = (to.min(u.last_frame()) - u.frame).max(0.0);
                    (advance_track(&mut u, n, None, None), w)
                })
                .collect();
            delta = slash_root(delta, s.lead_weight, &units);
        }
        if let (true, Some((d, w))) = (self.blend_root, fade_delta) {
            delta = blend_delta(d, delta, w);
        }
        delta
    }

    /// Samples `t` (mirrored when it is) into `out`.
    fn sample(map: &[Option<usize>], scratch: &mut Pose, t: &Track, skeleton: &Skeleton, out: &mut Pose) {
        if t.mirror {
            t.motion.sample(skeleton, t.frame, scratch);
            out.mirror_from(scratch, map);
        } else {
            t.motion.sample(skeleton, t.frame, out);
        }
    }

    pub fn pose(&mut self, skeleton: &Skeleton, out: &mut Pose) {
        let Some(cur) = &self.cur else {
            *out = skeleton.bind_pose();
            return;
        };
        if self.mirror_map.len() != skeleton.len() {
            self.mirror_map = skeleton.mirror_map();
            for &(a, b) in self.mirror_pairs {
                if let (Some(i), Some(j)) = (skeleton.index_of(a), skeleton.index_of(b)) {
                    self.mirror_map[i] = Some(j);
                    self.mirror_map[j] = Some(i);
                }
            }
        }
        let mut scratch = std::mem::take(&mut self.scratch);
        match &self.base {
            Some(base) if cur.motion.is_partial() => {
                Self::sample(&self.mirror_map, &mut scratch, base, skeleton, out);
                cur.motion.sample_over(skeleton, cur.frame, out);
            }
            _ => Self::sample(&self.mirror_map, &mut scratch, cur, skeleton, out),
        }
        if let Some(lean) = &self.lean {
            let w = (lean.param / LEAN_RANGE).clamp(-1.0, 1.0);
            if w.abs() > 1e-4 {
                let mut side = std::mem::take(&mut self.side);
                let t = if w < 0.0 { &lean.left } else { &lean.right };
                Self::sample(&self.mirror_map, &mut scratch, t, skeleton, &mut side);
                let centre = out.clone();
                let bones = skeleton.len();
                let mut cb = channel_bits_of(cur, bones, &self.mirror_map);
                if let Some(base) = self.base.as_ref().filter(|_| cur.motion.is_partial()) {
                    for (c, b) in cb.iter_mut().zip(channel_bits_of(base, bones, &self.mirror_map)) {
                        *c |= b;
                    }
                }
                let sb = channel_bits_of(t, bones, &self.mirror_map);
                let prev = (self.lean_prev.bones.len() == bones).then_some(&self.lean_prev);
                blend_children(out, &centre, &cb, &side, &sb, w.abs(), lean.per_channel, prev);
                self.lean_prev = out.clone();
                self.side = side;
            }
        }
        for r in &self.rings {
            let total: f32 = r.weights.iter().sum();
            if total > 1e-5 {
                let mut acc: Option<Pose> = None;
                let mut sum = 0.0;
                for (t, &w) in r.tracks.iter().zip(&r.weights) {
                    if w <= 1e-5 {
                        continue;
                    }
                    let last = t.last_frame().max(1.0);
                    // Over what is below: the move's leg motions animate
                    // the root bone but not the upper body.
                    let mut p = out.clone();
                    t.motion.sample_over(skeleton, r.frame.rem_euclid(last), &mut p);
                    sum += w;
                    acc = Some(match acc {
                        None => p,
                        Some(a) => {
                            let mut b = Pose::default();
                            b.blend_from(&a, &p, w / sum);
                            b
                        }
                    });
                }
                if let Some(a) = acc {
                    let stance = out.clone();
                    out.blend_from(&stance, &a, total.min(1.0));
                }
            }
        }
        if let Some(s) = &self.slash {
            let total: f32 = s.weights.iter().sum();
            if total > 1e-5 {
                let mut acc: Option<Pose> = None;
                let mut sum = 0.0;
                for (t, &w) in s.tracks.iter().zip(&s.weights) {
                    if w <= 1e-5 {
                        continue;
                    }
                    let mut t = t.clone();
                    t.frame = cur.frame.min(t.last_frame());
                    let mut p = Pose::default();
                    Self::sample(&self.mirror_map, &mut scratch, &t, skeleton, &mut p);
                    sum += w;
                    acc = Some(match acc {
                        None => p,
                        Some(a) => {
                            let mut b = Pose::default();
                            b.blend_from(&a, &p, w / sum);
                            b
                        }
                    });
                }
                if let Some(a) = acc {
                    let below = out.clone();
                    out.blend_from(&below, &a, total.min(1.0));
                }
            }
        }
        if let Some(h) = &self.angle_pose {
            let without = out.clone();
            let frame = h.angle.clamp(0.0, h.near.last_frame());
            let mut near = Pose::default();
            h.near.motion.sample(skeleton, frame, &mut near);
            let a = h.amount.clamp(0.0, 1.0);
            if a <= 0.5 {
                // The near pose at weight a over the stance at 1 − 2a
                // (normalised).
                let w = if a > 0.0 { a / (a + (1.0 - 2.0 * a)) } else { 0.0 };
                let stance = out.clone();
                out.blend_from(&stance, &near, w);
            } else {
                let mut far = Pose::default();
                h.far.motion.sample(skeleton, frame.min(h.far.last_frame()), &mut far);
                // `0x00BD6860` → `0x00A947E0`: the "ZangekiHold" node's
                // parameter is 2a − 1, but 0.99 once it reaches 1.
                let t = 2.0 * a - 1.0;
                out.blend_from(&near, &far, if t < 1.0 { t.max(0.0) } else { 0.99 });
            }
            let w = h.weight();
            if w < 1.0 {
                let with = out.clone();
                out.blend_from(&without, &with, w);
            }
        }
        if let Some((prev, elapsed, dur)) = &self.fade {
            let mut from = Pose::default();
            match &self.base {
                Some(base) if prev.motion.is_partial() => {
                    Self::sample(&self.mirror_map, &mut scratch, base, skeleton, &mut from);
                    prev.motion.sample_over(skeleton, prev.frame, &mut from);
                }
                _ => Self::sample(&self.mirror_map, &mut scratch, prev, skeleton, &mut from),
            }
            let to = out.clone();
            out.blend_from(&from, &to, *elapsed / *dur);
        }
        for a in self.aux.iter().filter(|a| a.layer < self.overlay_layer.max(1)) {
            let w = a.weight();
            if w > 1e-4 {
                let under = out.clone();
                let mut over = out.clone();
                a.track.motion.sample_over(skeleton, a.track.frame, &mut over);
                out.blend_from(&under, &over, w);
            }
        }
        if let Some(o) = &self.overlay {
            // Blended in over its blend frames (2 when the exe passes 0)
            // and out over the last 6 (the exe fades the layer when it
            // ends, `0x00A94BC0`; the fade-out length is *inferred*).
            let w = (o.frame / self.overlay_blend.max(1.0)).min((o.last_frame() - o.frame) / 6.0).clamp(0.0, 1.0);
            let under = out.clone();
            let mut over = out.clone();
            o.motion.sample_over(skeleton, o.frame, &mut over);
            out.blend_from(&under, &over, w);
        }
        for a in self.aux.iter().filter(|a| a.layer >= self.overlay_layer.max(1)) {
            let w = a.weight();
            if w <= 1e-4 {
                continue;
            }
            let under = out.clone();
            let mut over = out.clone();
            a.track.motion.sample_over(skeleton, a.track.frame, &mut over);
            out.blend_from(&under, &over, w);
        }
        self.scratch = scratch;
    }
}

/// Root motion between two motions' steps, `w` toward `b`.
fn blend_delta(a: RootDelta, b: RootDelta, w: f32) -> RootDelta {
    RootDelta { translation: a.translation.lerp(b.translation, w), yaw: a.yaw + (b.yaw - a.yaw) * w }
}

/// Moves a track by `frames`; root motion (scaled) of the step, sounds and
/// effects crossed.
fn advance_track(t: &mut Track, frames: f32, sounds: Option<&mut Vec<(f32, String)>>, effects: Option<(&mut Vec<EffectSeq>, &mut Vec<u8>)>) -> RootDelta {
    let last = t.last_frame();
    let start = t.frame;
    let (r0, e0) = t.motion.sample_root(start);
    let mut end = start + frames;
    let mut wrapped = false;
    if t.looping && end >= last && last > 0.0 {
        end -= last * (end / last).floor();
        wrapped = true;
    } else if !t.looping {
        end = end.min(last);
    }
    let (r1, e1) = t.motion.sample_root(end);
    let (mut dt, mut dyaw) = (r1 - r0, e1.y - e0.y);
    if wrapped {
        let (ra, ea) = t.motion.sample_root(last);
        let (rb, eb) = t.motion.sample_root(0.0);
        dt += ra - rb;
        dyaw += ea.y - eb.y;
        t.loops += 1;
    }
    if let Some(out) = sounds {
        let s0 = start / FRAMES_PER_SECOND;
        let s1 = (start + frames) / FRAMES_PER_SECOND;
        let len = last / FRAMES_PER_SECOND;
        for (at, name) in &t.seq.sounds {
            // Events in (s0, s1], also the wrapped part of a loop.
            let mut k = 0.0;
            while t.looping && len > 0.0 && at + k * len <= s1 {
                let e = at + k * len;
                if e > s0 || (s0 == 0.0 && e == 0.0) {
                    out.push((((e - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0), name.clone()));
                }
                k += 1.0;
            }
            if !t.looping && (*at > s0 || (s0 == 0.0 && *at == 0.0)) && *at <= s1 {
                out.push((((at - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0), name.clone()));
            }
        }
    }
    if let Some((out, steps)) = effects {
        let s0 = start / FRAMES_PER_SECOND;
        let s1 = (start + frames) / FRAMES_PER_SECOND;
        let len = last / FRAMES_PER_SECOND;
        let crossed = |at: f32| at > s0 || (s0 == 0.0 && at == 0.0);
        // Times in (s0, s1] (the wrapped part of a loop too).
        let hits = |at: f32| -> usize {
            if t.looping && len > 0.0 {
                let mut k = 0.0;
                let mut n = 0;
                while at + k * len <= s1 {
                    if crossed(at + k * len) {
                        n += 1;
                    }
                    k += 1.0;
                }
                n
            } else {
                usize::from(crossed(at) && at <= s1)
            }
        };
        for e in &t.seq.effects {
            for _ in 0..hits(e.start) {
                out.push(*e);
            }
        }
        for &(at, foot) in &t.seq.steps {
            for _ in 0..hits(at) {
                // A mirrored motion steps with the other foot.
                steps.push(if t.mirror { 1 - foot } else { foot });
            }
        }
    }
    t.frame = end;
    if t.mirror {
        dt.x = -dt.x;
        dyaw = -dyaw;
    }
    RootDelta { translation: dt * t.root_scale, yaw: dyaw }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seq_flags_and_speed() {
        let s = SeqData {
            sounds: vec![(0.25, "a".into())],
            sword: vec![(0.28, 0.33)],
            flags: vec![FlagWindow { start: 0.4, end: 1.16, flag0: 2, flag1: 0 }, FlagWindow { start: 1.13, end: 1.76, flag0: 1, flag1: 0 }],
            speeds: vec![(0.0, 0.26, 1.2)],
            attacks: Vec::new(),
            effects: Vec::new(),
            steps: Vec::new(),
        };
        assert_eq!(s.flags_at(0.2), (0, 0));
        assert_eq!(s.flags_at(1.15), (3, 0));
        assert_eq!(s.speed_at(0.1), 1.2);
        assert_eq!(s.speed_at(0.5), 1.0);
        assert!(s.sword_at(0.3) && !s.sword_at(0.5));
    }

    #[test]
    fn blend_children_missing_channels() {
        use mgrr_anim::{channel_bits as cb, BoneTransform};
        let bt = |y: f32| BoneTransform { translation: Vec3::new(0.0, y, 0.0), ..Default::default() };
        let centre = Pose { bones: vec![bt(50.0), bt(1.0)], ..Default::default() };
        let side = Pose { bones: vec![bt(1.0), bt(3.0)], ..Default::default() };
        // Bone 0: the side child has rotations only; bone 1: both translate.
        let c_bits = [cb::ANY | cb::TRANSLATE | cb::ROTATE, cb::ANY | cb::TRANSLATE];
        let s_bits = [cb::ANY | cb::ROTATE, cb::ANY | cb::TRANSLATE];
        let mut out = centre.clone();
        blend_children(&mut out, &centre, &c_bits, &side, &s_bits, 0.9, true, None);
        assert_eq!(out.bones[0].translation.y, 50.0);
        assert!((out.bones[1].translation.y - 2.8).abs() < 1e-5);
        // Without flag 0x80000 any record on the bone gives every channel.
        blend_children(&mut out, &centre, &c_bits, &side, &s_bits, 0.5, false, None);
        assert!((out.bones[0].translation.y - 25.5).abs() < 1e-4);
        // Only the side child weighed and it lacks the channel: the last pose stays.
        let prev = Pose { bones: vec![bt(40.0), bt(0.0)], ..Default::default() };
        blend_children(&mut out, &centre, &c_bits, &side, &s_bits, 1.0, true, Some(&prev));
        assert_eq!(out.bones[0].translation.y, 40.0);
        assert_eq!(out.bones[1].translation.y, 3.0);
    }
}

#[cfg(test)]
mod slash_root_tests {
    use super::*;

    #[test]
    fn weighted_mean_of_slots() {
        let d = |x: f32| RootDelta { translation: Vec3::new(x, 0.0, 0.0), yaw: x };
        // Sector at 0.25, the set's units at 0.5 / 0.25.
        let r = slash_root(d(4.0), Some(0.25), &[(d(0.0), 0.5), (d(8.0), 0.25)]);
        assert!((r.translation.x - 3.0).abs() < 1e-6 && (r.yaw - 3.0).abs() < 1e-6);
        // No sector: the units' mean alone (normalised).
        let r = slash_root(d(4.0), None, &[(d(2.0), 0.3), (d(6.0), 0.3)]);
        assert!((r.translation.x - 4.0).abs() < 1e-6);
        // Weightless: the lead's.
        assert_eq!(slash_root(d(1.0), None, &[]), d(1.0));
    }
}
