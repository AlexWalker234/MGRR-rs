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

use super::em0010::{Caution, Rng, TargetInfo, TickIn, TickOut};
use crate::player::controller::turn_toward;
use crate::player::motion::{AttackSeq, Lean, MotionLib, MotionPlayer, Track, LEAN_RANGE};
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

/// Successful part-cut damage: startup `0x00AF6E90` reads float parameters
/// through `0x00AC8570`; `0x00AFFFF0` applies the saved value via +0x30C.
fn part_cut_damage(params: &BattleParams, region: u32, difficulty: u32) -> i32 {
    let id = match region {
        0x12 => 0x2E,
        0x15 => 0x30,
        0x16..=0x19 => 0x2F,
        0x13 | 0x14 => 0x31,
        _ => return 0,
    };
    params.float_for_difficulty(id, difficulty).unwrap_or(0.0) as i32
}

/// `0x00AEDAA0`: advance through armor and weapon windows, then stop.
fn available_part(kind: u32, b: u16) -> Option<u32> {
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
            0xD => (b & 8 == 0).then_some(0xD),
            _ => None,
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

/// The leap's path (`0x00AFB2B0`): seven control points of two cubic
/// Bezier segments from `from` to `to`. The apex is the middle raised to
/// `from`'s height + 30 m (35 beyond 60 m); either side of it the points a
/// sixth of the leap away; the second and sixth points a sixth of the
/// leap's length from the ends toward their neighbours.
pub fn leap_curve(from: Vec3, to: Vec3) -> [Vec3; 7] {
    let d = to - from;
    let len = d.length();
    let h = if len > 60.0 { 35.0 } else { 30.0 };
    let apex = Vec3::new((from.x + to.x) * 0.5, from.y + h, (from.z + to.z) * 0.5);
    let a = apex - d / 6.0;
    let b = apex + d / 6.0;
    let p1 = from + (a - from).normalize_or(Vec3::Y) * (len / 6.0);
    let p5 = to + (b - to).normalize_or(Vec3::Y) * (len / 6.0);
    [from, p1, a, apex, b, p5, to]
}

/// The leap path at parameter `t` in 0..2 (`0x00A581B0` with no distance:
/// segment `floor(t)` at `t - floor(t)`, a cubic Bezier `0x00A56C00`).
pub fn bezier2(c: &[Vec3; 7], t: f32) -> Vec3 {
    let t = t.clamp(0.0, 2.0);
    let i = (t.floor() as usize).min(1);
    let u = t - i as f32;
    let (p0, p1, p2, p3) = (c[i * 3], c[i * 3 + 1], c[i * 3 + 2], c[i * 3 + 3]);
    let v = 1.0 - u;
    p0 * (v * v * v) + p1 * (3.0 * u * v * v) + p2 * (3.0 * u * u * v) + p3 * (u * u * u)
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
            look: look_controllers(kind),
            look_on: false,
            look_hold: 0.0,
            look_front: false,
            look_freeze: false,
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
            pattern: [0; 4],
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
            props_out: Vec::new(),
            raiden_stagger: false,
            body_breaks: 0,
            fx_owned: Vec::new(),
            run: false,
            parried_flag: false,
            hit_target: false,
            blocked_ahead: 0,
            blocked_hold: 0,
            stomp_chain: 0,
            // `0x00AF6E90`: `+0x21DC` = 1 (its clock 0).
            walk_mode: 1,
            walk_mode_time: 0.0,
            walk_time: 0.0,
            leap_from: -1,
            leap_from_prev: -1,
            blend_w: 0.0,
            root_scale: 1.0,
            hop_yaw: 0.0,
            leap_curve: None,
            leap_t: 0.0,
            leap_frames: 60.0,
            leap_prev_t: 0.0,
            blade_area: None,
            fx_stop: Vec::new(),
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

    /// The current motion's frame (`0x00A952E0` reads).
    pub fn motion_frame(&self) -> f32 {
        self.frame()
    }

    pub fn motion_finished(&self) -> bool {
        self.finished()
    }

    /// The posture pair (`00xx` far / `02xx` near): `FUN_00A9F4C0` + two
    /// children at positions 0 (far) and 1 (near), the parameter `+0x1D10`
    /// (`0x00AECFE0`). Built on `motion::Lean` with the far motion at its
    /// centre and the near one at +60.
    fn play_pair(&mut self, far: u32, near: u32, blend: f32, speed: f32) {
        if !self.play(far, blend, speed) {
            return;
        }
        if let Some(n) = self.track_of(near) {
            let left = self.motion.cur.clone().expect("just played");
            self.motion.lean = Some(Lean { left, right: n, param: self.posture * LEAN_RANGE });
        }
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

    /// `0x00AC80A0(scale, 1)`: the root motion's translation scale this
    /// frame (the charge's speed, the stomps' 0.9).
    fn set_root_scale(&mut self, scale: f32) {
        self.root_scale = scale;
        if let Some(t) = self.motion.cur.as_mut() {
            t.root_scale = Vec3::splat(scale);
        }
    }

    /// A bone's matrix in model space (the last pose).
    pub fn bone(&self, id: i16) -> Option<Mat4> {
        self.lib.skeleton.index_of(id).and_then(|i| self.world.get(i).copied())
    }

    /// A bone's world position.
    pub fn bone_pos(&self, id: i16) -> Option<Vec3> {
        self.bone(id).map(|m| self.root().transform_point3(m.w_axis.truncate()))
    }

    /// The bones' world frames for attached effects (`fx::attach_of`).
    pub fn attach(&self) -> std::sync::Arc<mgrr_fx::sim::Attach> {
        let root = self.root();
        let mut bones: Vec<(i16, Mat4)> = self.lib.skeleton.bones.iter().zip(&self.world).map(|(b, w)| (b.id, root * *w)).collect();
        bones.sort_by_key(|b| b.0);
        bones.dedup_by_key(|b| b.0);
        std::sync::Arc::new(mgrr_fx::sim::Attach { root, bones })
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
        // `0x00A15310`: the look-at rotations in the bones' own frames.
        if self.look_on {
            for c in &self.look {
                if let Some(b) = self.lib.skeleton.index_of(c.bone).and_then(|i| pose.bones.get_mut(i)) {
                    b.rotation *= c.rotation();
                }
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
        out.effects_stop.append(&mut self.fx_stop);
        // `0x00AFA5D0` (after the actions in the exe; here before them, a
        // frame earlier): the eyes' effect 2 runs unless the motion has
        // `Flag1` bit 0x35, which stops it (30 frames) and shows the `eye`
        // meshes. (Not for `SetType` 2.)
        if self.kind == RayBody::Ray01 && self.set_type != 2 {
            if !self.eye_fx && !self.flag(0x35) {
                self.eye_fx = true;
                out.effects.push(2);
            } else if self.eye_fx && self.flag(0x35) {
                self.eye_fx = false;
                out.effects_stop.push((2, 30.0));
            }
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
        if self.kind == RayBody::Ray01 {
            // `0x00AEAFE0`: the walk mode's clock (`+0x21DC` 1 for 900
            // frames, 2 for 1200) and the "Ray" probe ahead.
            self.walk_mode_time -= dt;
            if self.walk_mode_time < 0.0 {
                if self.walk_mode == 1 {
                    self.walk_mode = 2;
                    self.walk_mode_time = 1200.0;
                } else {
                    self.walk_mode = 1;
                    self.walk_mode_time = 900.0;
                }
            }
            self.probe_ahead(input.world);
            // The glow-off at most actions' start (`0x00AED150`) clears
            // `+0x1D20`.
            if self.step == 0 && !self.scripted() {
                self.hit_target = false;
            }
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
            _ if self.path.is_some() || self.leap_curve.is_some() => {}
            _ => {
                let mut d = Vec3::new(delta.x, 0.0, delta.z);
                // `0x00AF1390`: the hop back also moves back along its
                // start's facing + pi by half the root motion's speed.
                if self.action == action::HOP_BACK {
                    d += Vec3::new(self.hop_yaw.sin(), 0.0, self.hop_yaw.cos()) * d.length() * 0.5;
                }
                self.move_ground(input.world, d);
            }
        }
        out.effects_stop.append(&mut self.fx_stop);
        self.look_update(&t, dt);
        self.pose_now();
        out
    }

    /// The requests the actions make this frame (`+0x1544`..`+0x1560`, bit
    /// k = `+0x1544 + 4k`), from their state: charge `0x00AEBF20`
    /// (`+0x154C`, `+0x1550`), arm / blade slams `0x00AF2480` /
    /// `0x00AF2B30` (`+0x1550`), tail hit `0x00AF6180` and armless
    /// `0x00AF6980` (`+0x154C`..`+0x1554`), head laser `0x00AF95F0` (steps
    /// 2 / 3 `+0x1544`; step 5 frames 0-237 `+0x1544`, 90-237 `+0x155C`,
    /// 268-453 `+0x1548`, 358-453 `+0x1558`), jump `0x00AF52A0` (steps
    /// 1..4, frames 55-80: `+0x1558`, `+0x155C`).
    fn look_requests(&self) -> u8 {
        const YAW_ON: u8 = 1;
        const PITCH_ON: u8 = 2;
        const HEAD_OFF: u8 = 4;
        const SPINE_OFF: u8 = 8;
        const HOLD_PITCH: u8 = 0x20;
        const HOLD_YAW: u8 = 0x40;
        let f = self.frame();
        let within = |a: f32, b: f32| (a..=b).contains(&f);
        match self.action {
            action::CHARGE => HEAD_OFF | SPINE_OFF,
            action::ARM_SLAM | action::BLADE_SLAM => SPINE_OFF,
            action::TAIL_HIT | action::ARMLESS => HEAD_OFF | SPINE_OFF | 0x10,
            action::LASER => match self.step {
                2 | 3 => YAW_ON,
                5 => {
                    let mut r = 0;
                    if within(0.0, 237.0) {
                        r |= YAW_ON;
                    }
                    if within(90.0, 237.0) {
                        r |= HOLD_YAW;
                    }
                    if within(268.0, 453.0) {
                        r |= PITCH_ON;
                    }
                    if within(358.0, 453.0) {
                        r |= HOLD_PITCH;
                    }
                    r
                }
                _ => 0,
            },
            action::JUMP if (1..=4).contains(&self.step) && within(55.0, 80.0) => HOLD_PITCH | HOLD_YAW,
            _ => 0,
        }
    }

    /// The look-at part of `0x00B01870` (`Em0200`) / `0x005599B0`
    /// (`Em020a`): Raiden's position (object `+0x40`) as the point, the
    /// controllers released first (`0x00A84720`), then driven
    /// (`0x00A84780`). DEVIATION (*inferred*): `+0x4A0` (1 turns them off)
    /// is taken as 0 outside the scripted events, `DAT_01BEA060`'s event
    /// bits as clear, `+0x1F80` and the `+0xA84` carrier test as off.
    fn look_update(&mut self, t: &TargetInfo, dt: f32) {
        self.look_on = false;
        if !t.present || self.scripted() || self.world.is_empty() {
            return;
        }
        let to_model = self.root().inverse();
        let base = !self.flag(0x13);
        if self.kind == RayBody::Ray02 {
            let target = to_model.transform_point3(t.pos);
            let mut look = std::mem::take(&mut self.look);
            for c in &mut look {
                if let Some(m) = self.bone(c.bone) {
                    c.update(&m, target, [base; 2], [false; 2]);
                }
            }
            self.look = look;
            self.look_on = true;
            return;
        }
        // `0x00B01870`: off in the part QTEs' cuts (0x32, 0x39, 0x3A).
        if matches!(self.action, action::PART_HEAD | 0x39 | 0x3A) {
            return;
        }
        let mut req = self.look_requests();
        if self.action != action::LASER2 {
            if let Some(head) = self.bone_world(6) {
                // Raiden in a frame at bone 6 turned by its facing only.
                let fwd = head.transform_vector3(Vec3::Z);
                let frame = Mat4::from_rotation_translation(Quat::from_rotation_y(fwd.x.atan2(fwd.z)), head.w_axis.truncate());
                let l = frame.inverse().transform_point3(t.pos);
                let foot = |id: i16| self.bone_pos(id).map_or(f32::INFINITY, |p| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length());
                let (fl, fr) = (foot(LEFT_FOOT), foot(RIGHT_FOOT));
                if !self.look_front {
                    self.look_front = l.z > 0.0 && fl >= 8.0 && fr >= 8.0;
                } else if l.z < -2.0 || fl < 7.0 || fr < 7.0 {
                    self.look_front = false;
                }
                if !self.look_freeze {
                    self.look_freeze = self.look_front && l.x < 4.0 && l.x > -4.0 && l.z <= 5.0;
                } else if !self.look_front || l.x > 5.0 || l.x < -5.0 || l.z > 6.0 {
                    self.look_freeze = false;
                }
            }
        }
        if !self.look_front {
            req |= 4 | 8;
        }
        let (mut raw, mut low) = (t.pos, t.pos.with_y(t.pos.y.min(self.body.pos.y)));
        if self.look_hold > 0.0 {
            raw = self.aim;
            low = self.aim;
            self.look_hold -= dt;
        }
        let r = |b: u8| req & b != 0;
        let spine_yaw = base && !r(8);
        let head_pitch = (base || r(2)) && !r(4);
        let head_yaw = !r(4) && (r(1) || base);
        let hold_pitch = r(0x20) || self.look_freeze;
        let hold_yaw = r(0x40) || self.look_freeze;
        let spine_hold = r(0x80) || self.look_freeze;
        let (raw, low) = (to_model.transform_point3(raw), to_model.transform_point3(low));
        let mut look = std::mem::take(&mut self.look);
        for c in &mut look {
            let Some(m) = self.bone(c.bone) else { continue };
            if c.model_axis {
                c.update(&m, raw, [false, spine_yaw], [spine_hold; 2]);
            } else {
                c.update(&m, low, [head_pitch, head_yaw], [hold_pitch, hold_yaw]);
            }
        }
        self.look = look;
        self.look_on = true;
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

    /// A track of animation-map unit `id` (for the blend nodes' children).
    fn track_of(&mut self, id: u32) -> Option<Track> {
        let u = self.lib.map.get(id).cloned()?;
        let m = self.lib.motion(&u.motion)?;
        let seq = self.lib.seq(&u.motion);
        Some(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror })
    }

    /// The stomps' 3-child node ("RHUMITUKE" / "LHUMITUKE",
    /// `0x00AFDCF0` / `0x00AFE400`): children at positions 0 (near), 1 (mid),
    /// 2 (far), parameter `+0x924` in 0..2. On `motion::Lean`: the mid motion
    /// at the centre, near at −60, far at +60.
    fn play_triple(&mut self, near: u32, mid: u32, far: u32, blend: f32) {
        if !self.play(mid, blend, 1.0) {
            return;
        }
        if let (Some(l), Some(r)) = (self.track_of(near), self.track_of(far)) {
            self.motion.lean = Some(Lean { left: l, right: r, param: (self.blend_w - 1.0) * LEAN_RANGE });
        }
    }

    /// `FUN_00A947E0(0, 0, 0, w)`: the blend node's parameter.
    fn set_node_param(&mut self, p: f32) {
        if let Some(l) = self.motion.lean.as_mut() {
            l.param = p;
        }
    }

    /// `0x00AECFE0`: the posture weight `+0x1D10`: toward 1 by 0.1 a frame
    /// once Raiden is within 40 m (`+0x1D0C` set), back toward 0 by 0.06
    /// once he is beyond 47 m; 0 for `SetType` 1; fed to the posture node.
    fn update_posture(&mut self, t: &TargetInfo) {
        if self.posture_near {
            self.posture += (1.0 - self.posture) * 0.1;
            if t.dist2 > 2209.0 {
                self.posture_near = false;
            }
        } else {
            self.posture += -self.posture * 0.06;
            if t.dist2 <= 1600.0 {
                self.posture_near = true;
            }
        }
        if self.set_type == 1 {
            self.posture = 0.0;
            self.posture_near = false;
        }
        let p = self.posture * LEAN_RANGE;
        self.set_node_param(p);
    }

    /// `0x00AEAFE0`'s "Ray" probe (layer `0x19`): from 8 m behind RAY's head
    /// bone 6 to 15 m in front of it along RAY's facing; a hit counts
    /// `+0x1F9C` up and holds it for 10 frames (`+0x1FA0`), else it falls
    /// back to 0. DEVIATION: our stage has no collision layers; the probe
    /// skips the `musen` walls as RAY's other probes do.
    fn probe_ahead(&mut self, world: &crate::collision::CollisionWorld) {
        let Some(head) = self.bone_pos(HEAD_TOP_BONE) else { return };
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let from = head - fwd * 8.0;
        if world.raycast_except(from, fwd, 23.0, crate::collision::CollisionWorld::invisible_wall).is_some() {
            self.blocked_ahead += 1;
            self.blocked_hold = 10;
        } else {
            if self.blocked_hold != 0 {
                self.blocked_hold -= 1;
            }
            if self.blocked_hold == 0 {
                self.blocked_ahead = 0;
            }
        }
    }

    /// `+0x1CFC`: RAY has no right arm (`SetType` 4, `0x00AF6E90`).
    fn armless(&self) -> bool {
        self.set_type == 4
    }

    /// `0x00AE9AB0` (the tail's think): its own cursor `+0x2020`; `SetType`
    /// 0 picks from the first row, else the second, or with its hit points
    /// at or below the battle parameter the third (by the far cursor); laser
    /// 2 once used becomes the head laser.
    fn pattern_tail(&mut self) {
        const ROWS: [[u32; 8]; 3] = [[0x18, 3, 0x18, 0x14, 0xB, 0x14, 0x18, 3], [0x18, 0x1A, 0x18, 0x14, 0xB, 0x14, 0x18, 0x1A], [0x19, 0x1A, 0x19, 0x14, 0x19, 0x18, 0x19, 0x1A]];
        let i = (self.pattern[3] & 7) as usize;
        let a = if self.set_type == 0 {
            ROWS[0][i]
        } else {
            // DEVIATION: the third row's hit-point threshold
            // (`FUN_00FDBC60`, a battle parameter) is not traced; R-00's RAY
            // is `SetType` 0.
            let _ = ROWS[2];
            ROWS[1][i]
        };
        let a = if a == action::LASER2 && self.laser2_used { action::LASER } else { a };
        self.request(a, 0);
        self.pattern[3] = (self.pattern[3] + 1) % 8;
    }

    /// Plays a unit from frame `start` (`FUN_00AA4080`'s sixth argument;
    /// −1 elsewhere: the unit's own start).
    fn play_from(&mut self, id: u32, blend: f32, speed: f32, start: f32) {
        if self.play(id, blend, speed) {
            if let Some(t) = self.motion.cur.as_mut() {
                t.frame = start;
            }
        }
    }

    fn leap_end(&mut self, input: &TickIn) {
        let t = input.target;
        if !self.finished() {
            return;
        }
        self.set_wait();
        if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 1600.0 {
            self.request(if self.laser2_used { action::LASER } else { action::LASER2 }, 0);
        }
        if t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 3600.0 && self.rng.int(0, 1) != 0 {
            self.request(action::CHARGE, 0);
        }
        if self.leap_from_prev == 3 && t.abs_rel_yaw < 90.0 * DEG && t.hdist2 > 1600.0 {
            self.request(action::CHARGE, 0);
        }
        if self.weak {
            self.request(action::LASER2, 0);
        }
    }

    /// Moves along the leap's Bézier: the path's x / z first follow where
    /// RAY was pushed since the last frame (`0x00AEBE20`), then RAY is put
    /// on the path at `[0x24A]`, which runs 0 → 2 at 2 / frames a frame.
    fn follow_leap(&mut self, dt: f32) {
        let Some(mut c) = self.leap_curve else { return };
        let was = bezier2(&c, self.leap_prev_t);
        let drift = Vec3::new(self.body.pos.x - was.x, 0.0, self.body.pos.z - was.z);
        if self.leap_t > 0.0 {
            for p in &mut c {
                *p += drift;
            }
        }
        self.leap_curve = Some(c);
        let p = bezier2(&c, self.leap_t.min(2.0));
        self.leap_prev_t = self.leap_t;
        self.leap_t += 2.0 / self.leap_frames.max(1.0) * dt;
        self.body.pos = p;
        self.body.vel_y = 0.0;
        self.body.grounded = self.leap_t >= 2.0;
    }

    fn charge_start(&mut self, dt: f32, turn_start: f32) {
        let _ = dt;
        if self.finished() {
            self.step = 3;
        }
        self.set_root_scale(self.timer2);
        if self.flag(0) {
            self.turn(0.3, 0.01 * DEG, turn_start);
        }
    }

    fn charge_run(&mut self, input: &TickIn, rate: f32, per_frame: f32) {
        let t = input.target;
        let dt = input.time;
        self.timer -= dt;
        if t.abs_rel_yaw > 90.0 * DEG || self.timer < 0.0 {
            self.step = 5;
        }
        self.set_root_scale(self.timer2);
        // DEVIATION: the turn toward the `TOWER` object (`0xF0012`) when it
        // stands within 15° of Raiden's line is left out: `ba0012` is not in
        // the first fight's rooms.
        self.turn(rate, 0.01 * DEG, dt * per_frame);
    }

    fn charge_brake(&mut self, dt: f32) {
        self.timer -= dt;
        let f = self.frame();
        if self.timer < 0.0 && f > 0.0 && f <= 5.0 {
            self.step = 7;
        }
        self.set_root_scale(self.timer2);
    }

    fn charge_end(&mut self, input: &TickIn) {
        let t = input.target;
        if self.finished() {
            self.set_wait();
        }
        if self.flag(4) && t.dist2 > 100.0 {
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

    /// A part-QTE window opened by a parried attack (`+0x204C` = kind,
    /// `+0x2054` = 10, `+0x2050` = 60, phase flag 0x2D): no slow, no glow,
    /// skipped once the part's cuts are done (`open_qte`).
    fn parry_window(&mut self, kind: u32) {
        self.open_qte(kind, false, false);
    }

    fn laser_aim(&mut self, t: &TargetInfo) {
        if self.finished() {
            self.step = 2;
        }
        if t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
        }
    }

    fn laser_hold(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.finished() || self.timer < 0.0 {
            self.step = 4;
        }
        if t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
        }
    }

    fn laser_fire(&mut self) {
        if self.crossed(60.0) || self.crossed(268.0) {
            self.fx_stop.push((4, 60.0));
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
    }

    fn stomp_lift(&mut self, foot_d: f32, stop: f32) {
        self.set_root_scale(0.9);
        if self.finished() {
            self.count -= 1;
            // (The exe goes to the recovery whatever the count: the second
            // stomp is never reached from here.)
            let _ = (foot_d, stop);
            self.step = 4;
        }
    }

    fn stomp_down(&mut self, foot_d: f32, stop: f32) {
        if self.finished() {
            self.step = 4;
            self.count -= 1;
            if self.count > 0 {
                self.step = 2;
            }
            if foot_d > stop || self.hit_target {
                self.step = 4;
            }
        }
    }

    fn stomp_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    fn barrage_mark(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
        self.timer2 -= dt;
        if self.timer2 >= 0.0 || self.marks.len() > 5 {
            return;
        }
        self.timer2 += 4.0;
        let away = (self.body.pos - t.pos).with_y(0.0).normalize_or(Vec3::Y);
        let d = self.rng.float(0.0, 3.0) + 5.0;
        let mut p = t.pos + away * d;
        p.x += self.rng.float(-8.0, 8.0);
        p.z += self.rng.float(-8.0, 8.0);
        self.marks.push(p);
        self.effects_out.push((0xC4, p));
    }

    fn barrage_fire(&mut self, dt: f32) {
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

    fn barrage_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    fn blade_slam_swing(&mut self, t: &TargetInfo) {
        if self.set_type != 3 && self.flag(0x19) {
            self.blade_area = self.bone_world(PARTNER_BONE).map(|m| m.transform_point3(Vec3::new(0.0, 0.0, 8.7)));
        }
        if self.flag(10) && t.present {
            if let Some(m) = self.bone_world(PARTNER_BONE) {
                let tip = m.transform_point3(Vec3::new(0.0, 0.0, 8.7));
                if Vec2::new(tip.x - t.pos.x, tip.z - t.pos.z).length() < 16.0 {
                    self.slow = Some((60.0, 0.01));
                }
            }
        }
        if self.finished() {
            self.step = 3;
            if self.set_type == 3 {
                self.step = 5;
                self.set_flag(0x13);
            }
        }
    }

    fn blade_slam_end(&mut self) {
        if self.finished() {
            self.set_wait();
            self.arm_cooldown(60.0);
        }
    }

    fn laser2_aim(&mut self, t: &TargetInfo, dt: f32) {
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
        let away = (t.pos - self.body.pos).with_y(0.0).normalize_or(Vec3::Y);
        let want = t.pos + away * 10.0;
        let mut d = (want - self.aim) * 0.1;
        if d.length_squared() > 9.0 {
            d = d.normalize() * 3.0;
        }
        self.aim += d;
    }

    fn laser2_sweep(&mut self, t: &TargetInfo, dt: f32) {
        self.aim.x += self.aim_vel.x * dt;
        self.aim.z += self.aim_vel.z * dt;
        self.aim_vel *= 1.02f32.powf(dt);
        self.timer2 = wrap(self.timer2 + dt * 2.0 * DEG);
        let to = (t.pos - self.aim).normalize_or(Vec3::Y);
        self.aim.x += to.x * 0.03 * dt;
        self.aim.z += to.z * 0.03 * dt;
        self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 8;
            self.count3 -= 1;
            if self.count3 < 1 || t.hdist2 <= 625.0 {
                self.step = 10;
            }
            if self.weak {
                self.step = 8;
            }
        }
    }

    fn arm_missiles_fire(&mut self, t: &TargetInfo, dt: f32) {
        self.timer2 -= dt;
        if self.timer2 < 0.0 {
            self.set_flag(flag::ARM_MISSILES);
            if let Some((from, dir)) = self.tube(ARM_PODS[self.count as usize % 16]) {
                self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x13, speed: 2.0, kind: MissileKind::Arm, range: 800.0, damage: None });
            }
            self.count = (self.count + 1) % 16;
            self.timer2 = if self.set_type == 0 { 20.0 } else { 15.0 };
        }
        self.timer -= dt;
        if self.timer < 0.0 {
            self.step = 4;
        }
    }

    /// `0x00AF4780` (0x1A): the short volley, one unit `2064`: in its frames
    /// 100..260 one missile every 15 frames from the pods `0x806`.. once
    /// round (16; `0x3B003`, bullet kind 2 — 3 with `SetType` 3 —, param
    /// `0x13`, flag 0x3B); at its end the wait (the blade slam with `SetType`
    /// 3). It turns 0.06 a frame, ≤ 4°·dt, in `Flag0` bit 0.
    /// DEVIATION: bullet kind 2 (a rising, slowing homing missile, inline
    /// in `0x00AE8970`) flies as kind 4 (`MissileKind::Arm`).
    fn arm_missiles2(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step == 0 {
            self.play(0x86, 0.267, 1.0);
            self.beam = None;
            self.timer2 = 0.0;
            self.count = 0;
            self.count2 = 0;
            self.step = 1;
        }
        if self.step == 1 {
            if self.finished() {
                self.set_wait();
                self.cooldown = by_difficulty(self.difficulty, 60.0, 30.0, 6.0);
                if self.set_type == 3 {
                    self.request(action::BLADE_SLAM, 0);
                }
            }
            let f = self.frame();
            if f > 100.0 && f <= 260.0 {
                self.set_flag(flag::ARM_MISSILES);
                self.timer2 -= dt;
                if self.timer2 < 0.0 && self.count2 == 0 {
                    if let Some((from, dir)) = self.tube(ARM_PODS[self.count as usize % 16]) {
                        self.missiles.push(MissileReq { from, dir, target: t.pos, param: 0x13, speed: 2.0, kind: MissileKind::Arm, range: 800.0, damage: None });
                    }
                    self.count += 1;
                    self.timer2 = 15.0;
                    if self.count > 15 {
                        self.count2 = 1;
                    }
                }
            }
        }
        if self.flag(0) && t.present {
            self.turn(0.06, 0.01 * DEG, dt * 4.0 * DEG);
        }
    }

    /// Step 4 of the jump: another jump (step 1) or the press (step 5) by
    /// the jumps left, the angle and the distance (the last request wins).
    fn jump_land(&mut self, t: &TargetInfo) {
        let press_check = |s: &mut Self| {
            if s.count < 2 && s.flag(4) && t.abs_rel_yaw < 40.0 * DEG && t.dist2 > 625.0 {
                s.request(action::JUMP, 5);
            }
        };
        if self.count < 1 {
            press_check(self);
        } else {
            if self.flag(4) && t.abs_rel_yaw < 120.0 * DEG && t.dist2 <= 900.0 {
                self.request(action::JUMP, 1);
                if self.count < 2 {
                    self.request(action::JUMP, 5);
                }
            }
            if self.count < 1 || !self.flag(4) || t.abs_rel_yaw >= 60.0 * DEG || t.dist2 > 1444.0 {
                press_check(self);
            } else if self.count < 2 {
                if self.rng.int(0, 1) != 0 {
                    self.request(action::JUMP, 5);
                }
                press_check(self);
            }
        }
        if self.finished() {
            self.set_wait();
            self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
        }
    }

    /// `0x00AE97E0` (every frame after the actions): the motion's flags
    /// switch hit bodies off for Raiden's blows (`0x008F0450(name, 0x10000,
    /// on)`): `Flag1` bit 0x32 the arms' (`hand`, `kata`), 0x33 the tail's,
    /// 0x34 the body's and core's. Matched by substring of the body's name
    /// (`em0200_COL._<bone>_<part>`).
    pub fn hurtbox_on(&self, part: &str) -> bool {
        let name = format!("_{part}");
        if self.flag(0x32) && (name.contains("hand") || name.contains("kata")) {
            return false;
        }
        if self.flag(0x33) && name.contains("tail") {
            return false;
        }
        if self.flag(0x34) && (name.contains("_body") || name.contains("_core")) {
            return false;
        }
        true
    }

    /// `0x00AE9670` (vtable `+0x1A4`): the result of one of RAY's attacks on
    /// Raiden — landed (`+0x1D1C` / `+0x1D20`), or parried with hit kind
    /// `0xAF`..`0xB5` (`+0x1F98`).
    pub fn attack_result(&mut self, no: u32, landed: bool, parried: bool) {
        if landed {
            self.hit_target = true;
        }
        if parried && hit_kind(no).is_some_and(|k| (0xAF..=0xB5).contains(&k)) {
            self.parried_flag = true;
        }
    }

    /// Event 0x10 on RAY (`0x00AE8F30`): the QTE `0x2F`; the sword, its
    /// arm's and hand's hit bodies off.
    pub fn start_qte1(&mut self) {
        self.beam = None;
        self.path = None;
        self.leap_curve = None;
        self.cut_region = 0x10;
        self.event = Some(RayEvent::Qte1);
        self.request(action::QTE, 0);
    }

    /// The per-action think (`0x00AFFFF0`).
    fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        let _ = out;
        let t = input.target;
        let d = self.difficulty;
        match self.action {
            action::WAIT => self.think_wait(input),
            // `0x00AEBD10`.
            action::WALK => {
                self.walk_time += input.time;
                if self.step != 0 && self.step < 4 {
                    self.timer -= input.time;
                    if self.step == 3 && t.abs_rel_yaw > 80.0 * DEG {
                        self.step = 4;
                    } else if self.walk_mode == 1 {
                        if self.step == 3 && t.hdist2 < 900.0 {
                            self.step = 4;
                        } else if self.walk_time > 300.0 && t.hdist2 > 2500.0 {
                            self.request(action::CHARGE, 0);
                        }
                    } else if t.dist2 <= 2500.0 {
                        self.request(action::LEAP, 0);
                    }
                }
            }
            action::CHARGE => {
                // The run stops: blocked ahead for more than 3 frames,
                // Raiden behind, or `+0x1FAC` (never set in R-00).
                if self.step == 4 && (self.blocked_ahead > 3 || t.abs_rel_yaw > 90.0 * DEG) {
                    self.step = 5;
                }
            }
            // `0x00AEC5E0` / `0x00AEC6D0` (Hard and above).
            action::STOMP_R | action::STOMP_L if self.step != 0 && d > 1 => {
                if self.flag(4) && !self.hit_target && t.hdist2 <= 1225.0 && t.hdist2 > 25.0 && t.abs_rel_yaw < 150.0 * DEG {
                    let a = if self.stomp_chain & 1 == 0 { action::JUMP } else { action::MISSILES };
                    self.request(a, 0);
                    self.stomp_chain += 1;
                }
                if self.flag(4) && !self.hit_target && t.hdist2 <= 1225.0 && t.hdist2 > 400.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.pattern_mid();
                }
            }
            // `0x00AEC7C0` (Hard and above): the tail.
            action::BARRAGE if self.step != 0 && d > 1 => {
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 90.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AEC860`: weak, Raiden within 40 m → the blade slam.
            action::LASER2 if self.weak && t.hdist2 < 1600.0 => {
                self.beam = None;
                self.request(action::BLADE_SLAM, 0);
            }
            // `0x00AEC8D0`: both tests run; the last request wins.
            action::ARM_MISSILES if self.step != 0 => {
                if self.flag(4) && t.hdist2 <= 2025.0 && t.hdist2 > 400.0 && t.abs_rel_yaw < 90.0 * DEG && !self.armless() {
                    self.request(action::BLADE_SLAM, 0);
                }
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AECA00` (Hard and above).
            action::ARM_MISSILES2 if self.step != 0 && d > 1 => {
                if self.flag(4) && t.hdist2 <= 5625.0 && t.hdist2 > 1600.0 && t.abs_rel_yaw < 150.0 * DEG {
                    self.request(action::TAIL, 0);
                }
            }
            // `0x00AECA80` (Hard and above): a charge, or one in three the
            // pattern `0x00AE9AB0`.
            action::TAIL | action::TAIL2 if self.step != 0 && d > 1 => {
                let far = self.flag(4) && t.hdist2 <= 40000.0 && t.hdist2 > 2500.0 && t.abs_rel_yaw < 90.0 * DEG;
                if far {
                    self.request(action::CHARGE, 0);
                }
                if self.rng.int(0, 2) == 0 && far {
                    self.pattern_tail();
                }
            }
            // `0x00AF5240` (below Hard): after a jump that hit Raiden, the
            // hop back (or a leap when blocked behind).
            action::JUMP if d < 2 && self.hit_target && self.flag(4) => {
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
                self.request(a, 0);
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
        if self.timer <= 0.0 {
            limit = 100.0;
            if t.dist2 > 2500.0 {
                self.request(action::WALK, 0);
            }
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

    /// `0x00AF6BF0` (15–26 m ahead): beyond 12 m a stomp with the foot
    /// within 7 m of Raiden (bone `0x20` → `0x13`, then `0x2B` → `0x12`,
    /// which wins) or the jump; nearer, or with no foot near, a coin: the
    /// wait or the hop back (a leap when blocked behind).
    fn pattern_near(&mut self, input: &TickIn) {
        const TABLE: [u32; 8] = [0x13, 0x1D, 0x12, 0x13, 0x1D, 0x13, 0x13, 0x1D];
        let mut a = TABLE[(self.pattern[0] & 7) as usize];
        let t = input.target.pos;
        let near = |p: Option<Vec3>| p.is_some_and(|p| Vec2::new(p.x - t.x, p.z - t.z).length() < 7.0);
        let hd = Vec2::new(self.body.pos.x - t.x, self.body.pos.z - t.z).length();
        let mut coin = hd < 12.0;
        if !coin && (a == action::STOMP_L || a == action::STOMP_R) {
            let l = near(self.bone_pos(LEFT_FOOT));
            let r = near(self.bone_pos(RIGHT_FOOT));
            if r {
                a = action::STOMP_R;
            } else if l {
                a = action::STOMP_L;
            } else {
                coin = true;
            }
        }
        if coin {
            a = action::WAIT;
            if self.rng.int(0, 1) != 0 {
                a = if self.blocked_behind(input.world) { action::LEAP } else { action::HOP_BACK };
            }
        }
        // (Action 0 is requested too: the wait restarts.)
        self.request(a, 0);
        self.pattern[0] = (self.pattern[0] + 1) % 8;
    }

    /// `0x00AE9920` (25–35 m): the barrage / charge, or the arm slams when
    /// angry: `SetType` 0 with half its hit points gone or a part cut
    /// (`+0xDC4`), or `SetType` 1 (not without the right arm, `+0x1CFC`).
    /// A charge with the "Ray" probe blocked for more than a frame becomes
    /// a leap that remembers it (`+0x2044` = 3).
    fn pattern_mid(&mut self) {
        const ANGRY: [u32; 8] = [0x16, 0x16, 3, 0x16, 0x16, 3, 0x16, 0x16];
        const NORMAL: [u32; 8] = [0x14, 3, 3, 0x14, 3, 0x14, 0x14, 3];
        let i = (self.pattern[1] & 7) as usize;
        let mut a = NORMAL[i];
        if self.set_type == 0 && !self.armless() && (self.hp as f32 <= self.max_hp as f32 * 0.5 || self.cut_parts != 0) {
            a = ANGRY[i];
        }
        if self.set_type == 1 && !self.armless() {
            a = ANGRY[i];
        }
        if a == action::CHARGE && self.blocked_ahead > 1 {
            a = action::LEAP;
            self.leap_from = 3;
        }
        self.request(a, 0);
        self.pattern[1] = (self.pattern[1] + 1) % 8;
    }

    /// `0x00AE9A30` (35–60 m): barrage, head laser, tail, the short arm
    /// missiles `0x1A` (the tail is the head laser when `+0x1D04` is set,
    /// never in R-00).
    fn pattern_far(&mut self) {
        const TABLE: [u32; 8] = [0x14, 0xB, 0x1B, 0x1A, 0x1A, 0x14, 0xB, 0x1B];
        let a = TABLE[(self.pattern[2] & 7) as usize];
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
        // `0x00AC80A0` is called by every action that moves by its motion;
        // the scale is 1 unless the action says otherwise.
        self.set_root_scale(1.0);
        self.blade_area = None;
        match self.action {
            action::WAIT => {
                if self.step == 0 {
                    if self.weak {
                        self.play(0xDC, 0.267, 1.0);
                    } else {
                        self.play_pair(0x05, 0x06, 0.267, 1.0);
                    }
                    self.timer = self.wait_timer();
                    self.count = 0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
                if self.step == 1 {
                    self.update_posture(&t);
                    // Below Hard, Raiden within 22 m holds the wait 240 frames once.
                    if self.difficulty < 2 && self.count == 0 && t.hdist2 <= 484.0 {
                        self.count = 1;
                        self.timer = 240.0;
                    }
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
            action::WALK => self.walk(input),
            action::LEAP => self.leap(input),
            action::CHARGE => self.charge(input),
            action::MISSILES => self.missiles_shoulder(input),
            action::HOP => {
                // Inline (`0x00B016A0` case 5): unit `0x1E`, 10 frames of blend.
                if self.step == 0 {
                    self.play_from(0x1E, 0.1667, 1.0, 0.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::HOP_BACK => {
                // `0x00AF1390`: the same unit at 1.3, pushed back along the
                // facing + π at its start by half the root motion's speed
                // (in `tick`); at its end the jump is requested, then the
                // wait (the last request wins).
                if self.step == 0 {
                    self.play_from(0x1E, 0.1667, 1.3, 0.0);
                    self.hop_yaw = wrap(self.yaw + std::f32::consts::PI);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::JUMP, 0);
                    self.set_wait();
                }
            }
            action::TURN_R90 | action::TURN_R180 | action::TURN_L90 | action::TURN_L180 => {
                // Inline: the posture pair at 0.9 (1.2 one in three) speed,
                // the root motion scaled 1.5 (1 near, `+0x1D0C`); turning
                // toward Raiden beyond 20 m in its `Flag0` bit-0 window.
                if self.step == 0 {
                    let (far, near) = match self.action {
                        action::TURN_R90 => (0x2B, 0x30),
                        action::TURN_R180 => (0x2D, 0x32),
                        action::TURN_L90 => (0x2C, 0x31),
                        _ => (0x2E, 0x33),
                    };
                    let speed = if self.rng.int(0, 2) == 1 { 1.2 } else { 0.9 };
                    self.play_pair(far, near, 0.267, speed);
                    self.timer = if self.posture_near { 1.0 } else { 1.5 };
                    self.step = 1;
                }
                if self.step == 1 {
                    self.update_posture(&t);
                    self.set_root_scale(self.timer);
                    if self.finished() {
                        self.set_wait();
                    }
                }
                if self.flag(0) && t.hdist2 > 400.0 {
                    self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
                }
            }
            action::LASER => self.laser(input, out),
            action::ROAR => {
                // `0x00AF1FF0`: the posture pair `0008` / `0208`.
                if self.step == 0 {
                    self.play_pair(0x07, 0x08, 0.267, 1.0);
                    self.beam = None;
                    self.step = 1;
                }
                self.update_posture(&t);
                if self.finished() {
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
            action::ARM_MISSILES2 => self.arm_missiles2(input),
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

    /// `0x00AF0630`: the walk — start (`0010` / `0210`), five loops, stop,
    /// all posture pairs; it turns toward Raiden 0.2° a frame at most while
    /// walking (`+0x1F90` is set every frame by the update `0x00B01870`; the
    /// route turn of `0x00A979D0` needs a route, RAY's set has none). At its
    /// end the roar follows when `+0x203C` is set.
    fn walk(&mut self, input: &TickIn) {
        let t = input.target;
        match self.step {
            0 => {
                self.play_pair(0x10, 0x1F, 0.267, 1.0);
                self.timer = self.rng.int(1, 5) as f32 * 60.0;
                self.count = 0;
                self.step = 1;
            }
            1 => {
                self.update_posture(&t);
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play_pair(0x11, 0x20, 0.0167, 1.0);
                self.step = 3;
            }
            3 => {
                self.update_posture(&t);
                if self.motion_end() {
                    self.count += 1;
                    if self.count > 4 {
                        self.step = 4;
                    }
                }
            }
            4 => {
                self.play_pair(0x12, 0x21, 0.5, 1.0);
                self.step = 5;
            }
            5 => {
                self.update_posture(&t);
                if self.finished() {
                    self.set_wait();
                }
            }
            _ => {}
        }
        if self.step < 4 {
            self.turn(0.1, 0.01 * DEG, 0.2 * DEG);
        }
    }

    /// `0x00AFD4E0`: the leap. `0060` (from frame 110 along the path),
    /// `0061` in the air, `0062` landing. The point: Raiden's position moved
    /// `Lcg(−10, 10)` m along the line from RAY to him (`0x00AFB020` looks for
    /// a route point first; RAY's set has none — `pa15_path.bin` is empty);
    /// weak, an end of the arena (`(95, 10.17, 74)` or `(105, 10.4, −77.52)`).
    /// The path is the two-segment Bézier of `0x00AFB2B0` over 60 frames
    /// (plus half a frame per metre beyond 30 m). Afterwards: laser 2 (the
    /// head laser once it was used) beyond 40 m ahead, a charge one in two
    /// beyond 60 m or when the leap replaced a charge, laser 2 when weak.
    fn leap(&mut self, input: &TickIn) {
        let t = input.target;
        match self.step {
            0 => {
                self.play(0x0A, 0.267, 1.0);
                self.timer = 600.0;
                self.timer2 = 20.0;
                self.count = 0;
                let line = (t.pos - self.body.pos).normalize_or(Vec3::Z);
                let mut to = t.pos + line * self.rng.int(-10, 10) as f32;
                if self.weak {
                    self.timer2 = 28.0;
                    to = if self.body.pos.z <= 0.0 { Vec3::new(95.0, 10.17, 74.0) } else { Vec3::new(105.0, 10.4, -77.52) };
                }
                self.saved = to;
                self.leap_t = 0.0;
                self.leap_prev_t = 0.0;
                self.leap_from_prev = self.leap_from;
                self.leap_from = -1;
                self.leap_curve = None;
                self.path = None;
                let d = Vec2::new(to.x - self.body.pos.x, to.z - self.body.pos.z).length();
                self.leap_frames = 60.0;
                if d > 30.0 {
                    self.leap_frames = (d - 30.0) * 0.5 + 60.0;
                }
                self.step = 1;
            }
            1 => {
                // From frame 110 of `0060` (`0x00A950A0`).
                if self.frame() > 110.0 && self.leap_curve.is_none() {
                    self.leap_curve = Some(leap_curve(self.body.pos, self.saved));
                }
                if self.leap_curve.is_some() {
                    self.follow_leap(input.time);
                }
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x0B, 0.0333, 1.0);
                self.step = 3;
                self.follow_leap(input.time);
                if self.leap_t >= 2.0 {
                    self.step = 4;
                }
            }
            3 => {
                self.follow_leap(input.time);
                if self.leap_t >= 2.0 {
                    self.step = 4;
                }
            }
            4 => {
                self.play(0x0C, 0.0833, 1.0);
                self.leap_curve = None;
                self.step = 5;
                self.leap_end(input);
            }
            5 => self.leap_end(input),
            _ => {}
        }
        if self.step == 3 {
            self.turn(0.1, 0.01 * DEG, 2.0 * DEG);
            if self.weak {
                self.turn(0.2, 0.01 * DEG, 8.0 * DEG);
            }
        }
    }


    /// `0x00AEBF20`: the charge. Parried (`+0x1F98`) once running: the
    /// stagger and the head's part-QTE window (`+0x204C` = `0xC`, 10 frames
    /// of delay, 60 frames, phase flag 0x2D) unless the head is cut through.
    /// `2100` (blend 16 frames) turning in (0.3 a frame, 7° / 10° / 14°),
    /// the run `2101` up to 480 frames turning (0.1 / 0.12 / 0.15 a frame,
    /// 0.5° / 1° / 2° × dt) until Raiden is behind or the "Ray" probe was
    /// blocked (the think), 20 frames, then `2102` once the run's phase is in
    /// its first 5 frames; the root motion scaled 1.15 / 1.3 on Hard and
    /// above with Raiden beyond 55 / 80 m. Afterwards the turns toward him.
    fn charge(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step != 0 && self.parried_flag {
            self.request(action::STAGGER, 0);
            self.body_breaks = 0;
            self.parry_window(0xC);
            return;
        }
        let (turn_start, rate, per_frame) = match self.difficulty {
            2 => (10.0 * DEG, 0.12, 1.0 * DEG),
            d if d > 2 => (14.0 * DEG, 0.15, 2.0 * DEG),
            _ => (7.0 * DEG, 0.1, 0.5 * DEG),
        };
        if self.step == 0 {
            self.count2 = 0;
            self.step = 1;
        }
        match self.step {
            1 => {
                self.play(0x16, 0.267, 1.0);
                self.timer = 600.0;
                self.timer2 = 1.0;
                if self.difficulty > 1 {
                    if t.hdist2 > 3025.0 {
                        self.timer2 = 1.15;
                    }
                    if t.hdist2 > 6400.0 {
                        self.timer2 = 1.3;
                    }
                }
                self.parried_flag = false;
                self.count = 0;
                self.step = 2;
                self.charge_start(dt, turn_start);
            }
            2 => self.charge_start(dt, turn_start),
            3 => {
                self.play(0x17, 0.0, 1.0);
                self.timer = 480.0;
                self.step = 4;
                self.charge_run(input, rate, per_frame);
            }
            4 => self.charge_run(input, rate, per_frame),
            5 => {
                self.step = 6;
                self.timer = 20.0;
                self.charge_brake(dt);
            }
            6 => self.charge_brake(dt),
            7 => {
                self.play(0x18, 0.267, 1.0);
                self.count2 += 1;
                self.timer = 600.0;
                self.step = 8;
                self.charge_end(input);
            }
            8 => self.charge_end(input),
            _ => {}
        }
    }

    /// Tube direction and position of a missile bone.
    fn tube(&self, id: i16) -> Option<(Vec3, Vec3)> {
        let m = self.bone_world(id)?;
        Some((m.w_axis.truncate(), m.z_axis.truncate().normalize_or_zero()))
    }

    /// `0x00AF0AC0`: `0080`; from frame 15, a missile every 5 frames from
    /// the shoulder tubes, two salvos of six (`0x3B002`, param `0x14`,
    /// 1 m a frame, range 800): the first around where RAY stood (±5 m), the
    /// second on Raiden (±1 m, three times in four ±5 more). At its end,
    /// with the cooldown over and Raiden beyond 40 m within ±50°: the tail,
    /// then one in three each the charge and the barrage.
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
                if self.finished() {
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

    /// `0x00AF95F0`: the head laser. `2020` with RAY's own effect 4 (the
    /// charge glow on `+0x1590`), turning 3° a frame beyond 20 m; `2021`
    /// (30 frames at most, 1° a frame); `2022`: at frames 60 and 268 the
    /// glow stops and the beam bullet starts (param `0x15`, hit `0xBA`; flag
    /// 0x30 / 0x31), ending at 207 and 450; no turning while it fires.
    fn laser(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x70, 0.267, 1.0);
                self.beam = None;
                out.effects.push(4);
                self.step = 1;
                self.laser_aim(&t);
            }
            1 => self.laser_aim(&t),
            2 => {
                self.play(0x71, 0.0833, 1.0);
                self.timer = 30.0;
                self.step = 3;
                self.laser_hold(&t, dt);
            }
            3 => self.laser_hold(&t, dt),
            4 => {
                self.play(0x72, 0.0833, 1.0);
                self.step = 5;
                self.laser_fire();
            }
            5 => self.laser_fire(),
            _ => {}
        }
    }

    /// `0x00AFDCF0` (0x12) / `0x00AFE400` (0x13): the stomp. Parried
    /// (`+0x1F98`) in steps 3..5: the leg reaction (`0x28` / `0x29`) and the
    /// leg's part-QTE window (`0x10` / `0xE`, 10 frames of delay). Else the
    /// 3-child node "RHUMITUKE" / "LHUMITUKE" — near, mid, far (`2234` /
    /// `2230` / `2238`, left `2244` / `2240` / `2248`) — lift and stomp, one
    /// or (one in four) two stomps, recover; the root motion at 0.9 while
    /// lifting. The node's parameter follows the stomping foot's distance
    /// to Raiden (bone `0x20` for 0x12, `0x2B` for 0x13; 0 near .. 2 far,
    /// eased 0.3 a frame in `Flag0` bit 0) and RAY turns so that its
    /// locator `0xF00` points at Raiden (0.1 a frame, ≤ 3°), both until an
    /// attack of RAY's hit Raiden (`+0x1D20`).
    fn stomp(&mut self, input: &TickIn) {
        let right = self.action == action::STOMP_R;
        if (3..=5).contains(&self.step) && self.parried_flag {
            self.request(if right { action::LEG_L } else { action::LEG_R }, 0);
            self.body_breaks = 0;
            self.parry_window(if right { 0x10 } else { 0xE });
            return;
        }
        let t = input.target;
        // The exe measures 0x12's stomp from bone 0x20 and 0x13's from 0x2B.
        let foot = if right { LEFT_FOOT } else { RIGHT_FOOT };
        let (near, mid, far) = if right { (0x55u32, 0x52u32, 0x58u32) } else { (0x5E, 0x5B, 0x61) };
        let (d_min, d0, d1, d2, k0, k1, stop) = if right { (9.873, 10.97, 19.4, 30.75, 0.118624, 0.0881057, 35.75) } else { (11.988, 13.32, 25.85, 37.4, 0.0798085, 0.0865801, 42.4) };
        let foot_pos = self.bone_pos(foot);
        let foot_d = foot_pos.map_or(0.0, |p| Vec2::new(p.x - t.pos.x, p.z - t.pos.z).length());
        match self.step {
            0 => {
                self.blend_w = 1.0;
                self.play_triple(near, mid, far, 0.5);
                // `0x00AFB740`: the pack's effect `0xCE` on the locator
                // `0xF00`. DEVIATION: started at the locator's position, not
                // attached to it.
                if let Some(p) = self.bone_pos(PARTNER_BONE) {
                    self.effects_out.push((0xCE, p));
                }
                self.count = if self.rng.int(0, 3) == 1 { 2 } else { 1 };
                self.hit_target = false;
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
                self.stomp_lift(foot_d, stop);
            }
            1 => self.stomp_lift(foot_d, stop),
            2 => {
                self.play_triple(near + 1, mid + 1, far + 1, 0.0833);
                self.step = 3;
                self.stomp_down(foot_d, stop);
            }
            3 => self.stomp_down(foot_d, stop),
            4 => {
                self.play_triple(near + 2, mid + 2, far + 2, 0.0833);
                self.step = 5;
                self.stomp_end();
            }
            5 => self.stomp_end(),
            _ => {}
        }
        if self.flag(0) && !self.hit_target && foot_d > d_min {
            let mut w = self.blend_w;
            if foot_d < d0 {
                w = 0.0;
            }
            if foot_d > d2 {
                w = 2.0;
            }
            if foot_d >= d0 && foot_d < d1 {
                w = (foot_d - d0) * k0;
            }
            if foot_d >= d1 && foot_d < d2 {
                w = (foot_d - d1) * k1 + 1.0;
            }
            self.blend_w += (w - self.blend_w) * 0.3;
        }
        self.set_node_param((self.blend_w - 1.0) * LEAN_RANGE);
        if self.flag(0) && !self.hit_target {
            if let Some(loc) = self.bone_pos(PARTNER_BONE) {
                let off = wrap((loc.x - self.body.pos.x).atan2(loc.z - self.body.pos.z) - self.yaw);
                let want = wrap((t.pos.x - self.body.pos.x).atan2(t.pos.z - self.body.pos.z) - off);
                self.yaw = turn_toward(self.yaw, want, 0.1, 3.0 * DEG, 0.1 * DEG);
            }
        }
    }

    /// `0x00AFEB10`: the marked barrage. `2000`; `2001` marks six points
    /// every 4 frames for 39 frames, each 5–8 m from Raiden toward RAY and
    /// ±8 m, with the pack's effect `0xC4` on it; `2001` again firing one
    /// shoulder missile (kind 6, param `0x14`) at each mark every 3 frames
    /// (78 frames), each stopping its mark; flag 0x2F; `2002`.
    fn barrage(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x69, 0.267, 1.0);
                self.beam = None;
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer2 = 4.0;
                self.timer = 39.0;
                self.marks.clear();
                self.step = 3;
                self.barrage_mark(&t, dt);
            }
            3 => self.barrage_mark(&t, dt),
            4 => {
                self.play(0x6A, 0.0, 1.0);
                self.timer = 78.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 5;
                self.barrage_fire(dt);
            }
            5 => self.barrage_fire(dt),
            6 => {
                self.play(0x6B, 0.0833, 1.0);
                self.step = 7;
                self.barrage_end();
            }
            7 => self.barrage_end(),
            _ => {}
        }
    }

    /// `0x00AF2480`: the arm slam (`2400` from frame 0, `2401` at ×2, `2402`
    /// at ×1.4). Parried (`+0x1F98`) in steps 1..5: stuck (`0x2A`). In
    /// `Flag0` bit 10 it closes in: during `2400` to 30 m of Raiden (1 % of
    /// the gap a frame), during `2402` to 35 m (0.1 %) and back out to 33 m
    /// (1 %). It turns 5° a frame toward Raiden beyond 15 m and 5°.
    fn arm_slam(&mut self, input: &TickIn) {
        if (1..6).contains(&self.step) && self.parried_flag {
            self.body_breaks = 0;
            self.request(action::ARM_STUCK, 0);
            return;
        }
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play_from(0x74, 0.0833, 1.0, 0.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
            }
            2 => {
                self.play_from(0x75, 0.0, 2.0, 0.0);
                self.step = 3;
            }
            4 => {
                self.play_from(0x76, 0.0833, 1.4, 0.0);
                self.step = 5;
            }
            _ => {}
        }
        match self.step {
            1 | 3 => {
                if self.finished() {
                    self.step += 1;
                }
            }
            5 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                }
            }
            _ => {}
        }
        if self.flag(10) {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let len = d.length();
            let n = d.normalize_or(Vec3::Y);
            if self.step == 1 && len * len > 900.0 {
                self.body.pos += n * (30.0 - len) * 0.01 * dt;
            }
            if self.step == 5 {
                if len * len > 1225.0 {
                    self.body.pos += n * (35.0 - len) * 0.001 * dt;
                }
                if len * len < 1089.0 {
                    self.body.pos += n * (33.0 - len) * 0.01 * dt;
                }
            }
        }
        let hd = Vec2::new(self.body.pos.x - t.pos.x, self.body.pos.z - t.pos.z).length();
        if hd >= 15.0 && self.flag(0) && t.abs_rel_yaw > 5.0 * DEG {
            self.turn(0.1, 0.01 * DEG, 5.0 * DEG);
        }
    }

    /// `0x00AF2B30`: the blade-arm slam `2440` → `2442`. Flag 0x15. In its
    /// `Flag0` bit 0x19 window RAY carries a QTE area (kind `0x14`, type 9:
    /// Raiden's B + Y, `+0xE74`) at its locator `0xF00` + (0, 0, 8.7), radius
    /// 14, height 2.5 (`crate::boss`); in bit 10, with the blade tip there
    /// within 16 m of Raiden, the world slows (`FUN_00B7AB80(60, 0.01)`).
    /// In bit 0 the locator homes on Raiden (a tenth of the gap, at most
    /// 0.1 m a frame) and RAY turns hard (0.3 a frame, ≤ 16°). The parry of
    /// its `No` 0x10 (hit kind `0xB5`) is the other way into the QTE
    /// (`parried`).
    fn blade_slam(&mut self, input: &TickIn) {
        let t = input.target;
        if self.step == 0 {
            self.step = 1;
            self.count = self.rng.int(0, 1) + 1;
            self.parried_flag = false;
            self.set_flag(flag::BLADE_SLAM);
        }
        match self.step {
            1 => {
                self.play(0x98, 0.267, 1.0);
                self.beam = None;
                self.step = 2;
                self.blade_slam_swing(&t);
            }
            2 => self.blade_slam_swing(&t),
            3 => {
                self.play(0x9A, 0.0167, 1.0);
                self.step = 4;
                self.blade_slam_end();
            }
            4 => self.blade_slam_end(),
            5 => {
                // `SetType` 3: the QTE starts by itself.
                self.event = Some(RayEvent::Qte1);
                self.request(action::QTE, 0);
                return;
            }
            _ => {}
        }
        if self.flag(0) {
            if let Some(p) = self.bone_pos(PARTNER_BONE) {
                let mut d = (t.pos - p).with_y(0.0) * 0.1;
                if d.length_squared() > 0.01 {
                    d = d.normalize() * 0.1;
                }
                self.body.pos += d;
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


    /// `0x00AF3100`: the sweeping laser. `2026` (head IK limits set, laser 2
    /// marked used, two sweeps); `2027` for 15 frames: the aim point
    /// (`+0x1570`) moves a tenth of the way (≤ 3 m a frame) toward 10 m
    /// beyond Raiden on RAY's line; `2028` fires (bullet `0x35`, param
    /// `0x16`, flag 0x30 / 0x31, the glow on `+0x1590` stopped); `2029` for
    /// 180 frames: the aim drifts by a velocity set at 0.2 m a frame toward
    /// Raiden, growing 1.02^dt, and creeps 0.03 m a frame toward him; then
    /// another sweep (`2027` 30 frames) unless the sweeps are used up or
    /// Raiden is within 25 m — weak, always — else `202A`.
    fn laser2(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x7C, 0.267, 1.0);
                self.beam = None;
                self.count3 = 2;
                self.laser2_used = true;
                self.step = 1;
                self.laser2_limits(true);
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x7D, 0.267, 1.0);
                self.timer = 15.0;
                self.count = 0;
                self.aim = t.pos;
                self.step = 3;
                self.laser2_aim(&t, dt);
            }
            3 => self.laser2_aim(&t, dt),
            4 => {
                self.play(0x7E, 0.0, 1.0);
                self.fx_stop.push((4, 30.0));
                if self.beam.is_none() {
                    self.laser_flag();
                }
                self.beam = Some(Beam { param: 0x16, aim: Some(self.aim) });
                self.step = 5;
            }
            5 => {
                if self.finished() {
                    self.step = 6;
                }
            }
            6 => {
                self.play(0x7F, 0.0, 1.0);
                self.timer = 180.0;
                self.count = 0;
                let to = t.pos - self.aim;
                self.aim_vel = to.normalize_or(Vec3::Y) * 0.2;
                self.timer2 = 0.0;
                self.step = 7;
                self.laser2_sweep(&t, dt);
            }
            7 => self.laser2_sweep(&t, dt),
            8 => {
                self.play(0x7D, 0.0833, 1.0);
                self.timer = 30.0;
                self.count = 0;
                self.beam = None;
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
            11 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                    self.laser2_limits(false);
                }
            }
            _ => {}
        }
        // `0x00AF3100`: the saved point (`+0x1570`, the aim) is looked at
        // in steps 3, 5, 9 (2 frames on) and 7 (10).
        match self.step {
            3 | 5 | 9 => self.look_hold = 2.0,
            7 => self.look_hold = 10.0,
            _ => {}
        }
        if matches!(self.step, 1 | 5) && t.present && t.hdist2 > 400.0 {
            self.turn(0.1, 0.01 * DEG, 3.0 * DEG);
        }
    }

    /// `0x00AF3100` steps 0 / 0xB: the head controllers' limits for the
    /// laser 2 (pitch 9 / 25 / 25 degrees down, yaw 6 / 25 / 25 either way,
    /// 1 degree a frame) and back (`0x00AF6E90`'s, half a degree a frame).
    fn laser2_limits(&mut self, wide: bool) {
        let (p, y, step): ([f32; 3], [f32; 3], f32) = if wide {
            ([0.157_079_64, 0.436_332_32, 0.436_332_32], [0.104_719_76, 0.436_332_32, 0.436_332_32], 0.017_453_292)
        } else {
            ([0.104_719_76, 0.174_532_92, 0.174_532_92], [0.104_719_76, 0.174_532_92, 0.174_532_92], 0.008_726_646)
        };
        for (k, c) in self.look.iter_mut().filter(|c| !c.model_axis).enumerate().take(3) {
            c.set_limits([p[k], -0.174_532_92, 0.1, 0.000_174_532_92, step], [y[k], -y[k], 0.1, 0.000_174_532_92, step]);
        }
    }

    /// `0x00AF4190`: arm pods open (`2060`), `2061` for 540 frames firing a
    /// missile every 20 frames (15 with `SetType` ≠ 0) from the pods
    /// `0x806`..`0x815` in turn (`0x3B003`, bullet kind 4, param `0x13`, 2 m
    /// a frame, range 800, flag 0x3B); `2062` closes.
    fn arm_missiles(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x82, 0.267, 1.0);
                self.beam = None;
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.step = 2;
                }
            }
            2 => {
                self.play(0x83, 0.0, 1.0);
                self.timer = 540.0;
                self.count = 0;
                self.timer2 = 0.0;
                self.step = 3;
                self.arm_missiles_fire(&t, dt);
            }
            3 => self.arm_missiles_fire(&t, dt),
            4 => {
                self.play(0x85, 0.0833, 1.0);
                self.step = 5;
            }
            5 => {
                if self.finished() {
                    self.set_wait();
                    self.cooldown = by_difficulty(self.difficulty, 60.0, 30.0, 6.0);
                }
            }
            _ => {}
        }
    }

    /// `0x00AF4CD0`: two tail swipes (`2040` then `2050`, or the other way
    /// round for 0x1C); within 30 m after the first it stops (missiles /
    /// leap). Parried (`+0x1F98`): the tail hit `0x26`, a half turn and the
    /// tail's part-QTE window (`0xD`) unless the tail is cut.
    fn tail(&mut self, input: &TickIn) {
        let t = input.target;
        if self.step != 0 && self.parried_flag {
            self.request(action::TAIL_HIT, 0);
            self.body_breaks = 0;
            self.yaw = wrap(self.yaw + std::f32::consts::PI);
            self.parry_window(0xD);
            return;
        }
        let first = if self.action == action::TAIL2 { 0x8A } else { 0x89 };
        let second = if self.action == action::TAIL { 0x8A } else { 0x89 };
        match self.step {
            0 => {
                self.set_flag(flag::LEG_ATTACK);
                self.play(first, 0.267, 1.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 1;
            }
            2 => {
                self.play(second, 0.267, 1.0);
                self.beam = None;
                self.step = 3;
            }
            _ => {}
        }
        match self.step {
            1 => {
                if self.finished() {
                    self.step = 2;
                    if t.hdist2 <= 900.0 {
                        self.set_wait();
                        self.arm_cooldown(60.0);
                        let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                        self.request(a, 0);
                    }
                }
            }
            3 => {
                if self.finished() {
                    self.set_wait();
                    self.arm_cooldown(60.0);
                }
            }
            _ => {}
        }
        if self.flag(0) {
            self.turn(0.1, 0.01 * DEG, 10.0 * DEG);
        }
    }

    /// `0x00AF52A0`: jumps toward Raiden (crouch `2302` / `2300`, landing
    /// on him `2303` / `2301`; one or two, two or three on Hard and above),
    /// the press (`2307`, `2308`, lying `2309` 300 / 60 / 0 frames, getting
    /// up `230A`). Parried (`+0x1F98`) in steps 2..8: the stagger and the
    /// head's part-QTE window. In `Flag0` bit 0x19 RAY homes on Raiden
    /// (to 11 m, 10 m for the press; 0.4 of the gap, ≤ 0.5 m a frame); it
    /// turns 1° a frame beyond 15 m in bit 0.
    fn jump(&mut self, input: &TickIn) {
        let t = input.target;
        let dt = input.time;
        if self.step > 1 && self.step < 9 && self.parried_flag {
            self.request(action::STAGGER, 0);
            self.body_breaks = 0;
            self.parry_window(0xC);
            return;
        }
        if self.step == 0 {
            self.step = 1;
            self.count = self.rng.int(0, 1) + 1;
            if self.difficulty > 1 {
                self.count = self.rng.int(0, 2) + 2;
            }
            self.set_flag(flag::LEG_ATTACK);
        }
        match self.step {
            1 => {
                self.jump_crouch();
                if self.finished() {
                    self.step = 3;
                }
            }
            2 => {
                if self.finished() {
                    self.step = 3;
                }
            }
            3 => {
                let id = if (self.reactions > 1 || self.difficulty > 1) && self.rng.int(0, 2) != 0 { 0x8D } else { 0x90 };
                self.play(id, 0.267, 1.0);
                self.beam = None;
                self.parried_flag = false;
                self.step = 4;
                self.jump_land(&t);
            }
            4 => self.jump_land(&t),
            5 => {
                self.play(0x92, 0.1333, 1.0);
                self.beam = None;
                self.step = 6;
            }
            6 | 8 => {
                if self.finished() {
                    self.step += 1;
                }
            }
            7 => {
                self.play(0x93, 0.0333, 1.0);
                self.step = 8;
            }
            9 => {
                self.play(0x94, 0.0667, 1.0);
                self.timer = by_difficulty(self.difficulty, 300.0, 60.0, 0.0);
                self.step = 10;
                self.timer -= dt;
                if self.timer < 0.0 {
                    self.step = 11;
                }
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
            12 => {
                if self.finished() {
                    self.cooldown = by_difficulty(self.difficulty, 180.0, 60.0, 6.0);
                    self.set_wait();
                }
            }
            _ => {}
        }
        if self.flag(0x19) {
            let d = (self.body.pos - t.pos).with_y(0.0);
            let len = d.length();
            let keep = match self.step {
                2 | 4 => Some(11.0),
                6 | 8 => Some(10.0),
                _ => None,
            };
            if let Some(keep) = keep.filter(|k| len > *k) {
                let mut v = d.normalize_or(Vec3::Y) * (keep - len) * 0.4;
                if v.length_squared() > 0.25 {
                    v = v.normalize() * 0.5;
                }
                self.body.pos += v * dt;
            }
        }
        if self.flag(0) && t.dist2 > 225.0 {
            self.turn(0.1, 0.01 * DEG, 1.0 * DEG);
        }
    }

    /// The crouch: `2300`, or `2302` one in three after two reactions.
    fn jump_crouch(&mut self) {
        let id = if self.reactions > 1 && self.rng.int(0, 2) != 0 { 0x8C } else { 0x8F };
        self.play(id, 0.267, 1.0);
        self.beam = None;
        self.count -= 1;
        self.parried_flag = false;
        self.step = 2;
    }

    /// The reactions: the tail hit `0x26` (`0x00AF6180`, `4010`, then the
    /// roar), the stagger `0x27` (`0x00AF6240`, `4020`: the roar, then the
    /// missiles or a leap, one in three the jump within 40 m and ±60°, the
    /// leap when weak — the last request wins), the legs `0x28` / `0x29`
    /// (`0x00AF63A0`, `4430` / `4440`: the missiles or a leap), the arm stuck
    /// `0x2A` (`0x00AF6520`, `4420`: the wait). All but the arm keep RAY's
    /// part-QTE area up (`0x00AEDAA0`); the stagger, the legs and the arm
    /// keep the body pool full.
    fn reaction(&mut self, id: u32, input: &TickIn) {
        if self.action != action::TAIL_HIT {
            self.pools[0] = self.pools_max[0];
        }
        if self.step == 0 {
            let blend = match self.action {
                action::TAIL_HIT => 0.0,
                action::ARM_STUCK => 0.0333,
                _ => 0.1667,
            };
            self.play(id, blend, 1.0);
            self.beam = None;
            self.path = None;
            if self.action != action::TAIL_HIT {
                self.reactions += 1;
            }
            self.step = 1;
        }
        if self.step != 1 || !self.finished() {
            return;
        }
        let t = input.target;
        match self.action {
            action::TAIL_HIT => self.request(action::ROAR, 0),
            action::STAGGER => {
                self.request(action::ROAR, 0);
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                self.request(a, 0);
                if self.rng.int(0, 2) == 1 && t.abs_rel_yaw < 60.0 * DEG && t.dist2 <= 1600.0 {
                    self.request(action::JUMP, 0);
                }
                if self.weak {
                    self.request(action::LEAP, 0);
                }
            }
            action::ARM_STUCK => {
                self.set_wait();
                self.arm_cooldown(60.0);
            }
            _ => {
                self.set_wait();
                self.arm_cooldown(60.0);
                let a = if self.blocked_behind(input.world) { action::LEAP } else { action::MISSILES };
                self.request(a, 0);
            }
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
                // `0x00B00770` step 0xC: `sword_R` off, `Em0200RightHand`
                // (`em0201`, `0x20201`) made on RAY (`0x00ACF8B0`), playing
                // `0000` (its startup `0x00AFFE60`, `m017_01` hidden).
                self.play(0x102, 0.0, 1.0);
                if !self.hidden.contains(&"sword_R") {
                    self.hidden.push("sword_R");
                }
                self.props_out.push((0x20201, "0000"));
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
                // Step 0x14: the hand plays `90c5` (`0x00AEA310`).
                self.play(0x106, 0.0, 1.0);
                self.props_out.push((0x20201, "90c5"));
                self.step = 21;
            }
            21 => {
                if self.flag(10) && !self.hidden.contains(&"right_arm") {
                    // The arm comes off (`kata_R`, `right_arm` hidden, the cap
                    // `qterh` shown; the hand's `m017_01` shown).
                    self.hidden.extend(["right_arm", "kata_R", "sword_R", "wp_ar"]);
                    self.props_out.push((0x20201, "+m017_01"));
                }
                if self.finished() {
                    self.step = 22;
                }
            }
            22 => {
                self.play(0x107, 0.0, 1.0);
                self.props_out.push((0x20201, "90c6"));
                self.step = 23;
            }
            23 if self.finished() => self.step = 24,
            24 => {
                self.play(0x108, 0.0, 1.0);
                self.props_out.push((0x20201, "90c7"));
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
                // The hand deleted with the QTE's end (`0x009FDDE0`).
                self.props_out.push((0x20201, ""));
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
    /// At the start (step 0) the left arm (`left_arm`, `kata_L`,
    /// `missilepod_L`, `wp_al`) is hidden, the cap `qtelh` shown, and the
    /// hand object `Em020aLeftHand` (`em0205`, `0x20205`) made on RAY
    /// (`0x00ACF8B0`) plays `9050`; units `0x66`..`0x69` play `9051`..`9054`
    /// on it too (`0x00A9E290`). Not ported: `Em0200 Sho` (`0x20208`,
    /// `em0208`, removed on `9054` frame 8) and `Em0200_PlBlade` (`0x10102`
    /// on bone `0xE00`).
    fn arm_qte(&mut self) {
        const UNITS: [u32; 10] = [0x65, 0x66, 0x67, 0x68, 0x69, 0x6B, 0x78, 0x79, 0x7A, 0x7B];
        const HAND: [&str; 5] = ["9050", "9051", "9052", "9053", "9054"];
        if self.step == 0 {
            self.beam = None;
            self.path = None;
            if !self.hidden.contains(&"left_arm") {
                self.hidden.extend(["left_arm", "kata_L", "missilepod_L", "wp_al"]);
            }
        }
        let i = (self.step / 2) as usize;
        if i >= UNITS.len() {
            return;
        }
        if self.step.is_multiple_of(2) {
            self.play(UNITS[i], 0.0, 1.0);
            if let Some(m) = HAND.get(i) {
                self.props_out.push((0x20205, m));
            }
            self.step += 1;
            return;
        }
        // `9054` frame 142: the hand is let go (deleted).
        if UNITS[i] == 0x69 && self.crossed(142.0) {
            self.props_out.push((0x20205, ""));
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
                // frames above). Only during the start unit (steps 0 / 1), in
                // its `Flag0` bit-0 window, RAY slides (`0x00A981B0` with
                // `_CIpow` rates): x — action 6 toward Raiden's x + 3 m within
                // 300.5..318.5, action 7 to the middle lane 310
                // (`0x01881420`) — by 0.2^dt of the gap, at most 0.5 m a
                // frame; z to its lane's z − 3 (113.5, table `0x01881418`)
                // by 0.2^dt, at most 0.5 m (with the stream flag `+0x20E4`:
                // 0.3^dt, at most 1.5 m for 7 / 0.8 m for 6). The end unit
                // sets z to the lane (116.5) when it ends and eases it 0.2 a
                // frame. Not ported: the y ease to `+0x20E8` (0.2^dt, 0.3 m a
                // frame; the ground follow holds y) and the head-hit
                // interrupt (`+0x20FC` → action 0xC).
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
                        if self.finished() {
                            self.set_wait();
                            self.timer = by_difficulty(self.difficulty, self.rng.float(3.0, 4.0) * 60.0, self.rng.float(0.5, 2.0) * 60.0, 6.0);
                            self.body.pos.z = ROOF_LANE_Z;
                        }
                        self.body.pos.z += (ROOF_LANE_Z - self.body.pos.z) * 0.2;
                    }
                    _ => {}
                }
                if self.step <= 1 && self.flag(0) {
                    let goal_x = if mid { 310.0 } else { t.present.then(|| (t.pos.x + 3.0).clamp(300.5, 318.5)).unwrap_or(self.body.pos.x) };
                    self.body.pos.x = approach(self.body.pos.x, goal_x, 0.2f32.powf(dt), 0.01, 0.5 * dt);
                    let (k, max) = match (self.stream, mid) {
                        (false, _) => (0.2f32, 0.5),
                        (true, true) => (0.3, 1.5),
                        (true, false) => (0.3, 0.8),
                    };
                    self.body.pos.z = approach(self.body.pos.z, ROOF_LANE_Z - 3.0, k.powf(dt), 0.01, max * dt);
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
                // Two rounds or the time out; Raiden's stagger (his `vtable
                // +0x354`, action `0xD0`) stops it too.
                if self.timer3 < 0.0 || self.count3 > 1 || self.raiden_stagger {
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

    /// Raiden's blow on a hit body `part` (`0x00AFC7E0`, vtable `+0x32C`):
    /// hit points (none while weak); at 0 RAY turns weak (`+0x2F90`: hint
    /// `0x14` once, the stagger). Else the part's pool (not in the down
    /// actions 0x1F..0x21): the body's breaks into the stagger (every second
    /// break its effect `0x33` once) and the head's part-QTE window; a leg's
    /// half and its emptying into the leg reaction (`0x28` left, `0x29`
    /// right), the foot's blast `0x36` and `em0200_se_dmg_exp_foot`, its
    /// effect `0x35` / `0x34` the first time, and the leg's window. The
    /// requests are unconditional.
    pub fn take_hit(&mut self, damage: i32, part: &str) -> Vec<String> {
        let mut sounds = Vec::new();
        if !self.alive() || self.scripted() || self.run || self.set_type == 2 {
            return sounds;
        }
        self.caution = Caution::Battle;
        // 00AFCA49..00AFCA87 scales the hit by the contacted armor body:
        // body=2A, core=2B, both armored legs=2C (00AF70A0..B8). Exposed leg bodies
        // (ids 9/10) use 1.0. The previous port skipped these x87 multiplies.
        let p = part.to_ascii_lowercase();
        let left = p.contains("lreg") || p.contains("lfoot");
        let right = p.contains("rreg") || p.contains("rfoot");
        let param = if left && self.cut_parts & 0x10 == 0 { Some(0x2C) }
            else if right && self.cut_parts & 0x40 == 0 { Some(0x2C) }
            else if p.contains("core") { Some(0x2B) }
            else if !left && !right && p.contains("body") { Some(0x2A) }
            else { None };
        let scale = param.and_then(|id| self.params.float_for_difficulty(id, self.difficulty)).unwrap_or(1.0);
        let damage = if self.weak { 0 } else { (damage as f32 * scale) as i32 };
        self.hp = (self.hp - damage).max(if self.kind == RayBody::Ray01 { 0 } else { 1 });
        if self.kind == RayBody::Ray02 && self.hp < RUN_HP {
            self.start_run();
            return sounds;
        }
        if self.hp < 1 {
            self.hp = 1;
            self.request(action::STAGGER, 0);
            if !self.weak {
                self.weak = true;
                self.set_flag(flag::WEAK);
            }
            return sounds;
        }
        // Part by the hit body's name (`_lreg` → left leg, `_rreg` → right,
        // the rest the body; *inferred* mapping of the exe's part ids 1 / 8
        // body, 3 / 10 left, 2 / 9 right).
        let idx = if right {
            2
        } else if left {
            1
        } else {
            0
        };
        if matches!(self.action, 0x1F..=0x21) {
            return sounds;
        }
        match idx {
            0 => {
                self.part_hits[0] += 1;
                self.hit_now[0] = true;
                self.pools[0] -= damage;
                if self.pools[0] < 0 {
                    self.pools[0] = self.pools_max[0];
                    self.request(action::STAGGER, 0);
                    self.body_breaks += 1;
                    if self.body_breaks > 1 {
                        self.body_breaks = 0;
                        if !self.broke_once[0] {
                            self.fx_owned.push(0x33);
                        }
                        self.broke_once[0] = true;
                    }
                    self.open_qte(0xC, true, true);
                }
            }
            1 | 2 => {
                let (pool, hits_i, act) = if idx == 1 { (1, 2, action::LEG_L) } else { (2, 1, action::LEG_R) };
                // The leg's foot bone (`0x20` left, `0x2B` right), its first
                // break effect (`0x35` / `0x34`) and its QTE window (`0xE` /
                // `0x10`).
                let (foot, first_fx, window) = if idx == 1 { (LEFT_FOOT, 0x35, 0xE) } else { (RIGHT_FOOT, 0x34, 0x10) };
                let foot_pos = self.bone_pos(foot).unwrap_or(self.body.pos);
                self.part_hits[hits_i] += 1;
                self.hit_now[hits_i] = true;
                self.pools[pool] -= damage;
                let half = &mut self.legs_half[pool - 1];
                if !*half && (self.pools[pool] as f32) < self.pools_max[pool] as f32 * 0.5 {
                    *half = true;
                    self.effects_out.push((0x36, foot_pos));
                    sounds.push("em0200_se_dmg_exp_foot".into());
                    self.request(act, 0);
                    self.open_qte(window, true, true);
                }
                if self.pools[pool] < 0 {
                    if !self.broke_once[pool] {
                        self.fx_owned.push(first_fx);
                    }
                    self.broke_once[pool] = true;
                    self.effects_out.push((0x36, foot_pos));
                    self.pools[pool] = self.pools_max[pool];
                    self.request(act, 0);
                    sounds.push("em0200_se_dmg_exp_foot".into());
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
            0xD => 8,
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
        // The area exists only during the matching hit reaction. Opening
        // its timer while still idle makes this capture entry unreachable.
        if kind == 0xF { self.cut_parts |= 0x10; }
        if kind == 0x11 { self.cut_parts |= 0x40; }
        self.request(match kind {
            0xC => action::STAGGER,
            0x10 | 0x11 => action::LEG_R,
            0xD => action::TAIL_HIT,
            _ => action::LEG_L,
        }, 0);
        self.open_qte(kind, true, true);
    }

    /// The QTE area RAY carries while its window is open (`0x00AEDAA0`):
    /// its kind by the part's cuts so far (`+0xDC4`), else none.
    pub fn qte_area(&self) -> Option<u32> {
        let kind = self.qte_kind?;
        // Registered by the reactions 0x26..0x29 only (and the down actions
        // 0x1F..0x21, which nothing in R-00 requests).
        if !matches!(self.action, action::TAIL_HIT | action::STAGGER | action::LEG_L | action::LEG_R | 0x1F..=0x21) {
            return None;
        }
        if self.qte_delay >= 0.0 || self.qte_time <= 0.0 {
            return None;
        }
        available_part(kind, self.cut_parts)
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
            if self.cut_parts & bit == 0 {
                // `0x00A8EE30(damage, 0)`, followed by the completion
                // handler's <2 HP clamp and weakened flag.
                self.hp = (self.hp - part_cut_damage(&self.params, region, self.difficulty)).max(1);
                if self.hp == 1 {
                    self.weak = true;
                    self.set_flag(flag::WEAK);
                }
            }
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

    /// Parried by Raiden (`Pl0000_enemyHitCheck` `0x00BE9590`): the parry of
    /// hit kind `0xB5` (`No` 0x10, the blade slam) returns 3 from vtable
    /// `+0x184` (`0x00AE9080`) and RAY accepts event 0x10 in any action
    /// (`0x00AE8ED0`): the QTE starts — at any hit points.
    pub fn parried(&mut self, no: u32) -> bool {
        self.attack_result(no, false, true);
        if self.kind == RayBody::Ray01 && no == 0x10 && !self.scripted() {
            self.start_qte1();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_part_sequences_stop_prompting() {
        for (kind, armor, weapon, first_bit, all_bits) in [(0xE, 0xE, 0xF, 0x10, 0x30), (0x10, 0x10, 0x11, 0x40, 0xC0)] {
            assert_eq!(available_part(kind, 0), Some(armor));
            assert_eq!(available_part(kind, first_bit), Some(weapon));
            assert_eq!(available_part(kind, all_bits), None);
            assert_eq!(available_part(weapon, all_bits), None);
        }
        assert_eq!(available_part(0xC, 0), Some(0xC));
        assert_eq!(available_part(0xC, 1), Some(0x13));
        assert_eq!(available_part(0xC, 5), Some(0x12));
        assert_eq!(available_part(0xC, 7), None);
        assert_eq!(available_part(0xD, 8), None);
    }

    #[test]
    fn part_damage_uses_original_float_parameters() {
        use mgrr_formats::battle_param::BattleParam;
        let params = BattleParams { records: (0x2E..=0x31).map(|id| BattleParam {
            id, ints: [999; 6], floats: [id as f32 + 0.75, 0.0, 0.0, 0.0],
            unknown: 0, by_difficulty: [10.0, 20.0, 30.0, 40.0], tail: [0; 3],
        }).collect() };
        for (region, expected) in [(0x12, 0x2E), (0x13, 0x31), (0x14, 0x31), (0x15, 0x30), (0x16, 0x2F), (0x17, 0x2F), (0x18, 0x2F), (0x19, 0x2F)] {
            assert_eq!(part_cut_damage(&params, region, 1), expected);
            assert_eq!(part_cut_damage(&params, region, 2), 20);
        }
        assert_eq!(part_cut_damage(&params, 0x10, 1), 0);
    }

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
        eprintln!("RAY hit bodies: {:?}", body.hit_bodies.iter().map(|b| &b.part).collect::<Vec<_>>());
        assert!(body.hit_bodies.iter().any(|h| h.part == "rfoot" && h.capsule.is_some()), "{:?}", body.hit_bodies.iter().map(|h| &h.part).collect::<Vec<_>>());
        let class = super::super::assets::RayClass::load(&vfs, RAY01).unwrap();
        assert_eq!(super::super::assets::param_hp(&class.params, 0x22, 1), 3000);
        for id in 0x2A..=0x2D {
            eprintln!("RAY armor scale {id:#x}: {:?}", class.params.float_for_difficulty(id, 1));
        }
        for region in [0x12, 0x13, 0x15, 0x16] {
            let damage = part_cut_damage(&class.params, region, 1);
            assert!(damage > 0, "part {region:#x} has no completion damage");
            eprintln!("RAY part {region:#x} completion damage: {damage}");
        }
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

/// The look-at controllers' set-up: `Em0200`'s `0x00AF6E90` (bones 4 / 5 /
/// 6 with flag 2, 1 / 2 / 3 with flag 0x20; the bone `0x17` controller
/// `+0x1060` with its axis mode 0x10 is driven only by the arm slams and is
/// left out) and `Em020a`'s `0x0054D190` (bone 6). Arguments of
/// `0x00A82840` / `0x00A82870`: max, min, rate, cap, step.
fn look_controllers(kind: RayBody) -> Vec<crate::boss::lookat::LookAt> {
    use crate::boss::lookat::LookAt;
    const D10: f32 = 0.174_532_92;
    const D6: f32 = 0.104_719_76;
    const CAP: f32 = 0.000_174_532_92;
    const STEP: f32 = 0.008_726_646;
    match kind {
        RayBody::Ray02 => vec![LookAt::new(6, Some([D10, -D10, 0.06, CAP, 0.004_363_323]), Some([0.261_799_4, -0.261_799_4, 0.06, CAP, 0.004_363_323]))],
        RayBody::Ray01 => {
            let spine = |bone: i16, lim: f32| {
                let mut c = LookAt::new(bone, None, Some([lim, -lim, 0.1, CAP, STEP]));
                c.model_axis = true;
                c
            };
            vec![
                spine(1, 0.087_266_46),
                spine(2, D10),
                spine(3, 0.349_065_84),
                LookAt::new(4, Some([D6, -D10, 0.1, CAP, STEP]), Some([D6, -D6, 0.1, CAP, STEP])),
                LookAt::new(5, Some([D10, -D10, 0.1, CAP, STEP]), Some([D10, -D10, 0.1, CAP, STEP])),
                LookAt::new(6, Some([D10, -D10, 0.1, CAP, STEP]), Some([D10, -D10, 0.1, CAP, STEP])),
            ]
        }
    }
}
