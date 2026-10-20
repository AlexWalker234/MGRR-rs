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
//! The posture pair (`00xx` / `02xx`, weight `+0x1D10`) and the stomps' three
//! distance layers ("RHUMITUKE") are `motion::Lean` blend nodes: linear
//! weights between neighbours, every child at the same fraction of its own
//! length, the node's length from its first child (stomps: unit 0x55).
//! Head IK is nothing to port (the controller on bone 0x17 is never
//! updated). DEVIATION: the beam bullets are not objects (their EST 5 is
//! drawn on a stand-in controller key, `boss::LASER_CTL`) and the leap curve
//! (`0x00AFB2B0`) is approximated (inferred).

use super::em0010::{Caution, Rng, TargetInfo, TickIn, TickOut};
use crate::player::controller::turn_toward;
use crate::player::motion::{AttackSeq, Lean, LeanFirst, MotionLib, MotionPlayer, Track, LEAN_RANGE};
use crate::player::physics::{self, Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_anim::Pose;
use mgrr_formats::battle_param::BattleParams;
use std::sync::Arc;

mod base;
mod tick;
mod attacks;
mod think;
mod execute;
mod moves;
mod qte;
mod phase2;
mod lane;
pub mod tower;
mod guns;
mod damage;
pub mod roof_pool;
mod roof_acts;
pub mod stream;
mod parts;
mod util;
#[cfg(test)]
mod tests;
pub use parts::*;
pub use util::*;

/// The world proxy: `CharacterControl_create(r, 2r + 1)` with `+0x1FB4` =
/// 18 m (`0x00AF6E90`; 13 with `SetType` 1).
pub const CAPSULE: CapsuleShape = CapsuleShape { height: 37.0, radius: 18.0 };
pub const GRAVITY: f32 = physics::WORLD_GRAVITY * 5.0;
/// RAY's object ids (`em0200`, the roof body `em020a`, `em020b`).
pub const RAY01: u32 = 0x20200;
pub const RAY02: u32 = 0x2020A;
/// Raiden's locator in RAY's paired motions (bone `0xF00`).
pub const PARTNER_BONE: i16 = 0xF00;

/// RAY's member effect controllers (`docs/fx.md` "Owner stops").
pub mod ctl {
    /// `+0x3010`: the stomp's EST `0xCE` on the locator `0xF00`
    /// (`0x00AFB740`); stopped with fade 10 by the stomps (`0x00AFDCF0` /
    /// `0x00AFE400`) and the actions' start clean-up `0x00AED150` /
    /// `0x00AED090`.
    pub const STOMP: u32 = 0x3010;
    /// `+0x1BC0`: EST 3 on the cut part's bone (`0x00AFB7A0` part hold,
    /// `0x00554D40` roof head-down); stopped with fade 1 at the QTEs' start
    /// (`0x00B00770`, `0x00558D60`).
    pub const PART: u32 = 0x1BC0;
}

/// The actions whose handlers run `0x00AED150` (stop `+0x3010` with fade
/// 10, `+0x1590` with 60, end the laser bullet) at their start: its
/// callers `0x00AF1FF0` roar, `0x00AF4780` volley, `0x00AF6180` /
/// `0x00AF6240` / `0x00AF63A0` / `0x00AF6520` reactions, `0x00AF2B30`,
/// `0x00AFEB10`, the stomps, `0x00AF4CD0`, `0x00AF4190`, `0x00AF3100`,
/// `0x00AF52A0`, `0x00AF2480`, `0x00AF95F0`, `0x00B00770` (read at step 0 in
/// `0x00AF6180`, `0x00AF1FF0`, `0x00AFDCF0`, `0x00B00770`; step 0 for the
/// rest *inferred*). Not listed: `0x00AF22C0` (no action here) and the
/// dispatcher's inline cases (`0x00B016A0`, not traced).
pub fn clears_effects_at_start(a: u32) -> bool {
    use action::*;
    matches!(
        a,
        ROAR | ARM_MISSILES2 | TAIL_HIT | STAGGER | LEG_L | LEG_R | ARM_STUCK | BLADE_SLAM | BARRAGE | STOMP_R | STOMP_L | TAIL | TAIL2
            | ARM_MISSILES | LASER2 | JUMP | ARM_SLAM | LASER | QTE
    )
}
/// Bone 6: the head's top (the "Ray" probe `0x00AEAFE0`, the part
/// camera of the head's QTE).
pub const HEAD_TOP_BONE: i16 = 0x006;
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
    /// Action 3 (`0x005502E0`, not in the cycle).
    pub const R2_MISSILES3: u32 = 0x103;
    pub const R2_MISSILES: u32 = 0x104;
    /// Action 0xC (`0x0054B090`): the head hit.
    pub const R2_HEAD_HIT: u32 = 0x10C;
    /// Action 0xD (`0x00547800`): stop the stream.
    pub const R2_STREAM_STOP: u32 = 0x10D;
    /// Actions 0x10 / 0x11 (`0x0054A8E0` / `0x0054A9A0`): placed on the tower.
    pub const R2_PLACE_A: u32 = 0x110;
    pub const R2_PLACE_B: u32 = 0x111;
    /// Action 0x15 (`0x0054C680`).
    pub const R2_ACT15: u32 = 0x115;
    /// Action 0x19 (`0x00554D40`): head down.
    pub const R2_HEAD_DOWN: u32 = 0x119;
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
    /// Actions 0x12 / 0x13 (`0x005511C0`) and 0x14 (`0x005515F0`) of the
    /// tower (`ray/tower.rs`).
    pub const R2_TOWER_A: u32 = 0x112;
    pub const R2_TOWER_B: u32 = 0x113;
    pub const R2_TOWER_END: u32 = 0x114;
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
    /// Pattern cursors `+0x2014` / `+0x2018` / `+0x201C` / `+0x2020`.
    pub pattern: [u32; 4],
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
    /// The look-at controllers (`docs/bosses.md` "Head look-at"): `Em0200`
    /// bones 1 / 2 / 3 (`+0x12D0` / `+0x13A0` / `+0x1470`, yaw) and 4 / 5 /
    /// 6 (`+0xDF0` / `+0xEC0` / `+0xF90`); `Em020a` bone 6 (`+0x1040`).
    pub look: Vec<crate::boss::lookat::LookAt>,
    /// The rotations are on the bones this frame (`0x00A84780` ran, not
    /// only `0x00A84720`).
    pub look_on: bool,
    /// `+0x1564`: frames the saved point (`+0x1570`, laser 2's aim) is
    /// looked at instead of Raiden.
    look_hold: f32,
    /// `+0x2034` (Raiden ahead, both feet at least 8 m from him) and
    /// `+0x2038` (and close under the head: the controllers hold).
    look_front: bool,
    look_freeze: bool,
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
    /// The tower fight (`ray/tower.rs`).
    pub tower: tower::TowerWork,
    /// The roof: attack cycle cursor (`+0x20B0`), the stream is on.
    pub cycle: usize,
    pub stream: bool,
    /// Backed off to the far lane for the stream.
    pub stream_moved: bool,
    /// The roof's lane height `+0x20E8` (a y; `lane.rs`).
    pub lane_y: f32,
    /// The roof stream `+0x2268..+0x2278` (`stream.rs`), `NEWTOWER`'s
    /// bone 1 matrix (`None`: the tower is not placed) and this tick's shots.
    pub roof_stream: stream::Stream,
    /// The roof body's head pool, timers and commands (`roof_pool.rs`).
    pub roof: roof_pool::RoofWork,
    pub newtower: Option<Mat4>,
    pub stream_shots: Vec<stream::StreamShot>,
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
    /// Starts on RAY's member effect controllers (`TickOut::ctl_fx`).
    pub ctl_fx_out: Vec<super::em0010::CtlFx>,
    /// Stops of RAY's member controllers: (offset, fade) (`TickOut::ctl_stops`).
    pub ctl_stops_out: Vec<(u32, f32)>,
    /// The objects RAY's paired events drive (`crate::boss::props`): (object
    /// id, motion) — `"0000"`.. plays it (made on first use), `""` deletes
    /// it, `"+mesh"` shows a mesh. `0x20201` `Em0200RightHand` (`em0201`,
    /// QTE1), `0x20205` `Em020aLeftHand` (`em0205`, the left-arm QTE),
    /// `0x2020B` `Em020b` (the halves, the end).
    pub props_out: Vec<(u32, &'static str)>,
    /// Raiden is in his stagger (action `0xD0`, his `vtable +0x354`): the
    /// roof salvo stops (`0x00556010`). Set by `crate::boss`.
    pub raiden_stagger: bool,
    /// Own effects started outside a tick (vtable `+0x358` = `0x00AFAF20`).
    pub fx_owned: Vec<u32>,
    /// Body pool breaks since the last body effect (`+0x7F1`).
    pub body_breaks: u32,
    /// Pools broken once (`+0x751` body, `+0x74E` right, `+0x74F` left):
    /// their effect plays only the first time.
    pub broke_once: [bool; 3],
    /// `+0x1F98`: Raiden parried one of RAY's attacks (`0x00AE9670`, the
    /// result bits `0xE` for hit kinds `0xAF`..`0xB5`): the attacks read it
    /// for their reaction and part-QTE window.
    pub parried_flag: bool,
    /// `+0x1D20` (and `+0x1D1C`): an attack of RAY's hit Raiden
    /// (`0x00AE9670` result bit 1); the stomps stop and do not chain.
    pub hit_target: bool,
    /// `+0x1F9C` / `+0x1FA0`: frames the "Ray" probe ahead of the head found
    /// the stage (`0x00AEAFE0`), held for 10 frames after the last hit.
    pub blocked_ahead: u32,
    pub blocked_hold: u32,
    /// `+0x202C`: the stomps' follow-up counter (jump / missiles in turn,
    /// `0x00AEC5E0`).
    pub stomp_chain: u32,
    /// `+0x21DC` / `+0x21E0`: the walk mode (1 for 900 frames, then 2 for
    /// 1200, alternating; `0x00AEAFE0`) and its clock.
    pub walk_mode: u32,
    pub walk_mode_time: f32,
    /// `+0x1F94`: frames walked (`0x00AEBD10`).
    pub walk_time: f32,
    /// `+0x2044` / `+0x2048`: the action that asked for the leap (3: a
    /// charge turned into a leap by `0x00AE9920`); read back after it.
    pub leap_from: i32,
    pub leap_from_prev: i32,
    /// `+0x924`: the blend node's parameter of the current action (the
    /// stomps' distance layers).
    pub blend_w: f32,
    /// `0x00AC80A0`'s first argument this frame: the root motion's scale.
    pub root_scale: f32,
    /// The hop back's direction (`+0x920`: the facing + pi at its start).
    pub hop_yaw: f32,
    /// The leap's Bezier path (`0x00AFB2B0`: 7 points, two cubic segments),
    /// its parameter `[0x24A]` (0..2), its length in frames `[0x24B]` and the
    /// parameter of the last frame (`+0x2200`, for the drift `0x00AEBE20`).
    pub leap_curve: Option<[Vec3; 7]>,
    pub leap_t: f32,
    pub leap_frames: f32,
    pub leap_prev_t: f32,
    /// The blade slam's QTE area (`0x00AF2B30`: kind `0x14`, type 9 at
    /// bone `0xF00` + (0, 0, 8.7), radius 14, height 2.5) while its flag
    /// 0x19 is up; read by `crate::boss`.
    pub blade_area: Option<Vec3>,
    /// Own effects to stop (vtable `+8` of an effect controller, e.g. the
    /// laser's glow on `+0x1590` when the beam starts).
    pub fx_stop: Vec<(u32, f32)>,
    /// The global `DAT_018A9EEC`: set by the startup (`0x00AF6E90`, also
    /// `Em020a` `0x0054D190`), cleared as the armless action `0x36` starts
    /// (`0x00AF6980`). Raiden's lock-on upkeep (`0x00B856E0`) keeps the
    /// target manager's slot C empty while it is set.
    pub boss_flag: bool,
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
    /// The tail cut off (`0x00AFFFF0`, cut region `0x15`). `pa15.trg` #32 /
    /// #33 read it at `btl_ray_ev`: without it the wreck's invisible wall
    /// with the tail (`ra04` `musen_10`) goes on, with it the one without
    /// (`musen_20`). Cleared by the phase's start (`0x00D66830`).
    pub const TAIL_CUT: u32 = 0x56;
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

impl Ray {
}
