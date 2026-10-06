//! `Em0200`: Metal Gear RAY, the R-00 boss (`docs/bosses.md`), and its
//! second body `Em020a` (RAY on the roof, the second half of the fight).
//!
//! Same engine scheme as the other enemies: the action at `+0x618`, its step
//! at `+0x61C`, `FUN_00A8CAF0(action, step, ..)` sets both at once (the last
//! request of a frame wins), the per-action think `0x00AFFFF0` runs before the
//! action dispatcher `0x00B016A0` (update `0x00B01870`, vtable 19 of
//! `0x167C03C`). Motions are animation-map ids of `em0200_animationMap.bxm`.
//!
//! | Id | Handler | Does |
//! |---|---|---|
//! | 0 | inline | wait `0x05` `0000`; think `0x00AF91B0` |
//! | 1 | `0x00AF0630` | walk `0x10` `0010` → loop `0x11` ×5 → `0x12` |
//! | 2 | `0x00AFD4E0` | leap back `0x0A` `0060` → `0x0B` → `0x0C` along an arc 40 m away (weak: to an end of the arena) |
//! | 3 | `0x00AEBF20` | charge `0x16` `2100` → run `0x17` `2101` (480 f) → `0x18` `2102` |
//! | 4 | `0x00AF0AC0` | shoulder missiles `0x1D` `0080`: 2 salvos × 6 from tubes `0x800`..`0x805` |
//! | 5 / 6 | inline / `0x00AF1390` | hop `0x1E` `0082` |
//! | 7..10 | inline | turns `0051` / `0053` / `0059` / `005B` |
//! | 0xB | `0x00AF95F0` | head laser `2020` → `2021` → `2022`, beams at frames 60–207 and 268–450 |
//! | 0xC | `0x00AF1FF0` | roar `0x07` `0008` |
//! | 0x12 / 0x13 | `0x00AFDCF0` / `0x00AFE400` | stomp right / left (`2230`.. / `2240`..), 1–2 times |
//! | 0x14 | `0x00AFEB10` | marked barrage `2000` → `2001` ×2 → `2002`: 6 missiles at points around Raiden |
//! | 0x16 | `0x00AF2480` | arm slam `2400` → `2401` → `2402`, homing |
//! | 0x17 | `0x00AF2B30` | blade-arm slam `2440` → `2442`; parried (hit kind 3) → the QTE |
//! | 0x18 | `0x00AF3100` | sweeping laser `2026` → `2027` / `2028` / `2029` ×2 → `202A` |
//! | 0x19 | `0x00AF4190` | arm missiles `2060` → `2061` (540 f, one every 20 f) → `2062` |
//! | 0x1B / 0x1C | `0x00AF4CD0` | tail swipes `2040` + `2050` |
//! | 0x1D | `0x00AF52A0` | jumps `2302` / `2300` → `2303` / `2301`, the body press `2307`..`230A` |
//! | 0x26..0x2A | `0x00AF6180`.. | reactions `4010`, `4020`, `4430` / `4440`, `4420` |
//! | 0x2F | `0x00B00770` | the QTE with Raiden (`9060`..`90C8`) |
//!
//! DEVIATION: the exe blends two posture layers (`00xx` / `02xx`, weight
//! `+0x1D10` by distance) and three stomp distance layers ("RHUMITUKE"); we
//! play the motion of the nearest weight. Head IK, the beam bullets' own
//! drawing and the leap curve (`0x00AFB2B0`) are approximated (inferred).

use super::em0010::{Caution, Rng, TickIn, TickOut};
use crate::player::controller::turn_toward;
use crate::player::motion::{AttackSeq, MotionLib, MotionPlayer, Track};
use crate::player::physics::{self, Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_anim::Pose;
use mgrr_formats::battle_param::BattleParams;
use std::sync::Arc;

/// The world proxy: `CharacterControl_create(r, 2r + 1)` with `+0x1FB4` =
/// 18 m (`0x00AF6E90`; 13 with `SetType` 1).
pub const CAPSULE: CapsuleShape = CapsuleShape { height: 37.0, radius: 18.0 };
pub const GRAVITY: f32 = physics::WORLD_GRAVITY * 5.0;
/// RAY's object ids (`em0200`, the roof body `em020a`, `em020b`).
pub const RAY01: u32 = 0x20200;
pub const RAY02: u32 = 0x2020A;
/// Raiden's locator in RAY's paired motions (bone `0xF00`).
pub const PARTNER_BONE: i16 = 0xF00;
/// The head (the laser's muzzle, bone `0x00A`, after `0x009`).
pub const HEAD_BONE: i16 = 0x00A;
pub const NECK_BONE: i16 = 0x009;
/// Feet: left `0x020`, right `0x02B`.
pub const LEFT_FOOT: i16 = 0x020;
pub const RIGHT_FOOT: i16 = 0x02B;
/// Shoulder missile tubes (`0x800`..`0x805`) and the left-arm pods
/// (`0x806`..`0x815`).
pub const SHOULDER_TUBES: [i16; 6] = [0x800, 0x801, 0x802, 0x803, 0x804, 0x805];
pub const ARM_PODS: [i16; 16] = [0x806, 0x807, 0x808, 0x809, 0x80a, 0x80b, 0x80c, 0x80d, 0x80e, 0x80f, 0x810, 0x811, 0x812, 0x813, 0x814, 0x815];

/// Action ids (`+0x618`) of `Em0200`.
pub mod action {
    pub const WAIT: u32 = 0;
    pub const WALK: u32 = 1;
    pub const LEAP: u32 = 2;
    pub const CHARGE: u32 = 3;
    pub const MISSILES: u32 = 4;
    pub const HOP: u32 = 5;
    pub const HOP_BACK: u32 = 6;
    pub const TURN_R90: u32 = 7;
    pub const TURN_R180: u32 = 8;
    pub const TURN_L90: u32 = 9;
    pub const TURN_L180: u32 = 10;
    pub const LASER: u32 = 0xB;
    pub const ROAR: u32 = 0xC;
    pub const STOMP_R: u32 = 0x12;
    pub const STOMP_L: u32 = 0x13;
    pub const BARRAGE: u32 = 0x14;
    pub const ARM_SLAM: u32 = 0x16;
    pub const BLADE_SLAM: u32 = 0x17;
    pub const LASER2: u32 = 0x18;
    pub const ARM_MISSILES: u32 = 0x19;
    pub const ARM_MISSILES2: u32 = 0x1A;
    pub const TAIL: u32 = 0x1B;
    pub const TAIL2: u32 = 0x1C;
    pub const JUMP: u32 = 0x1D;
    pub const TAIL_HIT: u32 = 0x26;
    pub const STAGGER: u32 = 0x27;
    pub const LEG_L: u32 = 0x28;
    pub const LEG_R: u32 = 0x29;
    pub const ARM_STUCK: u32 = 0x2A;
    pub const QTE: u32 = 0x2F;
    /// Parts cut in a part QTE (`0x00AFB7A0`): head, tail, left foot,
    /// right foot (`0x00AE8F30` events 0x12–0x14, 0x15, 0x16 / 0x17,
    /// 0x18 / 0x19).
    pub const PART_HEAD: u32 = 0x32;
    pub const PART_TAIL: u32 = 0x33;
    pub const PART_LFOOT: u32 = 0x34;
    pub const PART_RFOOT: u32 = 0x35;
    pub const ARMLESS: u32 = 0x36;
    /// `Em020a` (the roof): ours, offset by 0x100 (`0x00559860`).
    pub const R2_WAIT: u32 = 0x100;
    pub const R2_MOVE: u32 = 0x101;
    pub const R2_MISSILES: u32 = 0x104;
    pub const R2_LASER: u32 = 0x105;
    /// Actions 6 / 7 (`0x00555980`): the side steps.
    pub const R2_STEP: u32 = 0x106;
    pub const R2_STEP_MID: u32 = 0x107;
    /// Action 8 (`0x00556010`): the pod-bullet salvos.
    pub const R2_SALVO: u32 = 0x108;
    /// Action 9 (`0x00557130`): the arm shots from one side.
    pub const R2_ARM_SHOTS: u32 = 0x109;
    /// Action 0xE (`0x0054B430`): hit points below 11 — unit `0x52`
    /// (`4f28`) while the left-arm pods fire the missiles Raiden runs on.
    pub const R2_RUN: u32 = 0x10E;
    /// Action 0xF (`0x0054BC30`): the loop `0x3A` (`2068`) firing them.
    pub const R2_RUN_LOOP: u32 = 0x10F;
    /// Ours: the missile stream (`0x00551D10`; its action number is not in
    /// the dispatcher `0x00559860`).
    pub const R2_STREAM: u32 = 0x1F0;
    pub const R2_STAGGER: u32 = 0x10B;
    /// Action 0x16 (`0x00558D60`, Raiden's `0xF8` `0x00548800`): the
    /// left-arm QTE, started by message 0xE from `pa15`'s
    /// `btl_ray02_2_start` script (`0x00D59630` → `0x00B8FBA0`).
    pub const R2_ARM_QTE: u32 = 0x116;
    pub const R2_FINAL: u32 = 0x117;
    /// Ours: cut in half by Raiden's free cut (the pieces took over).
    pub const CUT: u32 = 0xFFFF_0001;
    /// Ours: driven by an in-engine event (`crate::cutscene`).
    pub const EVENT: u32 = 0xFFFF_0002;
}

/// RAY's two bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayBody {
    /// `em0200` (`Em0200`, the first fight).
    Ray01,
    /// `em020a` (`Em020a`, the roof: missiles, the run, the end).
    Ray02,
}

/// A missile RAY fires.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MissileReq {
    pub from: Vec3,
    /// The tube's direction.
    pub dir: Vec3,
    pub target: Vec3,
    /// Battle parameter of the hit.
    pub param: u32,
    /// Initial speed (m per frame, `FUN_00416E30`).
    pub speed: f32,
    pub kind: MissileKind,
    /// Range (m, `FUN_00416E30`); the arm missiles' lifetime is range /
    /// speed frames.
    pub range: f32,
    /// The description's own damage (word 5) instead of `param`'s.
    pub damage: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileKind {
    /// `0x3B002` (`wpb002`) from the shoulder tubes: up, then down on the
    /// marked point.
    Shoulder,
    /// `0x3B003` (`wpb003`) from the arm pods: 50 m up, then homing on Raiden.
    Arm,
    /// `0x3B002` of the roof stream (`0x00551D10`): Raiden can run on them.
    Stream,
}

/// A pod bullet the roof body fires (`0x00ADAA00`, `crate::enemy::gun`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PodShot {
    pub from: Vec3,
    /// The pod bone's forward.
    pub dir: Vec3,
    /// m per frame.
    pub speed: f32,
}

/// A laser beam RAY holds (`0xBA` bullets, type 6 / `0x35`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    pub param: u32,
    /// Aim point (laser 2), else along the head.
    pub aim: Option<Vec3>,
}

/// A scripted event RAY starts with Raiden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayEvent {
    /// Event 0x10: the blade slam parried → the QTE (`0x2F`).
    Qte1,
    /// The roof: Raiden reached RAY → the left-arm QTE and the end.
    Final,
    /// The roof body's hit points fell below 11 (`0x0054F6A0`): the
    /// missile run (`FUN_00C81E40(2)`, `btl_ray02_2_start`).
    Run,
    /// The left-arm QTE ended (`0x00558D60` step 0x13: `FUN_00C81E40(3)`).
    ArmCut,
}

/// RAY.
pub struct Ray {
    pub lib: MotionLib,
    pub motion: MotionPlayer,
    pub body: Body,
    pub yaw: f32,
    pub action: u32,
    pub step: u32,
    pub kind: RayBody,
    pub set_type: i32,
    pub difficulty: u32,
    pub caution: Caution,
    pub hp: i32,
    pub max_hp: i32,
    /// `+0x2F90`: hit points ran out: RAY flees, lasers, and its blade slam
    /// can be parried into the QTE.
    pub weak: bool,
    /// Timers `[0x248]` / `[0x249]` and counters `[0x250]` / `[0x251]` / `[0x252]`.
    pub timer: f32,
    pub timer2: f32,
    pub count: i32,
    pub count2: i32,
    pub count3: i32,
    /// Attack cooldown `+0xDD8` and the roar's `+0xDD4` (frames).
    pub cooldown: f32,
    pub roar_cooldown: f32,
    /// Pattern cursors `+0x2014` / `+0x2018` / `+0x201C`.
    pub pattern: [u32; 3],
    /// Hits per part (`+0x1D24` body, `+0x1D28` right leg, `+0x1D2C` left)
    /// and this frame's hits (`+0x1D40` / `+0x1D4C` / `+0x1D48`).
    pub part_hits: [i32; 3],
    pub hit_now: [bool; 3],
    /// Part hit points (`[0x735]` body = param 0x28, `[0x731]` left leg =
    /// 0x26, `[0x733]` right = 0x27) with their maxima and damage states.
    pub pools: [i32; 3],
    pub pools_max: [i32; 3],
    pub legs_half: [bool; 2],
    /// `+0x1F98`: hit during an attack (the reaction afterwards).
    pub hit_flag: bool,
    /// Reactions so far (`+0x1FC0`).
    pub reactions: i32,
    /// The laser 2 was used (`+0x30C0`).
    pub laser2_used: bool,
    /// Its own effect 2 is started (`0x00AF6E90`: `0x00E02D50(this, 2, ..)`
    /// on controller `+0x16F0` at startup: the eyes' glow; the `eye` meshes
    /// are hidden there).
    pub eye_fx: bool,
    /// Posture blend `+0x1D10` (`0x00AECFE0`).
    pub posture: f32,
    pub posture_near: bool,
    pub rng: Rng,
    pub params: Arc<BattleParams>,
    pub face: Option<Vec3>,
    pub hit_done: Vec<(String, u32, u32)>,
    pub speed: f32,
    pub stunned: f32,
    /// Saved position (`[600]`) and the leap / jump path (from, to, progress, frames).
    pub saved: Vec3,
    pub path: Option<(Vec3, Vec3, f32, f32)>,
    /// Laser 2's aim point (`[0x55C]`) and its drift.
    pub aim: Vec3,
    pub aim_vel: Vec3,
    /// Barrage marks (`[0x221]`..).
    pub marks: Vec<Vec3>,
    /// Bone matrices (model space) of the last pose.
    pub world: Vec<Mat4>,
    pose: Pose,
    /// Frames of the current motion before / after the last step.
    pub last_step: (f32, f32),
    /// Outputs for the boss module this tick.
    pub missiles: Vec<MissileReq>,
    pub pods: Vec<PodShot>,
    /// The roof salvo's gun pitch (`[0x24A]`, added to bone `0x12`'s
    /// rotation x; aims the pods) and the arm shots' side (`[0x252]`).
    pub gun_pitch: f32,
    pub side: i32,
    /// The salvo's total time `[0x24B]`.
    pub timer3: f32,
    /// Action 9's lane x (`[0x249]`).
    pub action_x: f32,
    pub beam: Option<Beam>,
    /// World slow requested (frames, rate): the slam's parry moment
    /// (`FUN_00B7AB80(60, 0.01)`).
    pub slow: Option<(f32, f32)>,
    pub event: Option<RayEvent>,
    /// Raiden's step in the paired event and his mash weight (`+0x920`).
    pub partner_step: u32,
    pub partner_weight: f32,
    /// Hidden meshes (prefix match): the arms after the QTE cuts.
    pub hidden: Vec<&'static str>,
    /// The roof: attack cycle cursor (`+0x20B0`), the stream is on.
    pub cycle: usize,
    pub stream: bool,
    /// Backed off to the far lane for the stream.
    pub stream_moved: bool,
    pub age: u32,
    /// Phase flags set this tick (`FlagManager::set` `0x00C81B30` on
    /// `0x018ABF30`): the RAY battle's radio hints (`pa15.trg`,
    /// `docs/radio.md`).
    pub flags: Vec<u32>,
    /// Fight frames (`+0x30C8`): flag 0x2C after 1800.
    pub fight_time: f32,
    /// A laser fired before (flag 0x30 set: the next sets 0x31).
    pub lasered: bool,
    /// The roof body's run started (`0x0054F6A0`; the exe's `+0x4E4` = 1:
    /// no more hits).
    pub run: bool,
    /// The part-QTE window (`+0x204C` kind, `+0x2054` delay, `+0x2050`
    /// frames left): opened when a pool breaks (`0x00AE9BD0` / `CA0` /
    /// `D70`), counted down by `0x00AE9EA0`.
    pub qte_kind: Option<u32>,
    pub qte_delay: f32,
    pub qte_time: f32,
    /// Parts already cut (`+0xDC4`) and the region of the cut in progress
    /// (`+0xDC0`).
    pub cut_parts: u16,
    pub cut_region: u32,
    /// `in_*` meshes shown (the armour taken off) and the cut scars shown.
    pub shown: Vec<&'static str>,
    /// The armour debris to spawn for the cut in progress (object id,
    /// `em0207` etc.), taken by `crate::boss`.
    pub debris: Option<u32>,
    /// Effects at positions queued outside a tick (`0x00AFAF90`).
    pub effects_out: Vec<(u32, Vec3)>,
    /// Own effects started outside a tick (vtable `+0x358` = `0x00AFAF20`).
    pub fx_owned: Vec<u32>,
    /// Body pool breaks since the last body effect (`+0x7F1`).
    pub body_breaks: u32,
    /// Pools broken once (`+0x751` body, `+0x74E` right, `+0x74F` left):
    /// their effect plays only the first time.
    pub broke_once: [bool; 3],
}

/// The armour debris object of a cut region (`0x00AFB7A0`) and the meshes
/// it hides (`L_reg`) and shows (`in_L_reg`).
pub fn part_meshes(region: u32) -> (Option<u32>, &'static [&'static str], &'static [&'static str]) {
    match region {
        0x12 => (Some(0x20209), &["head_top"], &["in_head_top"]),
        0x15 => (Some(0x20202), &["back_tail", "front_tail"], &[]),
        0x16 => (Some(0x20207), &["L_reg"], &["in_L_reg"]),
        0x18 => (Some(0x20206), &["R_reg"], &["in_R_reg"]),
        _ => (None, &[], &[]),
    }
}

/// `0x00AE9BD0` etc.: the part-QTE window's delay and length (frames).
pub const QTE_DELAY: f32 = 10.0;
pub const QTE_FRAMES: f32 = 60.0;

/// Phase flags RAY sets (`pa15.trg` conditions; `docs/radio.md`).
pub mod flag {
    /// RAY weakened (`Em0200_onPlayerHit` / `thinkAction`): "Now, Raiden!".
    pub const WEAK: u32 = 0x14;
    /// The blade slam (`actBladeSlam`): "Stop that blade!".
    pub const BLADE_SLAM: u32 = 0x15;
    /// 30 s of fight (`Em0200_preUpdate`, 1800 frames): "go for the legs".
    pub const FIGHT_TIME: u32 = 0x2C;
    /// A leg attack (charge, stomps, tail, jump): "Use Blade Mode on its armor".
    pub const LEG_ATTACK: u32 = 0x2D;
    /// Gun rounds (`cRayBattery`, not implemented): "deflect those shots".
    pub const SHOTS: u32 = 0x2E;
    /// The marked barrage: "Cut that missile".
    pub const BARRAGE: u32 = 0x2F;
    /// The first / a later laser: "plasma cannon" / "dodge that plasma".
    pub const LASER: u32 = 0x30;
    pub const LASER_AGAIN: u32 = 0x31;
    /// The run up the arm in the QTE (`placePartner` step 0xE, `RUNSLASH`).
    pub const ARM_RUN: u32 = 0x32;
    /// The arm missiles (HEMP): "use Blade Mode on those missiles".
    pub const ARM_MISSILES: u32 = 0x3B;
}

/// The hit kind of an `AttackTrack` `No` (vtable 76, `0x00AEBA00`); `No` 0
/// (the warning areas) maps to itself.
pub fn hit_kind(no: u32) -> Option<u32> {
    Some(match no {
        0 => 0,
        4 => 0xAF,
        6 => 0xB0,
        8 => 0xB1,
        10 => 0xB2,
        0xC | 0x16 => 0xB3,
        0xE => 0xB4,
        0x10 => 0xB5,
        0x12 => 0xB7,
        0x14 => 0xB8,
        0x18 => 0x147,
        _ => return None,
    })
}

/// Damage of a RAY attack without its own battle parameter record (`No`
/// 0xE / 0x10 / 0x12): the records' common 80 (*inferred*).
pub const DEFAULT_DAMAGE: i32 = 80;

fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

const DEG: f32 = std::f32::consts::PI / 180.0;

/// The roof body's lane depth (`0x01881418`: z 116.5 for every lane).
const ROOF_LANE_Z: f32 = 116.5;

/// The roof body's pod gun (`0x00556010` pitches it toward Raiden).
pub const GUN_BONE: i16 = 0x012;

/// The roof body's hit points below which the run starts (`0x0054F6A0`:
/// `+0x870 < 0xB` → 10).
pub const RUN_HP: i32 = 11;
/// Where the roof body stands for the run (`0x0054F6A0` / the
/// `btl_ray02_2_start` script `0x00D59630`: vtable `+0x6C` with
/// `DAT_016410A8` / `01641540` / `0164153C`).
pub const RUN_RAY: Vec3 = Vec3::new(310.0, 17.45, 212.5);
/// The run's missiles (`0x0054B430` / `0x0054BC30`): `0x3B003` from the
/// left-arm pods, 0.33 m a frame (`DAT_01640894`), range 200, damage 50
/// (description word 5 = `0x32`), behaviour kind 4 (`0x00AD97E0`).
pub const RUN_MISSILE_SPEED: f32 = 0.33;
pub const RUN_MISSILE_RANGE: f32 = 200.0;
pub const RUN_MISSILE_DAMAGE: i32 = 50;
/// The points the run's missiles are launched toward (the two actions'
/// stack tables, rebuilt from their x87 stores): x 328 / 323 / 332 by
/// turn, the heights below, z 115; used as (x − 18.5, y (+ 5 in the loop),
/// z − 17.5). Action 0xE cycles the first 27, the loop all 30.
pub const RUN_LANE_Y: [f32; 30] = [18.0, 18.0, 18.0, 20.0, 20.0, 20.0, 23.0, 23.0, 23.0, 25.0, 25.0, 25.0, 28.0, 28.0, 28.0, 25.0, 25.0, 25.0, 23.0, 23.0, 23.0, 20.0, 20.0, 20.0, 18.0, 18.0, 18.0, 16.0, 16.0, 16.0];
pub const RUN_LANE_X: [f32; 3] = [328.0, 323.0, 332.0];

/// Point `i` of the run's lane (`0x0054B430`; `up` = the loop's + 5 m).
pub fn run_point(i: usize, up: bool) -> Vec3 {
    Vec3::new(RUN_LANE_X[i % 3] - 18.5, RUN_LANE_Y[i % 30] + if up { 5.0 } else { 0.0 }, 115.0 - 17.5)
}

/// `0x00A981B0`: `cur` moves by (target − cur) × `k`, at most `max`; a
/// step under `eps` lands on the target.
pub fn approach(cur: f32, target: f32, k: f32, eps: f32, max: f32) -> f32 {
    let d = (target - cur) * k;
    if d * d > max * max {
        return cur + max.copysign(d);
    }
    if d * d < eps * eps {
        return target;
    }
    cur + d
}

/// A per-difficulty value of the exe's pattern `x; if d == 2 → y; if d > 2 → z`.
fn by_difficulty(d: u32, normal: f32, hard: f32, very_hard: f32) -> f32 {
    if d > 2 {
        very_hard
    } else if d == 2 {
        hard
    } else {
        normal
    }
}

/// A part pool from its battle parameter (float column on Normal, the
/// per-difficulty floats otherwise: `0x26` = 170 / 120 / 230 / 400 / 400).
fn pool(p: &BattleParams, id: u32, difficulty: u32) -> i32 {
    let Some(r) = p.get(id) else { return 1 };
    let v = match difficulty {
        1 => r.floats[0],
        0 => r.by_difficulty[0],
        2 => r.by_difficulty[1],
        3 => r.by_difficulty[2],
        _ => r.by_difficulty[3],
    };
    (if v > 0.0 { v } else { r.floats[0] }).round().max(1.0) as i32
}

impl Ray {
    /// `0x00AF6E90` (`Em0200` startup) / `0x0054D190` (`Em020a`): hit points
    /// param `0x22` (3000) with `SetType` 0, else `0x23`; the roof body
    /// `0x24` (1500, *inferred*); part pools `0x26` / `0x27` / `0x28`.
    pub fn new(lib: MotionLib, params: Arc<BattleParams>, info: &super::set::SetInfo, seed: u64, difficulty: u32) -> Ray {
        let kind = if info.id == RAY01 { RayBody::Ray01 } else { RayBody::Ray02 };
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let hp_id = match (kind, info.set_type) {
            (RayBody::Ray02, _) => 0x24,
            (_, 0) => 0x22,
            _ => 0x23,
        };
        let hp = if info.hp > 0 { info.hp } else { super::assets::param_hp(&params, hp_id, difficulty).max(1) };
        let pools_max = [pool(&params, 0x28, difficulty), pool(&params, 0x26, difficulty), pool(&params, 0x27, difficulty)];
        let mut r = Ray {
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: action::WAIT,
            step: 0,
            kind,
            set_type: info.set_type,
            difficulty,
            caution: Caution::Normal,
            hp,
            max_hp: hp,
            weak: false,
            timer: 0.0,
            timer2: 0.0,
            count: 0,
            count2: 0,
            count3: 0,
            cooldown: 0.0,
            roar_cooldown: 0.0,
            pattern: [0; 3],
            part_hits: [0; 3],
            hit_now: [false; 3],
            pools: pools_max,
            pools_max,
            legs_half: [false; 2],
            hit_flag: false,
            reactions: 0,
            laser2_used: false,
            eye_fx: false,
            posture: 0.0,
            posture_near: false,
            rng,
            params,
            face: None,
            hit_done: Vec::new(),
            speed: 1.0,
            stunned: 0.0,
            saved: info.trans,
            path: None,
            aim: info.trans,
            aim_vel: Vec3::ZERO,
            marks: Vec::new(),
            world: Vec::new(),
            pose: Pose::default(),
            last_step: (0.0, 0.0),
            missiles: Vec::new(),
            pods: Vec::new(),
            gun_pitch: 0.0,
            side: 0,
            timer3: 0.0,
            action_x: 0.0,
            beam: None,
            slow: None,
            event: None,
            partner_step: 0,
            partner_weight: 0.0,
            hidden: Vec::new(),
            cycle: 0,
            stream: false,
            stream_moved: false,
            age: 0,
            flags: Vec::new(),
            fight_time: 0.0,
            lasered: false,
            qte_kind: None,
            qte_delay: 0.0,
            qte_time: 0.0,
            cut_parts: 0,
            cut_region: 0,
            shown: Vec::new(),
            debris: None,
            broke_once: [false; 3],
            effects_out: Vec::new(),
            body_breaks: 0,
            fx_owned: Vec::new(),
            run: false,
        };
        // The fight starts with RAY's roar (the entrance cutscene's end,
        // *inferred*: the exe's startup requests the wait `0x05`).
        match kind {
            RayBody::Ray01 if info.set_type == 4 => r.request(action::ARMLESS, 0),
            RayBody::Ray01 => r.request(action::ROAR, 0),
            RayBody::Ray02 => r.request(action::R2_WAIT, 0),
        }
        r.pose_now();
        r
    }

    pub fn alive(&self) -> bool {
        self.action != action::CUT
    }

    /// In an attack (the "attack coming" cue, the BGM's battle state).
    pub fn attacking(&self) -> bool {
        matches!(
            self.action,
            action::CHARGE
                | action::MISSILES
                | action::LASER
                | action::STOMP_R
                | action::STOMP_L
                | action::BARRAGE
                | action::ARM_SLAM
                | action::BLADE_SLAM
                | action::LASER2
                | action::ARM_MISSILES
                | action::TAIL
                | action::TAIL2
                | action::JUMP
                | action::R2_MISSILES
                | action::R2_LASER
                | action::R2_STREAM
                | action::R2_SALVO
                | action::R2_ARM_SHOTS
        )
    }

    /// In a scripted event with Raiden (no hits either way).
    pub fn scripted(&self) -> bool {
        matches!(
            self.action,
            action::QTE
                | action::ARMLESS
                | action::R2_ARM_QTE
                | action::R2_FINAL
                | action::CUT
                | action::EVENT
                | action::PART_HEAD
                | action::PART_TAIL
                | action::PART_LFOOT
                | action::PART_RFOOT
        )
    }

    /// `FUN_00A8CAF0(action, step)`.
    pub fn request(&mut self, a: u32, step: u32) {
        if !self.alive() {
            return;
        }
        self.action = a;
        self.step = step;
    }

    fn set_wait(&mut self) {
        let w = if self.kind == RayBody::Ray02 { action::R2_WAIT } else { action::WAIT };
        self.request(w, 0);
    }

    fn play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0200 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        self.last_step = (0.0, 0.0);
        true
    }

    /// Plays an animation-map unit from a scripted event (`crate::boss`).
    pub fn script_play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        self.play(id, blend, speed)
    }

    /// An in-engine event plays motion `name` (`Em0200_4f20`): RAY waits in
    /// `action::EVENT` while the motion carries it.
    pub fn script_motion(&mut self, name: &str, blend: f32, speed: f32) -> bool {
        let Some(m) = self.lib.motion(name) else { return false };
        let seq = self.lib.seq(name);
        let track = Track { name: name.to_string(), motion: m, seq, frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        // A cut RAY stays cut (its halves are pieces): the motion still moves
        // its bones (the partner's locator, RAY's end).
        if self.action != action::CUT {
            self.action = action::EVENT;
        }
        self.step = 0;
        true
    }

    /// The event is over: back to waiting.
    pub fn end_event(&mut self) {
        if self.action == action::EVENT {
            self.set_wait();
        }
    }

    pub fn motion_finished(&self) -> bool {
        self.finished()
    }

    /// The posture pair (`00xx` far / `02xx` near, `0x00AECFE0`).
    fn play_pair(&mut self, far: u32, near: u32, blend: f32, speed: f32) {
        let id = if self.posture > 0.5 { near } else { far };
        self.play(id, blend, speed);
    }

    /// The motion ended (`0x00A94CE0`): a one-shot at its end, a loop once
    /// it went round (most of RAY's map units loop).
    fn finished(&self) -> bool {
        match &self.motion.cur {
            Some(t) if t.looping => t.loops > 0,
            Some(t) => t.frame >= t.last_frame(),
            None => true,
        }
    }

    /// The motion ended (`0x00A94CE0`): the end of a one-shot, a loop's wrap.
    fn motion_end(&mut self) -> bool {
        match &mut self.motion.cur {
            Some(t) if t.looping => {
                if t.loops > 0 {
                    t.loops = 0;
                    true
                } else {
                    false
                }
            }
            Some(t) => t.frame >= t.last_frame(),
            None => true,
        }
    }

    pub fn flag(&self, bit: u32) -> bool {
        let (f0, f1) = self.motion.flags();
        if bit < 32 {
            f0 & (1 << bit) != 0
        } else {
            f1 & (1 << (bit - 32)) != 0
        }
    }

    /// The motion crossed `frame` in its last step (`0x00A952E0`).
    fn crossed(&self, frame: f32) -> bool {
        let (a, b) = self.last_step;
        a < frame && frame <= b
    }

    fn frame(&self) -> f32 {
        self.motion.frame()
    }

    /// vtable +0x308 toward the target.
    fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        if let Some(p) = self.face {
            self.turn_to(p, rate, threshold, max);
        }
    }

    fn turn_to(&mut self, p: Vec3, rate: f32, threshold: f32, max: f32) {
        let d = p - self.body.pos;
        if d.x * d.x + d.z * d.z > 1e-6 {
            self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), rate, max, threshold);
        }
    }

    fn root(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.body.pos)
    }

    /// A bone's matrix in model space (the last pose).
    pub fn bone(&self, id: i16) -> Option<Mat4> {
        self.lib.skeleton.index_of(id).and_then(|i| self.world.get(i).copied())
    }

    /// A bone's world position.
    pub fn bone_pos(&self, id: i16) -> Option<Vec3> {
        self.bone(id).map(|m| self.root().transform_point3(m.w_axis.truncate()))
    }

    /// A bone's world matrix.
    pub fn bone_world(&self, id: i16) -> Option<Mat4> {
        self.bone(id).map(|m| self.root() * m)
    }

    fn pose_now(&mut self) {
        let mut pose = std::mem::take(&mut self.pose);
        self.motion.pose(&self.lib.skeleton, &mut pose);
        // The pod gun's pitch on top of its motion (bone `0x12` `+0x90`).
        if self.gun_pitch != 0.0 {
            if let Some(b) = self.lib.skeleton.index_of(GUN_BONE).and_then(|i| pose.bones.get_mut(i)) {
                b.rotation *= Quat::from_rotation_x(self.gun_pitch);
            }
        }
        self.lib.skeleton.world_matrices(&pose, &mut self.world);
        self.pose = pose;
    }

    /// Attack windows of the current motion: the `No`s vtable 76
    /// (`0x00AEBA00`) turns into hit kinds (4 → `0xAF`, 6 → `0xB0`, 8 →
    /// `0xB1`, 10 → `0xB2`, 0xC → `0xB3`, 0xE → `0xB4`, 0x10 → `0xB5`, 0x12
    /// → `0xB7`, 0x14 → `0xB8`, 0x16 → `0xB3`, 0x18 → `0x147`) and the
    /// "attack coming" areas (`No` 0). The shape-4 `No` 3 ground areas of
    /// the slams have no hit kind: skipped.
    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        if self.scripted() {
            return Vec::new();
        }
        let Some(t) = &self.motion.cur else { return Vec::new() };
        let s = t.seconds();
        t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end && hit_kind(a.no).is_some()).map(|a| (*a, t.name.clone())).collect()
    }

    /// No room behind for a leap (`0x00AED900(-40)`: a probe 40 m back at
    /// 8 m height; *inferred* as a ray against the stage).
    fn blocked_behind(&self, world: &crate::collision::CollisionWorld) -> bool {
        let back = -Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        world.raycast_except(self.body.pos + Vec3::Y * 8.0, back, 40.0, crate::collision::CollisionWorld::invisible_wall).is_some()
    }

    /// One 60 Hz tick.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        out.effects_at.append(&mut self.effects_out);
        out.effects.append(&mut self.fx_owned);
        if !self.eye_fx && self.kind == RayBody::Ray01 {
            self.eye_fx = true;
            out.effects.push(2);
        }
        self.missiles.clear();
        self.pods.clear();
        self.slow = None;
        // `0x00AEAFE0`: the fight clock (+0x30C8) and its hint flag.
        if self.kind == RayBody::Ray01 && input.target.present && !self.scripted() {
            self.fight_time += dt;
            if self.fight_time > 1800.0 {
                self.set_flag(flag::FIGHT_TIME);
            }
        }
        // `0x00AEAFE0` counts the cooldowns down every frame.
        self.cooldown -= dt;
        if self.roar_cooldown > 0.0 {
            self.roar_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        // `0x00AE9EA0`: the part-QTE window's delay, then its frames.
        if self.qte_kind.is_some() {
            self.qte_delay -= dt;
            if self.qte_delay < 0.0 {
                self.qte_time -= dt;
            }
            if self.qte_time < 0.0 {
                self.qte_kind = None;
                self.qte_delay = 0.0;
                self.qte_time = 0.0;
            }
        }
        let t = input.target;
        if t.present {
            self.face = Some(t.pos);
            if self.caution != Caution::Battle {
                self.caution = Caution::Battle;
            }
        }
        // `0x00AECFE0`: the near posture toward 1 within 40 m, back to 0 past 47 m.
        if self.posture_near {
            self.posture += (1.0 - self.posture) * 0.1 * dt;
            if t.dist2 > 2209.0 {
                self.posture_near = false;
            }
        } else {
            self.posture -= self.posture * 0.06 * dt;
            if t.dist2 <= 1600.0 {
                self.posture_near = true;
            }
        }
        if self.kind == RayBody::Ray01 {
            if t.present && !self.scripted() {
                self.think(input, &mut out);
            }
            self.execute(input, &mut out);
        } else {
            if t.present && !self.scripted() {
                self.think2(input);
            }
            self.execute2(input, &mut out);
        }
        self.hit_now = [false; 3];
        let mut sounds = Vec::new();
        let f0 = self.frame();
        let name = self.motion.name().to_string();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        self.last_step = if self.motion.name() == name { (f0, self.frame()) } else { (0.0, self.frame()) };
        // A wrap of a loop: the crossing restarts from 0.
        if self.last_step.1 < self.last_step.0 {
            self.last_step = (-1.0, self.last_step.1);
        }
        out.sounds.extend(sounds);
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        match self.action {
            action::CUT => {}
            _ if self.scripted() => {
                // Paired motions carry the root themselves.
                self.body.pos += delta;
            }
            _ if self.path.is_some() => {}
            _ => self.move_ground(input.world, Vec3::new(delta.x, 0.0, delta.z)),
        }
        self.pose_now();
        out
    }

    /// Root motion over the ground. DEVIATION: the exe's 18 m proxy
    /// (`CAPSULE`) only meets the arena's bounds (its collision filter was
    /// not traced; against all of our stage geometry it jams): here RAY
    /// follows the ground under its root (eased 0.5 m a frame) and stops at
    /// walls 12 m up (buildings; it steps over cars and trees).
    fn move_ground(&mut self, world: &crate::collision::CollisionWorld, delta: Vec3) {
        let mut to = self.body.pos + delta;
        let skip = crate::collision::CollisionWorld::invisible_wall;
        if delta.length_squared() > 1e-8 {
            let d = delta.normalize();
            if world.raycast_except(self.body.pos + Vec3::Y * 12.0, d, delta.length() + 10.0, skip).is_some_and(|h| h.normal.y.abs() < 0.5) {
                to = self.body.pos;
            }
        }
        if let Some(h) = world.raycast_except(to + Vec3::Y * 6.0, Vec3::NEG_Y, 40.0, skip).filter(|h| h.normal.y > 0.7) {
            to.y = self.body.pos.y + (h.point.y - self.body.pos.y).clamp(-0.5, 0.5);
            self.body.grounded = true;
            self.body.ground_y = h.point.y;
        }
        self.body.vel_y = 0.0;
        self.body.pos = to;
    }

    /// The per-action think (`0x00AFFFF0`).
    fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        let _ = out;
        let t = input.target;
        let hard = self.difficulty > 1;
        match self.action {
            action::WAIT => self.think_wait(input),
            action::WALK => {
                // `0x00AEBD10`: close in → leap back.
                if self.step < 4 && t.dist2 <= 2500.0 && !self.weak {
                    self.timer -= input.time;
                    if t.dist2 <= 900.0 {
                        self.request(action::LEAP, 0);
                    }
                }
            }
            action::CHARGE => {
                if self.step == 4 && t.abs_rel_yaw > 90.0 * DEG {
                    self.step = 5;
                }
            }
            action::STOMP_R | action::STOMP_L if self.step != 0 && hard && self.flag(4) => {
                // `0x00AEC5E0`: chain into a jump / the missiles.
                if t.hdist2 <= 1225.0 && t.hdist2 > 25.0 && t.abs_rel_yaw < 150.0 * DEG {
                    let a = if self.count3 & 1 == 0 { action::JUMP } else { action::MISSILES };
                    self.count3 += 1;
                    self.request(a, 0);
                }
            }
            action::LASER2 if self.weak && t.hdist2 < 1600.0 => {
                // `0x00AEC860`: weak, Raiden near → the blade slam.
                self.beam = None;
                self.request(action::BLADE_SLAM, 0);
            }
            action::ARM_MISSILES if self.step != 0 && self.flag(4) => {
                // `0x00AEC8D0`.
                if t.hdist2 <= 2025.0 && t.hdist2 > 400.0 && t.abs_rel_yaw < 90.0 * DEG {
                    self.request(action::BLADE_SLAM, 0);
                } else if t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            _ => {}
        }
    }

    /// The wait's think (`0x00AF91B0`).
    fn think_wait(&mut self, input: &TickIn) {
        let t = input.target;
        if self.weak {
            self.request(action::LEAP, 0);
            return;
        }
        if self.step == 0 {
            return;
        }
        // Debug aid: `MGRR_RAY_PICK=0x14` makes every pick after a wait that
        // action.
        if let Some(a) = std::env::var("MGRR_RAY_PICK").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()) {
            if self.timer <= 0.0 {
                self.request(a, 0);
                return;
            }
        }
        let d = self.difficulty;
        let body_limit = if d > 2 {
            2
        } else if d > 1 {
            3
        } else if d == 1 {
            5
        } else {
            8
        };
        if body_limit < self.part_hits[0] && self.hit_now[0] {
            self.part_hits[0] = 0;
            let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
            self.request(a, 0);
            if self.rng.int(0, 2) != 0 {
                self.request(action::JUMP, 0);
            }
            if d > 1 && self.rng.int(0, 2) != 0 {
                self.request(action::JUMP, 0);
            }
            return;
        }
        let leg_limit = if d > 2 {
            3
        } else if d == 2 {
            5
        } else {
            8
        };
        if leg_limit < self.part_hits[1] && self.hit_now[1] {
            self.part_hits[1] = 0;
            self.request(action::STOMP_R, 0);
            return;
        }
        if leg_limit < self.part_hits[2] && self.hit_now[2] {
            self.part_hits[2] = 0;
            self.request(action::STOMP_L, 0);
            return;
        }
        if self.timer < 0.0 {
            if self.cooldown < 0.0 && t.hdist2 <= 100.0 {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
                self.request(a, 0);
                return;
            }
            if self.cooldown < 0.0 && t.hdist2 <= 225.0 {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP };
                self.request(a, 0);
                return;
            }
            if t.abs_rel_yaw < 60.0 * DEG && t.hdist2 < 676.0 && t.hdist2 > 225.0 {
                self.pattern_near(input);
                return;
            }
            if t.dist2 > 10000.0 {
                self.request(action::CHARGE, 0);
            }
        }
        if self.timer <= 0.0 {
            if self.cooldown < 0.0 && t.hdist2 > 625.0 && t.hdist2 < 1225.0 && t.abs_rel_yaw < 60.0 * DEG {
                self.pattern_mid();
                return;
            }
            if self.cooldown < 0.0 && t.hdist2 > 1225.0 && t.hdist2 < 3600.0 && t.abs_rel_yaw < 60.0 * DEG {
                self.pattern_far();
                return;
            }
        }
        let mut limit = 400.0;
        if self.timer <= 0.0 && t.dist2 > 2500.0 {
            self.request(action::WALK, 0);
            limit = 100.0;
        } else if self.timer <= 0.0 {
            limit = 100.0;
        }
        if t.dist2 > limit {
            if t.rel_yaw > 45.0 * DEG {
                self.request(action::TURN_L90, 0);
            }
            if t.rel_yaw > 125.0 * DEG {
                self.request(action::TURN_L180, 0);
            }
            if t.rel_yaw < -45.0 * DEG {
                self.request(action::TURN_R90, 0);
            }
            if t.rel_yaw < -125.0 * DEG {
                self.request(action::TURN_R180, 0);
            }
        }
    }

    /// `0x00AF6BF0` (15–26 m ahead): a stomp with the foot near Raiden, the
    /// jump, or the hop back.
    fn pattern_near(&mut self, input: &TickIn) {
        const TABLE: [u32; 8] = [0x13, 0x1D, 0x12, 0x13, 0x1D, 0x13, 0x13, 0x1D];
        let mut a = TABLE[(self.pattern[0] & 7) as usize];
        let t = input.target.pos;
        let near = |p: Option<Vec3>| p.is_some_and(|p| Vec2::new(p.x - t.x, p.z - t.z).length() < 7.0);
        let hd = Vec2::new(self.body.pos.x - t.x, self.body.pos.z - t.z).length();
        let mut fallback = hd < 12.0;
        if !fallback && (a == action::STOMP_L || a == action::STOMP_R) {
            let l = near(self.bone_pos(LEFT_FOOT));
            let r = near(self.bone_pos(RIGHT_FOOT));
            if r {
                a = action::STOMP_R;
            } else if l {
                a = action::STOMP_L;
            } else {
                fallback = true;
            }
        }
        if fallback {
            a = if self.rng.int(0, 1) == 0 { action::WAIT } else { action::HOP_BACK };
            if a == action::HOP_BACK && self.blocked_behind(input.world) {
                a = action::LEAP;
            }
        }
        if a != action::WAIT {
            self.request(a, 0);
        }
        self.pattern[0] = (self.pattern[0] + 1) % 8;
    }

    /// `0x00AE9920` (25–35 m): the barrage / charge, the arm slam when angry.
    fn pattern_mid(&mut self) {
        const NORMAL: [u32; 8] = [0x14, 3, 3, 0x14, 3, 0x14, 0x14, 3];
        const ANGRY: [u32; 8] = [0x16, 0x16, 3, 0x16, 0x16, 3, 0x16, 0x16];
        let i = (self.pattern[1] & 7) as usize;
        let angry = (self.set_type == 0 && (self.hp as f32 <= self.max_hp as f32 * 0.5 || self.legs_half.iter().any(|h| *h))) || self.set_type == 1;
        let a = if angry { ANGRY[i] } else { NORMAL[i] };
        self.request(a, 0);
        self.pattern[1] = (self.pattern[1] + 1) % 8;
    }

    /// `0x00AE9A30` (35–60 m): barrage, laser, tail, arm missiles.
    fn pattern_far(&mut self) {
        const TABLE: [u32; 8] = [0x14, 0xB, 0x1B, 0x1A, 0x1A, 0x14, 0xB, 0x1B];
        let a = TABLE[(self.pattern[2] & 7) as usize];
        // `0x1A` (`0x00AF4780`, `2064`): the arm missiles' long version.
        let a = if a == action::ARM_MISSILES2 { action::ARM_MISSILES } else { a };
        self.request(a, 0);
        self.pattern[2] = (self.pattern[2] + 1) % 8;
    }

    /// The wait's timer by difficulty (`[0x248]`: 90 / 30 / 10 frames).
    fn wait_timer(&self) -> f32 {
        by_difficulty(self.difficulty, 90.0, 30.0, 10.0)
    }

    fn arm_cooldown(&mut self, normal: f32) {
        self.cooldown = by_difficulty(self.difficulty, normal, 30.0, 6.0);
    }

    /// The action dispatcher (`0x00B016A0`).
    fn execute(&mut self, input: &TickIn, out: &mut TickOut) {
        let dt = input.time;
        let t = input.target;
        match self.action {
            action::WAIT => {
                if self.step == 0 {
                    if self.weak {
                        self.play(0xDC, 0.267, 1.0);
                    } else {
                        self.play_pair(0x05, 0x06, 0.267, 1.0);
                    }
                    self.timer = self.wait_timer();
                    self.step = 1;
                    self.count = 0;
                }
                if self.difficulty < 2 && self.count == 0 && t.hdist2 <= 1600.0 {
                    self.count = 1;
                    self.timer = 240.0;
                }
                if self.timer > 0.0 {
                    // (The exe's frame delta is never exactly 1: the timer
                    // ends below zero.)
                    self.timer -= dt;
                    if self.timer <= 0.0 {
                        self.timer = -1e-3;
                    }
                }
            }
            action::WALK => self.walk(),
            action::LEAP => self.leap(input),
            action::CHARGE => self.charge(input, out),
            action::MISSILES => self.missiles_shoulder(input),
            action::HOP | action::HOP_BACK => {
                if self.step == 0 {
                    self.play(0x1E, 0.167, if self.action == action::HOP_BACK { 1.3 } else { 1.0 });
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::TURN_R90 | action::TURN_R180 | action::TURN_L90 | action::TURN_L180 => {
                if self.step == 0 {
                    let (far, near) = match self.action {
                        action::TURN_R90 => (0x2B, 0x30),
                        action::TURN_R180 => (0x2D, 0x32),
                        action::TURN_L90 => (0x2C, 0x31),
                        _ => (0x2E, 0x33),
                    };
                    let speed = if self.rng.int(0, 1) == 1 { 1.2 } else { 0.9 };
                    self.play_pair(far, near, 0.267, speed);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
                if self.flag(0) && t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 0.5 * DEG);
                }
            }
            action::LASER => self.laser(input),
            action::ROAR => {
                if self.step == 0 {
                    self.play_pair(0x07, 0x08, 0.267, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    self.roar_cooldown = 3600.0;
                }
            }
            action::STOMP_R | action::STOMP_L => self.stomp(input),
            action::BARRAGE => self.barrage(input),
            action::ARM_SLAM => self.arm_slam(input),
            action::BLADE_SLAM => self.blade_slam(input),
            action::LASER2 => self.laser2(input),
            action::ARM_MISSILES => self.arm_missiles(input),
            action::TAIL | action::TAIL2 => self.tail(input),
            action::JUMP => self.jump(input),
            action::TAIL_HIT => self.reaction(0xA7, input),
            action::STAGGER => self.reaction(0xB0, input),
            action::LEG_L => self.reaction(0xB2, input),
            action::LEG_R => self.reaction(0xB3, input),
            action::ARM_STUCK => self.reaction(0xB1, input),
            action::QTE => self.qte(),
            action::PART_HEAD | action::PART_TAIL | action::PART_LFOOT | action::PART_RFOOT => self.sever(),
            action::ARMLESS => {
                if self.step == 0 {
                    self.play(0x10B, 0.0, 1.0);
                    self.step = 1;
                }
            }
            action::CUT | action::EVENT => {}
            _ => self.set_wait(),
        }
    }

    /// `0x00AF0630`: walk start, five loops, stop; turning toward Raiden
    /// (0.1, 0.01°, 0.6°).
    fn walk(&mut self) {
        match self.step {
            0 => {
                self.play_pair(0x10, 0x1F, 0.267, 1.0);
                self.timer = self.rng.int(1, 5) as f32 * 60.0;
                self.count = 0;
                self.step = 1;
            }
            1 if self.finished() => {
                self.play_pair(0x11, 0x20, 0.0167, 1.0);
                self.step = 2;
            }
            2 => {
                if self.motion_end() {
                    self.count += 1;
                    if self.count > 4 {
                        self.play_pair(0x12, 0x21, 0.5, 1.0);
                        self.step = 3;
                    }
                }
            }
            3 if self.finished() => self.set_wait(),
            _ => {}
        }
        if self.step < 3 {
            self.turn(0.1, 0.01 * DEG, 0.6 * DEG);
        }
    }

    /// `0x00AFD4E0`: the leap along a curve to a point within 10 m of
    /// Raiden on his line (from frame 110 of `0060`), `0061` in the air,
    /// `0062` landing; weak, to an end of the arena (`(95, 10.17, 74)` / `(105, 10.4, −77.52)`), then the
    /// laser 2. DEVIATION: the curve (`0x00AFB2B0`) is a parabola, peak
    /// *inferred* 12 m.
    fn leap(&mut self, input: &TickIn) {
        let dt = input.time;
        let t = input.target;
        match self.step {
            0 => {
                self.play(0x0A, 0.267, 1.0);
                // `0x00AFD4E0` step 0: by default Raiden's position moved
                // `Lcg(−10, 10)` m along the line from RAY to him. Then
                // `0x00AFB020` looks for a point of the enemy's route
                // (`+0x7D8`, the set's route slot: `<phase>_path%02x.bin`,
                // `0x00C75F70`) more than 40 m away, within ±80° of
                // straight away from Raiden (else any direction), in sight
                // 5 m up; RAY's set has no route (PathNo −1: the empty
                // `pa15_path.bin`), so the default holds.
                let line = (t.pos - self.body.pos).normalize_or(Vec3::Z);
                let mut to = t.pos + line * self.rng.int(-10, 10) as f32;
                if self.weak {
                    to = if self.body.pos.z <= 0.0 { Vec3::new(95.0, 10.17, 74.0) } else { Vec3::new(105.0, 10.4, -77.52) };
                }
                let dist = Vec2::new(to.x - self.body.pos.x, to.z - self.body.pos.z).length();
                let frames = 60.0 + (dist - 30.0).max(0.0) * 0.5;
                self.path = None;
                self.saved = to;
                self.timer2 = frames;
                self.count2 = 0;
                self.step = 1;
            }
            1 | 3 => {
                if self.step == 1 && self.frame() > 110.0 && self.path.is_none() {
                    self.path = Some((self.body.pos, self.saved, 0.0, self.timer2));
                }
                if self.path.is_some() {
                    self.follow_path(input, 12.0);
                }
                if self.step == 1 && self.finished() {
                    self.play(0x0B, 0.0333, 1.0);
                    self.step = 3;
                }
                if self.step == 3 && self.path.is_none() {
                    self.play(0x0C, 0.0833, 1.0);
                    self.step = 5;
                }
            }
            5 if self.finished() => {
                self.set_wait();
                if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 1600.0 {
                    self.request(if self.laser2_used { action::LASER } else { action::LASER2 }, 0);
                }
                if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 3600.0 && self.rng.int(0, 1) != 0 {
                    self.request(action::CHARGE, 0);
                }
                if self.weak {
                    self.request(action::LASER2, 0);
                }
            }
            _ => {}
        }
        let _ = dt;
        if self.step == 3 {
            self.turn(0.1, 0.01 * DEG, 2.0 * DEG);
        }
    }

    /// Moves along `path` (progress `+2 / frames` per frame to 2, as `[0x24A]`).
    fn follow_path(&mut self, input: &TickIn, peak: f32) {
        let Some((from, to, p, frames)) = self.path else { return };
        let p = (p + 2.0 / frames.max(1.0) * input.time).min(2.0);
        let k = p * 0.5;
        let mut pos = from.lerp(to, k);
        pos.y = from.y + (to.y - from.y) * k + 4.0 * peak * k * (1.0 - k);
        self.body.pos = pos;
        self.body.vel_y = 0.0;
        if p >= 2.0 {
            self.path = None;
            // Settle on the ground below.
            if let Some(h) = input.world.raycast(self.body.pos + Vec3::Y * 6.0, Vec3::NEG_Y, 40.0).filter(|h| h.normal.y > 0.7) {
                self.body.pos.y = h.point.y;
                self.body.grounded = true;
            }
        } else {
            self.path = Some((from, to, p, frames));
        }
    }

    /// `0x00AEBF20`: the charge (`2100` → `2101` up to 480 f → `2102`),
    /// turning into Raiden (speed ×1.15 / ×1.3 when far on Hard+).
    fn charge(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        if self.step != 0 && self.hit_flag {
            self.hit_flag = false;
            self.request(action::STAGGER, 0);
            return;
        }
        let (turn_start, rate, per_frame) = match self.difficulty {
            2 => (10.0 * DEG, 0.12, 1.0 * DEG),
            d if d > 2 => (14.0 * DEG, 0.15, 2.0 * DEG),
            _ => (7.0 * DEG, 0.1, 0.5 * DEG),
        };
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                let mut speed = 1.0;
                if self.difficulty > 1 {
                    if t.hdist2 > 3025.0 {
                        speed = 1.15;
                    }
                    if t.hdist2 > 6400.0 {
                        speed = 1.3;
                    }
                }
                self.timer2 = speed;
                self.play(0x16, 0.267, speed);
                self.timer = 600.0;
                self.hit_flag = false;
                self.step = 2;
            }
            2 => {
                if self.finished() {
                    self.step = 3;
                }
                if self.flag(0) {
                    self.turn(0.3, 0.01 * DEG, turn_start);
                }
            }
            3 => {
                self.play(0x17, 0.0, self.timer2);
                self.timer = 480.0;
                self.step = 4;
            }
            4 => {
                self.timer -= dt;
                if t.abs_rel_yaw > 90.0 * DEG || self.timer < 0.0 {
                    self.step = 5;
                }
                self.turn(rate, 0.01 * DEG, dt * per_frame);
            }
            5 => {
                self.timer = 20.0;
                self.step = 6;
            }
            6 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.play(0x18, 0.267, 1.0);
                    self.count2 += 1;
                    self.step = 8;
                }
            }
            8 if self.finished() => {
                self.set_wait();
                out.sounds.push((0.0, "em0200_se_foot_walk_stop".into()));
            }
            _ => {}
        }
    }

    /// Tube direction and position of a missile bone.
    fn tube(&self, id: i16) -> Option<(Vec3, Vec3)> {
        let m = self.bone_world(id)?;
        Some((m.w_axis.truncate(), m.z_axis.truncate().normalize_or_zero()))
    }

    /// `0x00AF0AC0`: `0080`; from frame 15, a missile every 5 frames from
    /// the shoulder tubes, two salvos of six (`0x3B002`, param `0x14`): the
    /// first around where RAY stood (±5 m), the second on Raiden (±1 m, often
    /// ±5 more).
    fn missiles_shoulder(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x1D, 0.267, 1.0);
                self.timer2 = 0.0;
                self.count = 0;
                self.count2 = 0;
                self.saved = self.body.pos;
                self.step = 1;
            }
            1 => {
                self.timer2 -= dt;
                if self.frame() >= 15.0 && self.timer2 < 0.0 && self.count2 < 2 {
                    if let Some((from, dir)) = self.tube(SHOULDER_TUBES[self.count as usize % 6]) {
                        let mut target = self.saved + Vec3::new(self.rng.float(-5.0, 5.0), 0.0, self.rng.float(-5.0, 5.0));
                        if self.count2 & 1 != 0 {
                            target = t.pos + Vec3::new(self.rng.float(-1.0, 1.0), 0.0, self.rng.float(-1.0, 1.0));
                            if self.rng.int(0, 3) != 0 {
                                target += Vec3::new(self.rng.float(-5.0, 5.0), 0.0, self.rng.float(-5.0, 5.0));
                            }
                        }
                        self.missiles.push(MissileReq { from, dir, target, param: 0x14, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
                    }
                    self.count += 1;
                    self.timer2 = 5.0;
                    if self.count > 5 {
                        self.count2 += 1;
                        self.count = 0;
                    }
                }
                if self.motion_end() {
                    self.set_wait();
                    if self.cooldown < 0.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 50.0 * DEG {
                        self.request(action::TAIL, 0);
                        if self.rng.int(0, 2) == 1 {
                            self.request(action::CHARGE, 0);
                        }
                        if self.rng.int(0, 2) == 1 {
                            self.request(action::BARRAGE, 0);
                        }
                    }
                }
            }
            _ => {}
        }
        self.turn(0.1, 0.01 * DEG, 0.2 * DEG);
    }

    /// `0x00AF95F0`: the head laser (`2020` → `2021` 30 f → `2022`), the
    /// beam from frame 60 to 207 and 268 to 450 of `2022` (param `0x15`),
    /// turning 1° a frame while Raiden is beyond 20 m.
    fn laser(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x70, 0.267, 1.0);
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
                if t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
                }
            }
            2 => {
                self.play(0x71, 0.0833, 1.0);
                self.timer = 30.0;
                self.step = 3;
            }
            3 => {
                self.timer -= dt;
                if self.finished() || self.timer < 0.0 {
                    self.step = 4;
                }
                if t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
                }
            }
            4 => {
                self.play(0x72, 0.0833, 1.0);
                self.step = 5;
            }
            5 => {
                if self.crossed(60.0) || self.crossed(268.0) {
                    if self.beam.is_none() {
                        self.laser_flag();
                    }
                    self.beam = Some(Beam { param: 0x15, aim: None });
                }
                if self.crossed(207.0) || self.crossed(450.0) {
                    self.beam = None;
                }
                if self.finished() {
                    self.beam = None;
                    self.set_wait();
                    self.arm_cooldown(60.0);
                }
                if t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
                }
            }
            _ => {}
        }
    }

    /// `0x00AFDCF0` / `0x00AFE400`: lift the foot (`2230` mid / `2234` near
    /// / `2238` far by the foot's distance to Raiden), stomp once or twice
    /// (`2231`..), recover (`2232`..); hit in the stuck window → the leg
    /// gives (`0x28` / `0x29`).
    fn stomp(&mut self, input: &TickIn) {
        let right = self.action == action::STOMP_R;
        if (3..=5).contains(&self.step) && self.hit_flag {
            self.hit_flag = false;
            self.request(if right { action::LEG_R } else { action::LEG_L }, 0);
            return;
        }
        let foot = if right { RIGHT_FOOT } else { LEFT_FOOT };
        let base: u32 = if right { 0x52 } else { 0x5B };
        // Layer weight `+0x924` from the foot's distance (0 near .. 2 far).
        let t = input.target;
        let d = self.bone_pos(foot).map_or(20.0, |p| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length());
        let w = if d < 10.97 {
            0.0
        } else if d < 19.4 {
            (d - 10.97) * 0.118624
        } else if d < 30.75 {
            (d - 19.4) * 0.0881057 + 1.0
        } else {
            2.0
        };
        if self.flag(0) {
            self.timer2 += (w - self.timer2) * 0.3;
        }
        // Layers 0 near (`2234`), 1 mid (`2230`), 2 far (`2238`).
        let layer = |w: f32, k: u32| -> u32 {
            let off = match (w + 0.5) as u32 {
                0 => 3,
                1 => 0,
                _ => 6,
            };
            base + off + k
        };
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                self.timer2 = 1.0;
                self.count = if self.rng.int(0, 3) == 1 { 2 } else { 1 };
                self.hit_flag = false;
                self.play(layer(self.timer2, 0), 0.5, 0.9);
                self.step = 1;
            }
            1 if self.finished() => {
                self.count -= 1;
                self.step = 2;
            }
            2 => {
                self.play(layer(self.timer2, 1), 0.0833, 1.0);
                self.step = 3;
            }
            3 if self.finished() => {
                self.count -= 1;
                let far = Vec2::new(t.pos.x - self.body.pos.x, t.pos.z - self.body.pos.z).length() > 35.75;
                self.step = if self.count > 0 && !far { 2 } else { 4 };
            }
            4 => {
                self.play(layer(self.timer2, 2), 0.0833, 1.0);
                self.step = 5;
            }
            5 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        // Turn so the locator `0xF00` (the stomping foot's line) faces Raiden.
        if self.flag(0) && self.step <= 1 {
            self.turn(0.1, 0.1 * DEG, 3.0 * DEG);
        }
    }

    /// `0x00AFEB10`: `2000`; `2001` marks six points 5–8 m from Raiden toward
    /// RAY (±8 m) every 4 frames for 39 frames, `2001` again firing one
    /// shoulder missile at each mark every 3 frames (78 frames), `2002`.
    fn barrage(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x69, 0.267, 1.0);
                self.step = 1;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer2 = 4.0;
                self.timer = 39.0;
                self.marks.clear();
                self.step = 3;
            }
            3 => {
                self.timer -= dt;
                self.timer2 -= dt;
                if self.timer2 < 0.0 && self.marks.len() < 6 {
                    self.timer2 += 4.0;
                    let away = (self.body.pos - t.pos).with_y(0.0).normalize_or_zero();
                    let d = self.rng.float(0.0, 3.0) + 5.0;
                    let p = t.pos + away * d + Vec3::new(self.rng.float(-8.0, 8.0), 0.0, self.rng.float(-8.0, 8.0));
                    self.marks.push(p);
                }
                if self.timer < 0.0 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer = 78.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 5;
            }
            5 => {
                self.timer2 -= dt;
                if self.timer2 < 0.0 && (self.count as usize) < self.marks.len().min(6) {
                    let i = self.count as usize;
                    if let Some((from, dir)) = self.tube(SHOULDER_TUBES[i % 6]) {
                        self.missiles.push(MissileReq { from, dir, target: self.marks[i], param: 0x14, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
                    }
                    self.set_flag(flag::BARRAGE);
                    self.count += 1;
                    self.timer2 = 3.0;
                }
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 6;
                }
            }
            6 => {
                self.play(0x6B, 0.0833, 1.0);
                self.step = 7;
            }
            7 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
    }

    /// `0x00AF2480`: the arm slam (`2400` → `2401` ×2 speed → `2402` ×1.4),
    /// keeping about 30 m from Raiden while flag 10 is up; hit while slamming
    /// → stuck (`0x2A`).
    fn arm_slam(&mut self, input: &TickIn) {
        if (1..6).contains(&self.step) && self.hit_flag {
            self.hit_flag = false;
            self.request(action::ARM_STUCK, 0);
            return;
        }
        let t = input.target;
        match self.step {
            0 => {
                self.play(0x74, 0.0833, 1.0);
                self.hit_flag = false;
                self.step = 1;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x75, 0.0, 2.0);
                self.step = 3;
            }
            3 if self.finished() => self.step = 4,
            4 => {
                self.play(0x76, 0.0833, 1.4);
                self.step = 5;
            }
            5 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        // Homing (flag 10): close in to 30 m during the wind-up.
        if self.flag(10) && self.step == 1 {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let len = d.length();
            if len > 30.0 {
                self.body.pos -= d / len * (len - 30.0) * 0.01 * input.time;
            }
        }
        if self.flag(0) && t.hdist2 >= 225.0 && t.abs_rel_yaw > 5.0 * DEG {
            self.turn(0.1, 0.01 * DEG, 5.0 * DEG);
        }
    }

    /// `0x00AF2B30`: the blade-arm slam `2440` → `2442`; flag 0x19 shows the
    /// parry marker at `0xF00` + 8.7 m; at flag 10 with the blade within
    /// 16 m of Raiden the world slows (`FUN_00B7AB80(60, 0.01)`). Its `No`
    /// 0x10 hit is the one the parry turns into the QTE (hit kind 3).
    fn blade_slam(&mut self, input: &TickIn) {
        let t = input.target;
        match self.step {
            0 => {
                self.set_flag(flag::BLADE_SLAM);
                self.count = self.rng.int(0, 1) + 1;
                self.hit_flag = false;
                self.play(0x98, 0.267, 1.0);
                self.step = 2;
            }
            2 => {
                if self.flag(10) {
                    if let Some(m) = self.bone_world(PARTNER_BONE) {
                        let tip = m.transform_point3(Vec3::new(0.0, 0.0, 8.7));
                        if Vec2::new(tip.x - t.pos.x, tip.z - t.pos.z).length() < 16.0 && self.crossed_flag(10) {
                            self.slow = Some((60.0, 0.01));
                        }
                    }
                }
                if self.finished() {
                    self.step = 3;
                }
            }
            3 => {
                self.play(0x9A, 0.0167, 1.0);
                self.step = 4;
            }
            4 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        // Homing (flag 0): the locator toward Raiden (10 % a frame, at most
        // 0.1 m), turning hard. DEVIATION: weak, at most 0.3 m — our arena's
        // invisible walls keep Raiden ~35 m from where RAY lands, beyond the
        // exe's 7 m of homing (*inferred* fix so the parry can happen).
        if self.flag(0) {
            if let Some(p) = self.bone_pos(PARTNER_BONE) {
                let mut d = (t.pos - p).with_y(0.0) * 0.1;
                if d.length_squared() > 0.01 {
                    d = d.normalize() * 0.1;
                }
                self.body.pos += d * input.time;
            }
            // Weak: a lunge to 24 m of Raiden (0.5 m a frame).
            let to = (t.pos - self.body.pos).with_y(0.0);
            if self.weak && to.length() > 24.0 {
                self.body.pos += to.normalize() * (to.length() - 24.0).min(0.5) * input.time;
            }
            self.turn(0.3, 0.01 * DEG, 16.0 * DEG);
        }
    }

    /// `Em0200_actLaser` / `actLaser2` when the beam bullet is created: phase
    /// flag 0x30, or 0x31 when 0x30 is already up (`0x00C81C60`).
    fn laser_flag(&mut self) {
        self.set_flag(if self.lasered { flag::LASER_AGAIN } else { flag::LASER });
        self.lasered = true;
    }

    /// Queues a phase flag for the trigger system (drained every tick by
    /// `radio::collect_flags`).
    fn set_flag(&mut self, f: u32) {
        if !self.flags.contains(&f) {
            self.flags.push(f);
        }
    }

    /// Flag `bit` came up in the last step.
    fn crossed_flag(&self, bit: u32) -> bool {
        let Some(tr) = &self.motion.cur else { return false };
        let s0 = (self.last_step.0 / 60.0).max(0.0);
        let (a0, a1) = tr.seq.flags_at(s0);
        let prev = if bit < 32 { a0 & (1 << bit) != 0 } else { a1 & (1 << (bit - 32)) != 0 };
        self.flag(bit) && (!prev || self.last_step.0 <= 0.0)
    }

    /// `0x00AF3100`: the sweeping laser: charge `2026`, aim `2027` (15 f,
    /// the aim point follows Raiden 10 m beyond him at ≤ 3 m a frame), fire
    /// `2028` (beam `0xBA`, param `0x16`), sweep `2029` (180 f), twice, end
    /// `202A`; weak it repeats.
    fn laser2(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x7C, 0.267, 1.0);
                self.beam = None;
                self.count3 = 2;
                self.laser2_used = true;
                self.aim = t.pos;
                self.step = 1;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x7D, 0.267, 1.0);
                self.timer = 15.0;
                self.step = 3;
            }
            3 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 4;
                }
                let away = (t.pos - self.body.pos).with_y(0.0).normalize_or_zero();
                let want = t.pos + away * 10.0;
                let mut d = (want - self.aim) * 0.1;
                if d.length_squared() > 9.0 {
                    d = d.normalize() * 3.0;
                }
                self.aim += d * dt;
            }
            4 => {
                self.play(0x7E, 0.0, 1.0);
                if self.beam.is_none() {
                    self.laser_flag();
                }
                self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
                self.step = 5;
            }
            5 if self.finished() => self.step = 6,
            6 => {
                self.play(0x7F, 0.0, 1.0);
                self.timer = 180.0;
                self.timer2 = 0.0;
                self.aim_vel = (t.pos - self.aim).with_y(0.0).normalize_or_zero() * 0.2;
                self.step = 7;
            }
            7 => {
                // Sweep: drift toward Raiden with a wobble, 0.03 m a frame.
                self.aim += self.aim_vel * self.timer2.cos() * 0.8 * dt;
                self.timer2 = wrap(self.timer2 + 2.0 * DEG * dt);
                let to = (t.pos - self.aim).with_y(0.0).normalize_or_zero();
                self.aim += to * 0.03 * 60.0 * dt * 0.5;
                self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.count3 -= 1;
                    self.step = if self.weak {
                        8
                    } else if self.count3 < 1 || t.hdist2 <= 625.0 {
                        10
                    } else {
                        8
                    };
                }
            }
            8 => {
                self.play(0x7D, 0.0833, 1.0);
                self.beam = None;
                self.timer = 30.0;
                self.step = 9;
            }
            9 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 2;
                }
            }
            10 => {
                self.play(0x80, 0.0833, 1.0);
                self.beam = None;
                self.step = 11;
            }
            11 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        if self.flag(0) && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
        }
    }

    /// `0x00AF4190`: arm pods open (`2060`), `2061` for 540 frames firing a
    /// missile every 20 frames (15 with `SetType` ≠ 0) from the pods
    /// `0x806`..`0x815` (`0x3B003`, param `0x13`): 50 m up, then on Raiden;
    /// `2062` closes.
    fn arm_missiles(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x82, 0.267, 1.0);
                self.beam = None;
                self.step = 1;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x83, 0.0, 1.0);
                self.timer = 540.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 3;
            }
            3 => {
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    if let Some((from, dir)) = self.tube(ARM_PODS[self.count as usize % 16]) {
                        self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x13, speed: 2.0, kind: MissileKind::Arm, range: 800.0, damage: None });
                    }
                    self.set_flag(flag::ARM_MISSILES);
                    self.count = (self.count + 1) % 16;
                    self.timer2 = if self.set_type == 0 { 20.0 } else { 15.0 };
                }
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0x85, 0.0833, 1.0);
                self.step = 5;
            }
            5 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        self.turn(0.1, 0.01 * DEG, 0.5 * DEG);
    }

    /// `0x00AF4CD0`: two tail swipes (`2040` then `2050`, or the other way
    /// round); within 30 m after the first it stops (missiles / leap); hit →
    /// `0x26` and a half turn.
    fn tail(&mut self, input: &TickIn) {
        let t = input.target;
        if self.step != 0 && self.hit_flag {
            self.hit_flag = false;
            self.yaw = wrap(self.yaw + std::f32::consts::PI);
            self.request(action::TAIL_HIT, 0);
            return;
        }
        let first = if self.action == action::TAIL2 { 0x8A } else { 0x89 };
        let second = if self.action == action::TAIL2 { 0x89 } else { 0x8A };
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                self.play(first, 0.267, 1.0);
                self.hit_flag = false;
                self.step = 1;
            }
            1 if self.finished() => {
                if t.hdist2 <= 900.0 {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                    let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                    self.request(a, 0);
                } else {
                    self.play(second, 0.267, 1.0);
                    self.step = 3;
                }
            }
            3 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {}
        }
        if self.flag(0) {
            self.turn(0.1, 0.01 * DEG, 10.0 * DEG);
        }
    }

    /// `0x00AF52A0`: jumps toward Raiden (`2302` / `2300` crouch, `2303` /
    /// `2301` landing on him, 1–2 times, 2–3 on Hard+), homing to within
    /// 11 m (flag 0x19); the press (`2307`, `2308`, lying `2309` 300 f,
    /// getting up `230A`) when he is near. Hit while jumping → stagger.
    fn jump(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step > 1 && self.step < 9 && self.hit_flag {
            self.hit_flag = false;
            self.request(action::STAGGER, 0);
            return;
        }
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                self.count = self.rng.int(0, 1) + 1;
                if self.difficulty > 1 {
                    self.count = self.rng.int(0, 2) + 2;
                }
                self.step = 1;
                self.jump_crouch();
            }
            1 => self.jump_crouch(),
            2 if self.finished() => self.step = 3,
            3 => {
                let id = if (self.reactions > 1 || self.difficulty > 1) && self.rng.int(0, 2) != 0 { 0x8D } else { 0x90 };
                self.play(id, 0.267, 1.0);
                self.hit_flag = false;
                self.step = 4;
            }
            4 => {
                if self.flag(4) {
                    if self.count >= 1 && t.abs_rel_yaw < 120.0 * DEG && t.dist2 <= 900.0 {
                        self.step = 1;
                    } else if self.count < 2 && t.abs_rel_yaw < 40.0 * DEG && t.dist2 > 625.0 {
                        self.step = 5;
                    }
                }
                if self.step == 4 && self.finished() {
                    self.set_wait();
                    self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
                }
            }
            5 => {
                self.play(0x92, 0.133, 1.0);
                self.step = 6;
            }
            6 if self.finished() => self.step = 7,
            7 => {
                self.play(0x93, 0.0333, 1.0);
                self.step = 8;
            }
            8 if self.finished() => self.step = 9,
            9 => {
                self.play(0x94, 0.0667, 1.0);
                self.timer = by_difficulty(self.difficulty, 300.0, 60.0, 0.0);
                self.step = 10;
            }
            10 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 11;
                }
            }
            11 => {
                self.play(0x95, 0.0667, 1.0);
                self.step = 12;
            }
            12 if self.finished() => {
                self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
                self.set_wait();
            }
            _ => {}
        }
        // Homing (flag 0x19) while airborne: toward 11 m (10 m for the press).
        if self.flag(0x19) {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let keep = if self.step >= 6 { 10.0 } else { 11.0 };
            let len = d.length();
            if len > keep && matches!(self.step, 2 | 4 | 6 | 8) {
                let mut v = -d / len * (len - keep) * 0.4;
                if v.length() > 0.5 {
                    v = v.normalize() * 0.5;
                }
                self.body.pos += v * dt;
            }
        }
        if self.flag(0) && t.dist2 > 225.0 {
            self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
        }
    }

    fn jump_crouch(&mut self) {
        let id = if self.reactions > 1 && self.rng.int(0, 2) != 0 { 0x8C } else { 0x8F };
        self.play(id, 0.267, 1.0);
        self.count -= 1;
        self.hit_flag = false;
        self.step = 2;
    }

    /// The reactions (`0x00AF6180` tail `4010`, `0x00AF6240` stagger `4020`,
    /// `0x00AF63A0` legs `4430` / `4440`, `0x00AF6520` arm `4420`), then the
    /// missiles or a leap.
    fn reaction(&mut self, id: u32, input: &TickIn) {
        match self.step {
            0 => {
                self.play(id, 0.167, 1.0);
                self.beam = None;
                self.path = None;
                self.reactions += 1;
                self.step = 1;
            }
            1 if self.finished() => {
                self.set_wait();
                self.arm_cooldown(60.0);
                if self.action == action::TAIL_HIT {
                    self.request(action::ROAR, 0);
                    return;
                }
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                self.request(a, 0);
                let t = input.target;
                if self.action == action::STAGGER && self.rng.int(0, 2) == 1 && t.abs_rel_yaw < 60.0 * DEG && t.dist2 <= 1600.0 {
                    self.request(action::JUMP, 0);
                }
                if self.weak {
                    self.request(action::LEAP, 0);
                }
            }
            _ => {}
        }
    }

    /// `0x00B00770`: RAY's side of the QTE, its steps following Raiden's
    /// (`FUN_00A8CAC0` of the partner): `9060`, the struggle `9061` (frame
    /// from Raiden's push), the throw `9063`, `9064`, then the arm run and
    /// cut `90C0`..`90C8` (teleported to (64, 11, 0) facing +X at `90C0`,
    /// to (98.04, 10.2, −25.3) at `90C7`); the arm is gone at `90C5`.
    fn qte(&mut self) {
        let ps = self.partner_step;
        match self.step {
            0 => {
                self.beam = None;
                self.path = None;
                self.play(0xFC, 0.0, 1.0);
                self.step = 1;
            }
            1 => {
                if ps >= 2 && self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0xFD, 0.0, 0.0);
                self.step = 3;
            }
            3 => {
                // The struggle: RAY's motion goes with Raiden's push.
                self.speed = self.partner_weight.clamp(0.0, 1.0);
                if ps >= 4 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0xFE, 0.0333, 1.0);
                self.step = 5;
            }
            5 if ps >= 6 && self.finished() => self.step = 6,
            6 => {
                self.play(0xFF, 0.0333, 0.0);
                self.step = 7;
            }
            7 => {
                // `FUN_00A95EE0(0, partner)`: in step with Raiden's `9064`.
                self.speed = self.partner_weight.clamp(0.0, 1.0);
                if ps >= 8 {
                    self.step = 8;
                }
            }
            8 => {
                self.play(0x100, 0.0, 1.0);
                self.body.pos = Vec3::new(64.0, 11.0, 0.0);
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.step = 9;
            }
            9 if self.finished() => self.step = 10,
            10 => {
                self.play(0x101, 0.0, 1.0);
                self.step = 11;
            }
            11 if self.finished() => self.step = 12,
            12 => {
                self.play(0x102, 0.0, 1.0);
                self.step = 13;
            }
            13 if self.finished() => self.step = 14,
            14 => {
                self.play(0x103, 0.0, 1.0);
                self.step = 15;
            }
            15 if self.finished() => self.step = 16,
            16 => {
                self.play(0x104, 0.0, 1.0);
                self.step = 17;
            }
            17 if self.finished() => self.step = 18,
            18 => {
                self.play(0x105, 0.0, 1.0);
                self.step = 19;
            }
            19 if self.finished() => self.step = 20,
            20 => {
                self.play(0x106, 0.0, 1.0);
                self.step = 21;
            }
            21 => {
                if self.flag(10) && !self.hidden.contains(&"right_arm") {
                    // The arm comes off (`kata_R`, `right_arm` hidden, the cap
                    // `qterh` shown).
                    self.hidden.extend(["right_arm", "kata_R", "sword_R", "wp_ar"]);
                }
                if self.finished() {
                    self.step = 22;
                }
            }
            22 => {
                self.play(0x107, 0.0, 1.0);
                self.step = 23;
            }
            23 if self.finished() => self.step = 24,
            24 => {
                self.play(0x108, 0.0, 1.0);
                self.body.pos = Vec3::new(98.04, 10.2, -25.3);
                self.yaw = 0.0;
                self.step = 25;
            }
            25 if self.finished() => self.step = 26,
            26 => {
                self.play(0x109, 0.0, 1.0);
                self.step = 27;
            }
            27 if self.finished() => {
                self.request(action::ARMLESS, 0);
            }
            _ => {}
        }
    }

    /// One of the run's missiles (`0x0054B430` / `0x0054BC30`): from left-arm
    /// pod `pod` along its bone, toward lane point `point`, homing on Raiden
    /// (`FUN_0043FED0(player, 0, 0)`).
    fn fire_run_missile(&mut self, pod: usize, point: usize, up: bool) {
        if let Some((from, dir)) = self.tube(ARM_PODS[pod % 16]) {
            self.missiles.push(MissileReq { from, dir, target: run_point(point, up), param: 0, speed: RUN_MISSILE_SPEED, kind: MissileKind::Arm, range: RUN_MISSILE_RANGE, damage: Some(RUN_MISSILE_DAMAGE) });
        }
    }

    /// `0x0054B430` (roof action 0xE): unit `0x52` (`4f28`, no blend); in
    /// its `Flag0` bit-10 windows a missile every frame, every 10 frames in
    /// the bit-25 windows (`+0x924`), from pods `0x806`.. in turn (`+0x940`,
    /// 16) toward the lane's first 27 points (`+0x948`); at the unit's end
    /// the action-end callback (`0x00547EF0`, `+0x4A0` = 1) starts 0xF.
    fn run_pods(&mut self, input: &TickIn) {
        let dt = input.time;
        if self.step == 0 {
            self.play(0x52, 0.0, 1.0);
            self.timer2 = 0.0;
            self.count = 0;
            self.count3 = 0;
            self.step = 1;
        }
        if self.finished() {
            self.request(action::R2_RUN_LOOP, 0);
            return;
        }
        let slow = self.flag(25);
        if self.flag(10) || slow {
            self.timer2 -= dt;
            if self.timer2 < 0.0 {
                self.fire_run_missile(self.count3 as usize, self.count as usize, false);
                self.timer2 = if slow { 10.0 } else { 1.0 };
                self.count3 = (self.count3 + 1) % 16;
                self.count = (self.count + 1) % 27;
            }
        }
    }

    /// `0x0054BC30` (roof action 0xF): the loop `0x3A` (`2068`, blend 16
    /// frames); a missile every 14 frames toward the lane's 30 points 5 m
    /// higher, every 20 skipping a pod while Raiden is within 25 m
    /// horizontally (`+0xA90` ≤ 625). Not ported: its steps 2 / 3 (range 40,
    /// every 7 frames), which nothing in R-00's flow was seen to request.
    fn run_loop(&mut self, input: &TickIn) {
        let dt = input.time;
        if self.step == 0 {
            self.play(0x3A, 0.267, 1.0);
            self.timer2 = 0.0;
            self.count = 0;
            self.count3 = 0;
            self.step = 1;
        }
        self.timer2 -= dt;
        if self.timer2 < 0.0 {
            self.fire_run_missile(self.count3 as usize, self.count as usize, true);
            self.timer2 = 14.0;
            self.count3 += 1;
            if input.target.present && input.target.hdist2 <= 625.0 {
                self.timer2 = 20.0;
                self.count3 += 1;
            }
            if self.count3 > 15 {
                self.count3 = 0;
            }
            self.count = (self.count + 1) % 30;
        }
    }

    /// `0x00558D60` (roof action 0x16): the left-arm QTE, RAY's side — units
    /// `0x65` `9050`, `0x66` `9051`, `0x67` `9052`, `0x68` `9053`, `0x69`
    /// `9054`, `0x6B` `907f`, `0x78`..`0x7B` `9080`..`9083`, each after the
    /// last ends (Raiden's `0xF8` `0x00548800` plays the partner units
    /// `0x6D`.. and the two sides set each other's steps, `FUN_00A8CB60`); on
    /// `9054` frame 8 the arm's hit bodies go (vtable `+0x358(0x18)`), on
    /// frame 142 the hand object `Em020aLeftHand` (`em0205`) is let go; after
    /// `9083` phase event 3 (`FUN_00C81E40(3)`).
    /// DEVIATION: the exe swaps the left arm (`left_arm`, `kata_L`,
    /// `missilepod_L`, `wp_al`) for the separate `em0205` object at the start
    /// and shows the cap `qtelh`; we keep RAY's own arm meshes and hide them
    /// on frame 8 of `9054` (`em0205` is not loaded).
    fn arm_qte(&mut self) {
        const UNITS: [u32; 10] = [0x65, 0x66, 0x67, 0x68, 0x69, 0x6B, 0x78, 0x79, 0x7A, 0x7B];
        if self.step == 0 {
            self.beam = None;
            self.path = None;
        }
        let i = (self.step / 2) as usize;
        if i >= UNITS.len() {
            return;
        }
        if self.step.is_multiple_of(2) {
            self.play(UNITS[i], 0.0, 1.0);
            self.step += 1;
            return;
        }
        if UNITS[i] == 0x69 && self.crossed(8.0) && !self.hidden.contains(&"left_arm") {
            self.hidden.extend(["left_arm", "kata_L", "missilepod_L", "wp_al"]);
        }
        if self.finished() {
            self.step += 1;
            if (self.step / 2) as usize >= UNITS.len() {
                self.event = Some(RayEvent::ArmCut);
            }
        }
    }

    /// Roof think: the wait picks the next attack of the cycle when its
    /// timer `+0xE84` ran out (`0x005473C0`: 5 laser, 6, 8, 7, 9, 1 move, 4
    /// missiles, 6, 1, 7, 9, 1, 4). The run is started by a hit
    /// (`start_run`), not by the think.
    fn think2(&mut self, input: &TickIn) {
        let _ = input;
        if self.action != action::R2_WAIT || self.step == 0 || self.timer > 0.0 {
            return;
        }
        const CYCLE: [u32; 13] = [5, 6, 8, 7, 9, 1, 4, 6, 1, 7, 9, 1, 4];
        // 6 / 7 are the side steps (`0x00555980`), 8 the pod salvos
        // (`0x00556010`), 9 the arm shots (`0x00557130`).
        for _ in 0..CYCLE.len() {
            let a = CYCLE[self.cycle % CYCLE.len()];
            self.cycle += 1;
            let next = match a {
                5 => Some(action::R2_LASER),
                4 => Some(action::R2_MISSILES),
                1 => Some(action::R2_MOVE),
                6 => Some(action::R2_STEP),
                7 => Some(action::R2_STEP_MID),
                8 => Some(action::R2_SALVO),
                9 => Some(action::R2_ARM_SHOTS),
                _ => None,
            };
            if let Some(n) = next {
                self.request(n, 0);
                return;
            }
        }
    }

    /// The roof's actions (`0x00559860`).
    fn execute2(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        let _ = out;
        match self.action {
            action::R2_WAIT => {
                if self.step == 0 {
                    self.play(0x08, 0.267, 1.0);
                    self.step = 1;
                    self.beam = None;
                }
                if self.timer > 0.0 {
                    self.timer -= dt;
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_MOVE => {
                // `0x0054FF60`: `6080`, x to the middle lane (310), z back to
                // 132.5; then the wait. DEVIATION: its 4 m descent after frame
                // 100 is left out (our ground follow keeps RAY on the ground).
                if self.step == 0 {
                    self.play(0x27, 0.267, 1.0);
                    self.step = 1;
                }
                let k = (0.02 * dt).min(1.0);
                self.body.pos.x += (310.0 - self.body.pos.x) * k;
                self.body.pos.z += (132.5 - self.body.pos.z) * k;
                if self.finished() || (self.body.pos.z - 132.5).abs() < 0.3 {
                    if self.stream {
                        self.stream_moved = true;
                    }
                    self.set_wait();
                    self.timer = 30.0;
                }
            }
            action::R2_MISSILES => {
                // `0x005509C0`: `6401` → `6402` (300 f, a missile at Raiden
                // every 30 f, param `0x19`) → `6403`; then 3–4 s.
                match self.step {
                    0 => {
                        self.play(0x2A, 0.267, 1.0);
                        self.timer2 = 10.0;
                        self.count3 = 0;
                        self.step = 1;
                    }
                    1 => {
                        self.timer2 -= dt;
                        if self.finished() || self.timer2 < 0.0 {
                            self.step = 2;
                        }
                    }
                    2 => {
                        self.play(0x2B, 0.167, 1.0);
                        self.timer = 300.0;
                        self.timer2 = 0.0;
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        self.timer2 -= dt;
                        if self.timer2 < 0.0 {
                            if let Some((from, dir)) = self.tube(SHOULDER_TUBES[self.count3 as usize % 6]) {
                                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x19, speed: 1.0, kind: MissileKind::Shoulder, range: 800.0, damage: None });
                            }
                            self.count3 = (self.count3 + 1) % 6;
                            self.timer2 = 30.0;
                        }
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(0x2C, 0.0, 1.0);
                        self.step = 5;
                    }
                    5 if self.finished() => {
                        self.set_wait();
                        self.timer = self.rng.float(3.0, 4.0) * 60.0;
                    }
                    _ => {}
                }
            }
            action::R2_LASER => {
                // `0x005552E0`: `6200` → `6201` (240 f) → `6202`, beams at
                // frames 40–200 and 260–450 (param `0x1A`).
                match self.step {
                    0 => {
                        self.play(0x09, 0.267, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(0x0A, 0.267, 1.0);
                        self.timer = 240.0;
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(0x0B, 0.267, 1.0);
                        self.step = 5;
                    }
                    5 => {
                        if self.crossed(40.0) || self.crossed(260.0) {
                            self.beam = Some(Beam { param: 0x1A, aim: None });
                        }
                        if self.crossed(200.0) || self.crossed(450.0) {
                            self.beam = None;
                        }
                        if self.finished() {
                            self.beam = None;
                            self.set_wait();
                            self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                        }
                    }
                    _ => {}
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_STEP | action::R2_STEP_MID => {
                // `0x00555980` (actions 6 / 7): start `0x0D` / `0x10`, the
                // hold `0x0E` / `0x11` for 240 frames (60 above Hard), the end
                // `0x0F` / `0x12`; then the wait (3–4 s, 0.5–2 s on Hard, 6
                // frames above). In the units' `Flag0` bit-0 window RAY slides
                // along x — action 6 toward Raiden's x + 3 m within
                // 300.5..318.5, action 7 to the middle lane 310 — at most 0.5 m
                // a frame, z at most 1.5 m a frame (0.8 m without the lane
                // change flag `+0x20E4`) toward its lane 116.5 (table
                // `0x01881418`), its yaw at most 0.3 a frame toward `+0x20E8`.
                // DEVIATION: the step's proportional rate (`0x00FDC1F0`'s
                // result, not traced) is taken as 1: RAY moves at the cap.
                let mid = self.action == action::R2_STEP_MID;
                let units = if mid { [0x10, 0x11, 0x12] } else { [0x0D, 0x0E, 0x0F] };
                match self.step {
                    0 => {
                        self.play(units[0], 0.267, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(units[1], 0.267, 1.0);
                        self.timer = if self.difficulty > 2 { 60.0 } else { 240.0 };
                        self.step = 3;
                    }
                    3 => {
                        self.timer -= dt;
                        if self.timer < 0.0 {
                            self.step = 4;
                        }
                    }
                    4 => {
                        self.play(units[2], 0.267, 1.0);
                        self.step = 5;
                    }
                    5 => {
                        // The end eases z 0.2 a frame to the lane, snapped
                        // when the unit ends.
                        self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.2;
                        if self.finished() {
                            self.body.pos.z = ROOF_LANE_Z;
                            self.set_wait();
                            self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                        }
                    }
                    _ => {}
                }
                if self.flag(0) && t.present {
                    let goal_x = if mid { 310.0 } else { (t.pos.x + 3.0).clamp(300.5, 318.5) };
                    let step = |cur: f32, goal: f32, max: f32| -> f32 {
                        let d = goal - cur;
                        if d.abs() < 0.01 {
                            goal
                        } else {
                            cur + d.clamp(-max, max)
                        }
                    };
                    self.body.pos.x = step(self.body.pos.x, goal_x, 0.5 * dt);
                    self.body.pos.z = step(self.body.pos.z, ROOF_LANE_Z, if mid { 1.5 } else { 0.8 } * dt);
                }
            }
            action::R2_STREAM => {
                // `0x00551D10`: a missile every 5 frames from the shoulder
                // tubes along a path Raiden can run up (speeds 1.3 / 1.1 /
                // 0.9 / 0.5 by tube). DEVIATION: the paths climb the
                // `NEWTOWER` in the exe; ours arc from RAY toward Raiden.
                match self.step {
                    0 => {
                        self.play(0x2B, 0.267, 1.0);
                        self.timer2 = 0.0;
                        self.count3 = 0;
                        self.step = 1;
                    }
                    1 => {
                        self.timer2 -= dt;
                        if self.timer2 < 0.0 {
                            let i = self.count3 as usize % 6;
                            if let Some((from, dir)) = self.tube(SHOULDER_TUBES[i]) {
                                let speed = [1.3, 1.1, 0.9, 0.5, 1.1, 0.9][i];
                                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x1C, speed, kind: MissileKind::Stream, range: 800.0, damage: None });
                            }
                            self.count3 += 1;
                            // DEVIATION: every 30 frames (the exe: 5), a
                            // second's pause after six.
                            self.timer2 = if self.count3 % 6 == 0 { 60.0 } else { 30.0 };
                        }
                    }
                    _ => {}
                }
                self.turn(0.05, 1.0 * DEG, 0.5 * DEG);
            }
            action::R2_SALVO => self.salvo(input),
            action::R2_ARM_SHOTS => self.arm_shots(input),
            action::R2_STAGGER => self.reaction(0x2F, input),
            action::R2_RUN => self.run_pods(input),
            action::R2_RUN_LOOP => self.run_loop(input),
            action::R2_ARM_QTE => self.arm_qte(),
            action::R2_FINAL | action::CUT | action::EVENT => {}
            _ => self.set_wait(),
        }
    }

    /// `0x00556010` / `0x00557130`: the gun bone `0x12` pitches toward
    /// Raiden: his position in the bone's frame gives the angle
    /// −atan2(z, −y); `[0x24A]` moves toward it by 0.2^dt of the difference
    /// a frame (`_CIpow(0.2, dt)`), and is added to the bone's rotation x.
    fn aim_gun(&mut self, target: Vec3, dt: f32) {
        let Some(m) = self.bone_world(GUN_BONE) else { return };
        // The bone's own pitch is in its matrix: take it back out.
        let base = m * Mat4::from_rotation_x(-self.gun_pitch);
        let l = base.inverse().transform_point3(target);
        let want = wrap(-(l.z.atan2(-l.y)));
        let diff = wrap(want - self.gun_pitch);
        self.gun_pitch = wrap(0.2f32.powf(dt) * diff + self.gun_pitch);
    }

    /// One pod bullet from bone `id` along its forward (`0x00416E30` /
    /// `0x0043FE30`: speed m a frame, range 200), and phase flag `0x33`.
    fn fire_pod(&mut self, id: i16, speed: f32) {
        self.set_flag(0x33);
        if let Some((from, dir)) = self.tube(id) {
            self.pods.push(PodShot { from, dir, speed });
        }
    }

    /// `0x00556010` (roof action 8): the pod-bullet salvos. `0x14` (0.267 s
    /// blend) while easing to x 318 / z 116.5; `0x15` for at most 720
    /// frames: after 90 frames a bullet from pods `0x806`.. in turn every 6
    /// frames (4 above Hard), 12 (8) after each odd one, 60 after sixteen,
    /// at 0.3 m a frame; two rounds of sixteen end it; `0x15` again for 120
    /// frames while the gun's pitch returns 0.5° a frame; `0x16`; the wait
    /// (3–4 s, Hard 0.5–2 s, above 6 frames) easing to x 310 / z 116.5 by
    /// 0.06 a frame. Not ported: its steps 4 / 5 (a slower second salvo at
    /// 0.15 m a frame while RAY drifts −0.04 m a frame down to x 311.5;
    /// not entered from this function), the stream-lane effect `0x00551C80`,
    /// the abort when Raiden's `+0x354` / `+0x1FC` hold (on the missiles).
    fn salvo(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        let hard = self.difficulty > 2;
        match self.step {
            0 | 1 => {
                if self.step == 0 {
                    self.play(0x14, 0.267, 1.0);
                    self.gun_pitch = 0.0;
                    self.step = 1;
                } else if self.motion_end() {
                    self.step = 2;
                }
                // `0x00A981B0` eases: x to 318 (0.15^dt, ≤ 0.5 m), z to
                // 116.5 (0.3^dt, ≤ 1.5 m); y to `+0x20E8` (the lane height)
                // left to the ground follow.
                self.body.pos.x = approach(self.body.pos.x, 318.0, 0.15f32.powf(dt), 0.01, 0.5 * dt);
                self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z, 0.3f32.powf(dt), 0.01, 1.5 * dt);
                if t.present {
                    self.aim_gun(t.pos, dt);
                }
            }
            2 => {
                self.play(0x15, 0.0, 1.0);
                self.timer3 = 720.0;
                self.timer2 = 90.0;
                self.count = 0;
                self.count3 = 0;
                self.step = 3;
            }
            3 => {
                self.timer3 -= dt;
                if self.timer3 < 0.0 || self.count3 > 1 {
                    self.step = 6;
                    return;
                }
                if t.present {
                    self.aim_gun(t.pos, dt);
                }
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    self.fire_pod(ARM_PODS[self.count as usize % 16], 0.3);
                    self.timer2 = if hard { 4.0 } else { 6.0 };
                    self.count += 1;
                    if self.count & 1 != 0 {
                        self.timer2 = if hard { 8.0 } else { 12.0 };
                    }
                    if self.count >= 16 {
                        self.count3 += 1;
                        self.timer2 = 60.0;
                        self.count = 0;
                    }
                }
            }
            6 => {
                self.play(0x15, 0.0333, 1.0);
                self.timer = 120.0;
                self.step = 7;
            }
            7 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 8;
                }
                // Back to 0 by 0.5° a frame.
                let s = 0.5 * DEG;
                self.gun_pitch = if self.gun_pitch > 0.0 { (self.gun_pitch - s).max(0.0) } else { (self.gun_pitch + s).min(0.0) };
            }
            8 => {
                self.play(0x16, 0.1333, 1.0);
                self.step = 9;
            }
            9 => {
                if self.motion_end() {
                    self.set_wait();
                    self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                }
                self.body.pos.x += (310.0 - self.body.pos.x) * 0.06;
                self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.06;
            }
            _ => self.step = 6,
        }
    }

    /// `0x00557130` (roof action 9): eight shots from one arm. The side by
    /// `Lcg(0, 1)` (units `0x19..0x1E` / `0x20..0x25`); x toward Raiden
    /// clamped to 319..337 at the start, 300.5..318.5 in the unit's `Flag0`
    /// bit-0 window; the aim `0x1A` / `0x21`; aborted (to the end unit)
    /// when Raiden is on the other side of RAY's x; `0x1B` / `0x22` easing
    /// x to 305.5 / 312.5; `0x1C` / `0x23`: a bullet every 15 frames (8
    /// above Hard) from the side's pods (`0x807`, `0x809`.. / `0x806`,
    /// `0x808`..) at 0.3 m a frame, aimed 30 m along the pod; after eight,
    /// 90 more frames; `0x1D` / `0x24`, `0x1A` / `0x21`, `0x1E` / `0x25`;
    /// the wait (3–4 s, Hard 0.5–2 s, above 6 frames) easing to x 310 /
    /// z 116.5 by 0.05 a frame. Not ported: the stream interrupt (`+0x20FC`
    /// → action `0xC`), the arms' part toggles `0x00C4D210`. The x eases
    /// use `_CIpow` bases taken from action 8 (*inferred*: 0.15 / 0.2).
    fn arm_shots(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        let hard = self.difficulty > 2;
        let s = self.side != 0;
        let u = |a: u32, b: u32| if s { b } else { a };
        match self.step {
            0 | 1 => {
                if self.step == 0 {
                    self.side = self.rng.int(0, 1);
                    let s = self.side != 0;
                    self.play(if s { 0x20 } else { 0x19 }, 0.267, 1.0);
                    self.action_x = if t.present { t.pos.x.clamp(319.0, 337.0) } else { self.body.pos.x };
                    self.step = 1;
                } else if self.motion_end() {
                    self.step = 2;
                }
                if self.flag(0) && t.present {
                    self.action_x = t.pos.x.clamp(300.5, 318.5);
                    self.body.pos.x = approach(self.body.pos.x, self.action_x, 0.15f32.powf(dt), 0.01, 0.5 * dt);
                    self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z, 0.3f32.powf(dt), 0.01, 1.5 * dt);
                }
            }
            2 => {
                self.play(u(0x1A, 0x21), 0.267, 1.0);
                self.timer = 0.0;
                self.step = 3;
            }
            3 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 4;
                    if t.present && ((s && t.pos.x < self.body.pos.x) || (!s && self.body.pos.x < t.pos.x)) {
                        self.step = 12;
                    }
                }
            }
            4 => {
                self.play(u(0x1B, 0x22), 0.0333, 1.0);
                self.step = 5;
            }
            5 => {
                if self.motion_end() {
                    self.step = 6;
                }
                if t.present {
                    if s && self.body.pos.x <= t.pos.x && self.body.pos.x > 305.5 {
                        self.body.pos.x = approach(self.body.pos.x, 305.5, 0.2f32.powf(dt), 0.01, 0.2 * dt);
                    }
                    if !s && t.pos.x <= self.body.pos.x && self.body.pos.x < 312.5 {
                        self.body.pos.x = approach(self.body.pos.x, 312.5, 0.2f32.powf(dt), 0.01, 0.2 * dt);
                    }
                }
            }
            6 => {
                self.play(u(0x1C, 0x23), 0.0333, 1.0);
                self.timer2 = 0.0;
                self.count = 0;
                self.timer = 240.0;
                self.count2 = 0;
                self.step = 7;
            }
            7 => {
                self.timer -= dt;
                if self.count2 == 1 {
                    self.step = 8;
                    return;
                }
                self.timer2 -= dt;
                if self.timer2 < 0.0 {
                    // Side 0 shoots from the odd pods, side 1 from the even.
                    let i = self.count as usize % 8;
                    let pod = ARM_PODS[i * 2 + usize::from(!s)];
                    self.fire_pod(pod, 0.3);
                    self.timer2 = if hard { 8.0 } else { 15.0 };
                    self.count += 1;
                    if self.count > 7 {
                        self.count = 0;
                        self.timer2 += 90.0;
                        self.count2 = 1;
                    }
                }
            }
            8 => {
                self.play(u(0x1D, 0x24), 0.0333, 1.0);
                self.step = 9;
            }
            9 => {
                if self.motion_end() {
                    self.step = 10;
                }
            }
            10 => {
                self.play(u(0x1A, 0x21), 0.0333, 1.0);
                self.timer = 0.0;
                self.step = 11;
            }
            11 => {
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 12;
                }
            }
            12 => {
                self.play(u(0x1E, 0x25), 0.1333, 1.0);
                self.step = 13;
            }
            13 => {
                if self.motion_end() {
                    self.set_wait();
                    self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                }
                self.body.pos.x += (310.0 - self.body.pos.x) * 0.05;
                self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.05;
            }
            _ => self.step = 12,
        }
    }

    /// Raiden's blow on a hit body `part` (`0x00AFC7E0`): hit points (none
    /// while weak), the part pools (legs at half → `0x28` / `0x29` and the
    /// foot's blast, body pool → stagger `0x27`), the hit counters, the
    /// "hit during an attack" flag. At 0 hit points RAY turns weak
    /// (`+0x2F90`, hint `0x14`, stagger, the `5000` layer).
    pub fn take_hit(&mut self, damage: i32, part: &str) -> Vec<String> {
        let mut sounds = Vec::new();
        if !self.alive() || self.scripted() || self.run {
            return sounds;
        }
        self.caution = Caution::Battle;
        let damage = if self.weak { 0 } else { damage };
        self.hp = (self.hp - damage).max(if self.kind == RayBody::Ray01 { 0 } else { 1 });
        self.hit_flag = true;
        if self.kind == RayBody::Ray02 && self.hp < RUN_HP {
            self.start_run();
            return sounds;
        }
        if self.hp < 1 && !self.weak {
            self.weak = true;
            self.set_flag(flag::WEAK);
            self.hp = 1;
            self.beam = None;
            self.path = None;
            self.request(action::STAGGER, 0);
            sounds.push("em0200_vo_damage".into());
            return sounds;
        }
        // Part by the hit body's name (`_lreg` → left leg, `_rreg` → right,
        // the rest the body; *inferred* mapping of the exe's part ids 1/2/3).
        let p = part.to_ascii_lowercase();
        let idx = if p.starts_with("r") && (p.contains("reg") || p.contains("foot")) || p.starts_with("crfoot") {
            2
        } else if p.starts_with("l") && (p.contains("reg") || p.contains("foot")) || p.starts_with("clfoot") {
            1
        } else {
            0
        };
        let busy = matches!(self.action, action::STAGGER | action::LEG_L | action::LEG_R | action::ARM_STUCK | action::TAIL_HIT) || self.path.is_some();
        match idx {
            0 => {
                self.part_hits[0] += 1;
                self.hit_now[0] = true;
                self.pools[0] -= damage;
                if self.pools[0] < 0 {
                    self.pools[0] = self.pools_max[0];
                    if !busy {
                        self.request(action::STAGGER, 0);
                    }
                    // `0x00AFC7E0`: every second break the body's effect
                    // `0x33` (once), then the head's part-QTE window.
                    self.body_breaks += 1;
                    if self.body_breaks > 1 {
                        self.body_breaks = 0;
                        if !self.broke_once[0] {
                            self.broke_once[0] = true;
                            self.fx_owned.push(0x33);
                        }
                    }
                    self.open_qte(0xC, true, true);
                }
            }
            1 | 2 => {
                let (pool, hits_i, act) = if idx == 1 { (1, 2, action::LEG_L) } else { (2, 1, action::LEG_R) };
                // The leg's foot bone (`0x20` left, `0x2B` right), its first
                // break effect (`0x35` / `0x34`) and its QTE window (`0xE` /
                // `0x10`).
                let (foot, first_fx, window) = if idx == 1 { (0x20, 0x35, 0xE) } else { (0x2B, 0x34, 0x10) };
                let foot_pos = self.bone_pos(foot).unwrap_or(self.body.pos);
                self.part_hits[hits_i] += 1;
                self.hit_now[hits_i] = true;
                self.pools[pool] -= damage;
                let half = &mut self.legs_half[pool - 1];
                if !*half && (self.pools[pool] as f32) < self.pools_max[pool] as f32 * 0.5 {
                    *half = true;
                    self.effects_out.push((0x36, foot_pos));
                    sounds.push("em0200_se_dmg_exp_foot".into());
                    if !busy {
                        self.request(act, 0);
                    }
                    self.open_qte(window, true, true);
                }
                if self.pools[pool] < 0 {
                    if !self.broke_once[pool] {
                        self.broke_once[pool] = true;
                        self.fx_owned.push(first_fx);
                    }
                    self.effects_out.push((0x36, foot_pos));
                    self.pools[pool] = self.pools_max[pool];
                    sounds.push("em0200_se_dmg_exp_foot".into());
                    if !busy {
                        self.request(act, 0);
                    }
                    self.open_qte(window, true, true);
                }
            }
            _ => {}
        }
        sounds
    }

    /// `0x0054F6A0` (the roof body's hit handler) with its hit points below
    /// 11: they stay at 10, action 0xB is requested and then `0x00547EB0`
    /// (action 0xE, `+0x4A0` = 1 so that 0xF follows) in the same frame —
    /// the last request wins —, RAY is put at (310, 17.45, 212.5) (vtable
    /// `+0x6C`), phase event 2 (`FUN_00C81E40(2)`: `btl_ray02_2_start`) and
    /// `+0x4E4` = 1 (no more hits).
    pub fn start_run(&mut self) {
        self.hp = RUN_HP - 1;
        self.run = true;
        self.beam = None;
        self.path = None;
        self.request(action::R2_RUN, 0);
        self.body.pos = RUN_RAY;
        self.event = Some(RayEvent::Run);
    }

    /// Opens the part-QTE window (`0x00AE9BD0` head `0xC`, `0x00AE9CA0`
    /// right leg `0x10`, `0x00AE9D70` left leg `0xE`): skipped once both of
    /// the part's cuts are done; `now` (the pool broke this hit) skips the
    /// 10-frame delay and slows the world (`FUN_00B7AB80(60, 0.01)`).
    /// Phase flag 0x2D ("Use Blade Mode to damage its armor!").
    fn open_qte(&mut self, kind: u32, now: bool, target: bool) {
        self.qte_kind = None;
        let all = match kind {
            0xC => 7,
            0x10 => 0xC0,
            _ => 0x30,
        };
        if self.cut_parts & all == all {
            return;
        }
        if now && target {
            self.slow = Some((60.0, 0.01));
        }
        self.qte_delay = if now { 0.0 } else { QTE_DELAY };
        self.qte_kind = Some(kind);
        self.qte_time = QTE_FRAMES;
        info!("RAY part QTE window {kind:#x} (now {now}, cut parts {:#x})", self.cut_parts);
        self.set_flag(flag::LEG_ATTACK);
    }

    /// Dev (`--boss-start part[-head|-r]`): opens a part-QTE window now.
    pub fn force_part_qte(&mut self, kind: u32) {
        self.open_qte(kind, true, true);
    }

    /// The QTE area RAY carries while its window is open (`0x00AEDAA0`):
    /// its kind by the part's cuts so far (`+0xDC4`), else none.
    pub fn qte_area(&self) -> Option<u32> {
        let kind = self.qte_kind?;
        if self.qte_delay >= 0.0 || self.qte_time <= 0.0 {
            return None;
        }
        let b = self.cut_parts;
        match kind {
            0xC | 0x12 | 0x13 => {
                if b & 1 == 0 {
                    Some(0xC)
                } else if b & 4 == 0 {
                    Some(0x13)
                } else if b & 2 == 0 {
                    Some(0x12)
                } else {
                    None
                }
            }
            0x10 | 0x11 => {
                if b & 0x40 == 0 {
                    Some(0x10)
                } else if b & 0x80 == 0 {
                    Some(0x11)
                } else {
                    None
                }
            }
            0xE | 0xF => {
                if b & 0x10 == 0 {
                    Some(0xE)
                } else if b & 0x20 == 0 {
                    Some(0xF)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// RAY's cut callback (vtable `+0x150`, `0x00AE8F30`): Raiden started
    /// the part QTE of `event` (0x12–0x19).
    pub fn part_cut(&mut self, event: u32) {
        self.cut_region = event;
        self.qte_kind = None;
        let a = match event {
            0x12..=0x14 => action::PART_HEAD,
            0x15 => action::PART_TAIL,
            0x16 | 0x17 => action::PART_LFOOT,
            _ => action::PART_RFOOT,
        };
        self.beam = None;
        self.path = None;
        self.request(a, 0);
    }

    /// `0x00AFB7A0`: RAY held in its reaction while Raiden cuts: units
    /// `0xC2` (head) / `0xC3` (tail) / `0xC5` (left foot) / `0xC4` (right
    /// foot); the armour comes off as its own object (`RayArmorDebris`:
    /// head `em0209`, tail `em0202`, left foot `em0207`, right foot
    /// `em0206`) and the inner meshes show.
    fn sever(&mut self) {
        if self.step != 0 {
            return;
        }
        self.step = 1;
        let unit = match self.action {
            action::PART_TAIL => 0xC3,
            action::PART_LFOOT => 0xC5,
            action::PART_RFOOT => 0xC4,
            _ => 0xC2,
        };
        self.play(unit, 10.0 / 60.0, 1.0);
        let (debris, outer, inner) = part_meshes(self.cut_region);
        for m in outer {
            if !self.hidden.contains(m) {
                self.hidden.push(m);
            }
        }
        for m in inner {
            if !self.shown.contains(m) {
                self.shown.push(m);
            }
        }
        self.debris = debris;
    }

    /// RAY's think when Raiden's part QTE ends (`0x00AFFFF0`, actions
    /// 0x32–0x35): cut → the part's blast (effect `0x36` at its bone), the
    /// scar mesh (`sc` / `srl` / `srr`) and the part marked cut (`+0xDC4`);
    /// not cut → the armour back on. Then the wait.
    pub fn part_done(&mut self, cut: bool) {
        let region = self.cut_region;
        let (_, outer, inner) = part_meshes(region);
        if cut {
            let (bit, bone, scar): (u16, Option<i16>, Option<&'static str>) = match region {
                0x12 => (1, Some(6), Some("sc")),
                0x13 => (4, None, None),
                0x14 => (2, None, None),
                0x15 => (8, None, None),
                0x16 => (0x10, Some(0x20), Some("srl")),
                0x17 => (0x20, None, None),
                0x18 => (0x40, Some(0x2B), Some("srr")),
                0x19 => (0x80, None, None),
                _ => (0, None, None),
            };
            self.cut_parts |= bit;
            if let Some(p) = bone.and_then(|b| self.bone_pos(b)) {
                self.effects_out.push((0x36, p));
            }
            if let Some(s) = scar {
                self.shown.push(s);
            }
        } else {
            self.hidden.retain(|h| !outer.contains(h));
            self.shown.retain(|h| !inner.contains(h));
        }
        self.debris = None;
        self.set_wait();
    }

    /// Parried by Raiden: the blade slam's `No` 0x10 while weak starts the
    /// QTE (`Pl0000_enemyHitCheck` `0x00BE9590`: hit kind 3 → event 0x10 on
    /// both; *inferred* gate: RAY's "can start" is its weak state).
    pub fn parried(&mut self, no: u32) -> bool {
        if self.kind == RayBody::Ray01 && no == 0x10 && self.weak && self.action == action::BLADE_SLAM {
            self.beam = None;
            self.event = Some(RayEvent::Qte1);
            self.request(action::QTE, 0);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_values() {
        assert_eq!(by_difficulty(1, 60.0, 30.0, 6.0), 60.0);
        assert_eq!(by_difficulty(2, 60.0, 30.0, 6.0), 30.0);
        assert_eq!(by_difficulty(4, 60.0, 30.0, 6.0), 6.0);
    }

    /// RAY's data: the body (145 bones, capsule hit bodies with their part
    /// names), the map's partner units (`0x10E` → `Pl0010_9060`), the
    /// battle parameters (3000 hit points on Normal), the turns' directions.
    #[test]
    #[ignore]
    fn ray_assets() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let body = super::super::assets::EnemyBody::load(&vfs, RAY01).unwrap();
        assert_eq!(body.wmb.bones.len(), 145);
        assert!(body.hit_bodies.iter().any(|h| h.part == "rfoot" && h.capsule.is_some()), "{:?}", body.hit_bodies.iter().map(|h| &h.part).collect::<Vec<_>>());
        let class = super::super::assets::RayClass::load(&vfs, RAY01).unwrap();
        assert_eq!(super::super::assets::param_hp(&class.params, 0x22, 1), 3000);
        let mut lib = class.motion_lib(mgrr_anim::Skeleton::from_wmb(&body.wmb)).unwrap();
        assert_eq!(lib.map.get(0x10E).map(|u| u.motion.as_str()), Some("Pl0010_9060"));
        assert!(lib.motion("Pl0010_9060").is_some());
        // 0051 turns right (negative yaw), 0059 left.
        for (name, sign) in [("em0200_0051", -1.0), ("em0200_0059", 1.0)] {
            let m = lib.motion(name).unwrap();
            let (_, e0) = m.sample_root(0.0);
            let (_, e1) = m.sample_root(m.loop_frames());
            assert!((e1.y - e0.y) * sign > 1.0, "{name}: {}", e1.y - e0.y);
        }
        let two = super::super::assets::RayClass::load(&vfs, RAY02).unwrap();
        let body2 = super::super::assets::EnemyBody::load(&vfs, RAY02).unwrap();
        let mut lib2 = two.motion_lib(mgrr_anim::Skeleton::from_wmb(&body2.wmb)).unwrap();
        let u = lib2.map.get(0x2A).unwrap().motion.clone();
        assert!(lib2.motion(&u).is_some(), "{u}");
    }
}
