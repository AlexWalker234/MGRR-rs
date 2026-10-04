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
//! DEVIATION: mirrored map entries (`mirror` = 1) play unmirrored; the
//! cross-fade blends the skeleton only (root motion follows the incoming
//! motion), and the sampler is the one of `mgrr-anim` (`docs/anim.md`).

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
            let motion = if other > 0 { format!("Pl{:04x}_{name}", other & 0xFFFF) } else { format!("{prefix}_{name}") };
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
/// right hand), −1 the character, 4094 / 3840 special frames. Shapes as the
/// data uses them (*inferred* from the retail values, the consumer was not
/// traced): 1 = capsule from `Offset + Rot·(0, Size.y, 0)` to `Offset`,
/// radius `Size.x` (Raiden's blade: three capsules from 0.1 m to 0.5 / 0.8 /
/// 1.5 m along +Z); 0 / 2 = box centred at `Offset` with half extents `Size`
/// (rotated by `Rot`); 3 = Raiden's wide swing area.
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

    /// `Flag0` / `Flag1` bits of the windows containing `t` (seconds).
    pub fn flags_at(&self, t: f32) -> (u32, u32) {
        self.flags.iter().filter(|w| t >= w.start && t <= w.end).fold((0, 0), |a, w| (a.0 | w.flag0, a.1 | w.flag1))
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
        Ok(MotionLib { skeleton, map, constants, bytes: Arc::new(dat_bytes), members, extra: HashMap::new(), motions: HashMap::new(), seqs: HashMap::new() })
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

/// Plays motions with cross-fades and reports root motion, sounds and
/// windows per step.
#[derive(Default)]
pub struct MotionPlayer {
    pub cur: Option<Track>,
    fade: Option<(Track, f32, f32)>,
    scratch: Pose,
    /// `EffectTrack` entries the last `step` crossed.
    pub effects_fired: Vec<EffectSeq>,
}

impl MotionPlayer {
    /// Starts `track` (its frame may be preset), cross-fading over
    /// `fade_frames`.
    pub fn play(&mut self, track: Track, fade_frames: f32) {
        self.fade = match (self.cur.take(), fade_frames > 0.0) {
            (Some(c), true) => Some((c, 0.0, fade_frames)),
            _ => None,
        };
        self.cur = Some(track);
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
        })
    }

    /// Advances one tick (`frames` = 1 at normal speed, scaled by the
    /// motion's `SpeedTrack`). Root motion of the current motion is
    /// returned; sound events crossed are appended with their offset into
    /// the tick (0..1).
    pub fn step(&mut self, frames: f32, sounds: &mut Vec<(f32, String)>) -> RootDelta {
        let mut delta = RootDelta::default();
        self.effects_fired.clear();
        if let Some((t, elapsed, dur)) = &mut self.fade {
            advance_track(t, frames, None, None);
            *elapsed += frames;
            if *elapsed >= *dur {
                self.fade = None;
            }
        }
        if let Some(t) = &mut self.cur {
            let rate = t.seq.speed_at(t.seconds());
            delta = advance_track(t, frames * rate, Some(sounds), Some(&mut self.effects_fired));
        }
        delta
    }

    pub fn pose(&mut self, skeleton: &Skeleton, out: &mut Pose) {
        let Some(cur) = &self.cur else {
            *out = skeleton.bind_pose();
            return;
        };
        cur.motion.sample(skeleton, cur.frame, out);
        if let Some((prev, elapsed, dur)) = &self.fade {
            let mut from = std::mem::take(&mut self.scratch);
            prev.motion.sample(skeleton, prev.frame, &mut from);
            let to = out.clone();
            out.blend_from(&from, &to, *elapsed / *dur);
            self.scratch = from;
        }
    }
}

/// Moves a track by `frames`; root motion (scaled) of the step, sounds and
/// effects crossed.
fn advance_track(t: &mut Track, frames: f32, sounds: Option<&mut Vec<(f32, String)>>, effects: Option<&mut Vec<EffectSeq>>) -> RootDelta {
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
    if let Some(out) = effects {
        let s0 = start / FRAMES_PER_SECOND;
        let s1 = (start + frames) / FRAMES_PER_SECOND;
        let len = last / FRAMES_PER_SECOND;
        for e in &t.seq.effects {
            let crossed = |at: f32| at > s0 || (s0 == 0.0 && at == 0.0);
            if t.looping && len > 0.0 {
                let mut k = 0.0;
                while e.start + k * len <= s1 {
                    if crossed(e.start + k * len) {
                        out.push(*e);
                    }
                    k += 1.0;
                }
            } else if crossed(e.start) && e.start <= s1 {
                out.push(*e);
            }
        }
    }
    t.frame = end;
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
        };
        assert_eq!(s.flags_at(0.2), (0, 0));
        assert_eq!(s.flags_at(1.15), (3, 0));
        assert_eq!(s.speed_at(0.1), 1.2);
        assert_eq!(s.speed_at(0.5), 1.0);
        assert!(s.sword_at(0.3) && !s.sword_at(0.5));
    }
}
