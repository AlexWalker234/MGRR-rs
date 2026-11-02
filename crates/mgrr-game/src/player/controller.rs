//! Raiden's controller: input → state → motion (animation map ids from the
//! exe) → root motion → the character body (`physics.rs`).
//!
//! The states follow the exe's player state machine
//! (`StateMachineFactoryPl0010_create` `0x00B91CC0`; ids in brackets) and the
//! Pl0000 actions around it:
//!
//! | State | Exe | Motions (animation map id → motion) |
//! |---|---|---|
//! | `Idle` | Idle (0x11) `0x00BAB440` | 4 `0000` sheathed / 5 `0200` blade drawn |
//! | `Walk` | Walk (0x2C) `0x00BB2550` | 29 / 28 `0010` / `0210` start, 31 / 30 `0011` / `0211` loop |
//! | `Run` | Run (0x24) `0x00BB0D60` | 18 / 17 `0020` / `0220` start, 20 / 19 `0021` / `0221` loop |
//! | `Stop` | (walk / run stops) | 34 / 32, 25 / 23, 26 / 24 |
//! | `NinjaRun` | Dash (10) `0x00BC9C70` | 54 `6000` start, 59 `6001` loop |
//! | `NinjaStop` | Idle from Dash `0x00BAB310` | 8 `6014`, 10 `603C` |
//! | `Jump` | Jump (0x12) `0x00BAB960` | 92 `0030` / 91 `6020` takeoff, 95 `0031` / 94 `6021` air |
//! | `Fall` | FreeFall (0xE) `0x00BAA6C0` | 117 `0032` / 115 `6022` |
//! | `Land` | Landing (0x13) `0x00BABD30` | 103 `0033`, 101 `0034`, 100 `6023` |
//! | `Vault` | LowOverJump (0x15) `0x00BAC520`, MiddleOverJump (0x17) `0x00BAC920`, AvoidMiddleOverJump (6) `0x00BA9180` (`avoid_vault.rs`) | 166 `6090`; 168 `6060`, 170 `6061`, 171 / 172 `6062` / `6063`, 176 `6064` |
//! | `Attack` | Pl0000 attack actions | `21xx` light, `22xx` strong chains |
//!
//! From the exe and data: the motions and their blend frames / loop /
//! cancel frames (animation map), root motion, the turn parameters (walk and
//! run 0.3 of the remaining angle, at most 30° a frame; ninja run
//! `kNinjaRunInterpolateTurnRate` / `MaxAngle` past
//! `kThresholdAngleOfRotation`; the turn function `0x00A984B0` with its rate
//! ramp), the stick dead zone `kLowerLimitOfWalk`, the
//! 10-tick attack / jump input buffers (`0x00A9A4C0`), air control
//! `kMaxVelocityOfJump` × 1.5 per frame (`0x00B8AE90`), the free-fall height
//! `kNeedHeightFreeFall`, the low-obstacle sizes of `<freerun>`, the motion
//! windows (`FlagsTrack`) and the sword hit windows (`AttackTrack`).
//! Inferred (marked in `docs/player.md`): the walk / run stick threshold, the
//! jump speed, the attack chains, the flag bit meanings. The blade is
//! sheathed only by the ninja run (`DashStatePl0010`, `docs/player.md`
//! "Sheathe"): the exe has no idle timer.

use super::blade::{self, Blade, BladeParams, Energy, Next, Phase, SlashKind};
use super::motion::{flag0, MotionLib, MotionPlayer, RootDelta, Track};
use super::freerun;
use super::physics::{self, Body};
use crate::blade::pieces::CutCommand;
use crate::blade::slow::Slow;
use crate::collision::CollisionWorld;
use crate::input::{action, PadState};
use bevy::prelude::*;
use mgrr_anim::FRAMES_PER_SECOND;

mod base;
mod event_unit;
mod pad_work;
mod reactions;
mod parry_check;
pub use parry_check::{parry_decision, ParryKind};
mod attacks;
mod enter;
mod scripted;
mod blade_mode;
mod air;
mod parkour;
mod tower;
mod freestrong;
mod action_inputs;
mod exe_inputs;
mod zangeki_jump;
mod zangeki_vault;
pub mod avoid_vault;
pub mod cut_deflect;
pub mod ar_mode;
pub use zangeki_jump::ZangekiJump;
mod tower_air;
pub mod sam_struggle;
mod tick;
mod body_wire;
mod high_jump_wire;
mod jump;
mod datsu_exit;
mod event_arm;
mod datsu_jump;
mod datsu_chain;
mod datsu_short;
pub mod blade_work;
mod raiden_msgs;
mod raiden_stance;
pub mod blade_resets;
pub mod blade_in_out;
mod work_dead;
mod blade_in_out_live;
mod air_request;
mod aerial_5e;
pub mod blade_exits;
pub use datsu_chain::{CHAIN_BELOW, CHAIN_RADIUS};

/// Animation map ids used by the controller.
pub mod anim {
    pub const IDLE: u32 = 4;
    pub const IDLE_DRAWN: u32 = 5;
    /// `IdleStatePl0010` out of Blade Mode (`0x00BAB440` unit 6, `0x00BCA750`
    /// unit 7 once the state is past 1 frame).
    pub const IDLE_FROM_ZANGEKI: [u32; 2] = [6, 7];
    pub const WALK_START: u32 = 29;
    pub const WALK_START_DRAWN: u32 = 28;
    pub const WALK_LOOP: u32 = 31;
    pub const WALK_LOOP_DRAWN: u32 = 30;
    pub const WALK_STOP: u32 = 34;
    pub const WALK_STOP_DRAWN: u32 = 32;
    pub const RUN_START: u32 = 18;
    pub const RUN_START_DRAWN: u32 = 17;
    pub const RUN_LOOP: u32 = 20;
    pub const RUN_LOOP_DRAWN: u32 = 19;
    pub const RUN_STOP_L: u32 = 25;
    pub const RUN_STOP_R: u32 = 26;
    pub const RUN_STOP_L_DRAWN: u32 = 23;
    pub const RUN_STOP_R_DRAWN: u32 = 24;
    /// Stops by the foot phase (`0x00B8AFD0`: 2 → the first): walk
    /// `0x22` / `0x23` (`0012` / `0013`), drawn `0x20` / `0x21`; run `0x19` /
    /// `0x1A`, drawn `0x17` / `0x18`.
    pub const WALK_STOPS: [u32; 2] = [0x22, 0x23];
    pub const WALK_STOPS_DRAWN: [u32; 2] = [0x20, 0x21];
    pub const RUN_STOPS: [u32; 2] = [0x19, 0x1A];
    pub const RUN_STOPS_DRAWN: [u32; 2] = [0x17, 0x18];
    /// `0x36` `6000` (the start from a standstill, `DashStatePl0010_enter`).
    pub const NINJA_START: u32 = 54;
    pub const NINJA_START_MIRROR: u32 = 55;
    pub const NINJA_LOOP: u32 = 59;
    /// `GearMin` loop `0x3B` `6001` / `0x3C` the same mirrored (`0x00BA9E10`).
    pub const NINJA_GEAR_MIN: [u32; 2] = [59, 60];
    /// `GearMax` loop `0x40` / `0x41` `6011`.
    pub const NINJA_GEAR_MAX: [u32; 2] = [64, 65];
    /// The blend node's side units (`0x00BA9ED0`): `0x43` `6002` at −60,
    /// `0x44` `6003` at +60; `GearMax` `0x45` `6012` / `0x46` `6013`.
    pub const NINJA_LEAN_MIN: [u32; 2] = [67, 68];
    pub const NINJA_LEAN_MAX: [u32; 2] = [69, 70];
    /// Into `GearMax` (`DashStatePl0010_execute`): `0x3D` `6010` / `0x3E` `6018`.
    pub const NINJA_GEAR_UP: [u32; 2] = [61, 62];
    /// Stops out of the ninja run (`0x00BAB310`): `GearMax` `8` `6014` / `9`
    /// `6015` (with EST `0x20` / `0x21`), `GearMin` `10` `603C` / `11` `603D`.
    pub const NINJA_STOP_MAX: [u32; 2] = [8, 9];
    pub const NINJA_STOP_MIN: [u32; 2] = [10, 11];
    pub const JUMP: u32 = 92;
    pub const JUMP_AIR: u32 = 95;
    /// The ninja-run variants of the action jump (action 5 / `0xD`,
    /// `0x00BBF670` / `0x00BC03D0`): the take-off `0xCF` `6025`, the air
    /// `0x7D` `6021`, the fall `0x7E` `6022`.
    pub const RUN_JUMP: u32 = 0xCF;
    pub const RUN_JUMP_AIR: u32 = 0x7D;
    pub const RUN_FALL: u32 = 0x7E;
    pub const FALL: u32 = 117;
    pub const NINJA_FALL: u32 = 115;
    pub const LAND: u32 = 103;
    pub const LAND_HIGH: u32 = 101;
    /// `0x6E` `6024`: the hard landing (`0x00BABD30`).
    pub const LAND_HARD: u32 = 110;
    pub const NINJA_LAND: u32 = 100;
    /// `LowOverJumpStatePl0010` (`0x00BAC520`): `0xA6` `6090`.
    pub const LOW_OVER_JUMP: u32 = 0xA6;
    /// `MiddleOverJumpStatePl0010` (`0x00BAC920` / `0x00BDF6E0`): `0xA8`
    /// `6060` take-off, `0xAA` `6061` over (its root lift scaled to the
    /// height), `0xAB` `6062` down / `0xAC` `6063` onto a thick top, `0xB0`
    /// `6064` running on.
    pub const MIDDLE_JUMP_OFF: u32 = 0xA8;
    pub const MIDDLE_JUMP_OVER: u32 = 0xAA;
    pub const MIDDLE_JUMP_DOWN: u32 = 0xAB;
    pub const MIDDLE_JUMP_ONTO: u32 = 0xAC;
    pub const MIDDLE_JUMP_RUN: u32 = 0xB0;
    /// The sheathe on layer 3 (`0x00BA9BF0`): `0x482` `0203` (upper body),
    /// in the prologue `0x483` `0400` (the left hand takes the sheath).
    pub const SHEATHE: u32 = 0x482;
    pub const SHEATHE_PROLOGUE: u32 = 0x483;
    /// The ninja run's hip layer 5 by gear (`0x00BA9A40`): `0x4D` `3F63`
    /// `GearMin`, `0x4E` `3F62` `GearMax`, `0x4F` `3F66` during the gear-up.
    pub const DASH_HIPS: [u32; 3] = [0x4D, 0x4E, 0x4F];
    /// `0x146` `0F01`: the helper `0x720` offset on layer 2 (sheathe) / 3
    /// (slash).
    pub const DASH_HELPER: u32 = 0x146;
    /// The ninja run's slashes (`DashStatePl0010_execute` `0x00BDD4E0`):
    /// `0x29A` / `0x29B` = `3F60` / `3F61` on the upper-body layer 4,
    /// alternating per press.
    pub const DASH_SLASH: [u32; 2] = [0x29A, 0x29B];
    /// Parry stance (`Pl0000` action 0xB7 → map 0x3DF `4615`, `0x00B96BD0`).
    pub const GUARD: u32 = 0x3DF;
    /// Parried an attack (0xB9 / 0xBA → 0x3DA `4613` / 0x3DB `4611`; heavy
    /// 0xBB / 0xBC → 0x3DC `4614`), the counter after a perfect parry
    /// (0xB8 → 0x3E0 `4616`) — `0x00B96FA0`.
    pub const PARRY: [u32; 2] = [0x3DA, 0x3DB];
    pub const PARRY_COUNTER: u32 = 0x3E0;
    /// Light hit reactions `4000..4008` by the side the hit came from
    /// (front first, then clockwise; the exe's selection was not traced).
    pub const DAMAGE_LIGHT: [u32; 8] = [0x414, 0x415, 0x416, 0x417, 0x418, 0x419, 0x41A, 0x41B];
    /// Medium hit reactions `4010..4018`.
    pub const DAMAGE_MEDIUM: [u32; 8] = [0x41E, 0x41F, 0x420, 0x421, 0x422, 0x423, 0x424, 0x425];
    /// `8550` (map 0x115): no R-00 Zandatsu plays it (the jump plays
    /// `0x521`..`0x523`, `controller/datsu_jump.rs`; the short `0x507`..`0x509`
    /// / `0x525`).
    pub const ZANDATSU: u32 = 0x115;
}

/// `Pl0000_setMaxHealth` in `Pl0000::startup` (`0x00C02660`): 500 hit points
/// (the prologue has no health upgrades, `0x00B7C980`).
pub const MAX_HP: i32 = 500;
/// The parry window after the stance starts (`+0xB90` = 90 frames,
/// `0x00B8CD60`).
pub const GUARD_FRAMES: f32 = 90.0;
/// The stance (`0x3DF`, behaviour `0x00B96BD0`) parries only inside its
/// `FlagsTrack` `Flag0` bit 11 window (`+0x940` = 1; `pl0010_4615`: 0–70
/// frames) while the 90-frame counter runs (`Pl0000_enemyHitCheck`
/// `0x00BE9590`).
pub const GUARD_WINDOW_FLAG0: u32 = 1 << 11;
/// The perfect parry (`0xB8`, `0x3E0`): the stance's `Flag1` bit 12 / 13 / 14
/// window on Easy / Normal / Hard and above (flags `0x2C` / `0x2D` / `0x2E`;
/// `4615`: 0.62 / 0.45 / 0.30 s), unless the attack's hit record carries
/// `0x1000` (`0x00BE9AEF`).
pub fn perfect_parry_flag1(difficulty: u8) -> u32 {
    match difficulty {
        0 => 1 << 12,
        1 => 1 << 13,
        _ => 1 << 14,
    }
}
/// Invincible frames after a hit (`vtable +0x220(30)` in the hit check).
pub const HIT_INVINCIBLE: f32 = 30.0;
/// The stick must point within 60° of the attacker (`0x00B87DF0(π/3)`).
pub const PARRY_ANGLE: f32 = std::f32::consts::FRAC_PI_3;
/// Blade Mode turns Raiden to an auto-target this near (m, *inferred*).
pub const BLADE_TARGET_RANGE: f32 = 4.0;
/// The bone the gut is attached to in the Zandatsu (`0x00AE4660`:
/// `0x00A8C5F0(0x6F, Raiden's model, gut, 0x700)`; `0x730` when
/// `DAT_018B9174 & 0xF00` is `0xC00`, not R-00's): the right hand's helper,
/// the sword's bone. The Zandatsu motion's own effect (`pl000f` EST 155) puts
/// the glow and the crush flash on bone 9, the hand itself. Placing the gut's
/// centre on it is *inferred* (the attach offset `+0x97C` is not traced).
pub const SPINE_HAND_BONE: i16 = 0x700;

/// The ninja run's gear-up, release and lean constants are in
/// `player::raiden_dash_execute` (`0x00BDD4E0`).
/// The lean parameter's sign against our yaw (increasing = turning left):
/// the exe's `+0x9F0` is `target − facing` and its `+60` unit `6003` is the
/// left lean (`probe_ninja_motions`: its head sits on +x, Raiden's left).
pub const LEAN_SIGN: f32 = 1.0;

/// Where an effect of Raiden's pack (`pl000f`, object `0x10010`) starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FxAt {
    /// The character's origin (the EST's own `PART` bones place its records).
    Root,
    /// A foot's ground contact (0 left `0x016`, 1 right `0x012`; the exe's
    /// `+0x5B0` / `+0x5C0` contact points).
    Contact(u8),
    /// A world point (an effect the exe starts on another object, e.g. the
    /// gut's `0x00AE24F0`), Raiden's rotation.
    Point(Vec3),
}

/// An effect Raiden's states start this tick (`FUN_004039A0` +
/// `FUN_00A963E0` on his pack).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxEvent {
    pub est: u32,
    pub at: FxAt,
    /// The `cEspControler` of Raiden's the start registers in (its offset:
    /// `0x3730`, `0xC40`, `0x39F0`, ...): `Pl0000` slot 248 `0x00BC3470`
    /// puts it in the request's `+0x94` (`0x00DFFB20`). `None`: his model's
    /// own controller (`OWNER_PLAYER_STATE`).
    pub ctl: Option<u16>,
}

/// A stop of an effect Raiden's states started (`FUN_00A8C9B0(0, est,
/// fade, delay)` → his controller's `0x00EAA5B0`; frames).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxStop {
    pub est: u32,
    pub fade: f32,
    pub delay: f32,
    /// `Some(offset)`: the stop of everything that controller started
    /// (`0x00EAA6E0(fade, delay)` on Raiden's `+offset`; `est` unused).
    pub ctl: Option<u16>,
}

/// How far the right foot (`0x012`) is ahead of the left (`0x016`) in the
/// character frame (+Z forward), metres — what the exe's foot phase
/// (`0x00B8AFD0`) compares.
pub fn foot_lead(skeleton: &mgrr_anim::Skeleton, player: &mut MotionPlayer) -> f32 {
    let mut pose = mgrr_anim::Pose::default();
    player.pose(skeleton, &mut pose);
    let mut w = Vec::new();
    skeleton.world_matrices(&pose, &mut w);
    let z = |id: i16| skeleton.index_of(id).map_or(0.0, |i| w[i].w_axis.z);
    z(0x012) - z(0x016)
}

/// Combat input of a tick, from the previous tick's battle resolution
/// (`combat.rs`).
#[derive(Debug, Clone, Default)]
pub struct CombatIn {
    /// The auto-target / lock-on target (an enemy's feet).
    pub target: Option<Vec3>,
    /// The attack aim part's world point (`0x00C15010` on the `+0x1370`
    /// copy): what the attack homing `0x00B8CED0` steers to.
    pub aim: Option<Vec3>,
    /// The aim target's motion flag 0x1D is up (its `vtable +0x228`,
    /// `0x00AC4B90`, answers false): the homing's second part is skipped.
    pub aim_flag_1d: bool,
    /// The locked target's feet (lock-on on and a part locked).
    pub lock: Option<Vec3>,
    /// The locked target's entity (the object of the lock handle).
    pub lock_entity: Option<Entity>,
    /// Lock-on on a target.
    pub locked: bool,
    /// Enemies whose attack is coming at Raiden (their `AttackTrack No 0`
    /// area holds him).
    pub incoming: Vec<Vec3>,
    /// An exposed spine in reach (Zandatsu).
    pub zandatsu: Option<Vec3>,
    /// A gut for the chain Zandatsu (`0x00BD5D10` with radius 5 m: waiting,
    /// within 5 m, not more than 3 m below Raiden unless above him).
    pub chain: Option<Vec3>,
    /// The enemies as the ninja run's vault search reads them
    /// (`avoid_vault::search`, `0x00C272E0`).
    pub vault_targets: Vec<avoid_vault::VaultTarget>,
}

/// World direction of a stick (camera-relative, up = away from the camera),
/// `None` inside `kLowerLimitOfWalk` (300).
pub fn stick_world_dir(stick: Vec2, cam_yaw: f32) -> Option<Vec3> {
    if stick.length_squared() < 300.0 * 300.0 {
        return None;
    }
    let fwd = Vec3::new(cam_yaw.sin(), 0.0, cam_yaw.cos());
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    Some((right * stick.x + fwd * -stick.y).normalize_or_zero())
}

/// How an enemy attack that reached Raiden ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitResult {
    Damaged,
    Parried,
    PerfectParry,
    /// Guard broken (`0x00BE9590`, record flag `0x100`: actions 0xBB / 0xBC).
    GuardBroken,
    Ignored,
}

/// Stick length above which the character runs (pad units): the idle /
/// attack handlers request action 3 (run) above `DAT_01649284` = 900²,
/// action 2 (walk) above `kLowerLimitOfWalk` (`0x00C0EB60`).
pub const RUN_THRESHOLD: f32 = 900.0;
/// The walk action (`0x00C0ED60`) goes on while the stick is past 250
/// (`DAT_01649288` = 62500 = 250²), else it stops; the run action
/// (`0x00C0EEF0`) goes on past 850 (`DAT_016492A0` = 722500 = 850²), else
/// it stops (it never drops back to a walk: only phase flag 7 does).
pub const WALK_KEEP2: f32 = 62500.0;
pub const RUN_KEEP2: f32 = 722500.0;
/// Walk / run start motions blend in over 10 frames (`DAT_0163D214`
/// 0.1667 s), their loops over 2 (`DAT_0163CF70` 0.0333 s) when the start
/// has less than 2 frames left (`FUN_00A95C80(0) < 2`); run stops over 5
/// (`DAT_0163D8F8`), walk stops over 10 (`0x00BBEF10` / `0x00BD9660`).
pub const MOVE_START_BLEND: f32 = 10.0;
pub const MOVE_LOOP_BLEND: f32 = 2.0;
/// Walk / run turn threshold (`vtable +0x308` second argument
/// `DAT_0163D824` = 0.1°).
pub const MOVE_TURN_THRESHOLD: f32 = 0.0017453292;
/// `FlagsTrack` bits the attack handlers test (`0x00A8C760` on `+0x790`):
/// 5 = home in on the target / stick, 25 = the special window.
pub const FLAG_HOMING: u32 = 1 << 5;
/// Motion flag 0x1D (an enemy's `vtable +0x228`, `0x00AC4B90`, tests it).
pub const FLAG0_1D: u32 = 1 << 0x1D;
pub const FLAG_SPECIAL: u32 = 1 << 25;
/// Input buffers (ticks) set on a press (`0x00A9A4C0`: 10).
pub const BUFFER_TICKS: u32 = 10;
/// Ground walk / run turn (`0x00BB0D60`: 0.3, 30° = 0.523599).
pub const TURN_RATE: f32 = 0.3;
pub const TURN_MAX: f32 = std::f32::consts::FRAC_PI_6;
/// The ninja run sheathes the blade this long after its last slash ended
/// (`DashStatePl0010 +0x90` = `DAT_0163B740` 2.0 s, `0x00BDD4E0`).
pub const DASH_SHEATHE_DELAY: f32 = 2.0;
/// The ninja run's deflect (`0x00BC4200`, `Pl0000` vtable `+0x3D0`): a
/// deflected hit sets `+0x2BFC` = 30 frames (`DAT_0163CF78`); the deflect
/// machine (`0x00B7D1B0`, `+0x1078`) holds the block pose `0x49F` `4511`
/// on layer 1 (blend 2 frames) and the hip layer `0x4A5` on layer 2 for 30
/// frames (`+0x107C`, renewed by each deflect) while a ninja-run loop
/// plays, then `+0x2C00` sheathes the blade.
pub const DEFLECT_FRAMES: f32 = 30.0;
/// The prologue's sheath: on the hip helper `0x711`, in the left hand
/// `0x701` while the sheathe plays (`FUN_00A9E120(3, bone, 0)`).
pub const SHEATH_HAND_BONE: i16 = 0x701;

/// The attack actions (`docs/player.md` "Attacks", `player::combo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chain {
    /// `0x4F`: a light-string node.
    Light,
    /// `0x50`: a link between two nodes.
    Link,
    /// `0x51`: a strong-tree state.
    Strong,
    /// `0x52`: the rush.
    Rush,
    /// `0x6B` / `0x6C`: the specials of the bit-25 window.
    Special,
    /// `0x61`: the directional attack at a target off to the side / behind.
    Directional,
    /// The skill attacks (`0x69` / `0x74` / `0x6E` / `0x75` / `0x53`), one
    /// unit each here.
    Skill,
    /// `0x7B` (`0x00B9BFD0`): every attack in Sam's duel (`DAT_01BEA090`
    /// bit 0x10; `0x00C070A0` takes it before anything else).
    Duel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Idle,
    Walk,
    Run,
    Stop,
    NinjaRun,
    NinjaStop,
    /// The free-run strong attack: `Pl0000` action `0x7A` (`second` false,
    /// unit `0x4B`) and its follow-up `0x79` (`second`, unit `0x2A9`);
    /// `controller/freestrong.rs`.
    FreeStrong { second: bool },
    Jump,
    Fall { ninja: bool },
    Land,
    Vault,
    Attack { chain: Chain, step: usize },
    /// Blade Mode (`Zangeki*`, `blade.rs`).
    Blade,
    /// Parry stance (`0xB7`).
    Guard,
    /// Parried (`0xB9` / `0xBA`), or the counter of a perfect parry (`0xB8`).
    Parry { perfect: bool },
    /// Hit by an enemy.
    Damage,
    /// Zandatsu (`ZangekiDatsu*`).
    Zandatsu,
    /// A scripted paired event with a boss (`Pl0000` actions `0xDF` RAY's
    /// QTE, `0xFB` the last one): the boss module plays the motions and
    /// places Raiden on the partner's locator (`crate::boss`).
    Event,
    /// Running over missiles (`0x3E` / `0x3D`, `crate::boss::missile`):
    /// placed by the boss module, no physics.
    MissileRun,
    /// `QuickTurnStatePl0010` (0x23): the ninja run's 180° turn.
    QuickTurn,
    /// The aerial attacks (`0x00B86B00`): `0x5B` light (`0x00B99330`),
    /// `0x5C` strong (`0x00B99680`).
    AirAttack { action: u32 },
    /// The gap jumps: `ShortCliffOverJumpStatePl0010` (0x25) and
    /// `LongCliffOverJumpStatePl0010` (0x14).
    Cliff { long: bool },
    /// `HighOverJumpStatePl0010` (0x10) / `AnywayHighJumpStatePl0010` (4):
    /// the ballistic jump onto / over a high wall.
    HighJump { anyway: bool },
    /// `DiveRollStatePl0010` (0xC): the dive through a gap (a surface with
    /// the `FlagValue` bit `0x40000` ahead).
    DiveRoll,
    /// `SlidingStatePl0010` (0x26): the slide under a bar (bit `0x20000`).
    Sliding,
    /// `WallPopStatePl0010` (0x2F): the pop up a wall from the air.
    WallPop,
    /// `WallEdgeGrabStatePl0010` From Over (0x2E) / From Below (0x2D): the
    /// grab of a wall's edge about 1 m above the feet.
    WallGrab { over: bool },
    /// `MiddleCatLeapStatePl0010` (0x16): the climb onto a 1–2 m obstacle
    /// within 1.5 m.
    MiddleCatLeap,
    /// `UnevenCliffOverJumpStatePl0010` (0x2B): the jump up a gap onto a
    /// ledge 0.5–2 m higher.
    UnevenCliff,
    /// `CatLeapStatePl0010` (9): the leap at a higher ledge across a gap.
    CatLeap,
    /// `Pl0000` action `0x3A` (`0x00BA5250`): the run down RAY's leaning
    /// tower, in the up frame of its face (`crate::boss` drives the tower).
    TowerRun,
    /// `Pl0000` action `0x38` (`0x00BA48C0`): the tower brake, a slowed run
    /// in the up frame with the lean blend; entered with the stick pulled
    /// back in the run (sub-state 4) or on landing from the jump (2).
    TowerBrake,
    /// `Pl0000` action `0x39` (`0x00BA4EC0`): the jump off the tower face.
    TowerJump,
    /// `Pl0000` action `0x49` (`0x00BC14E0`): the event QTE's after-unit.
    /// `0x00B95140` asks for it instead of the return action while `+0x10A8`
    /// (`Controller::unit_10a8`) is above 0; `controller/event_unit.rs`.
    EventUnit,
}

impl Act {
    pub fn name(&self) -> &'static str {
        match self {
            Act::Guard => "Guard",
            Act::Parry { .. } => "Parry",
            Act::Damage => "Damage",
            Act::Zandatsu => "Zandatsu",
            Act::Blade => "Blade",
            Act::Idle => "Idle",
            Act::Walk => "Walk",
            Act::Run => "Run",
            Act::Stop => "Stop",
            Act::NinjaRun => "NinjaRun",
            Act::NinjaStop => "NinjaStop",
            Act::FreeStrong { .. } => "FreeStrong",
            Act::Jump => "Jump",
            Act::Fall { .. } => "Fall",
            Act::Land => "Land",
            Act::Vault => "Vault",
            Act::AirAttack { .. } => "AirAttack",
            Act::Cliff { .. } => "Cliff",
            Act::HighJump { .. } => "HighJump",
            Act::DiveRoll => "DiveRoll",
            Act::Sliding => "Sliding",
            Act::WallPop => "WallPop",
            Act::WallGrab { .. } => "WallGrab",
            Act::MiddleCatLeap => "MiddleCatLeap",
            Act::UnevenCliff => "UnevenCliff",
            Act::CatLeap => "CatLeap",
            Act::TowerRun => "TowerRun",
            Act::EventUnit => "EventUnit",
            Act::TowerBrake => "TowerBrake",
            Act::TowerJump => "TowerJump",
            Act::Attack { .. } => "Attack",
            Act::Event => "Event",
            Act::MissileRun => "MissileRun",
            Act::QuickTurn => "QuickTurn",
        }
    }

    /// Driven from outside (the boss module): no input, no physics.
    pub fn scripted(&self) -> bool {
        matches!(self, Act::Event | Act::MissileRun)
    }

    fn airborne(&self) -> bool {
        matches!(self, Act::Jump | Act::Fall { .. } | Act::AirAttack { .. })
    }

    /// The free-run state machine is active (its gravity, `0x00BAAAD0`).
    fn freerun(&self) -> bool {
        matches!(self, Act::NinjaRun | Act::QuickTurn | Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap | Act::Fall { ninja: true })
    }
}

/// One tick's outputs for the rest of the game.
#[derive(Debug, Clone, Default)]
pub struct TickOut {
    /// Sound events with their offset into the tick (0..1).
    pub sounds: Vec<(f32, String)>,
    pub sword_active: bool,
    /// Blade Mode cuts made this tick.
    pub cuts: Vec<CutCommand>,
    /// Zandatsu requested (interact in Blade Mode); with an exposed spine
    /// in reach (`CombatIn::zandatsu`, `enemy::cut::Spine`) it starts.
    pub zandatsu: bool,
    /// The Zandatsu crush happened this tick (refill + remove the spine).
    pub zandatsu_crush: bool,
    /// Effects of Raiden's pack started this tick (`player::fx`).
    pub fx: Vec<FxEvent>,
    /// Stops of those effects this tick (run before the starts).
    pub fx_stops: Vec<FxStop>,
    /// A Blade Mode slash cut this tick: its screen line (`blade::screen_line`),
    /// for the slash effect (`player::fx`, `0x00BD5700`).
    pub blade_slash: Option<(Vec2, Vec2)>,
    /// The camera's R3 reset (`0x00DA0D70`) asked this tick (the jump
    /// Zandatsu's exit `0x00BB2E30`).
    pub camera_reset: bool,
    /// The Zangeki jump's target drift this tick (`0x00BF9C40`): the anchor
    /// in front of `Et000d` (`zangeki_jump::drift_anchor`). The caller moves
    /// the lock target by `zangeki_jump::drift_step(anchor, target)` when
    /// the target passes its gates and is on screen (`drift_on_screen`).
    pub zangeki_pull: Option<Vec3>,
}

/// Raiden's controller state.
#[derive(Component)]
pub struct Controller {
    pub lib: MotionLib,
    pub player: MotionPlayer,
    pub act: Act,
    /// Seconds in the current act.
    pub act_time: f32,
    /// Facing (radians, `atan2(dx, dz)`: 0 faces +Z).
    pub yaw: f32,
    pub body: Body,
    /// Blade in the hand (`+0xB74` == 0).
    pub drawn: bool,
    /// The prologue (`DAT_01BEA090` bit 31, player category 1): R-00's
    /// sheathe motions and the sheath in the left hand.
    pub prologue: bool,
    /// The sheath part follows the left hand (`SHEATH_HAND_BONE`).
    pub sheath_in_hand: bool,
    /// `DashStatePl0010 +0x90`: seconds until the run sheathes the
    /// blade after a slash (≤ 0 = off).
    dash_sheathe_timer: f32,
    /// A ninja-run slash (`0x29A` / `0x29B`) is on layer 4.
    dash_slashing: bool,
    /// `+0x2BFC`: frames left of the last deflect; `+0x2BB4`: a deflect
    /// this frame.
    deflect_hit: f32,
    deflect_now: bool,
    /// `+0x1078` = 5 (the block pose plays) and its timer `+0x107C`.
    deflecting: bool,
    deflect_timer: f32,
    /// `+0x2C04`: frames left of the Blade Mode slash's deflect window;
    /// `+0x2C08`: the window open (`cut_deflect`).
    cut_deflect: f32,
    cut_deflect_on: bool,
    jump_buffer: u32,
    /// The ninja run's sheathe layer after its slashes is playing.
    dash_sheathing: bool,
    /// Held in place by the boss module (a part QTE's free cut on RAY).
    pub pinned: bool,
    /// The free-run strong's Zangeki jump (event QTE 8, `Et000d` action 4).
    pub zangeki_jump: Option<ZangekiJump>,
    /// `0x7A`'s input asked for the jump this tick.
    zangeki_jump_due: bool,
    /// `+0x10A8`: the unit action `0x49` plays after an event QTE (−1 none;
    /// `0x00B7DF20` sets it, `0x00B7DBE0` and `0x00BC14E0` clear it).
    pub unit_10a8: i16,
    /// `et000d_7500.mot` (`et/et000d.dat`), loaded from the install.
    pub et000d_jump: Option<std::sync::Arc<super::et000d::EtMotion>>,
    /// The vault's Zangeki (event QTE 9) asked for in `0xAB` this tick.
    zangeki_vault_due: bool,
    /// AvoidMiddleOverJump's message 0x24 to this enemy (`Enemy::index`),
    /// delivered by `combat.rs` (vt+0x150, `0x00BDD120`).
    pub vault_message: Option<usize>,
    /// `et000d_6062.mot` (event 9), loaded from the install.
    pub et000d_vault: Option<std::sync::Arc<super::et000d::EtMotion>>,
    /// The Sai (`wp2030`) when the loadout's custom weapon is it
    /// (`0x00B948D0` at spawn; `0x00BEC5A0` each frame).
    pub sai: Option<super::sai_weapon::SaiWeapon>,
    /// Raiden's Blade Mode effect object (his `+0x4BC`, `player::et0006`).
    pub et0006: super::et0006::Et0006,
    /// The Zangeki state context's fields (`player::blade_states`).
    pub zctx: super::blade_states::ZangekiCtx,
    /// Raiden's fields the Blade Mode enter / leave (`0x00B7E090`,
    /// `0x00B8A040`, `0x00B95270`) write and nothing in the port reads yet.
    pub blade_fields: blade_in_out::BladeFields,
    /// The work machine's root is `DeadStatePl0010` (0xB) after the root
    /// `Zangeki`'s forced leave; reset by `0x00B89E20` (`work_dead.rs`).
    pub work_dead: bool,
    /// Raiden's fields the Zangeki exit resets (`0x00BD2F70`).
    pub zexit: super::blade_states::ExitPlayerFields,
    /// The left-hand IK post-control (`+0x3BF0`, `player::hand_ik`).
    pub hand_ik: super::hand_ik::HandIk,
    /// Horizontal velocity in the air (m/s).
    air_vel: Vec3,
    /// Horizontal ground velocity of the last tick (m/s).
    ground_vel: Vec3,
    /// Height the current fall started from.
    fall_from: f32,
    /// The landing's unit (`LandingStatePl0010 +0x30`; `None` = kept the
    /// air motion).
    land_unit: Option<u32>,
    /// `FreeFallStatePl0010 +0x34`: the fall's unit waits for the motion.
    fall_pending: Option<u32>,
    /// The actions' air work (jump / fall / landing).
    pub air: ActionAir,
    /// The tick after a free-run turn (`TurnStatePl0010`): no second turn.
    idle_turned: Option<u64>,
    /// `IdleStatePl0010 +0x30`: Idle was entered from `ZangekiState` (0x44, the
    /// state's `+0x2C`): 1 = unit 6 playing, 2 = unit 7 started (`0x00BCA750`).
    idle_from_zangeki: u8,
    /// `+0x41C0`: the last ground point `GroundTest` hit (`0x00B95720`).
    last_ground: Vec3,
    /// `+0x41E8`: the signed distance from `last_ground` while no ground is
    /// in reach (negative below it).
    ground_drop: f32,
    /// The over jumps' state (`LowOverJump` / `MiddleOverJump`).
    vault: VaultWork,
    /// The aerial attacks' work.
    air_attack: AirAttackWork,
    /// The gap jumps' work.
    cliff: CliffWork,
    /// The high jumps' work.
    high: HighJumpWork,
    /// The dive roll's / slide's work.
    surf: SurfaceWork,
    /// The wall states' work.
    wall: WallWork,
    /// The cat leaps' / uneven cliff's work.
    leap: LeapWork,
    /// The tower actions' work (`0x38` / `0x39` / `0x3A`).
    tower: TowerWork,
    /// `+0x2C5C`: the forced-rise timer of the jump (action 4 / 5). The
    /// jump input sets -1 (the normal, button-held rise); the long-fall
    /// re-jump sets 7 (the fall) or 20 (the dive); while it is >= 0 the
    /// jump rises 0.03 a frame in its air steps whatever the button does.
    /// Counts down a frame at a time while >= 0 (`0x00ABB300`).
    pub jump_force: f32,
    /// `+0x764 -> +0x120`: the frames the character proxy has gone without
    /// support (reset by any contact). *Inferred* from `Body::grounded`.
    proxy_air: f32,
    /// Raiden's up vector (`0x00B893E0`: the frame `+0xB0` and the proxy's
    /// up); +Y except on RAY's tower.
    pub up: Vec3,
    /// The body's roll about its forward axis (`+0x98`, the tower run's lean).
    pub roll: f32,
    /// The body's pitch `+0x90` (the aerial `0x5E`'s rise and dive; 0
    /// otherwise). Positive turns the nose down (`D3DXMatrixRotationX`).
    pub pitch: f32,
    /// `+0x27D0`: the result word the last landed blow relayed back
    /// (`0x00BDA310`); the aerial `0x5E` input reads bit 0. Cleared by the
    /// attack starts (`0x00B99D60` phase 0, `0x00B99330`, ...).
    pub hit_word: u32,
    /// The knock-flying reactions' velocity (`+0x890..+0x898`, m a frame).
    knock_vel: Vec3,
    /// The integrator's apex hang (`+0x3BBC` / `+0x3BC4` / `+0x3BC8`, `knock_air`).
    knock_hang: crate::player::knock_air::ApexHang,
    /// Sam's duel (`DAT_01BEA090` bit 0x10, set by `pa50`'s script): the
    /// attack chooser gives `0x7B` only and the stick walks, never runs.
    pub duel: bool,
    /// `+0x2628`: the duel attack's alternation count.
    duel_count: u32,
    /// `+0x507C`: a wall pop happened this air time (cleared by Landing and
    /// the free-run state's enter).
    wall_popped: bool,
    /// The playing unit's flag `0x80` (`0x00A96070(unit, 0x80, 1)`): its
    /// root translation is not applied (*inferred* meaning: the states set
    /// it where they move Raiden themselves — the high jumps' flight — or
    /// must not move him: the long cliff's take-off past the edge, the
    /// landing at the edge). Cleared by the next unit.
    root_off: bool,
    /// `+0x1020`: the attack homing's displacement a frame (added to the
    /// position by the object update `0x00ABB300`, then × 0.7^r).
    pub homing: Vec3,
    /// `+0x27C0`: a blow of the current attack landed (`0x00BDA310`).
    pub attack_hit: bool,
    /// `DAT_01BEA090` bit `0x800000` (`0x00416D50(8)`): the jump's aerial
    /// attacks are off. The exe sets it with `0x8000` (no Blade Mode from
    /// the attacks' inputs) in the scripted-control functions `0x009378B0`..
    /// `0x00937A30` (called by `0x00938AB0`..`0x0093A230`); nothing in the
    /// port sets it yet.
    pub no_air_attacks: bool,
    /// This frame's free-run analysis (`FreeRunActivity`, `Pl0000 +0x4250`).
    pub analysis: freerun::Analysis,
    /// Health 0..1 (HUD).
    pub life: f32,
    pub tick: u64,
    /// A QTE area holds Raiden (`+0xF4C` / `+0xF58`): set by the boss
    /// module every frame it does, read and cleared by the next tick.
    pub qte_area: bool,
    /// The Blade Mode BGM kind (the context's `+0x4C4`): 0 `bgm_Zangeki_*`,
    /// 1 `_SP_`, 2 `_SP_Ray1_`, 3 `_SP_Ray2_`, 4 `bgm_Datsu_*`, 5 none. Exit
    /// posts the event of the kind it holds (`0x00B92D70`).
    pub bgm_kind: u8,
    /// `+0xF5C`: frames LT has been held inside a QTE area.
    lt_frames: u32,
    /// `0x00B7A500` this frame: Blade Mode wanted.
    blade_wanted: bool,
    /// Blade Mode (while `act` is `Blade`).
    pub blade: Option<Blade>,
    /// Slow motion (`Pl0000 + 0x341C`, `blade::slow`).
    pub slow: Slow,
    /// Raiden's speed object (`0x00E04A00` target of vtable `+0x214`):
    /// the per-cut speed drop, on top of the slow's rate.
    pub speed: super::raiden_speed::RaidenSpeed,
    pub energy: Energy,
    pub blade_params: BladeParams,
    /// The energy rules around the cells (`player::energy`).
    pub energy_params: super::energy::EnergyParams,
    pub energy_clock: super::energy::EnergyClock,
    /// Hit points (`+0x870`) of `MAX_HP`.
    pub hp: i32,
    /// A phase script keeps Raiden alive (`pa50`'s second Sam fight): a
    /// lethal hit leaves 1 hit point and sets `lethal_hit` instead.
    pub undying: bool,
    pub lethal_hit: bool,
    /// The next enemy hit knocks Raiden back (`0xC9`) and cannot kill him:
    /// Sam's hit hook `0x004213B0` after his finish, when the blow would be
    /// lethal (`+0x10B8`, armed in `0x0041EE70`).
    pub forced_knockback: bool,
    /// This tick's combat input (set by `player_tick` before `tick`).
    pub combat: CombatIn,
    /// Frames since the parry counter `+0xB90` was armed (`0x00B8CD60`:
    /// 90, decremented by the pre-update `0x00BF2740`); above
    /// [`GUARD_FRAMES`] = spent.
    pub guard_frames: f32,
    /// The current `Act::Parry` is 0xBB / 0xBC (guard broken): outside `0x00AC0B30`.
    pub parry_broken: bool,
    /// `+0x27E0`: repeats of the flinch 0xC6 inside `+0x27E4`.
    pub flinch_repeat: u32,
    /// `+0x27E4` (`0x00BF35C0`: 30 frames from each flinch).
    pub flinch_timer: f32,
    /// Invincible frames left after a hit.
    pub invincible: f32,
    /// Zandatsu: crushed yet.
    zandatsu_done: bool,
    /// The short Zandatsu (state 0x33) rather than the jump (0x32).
    zandatsu_short: bool,
    /// The jump Zandatsu's phases (`0x00BEF4C0`).
    datsu_jump: datsu_jump::DatsuJump,
    /// The short Zandatsu's walk onto the gut (`0x00BB2F50` / `0x00BF0530`).
    datsu_short: datsu_short::DatsuShort,
    /// The chain Zandatsu: count `+0x370` and the window work
    /// (`controller/datsu_chain.rs`).
    pub(crate) datsu_chain: u32,
    chain: datsu_chain::Chain,
    /// The slow timer the Datsu states hold (`0x00BBC2A0` → `+0x524`,
    /// `0x00BBC310` each frame).
    datsu_slow_hold: f32,
    /// Camera calls for the camera (`0x00DA8810` / `0x00DB3E80`), taken
    /// into `PlayerStatus` each tick.
    pub cam_req: crate::camera_blend::CamRequest,
    /// The model's camera-track control (`+0x338`, `crate::motion_cam`):
    /// the states switch it on every frame they want the motion's camera.
    pub motion_cam: crate::motion_cam::MotionCam,
    /// The QTE end's cue `core_se_btl_qte_out` is due (`0x00B96B30`).
    pub qte_out_cue: bool,
    /// The camera yaw of this tick (stick directions).
    cam_yaw: f32,
    /// Hit-stop frames left: Raiden's motion holds after a blow lands
    /// (`combat::HIT_STOP_*`).
    pub hit_stop: f32,
    /// Motion rate of a scripted act (a QTE's mash drives it).
    pub event_rate: f32,
    /// Ninja run gear (`StateMachineContext +0x40`): 2 `GearMin` (Idle and
    /// Run reset it), 3 `GearMax`.
    pub gear: u8,
    /// The ninja run's gear loop (with its lean node) is the base motion.
    dash_loop: bool,
    /// `+0x38` / `+0x98` / `+0xB0` / `+0xB4`: the release timer and latch
    /// (`raiden_dash_execute::release`).
    dash_rel: crate::player::raiden_dash_execute::DashRelease,
    /// The slash unit (`0x29A` / `0x29B`) last put on layer 4.
    dash_slash: Option<u32>,
    /// `+0x58`: the lean parameter (degrees, ±60).
    pub lean: f32,
    /// `context +0x34`: Raiden came into the ninja run moving (the loop
    /// starts at once) rather than from a standstill (the start motion).
    moving_ctx: bool,
    /// Raiden `+0x265C` (`0x00BBEF10` / `0x00BA6960` set it on entry; `0x00B93700`
    /// clears it every frame): the walk action ran this frame. Read by `0x00DB57D0`.
    /// Original: 0x00B93700
    pub walk_flag: bool,
    /// The exe's pad work and the action-input words (`player::raiden_pad`,
    /// `player::raiden_action_work`): the pad update `0x00B93790` and the frame clears
    /// `0x00B93700` run on it at the start of every tick.
    pub work: super::raiden_pad::RaidenWork,
    /// The `DAT_01BEAxxx` game flags the pad-side functions read (none set by the port yet).
    pub game_flags: super::raiden_pad::GameFlags,
    /// Effects of this tick (moved into `TickOut::fx`).
    fx: Vec<FxEvent>,
    /// Effect stops of this tick (moved into `TickOut::fx_stops`).
    fx_stops: Vec<FxStop>,
    /// RAY's left-arm event QTE's aim (event `0x24`, `0x00BCF3E0`): set by
    /// `start_event_blade`, cleared by `end_event_blade`.
    pub event_aim: Option<super::event_aim::EventAim>,
    /// The R3 camera reset (`0x00DA0D70`) asked outside the tick (the event
    /// QTE's end), handed to the next `TickOut::camera_reset`.
    camera_reset_due: bool,
    /// AR Mode is on (`DAT_01BEA090` bit 0x40; the game work's toggle,
    /// `ar_mode::ArToggle`, sets it before the tick).
    pub ar_on: bool,
    /// `+0x2BD0`: the free-run deflect window (3 frames, renewed in
    /// action `0x47`; `0x00BC4200`).
    free_run_window: f32,
    /// `+0x39E8..`: the glow sphere (`player::glow`).
    glow: crate::player::glow::Glow,
    /// `+0xCF0`: the duel arm is shown (`0x00C064C0`).
    duel_arm: bool,
    /// The light string's current node (`+0x2644`) and the node a link
    /// leads to (`+0x2648`).
    combo_node: Option<usize>,
    combo_pending: Option<usize>,
    /// The strong tree's state (`+0x263C`, −1 = fresh) and its X flags
    /// (`+0x2630` / `+0x2638`) for the next `0x51`.
    strong_state: i32,
    strong_x_link: bool,
    strong_x_first: bool,
    /// The rush (`0x52`): phase, frames left (`+0x920`), budget (`+0x928`),
    /// Y presses during the start (`+0x948`).
    rush: (u8, f32, f32, u32),
    /// `+0x924`: the rush loop's speed.
    rush_speed: f32,
    /// The game's LCG for the random string (`0x00DDE2D0`).
    rng: super::combo::Lcg,
    /// Difficulty 0 Easy .. 4 Revengeance (`0x009C4BF0`): the perfect
    /// parry window.
    pub difficulty: u8,
    /// Frames the stick has been past `kLowerLimitOfWalk` (`+0x257C`; the parry
    /// buffer `+0x2570` and its yaw `+0x1070` are `work.pad`).
    stick_frames: u32,
    /// The damage handler's counters (`super::damage`).
    pub damage: super::damage::DamageWork,
    /// The hit-reaction action playing (`0xC5`..`0xDA`) and its phase
    /// (`+0x61C`), the random pick (`+0x940`), the stagger's hold (`+0x920`).
    pub damage_action: u32,
    damage_phase: u8,
    damage_pick: usize,
    damage_hold: f32,
    /// Pad rumble requested this tick (`FUN_00DDA360`: strength, second
    /// motor, frames).
    pub rumble: Option<(f32, f32, u32)>,
    /// The stick command detector (`0x00B84E50`).
    pub stick_cmd: super::combo::StickCommands,
    /// Owned skills (`super::combo::skill`), 0 on a new save.
    pub skills: u32,
    /// The player manager (`0x00C13920`): equipped weapons and upgrade records.
    pub manager: super::player_manager::PlayerManager,
    /// The costume word `DAT_01BEA024` (the loadout's costume).
    pub costume_id: u32,
    /// The directional attack's side (`+0xBF8`) and alternation (`+0xBF4`).
    dir_side: usize,
    dir_alt: usize,
    /// `+0x940`: the pair the directional attack took (`+0xBF4 & 1` when it
    /// started); its follow-up plays the pair's second unit.
    dir_pair: usize,
    /// The directional attack's phase is 2 or later: the follow-up
    /// (`0x00B9A3D0` phase 2 / 3, asked for by the input `0x00C09930`).
    dir_follow: bool,
    /// `+0xD30`: the stick's last world yaw.
    last_stick_yaw: Option<f32>,
    /// The ninja run's flick test (`0x00BDD4E0` `+0x70` last stick, `+0x80`
    /// latched stick with `+0x5C`, `+0x60` seconds since).
    qt_prev: Vec2,
    qt_latched: Option<Vec2>,
    qt_time: f32,
    /// The animation-map unit on the base layer (`play_id` / `play_id_fade` /
    /// `play_vault_unit`; `None` for a motion played by name): the map-id queries
    /// `0x00A9F760` / `0x00A9F7D0` (`controller/body_wire.rs`).
    unit_id: Option<u32>,
    /// `IdleStatePl0010`'s work (`0x00BCA750`, `player::raiden_body_states`).
    idle_w: crate::player::raiden_body_states::IdleWork,
    /// `Pl0000 +0x5080` as the free-run Idle sets it (`0x00BCA750`, its requests ran);
    /// the free-run input `0x00C07A90` reads it the next frame (the machine runs in the
    /// post-update `0x00BBDEC0`) and leaves the free run. `0x00B8A510` clears it.
    idle_5080: u32,
    /// `DashStatePl0010`'s work (`0x00B90D00` / `0x00BC9C70` / `0x00BAA0F0`).
    dash_w: crate::player::raiden_body_states::DashWork,
}

/// `DashStatePl0010_execute`: a stick drop of `DAT_0163DAD0` = 0.15 latches
/// the previous direction; within `DAT_0163D8F8` = 5 frames a push of at
/// least 0.7 (`DAT_0163D2E8`) at ≥ 120° from it (dot ≤ −0.5) is a QuickTurn.
pub const QUICK_TURN_DROP: f32 = 0.15;
pub const QUICK_TURN_WINDOW: f32 = 5.0 / 60.0;
pub const QUICK_TURN_PUSH: f32 = 0.7;
pub const QUICK_TURN_DOT: f32 = -0.5;
/// QuickTurn units (`0x00BB0C10`): `0x48` `6016` / `0x49` `6017` by the
/// foot phase.
pub const QUICK_TURN_UNITS: [u32; 2] = [0x48, 0x49];

/// The short Zandatsu takes a spine at most this far above the feet
/// (`0x00BE6620`, `DAT_0163D2C8`).
pub const ZANDATSU_SHORT_HEIGHT: f32 = 1.8;

/// The jump lands from `Pl0010::GroundTest` (`0x00B95720`: a sphere cast of
/// the proxy radius 0.5 m below the feet) within `DAT_01640A9C` = 0.36 m.
pub const JUMP_LAND_PROBE: f32 = 0.36;
pub const GROUND_TEST_DEPTH: f32 = 0.5;
/// `LandingStatePl0010_enter` (`0x00BABD30`): the hard landing `0x6E` when
/// the signed distance from the last ground `GroundTest` found to Raiden
/// (`+0x41E8`, negative below it, `0x00B95720`) is under −1.5 m
/// (`DAT_0163DFAC`).
pub const HARD_LANDING_DROP: f32 = -1.5;
/// Free-fall blend (`DAT_016A2400` = 0.1167 s = 7 frames).
pub const FALL_BLEND: f32 = 7.0;

/// `Pl0000`'s air work for the actions (jump 4 `0x00BBF670`, fall `0xB`
/// `0x00BC03D0`, landing `0xC` `0x00BC0630`): the velocity `+0x890`
/// (metres a frame; x / z here in the world) that the integrator
/// `GlobalStatePl0010` enter (`0x00BAAAD0`): the bone pairs mirrored units
/// swap (`0x00A95E20`): legs, arms, the fingers `0x2xx` ↔ `0x1xx`, the twist
/// bones and the blade / sheath hand helpers `0x701` ↔ `0x700`. The exe sets
/// it when the free-run machine starts and never takes it back, so it holds
/// for every mirrored unit. *Inferred*: bones off the list keep the
/// geometric partner (`Skeleton::mirror_map`; the exe's mirror sampler was
/// not traced).
pub const MIRROR_PAIRS: [(i16, i16); 38] = [
    (0xA, 6), (0xB, 7), (0xC, 8), (0xD, 9), (0x13, 0xF), (0x14, 0x10), (0x15, 0x11), (0x16, 0x12),
    (0x200, 0x100), (0x201, 0x101), (0x202, 0x102), (0x203, 0x103), (0x204, 0x104), (0x205, 0x105), (0x206, 0x106),
    (0x207, 0x107), (0x208, 0x108), (0x209, 0x109), (0x20A, 0x10A), (0x20B, 0x10B), (0x20C, 0x10C), (0x20D, 0x10D),
    (0x20E, 0x10E), (0x20F, 0x10F), (0x210, 0x110), (0x211, 0x111), (0x212, 0x112),
    (0x508, 0x501), (0x509, 0x502), (0x50A, 0x503), (0x50B, 0x504), (0x50C, 0x505), (0x50D, 0x506), (0x50E, 0x507),
    (0x513, 0x511), (0x514, 0x512), (0x516, 0x515), (0x701, 0x700),
];

/// The aerial attacks' work (`Pl0000`): `+0x2654` the air-attack flags
/// (bit 1 a light, bit 2 a strong this jump), `+0x2620` the light's next
/// unit, `+0x268C` the light string ended, `+0x920` the light's lift.
#[derive(Debug, Clone, Copy, Default)]
pub struct AirAttackWork {
    pub flags: u32,
    pub light_next: u32,
    pub light_done: bool,
    pub lift: f32,
    /// `0x5D`'s step (`+0x61C`): 0/1 the dive's start, 3 its loop, 5 the
    /// landing; `0x5E`'s phase (`0x00B99D60`).
    pub step: u32,
    /// `+0x8F4`: the facing the turn `vtable +0x308` aims at.
    pub face_yaw: f32,
}

/// `0x00B99330`: the light string's units (`2400`..`2404`).
pub const AIR_LIGHT_UNITS: [u32; 5] = [0x3B1, 0x3B2, 0x3B3, 0x3B4, 0x3B5];
/// `0x00B99680`: the strong attack `2410`.
pub const AIR_STRONG_UNIT: u32 = 0x3B7;
/// `0x00B99960`: the dive `2420` start, `2421` loop, `2422` landing.
pub const AIR_DIVE_UNITS: [u32; 3] = [0x3B9, 0x3BA, 0x3BB];
/// The light's start: vertical velocity 0.03 (`DAT_0163D2CC`), lift 0.06.
pub const AIR_LIGHT_RISE: f32 = 0.03;
pub const AIR_LIGHT_LIFT: f32 = 0.06;
/// Per frame (at Raiden's rate r): horizontal × 0.97^r (`DAT_016410B8`),
/// vertical and lift × 0.94^r (`DAT_0163E438`), lift − 0.005 r
/// (`DAT_0163DFA0`); `Flag0` bit 18 takes 0.004 r more off the vertical
/// velocity (`DAT_0164A078`).
pub const AIR_LIGHT_DAMP_XZ: f64 = 0.97;
pub const AIR_LIGHT_DAMP_Y: f64 = 0.94;
pub const AIR_LIGHT_LIFT_FALL: f32 = 0.005;
pub const AIR_ATTACK_SINK: f32 = 0.004;
/// The strong's start: vertical velocity 0.15 (`DAT_0163DAD0`); before
/// frame 15 (`DAT_0163BCD4`) +0.01 r a frame (`DAT_0163CCE0`).
pub const AIR_STRONG_RISE: f32 = 0.15;
pub const AIR_STRONG_HOLD_FRAMES: f32 = 15.0;
pub const AIR_STRONG_HOLD: f32 = 0.01;
/// `Flag0` bit 18 (`0x00A8C760(0x12)`).
pub const FLAG0_AIR_SINK: u32 = 1 << 18;

/// The high jumps' state: the exe's words (`raiden_high_jump::HighJumpWork`), the
/// turn parameters and the live side's frame data.
#[derive(Debug, Clone, Copy, Default)]
pub struct HighJumpWork {
    pub w: crate::player::raiden_high_jump::HighJumpWork,
    pub turn: crate::player::raiden_high_jump::Turn,
    /// The air unit `0xB5` plays.
    pub air: bool,
    /// `0xB5` passed frame 8: the wall request was made.
    pub wall_checked: bool,
    /// This frame's displacement (Raiden's frame: +Z forward).
    pub step: Vec3,
}

/// The dive roll's and the slide's work (`DiveRollStatePl0010` `+0x14` in
/// the air, `+0x20..+0x2C` the stored velocity, `+0x30` its decay;
/// `SlidingStatePl0010` `+0x34` sliding).
#[derive(Debug, Clone, Copy, Default)]
pub struct SurfaceWork {
    /// The playing unit (`DIVE_ROLL_UNITS` / `SLIDING_UNITS`).
    pub unit: u32,
    /// The stick yaw the turn follows (`+0x41B4`, `0x00B8AF00`).
    pub target: Option<f32>,
    /// The dive roll took its turn at frame 6.
    pub turned: bool,
    /// The velocity at the roll's end (`+0x560`, m/s) and its decay.
    pub vel: Vec3,
    pub decay: f32,
    /// The last frame's displacement / dt while the collision is off.
    pub last_vel: Vec3,
    /// The slide loop runs.
    pub sliding: bool,
}

/// The wall states `0x00BD3620` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallKind {
    /// `0x00B8B840` → WallPop `0x2F`.
    Pop,
    /// `0x00B8B920` → WallEdgeGrabFromOver `0x2E`.
    Over,
    /// `0x00B8B9C0` → WallEdgeGrabFromBelow `0x2D`.
    Below,
}

/// The wall states' work (`+0x30` the unit, `+0x34` let go, `+0x38` never
/// set, `+0x3C` a gap jump in range; WallPop's frame-35 landing test).
#[derive(Debug, Clone, Copy, Default)]
pub struct WallWork {
    pub unit: u32,
    pub let_go: bool,
    pub gap: bool,
}

/// The cat leaps' and the uneven cliff's work. MiddleCatLeap: `+0x50` the
/// next unit, `+0x60` / `+0x64` / `+0x68` record 8's thickness / height /
/// distance, `+0x6C` the last unit runs, `+0x70` it ended. UnevenCliff:
/// `+0x34` the next unit, `+0x38` run on, `+0x3C` a parkour ahead,
/// `+0x40` its frame, `+0x44` / `+0x48` the y / z scales, `+0x4C` the
/// thickness, `+0x50` the rate. CatLeap: `+0x30` / `+0x34` angle / speed,
/// `+0x38` / `+0x3C` the last offsets, `+0x40` may land, `+0x44` in the
/// air unit, `+0x48` the time, `+0x4C` the start height.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeapWork {
    pub unit: u32,
    pub next: u32,
    pub last: bool,
    pub ended: bool,
    pub height: f32,
    pub dist: f32,
    pub thickness: f32,
    pub run_on: bool,
    pub found: bool,
    pub at: f32,
    pub scale: Vec3,
    pub rate: f32,
    pub angle: f32,
    pub speed: f32,
    pub x: f32,
    pub y: f32,
    pub may_land: bool,
    pub air: bool,
    pub t: f32,
    pub start_y: f32,
    /// This frame's displacement in Raiden's frame (+Z forward).
    pub step: Vec3,
}

/// The tower run's work (`Pl0000 +0x61C` the step, `+0x3EA4` the forward
/// speed, `+0x924` the side speed, `+0x928` the smoothed lean; `+0x3EC0` the
/// face's normal found at the start, `+0x3ED0` the up vector that follows the
/// face).
#[derive(Debug, Clone, Copy, Default)]
pub struct TowerWork {
    pub step: u32,
    pub speed: f32,
    pub side: f32,
    pub lean: f32,
    pub face: Vec3,
    /// `+0x894`: the vertical speed along the up vector (m a frame) the
    /// integrator `0x00B7ADE0` moves (actions `0x38` / `0x39`).
    pub vy: f32,
    /// `+0x8A8`: the integrator's fall per frame.
    pub gravity: f32,
    /// `+0x92C`: frames spent in the brake's loop.
    pub timer: f32,
    /// `+0x8A0`: the landing test hit this frame.
    pub landed: bool,
}

/// Action `0x38`'s units: `0x4AE` (centre of the lean blend), `0x4AF` / `0x4B0`
/// (its two sides, at -1 / +1) and the stop `0x4B1`.
pub const TOWER_BRAKE_UNITS: [u32; 4] = [0x4AE, 0x4AF, 0x4B0, 0x4B1];
/// Action `0x39`'s units: the take-off `0x4B6`, the air loop `0x4B7`.
pub const TOWER_JUMP_UNITS: [u32; 2] = [0x4B6, 0x4B7];

/// Action `0x3A`'s units: `0x4B2` (`60c8`) at the start, then `0x4B4`
/// (`6011`, the ninja-run loop).
pub const TOWER_RUN_UNITS: [u32; 2] = [0x4B2, 0x4B4];

/// `MiddleCatLeapStatePl0010`: `0xAD` `60a0`, `0xAE` `60a1` (scaled by the
/// record), `0xAF` `60a2`; `0xB1` `60a5` for a record with `+0x28`.
pub const MIDDLE_CAT_LEAP_UNITS: [u32; 4] = [0xAD, 0xAE, 0xAF, 0xB1];
/// `UnevenCliffOverJumpStatePl0010`: `0x9E` `6060` (run-up), `0x9F` `6061`
/// (the jump), `0xA0` `6062` / `0xA1` `6063` (landing; far side high), `0xA2`
/// `6064` (running on).
pub const UNEVEN_CLIFF_UNITS: [u32; 5] = [0x9E, 0x9F, 0xA0, 0xA1, 0xA2];
/// `CatLeapStatePl0010`: `0xCA` `6025`, `0xCB` `6020`, the air `0xCC` `6021`.
pub const CAT_LEAP_UNITS: [u32; 3] = [0xCA, 0xCB, 0xCC];

/// `WallPopStatePl0010`: `0xC0` `60d0`, `0xC1` `60d1` (walls over 2 m).
pub const WALL_POP_UNITS: [u32; 2] = [0xC0, 0xC1];
/// `WallEdgeGrabStatePl0010`: From Over `0xC4` `60e0`, From Below `0xC5`
/// `60e1`, then `0xC6` `60e2` / `0xC7` `60e3`.
pub const WALL_GRAB_UNITS: [u32; 4] = [0xC4, 0xC5, 0xC6, 0xC7];

/// `DiveRollStatePl0010`: the roll `0x30` `60b0`, the fall `0x31` `60b1`
/// (loop), the landing `0x32` `60b2`.
pub const DIVE_ROLL_UNITS: [u32; 3] = [0x30, 0x31, 0x32];
/// `SlidingStatePl0010`: the start `0x2C` `60c7`, the slide `0x2D` `60ca`
/// (loop), the ends `0x2E` `60c8` (grounded) / `0x2F` `60c9` (airborne).
pub const SLIDING_UNITS: [u32; 4] = [0x2C, 0x2D, 0x2E, 0x2F];

/// `0x00BAB090` / `0x00BA8CD0`: the take-off `0xB3` `6080`, the air `0xB5`
/// `6081`.
pub const HIGH_JUMP_UNITS: [u32; 2] = [0xB3, 0xB5];

/// `0x00D83250(dist, height, g)`: the launch that peaks `height` up after
/// `dist`: vertical speed `sqrt(2 g h)`, horizontal `dist / (that / g)`;
/// (angle, speed).
pub fn ballistic_launch(dist: f32, height: f32, g: f32) -> (f32, f32) {
    let t = (2.0 * g * height).sqrt() / g;
    let vy = t * g;
    let vx = dist / t;
    (vy.atan2(vx), (vy * vy + vx * vx).sqrt())
}

/// The gap jumps' state (`+0x30` unit, `+0x34` node / rate, `+0x38` /
/// `+0x3C` the long cliff's units).
#[derive(Debug, Clone, Copy, Default)]
pub struct CliffWork {
    pub unit: u32,
    pub second_unit: u32,
    /// The long cliff's second unit plays; or a short cliff's hop.
    pub second: bool,
    /// Playback rate of the scaled unit (`0x00A96030`).
    pub rate: f32,
    pub scale: f32,
    /// `+0x7C`: the stick or the button was let go (`0x00BB9020`).
    pub released: bool,
    /// The context's `+0x110`: the long cliff's pair alternates.
    pub long_pair: bool,
    /// Actor `+0x4170` (a parkour move in progress: the free-run input's
    /// jump is blocked): set by the short cliff's enter `0x00BB14D0`,
    /// cleared at its motion flag 0x1C (`0x00BCC5F0`) and by its exit.
    pub lock_4170: bool,
}

/// `0x00BB1260`: the "CliffOverShort" node's children (positions 1..6).
pub const CLIFF_SHORT_NODE: [[u32; 6]; 2] = [[0x8C, 0x8E, 0x90, 0x92, 0x94, 0x96], [0x8D, 0x8F, 0x91, 0x93, 0x95, 0x97]];

/// The over jumps' state fields (`LowOverJumpStatePl0010` /
/// `MiddleOverJumpStatePl0010`).
#[derive(Debug, Clone, Copy, Default)]
pub struct VaultWork {
    pub middle: bool,
    /// `+0x30`: the unit playing / next.
    pub unit: u32,
    /// `+0x40`: the obstacle's thickness (record `+0x14`).
    pub thickness: f32,
    /// `+0x44`: the over unit's height scale.
    pub height_scale: f32,
    /// `+0x34`: run on (`0xB0`); `+0x38` a parkour was found; `+0x3C` the
    /// frame of `0xAB` to switch at.
    pub run_on: bool,
    pub found: bool,
    pub switch_frame: f32,
    /// `+0x48`: the last unit started; `+0x4C` it ended.
    pub last: bool,
    pub ended: bool,
    /// The proxy's gravity is back (`+0x764` `+0x104` = 0). The old name: the
    /// flag was read as "collision off", but the proxy update `0x008E9360`
    /// only skips its `g·dt²` with it; it still collides (`move_free`).
    pub collide: bool,
    /// `0xAC` instead of `0xAB`.
    pub onto: bool,
    /// AvoidMiddleOverJump (state 6, `avoid_vault.rs`) and its enemy
    /// (the state's handle from the context's `+0x90`).
    pub avoid: bool,
    pub target: Option<usize>,
}

impl VaultWork {
    fn next_unit(&self) -> u32 {
        if self.onto {
            anim::MIDDLE_JUMP_ONTO
        } else {
            anim::MIDDLE_JUMP_DOWN
        }
    }
}

/// `0x00B7ADE0` (`Pl0000` vtable `+0x31C`) hands the character proxy every
/// frame, on top of the motion's root displacement.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActionAir {
    /// The aerial light attack's lift this frame (added to the position).
    pub lift_step: f32,
    /// The aerial `0x5E` dive's push this frame (`+0xBE0` added to the
    /// swept position `+0x50`), moved with the proxy.
    pub push_step: Vec3,
    /// `+0x8A0`: the integrator / landing test found the ground this frame
    /// (`0x00B7ADE0`, `0x00B86EA0`; read by `vtable +0x324` = `0x00B7AD80`).
    pub landed: bool,
    /// The behaviour's step `+0x61C` (jump: 1 take-off, 3 air).
    pub step: u8,
    pub vel: Vec3,
    /// `+0x924`: frames the jump may still rise.
    rise_left: f32,
    /// `+0x940`: rising.
    pub rising: bool,
    /// `+0x928`: frames in the air (aerial attacks after 7).
    air_time: f32,
    /// `+0x2C60`: the vertical speed at the landing (metres a frame).
    land_speed: f32,
    /// `+0x944`: the landing runs on (`0x66`).
    land_run: bool,
    /// The landing is the action `0xC` (not the free-run state).
    pub action_land: bool,
    /// Frames the proxy has been off the ground (`+0x764 +0x124`).
    pub off_ground: f32,
    /// The ninja-run variant of the jump chain: action 5 (the jump out of
    /// the free run, `0x00C07A90`), and the fall `0xD` / landing `0xE` it
    /// leads to. The handlers are the same code as 4 / `0xB` / `0xC`
    /// (`0x00BBF670`, `0x00BC03D0`, `0x00BC0630`), tested on `+0x618`.
    pub run: bool,
}

/// `0x00B7ADE0`: the per-frame fall `+0x8A8` (`DAT_0163CCE0` 0.01 m a
/// frame²) and the descent's damping (0.999 a frame); `0x00BBF670`: the
/// rise 0.03 a frame for up to 7 frames (`DAT_0163D2CC`, `DAT_0163D370`),
/// at least while 3 are left (`DAT_0163B75C`); air steering 0.12 m a
/// frame along the stick (`DAT_0163CFA0`) eased 0.9 a frame (0.93 toward
/// rest); 0.7 a frame on the ground (`DAT_0163D2E8`).
pub const AIR_FALL: f32 = 0.01;
pub const AIR_DAMP: f32 = 0.999;
pub const JUMP_RISE: f32 = 0.03;
pub const JUMP_RISE_FRAMES: f32 = 7.0;
pub const JUMP_RISE_MIN_LEFT: f32 = 3.0;
pub const AIR_SPEED: f32 = 0.12;
/// Action 5 with the run button held (`0x00BBF670`): the steering's goal
/// speed, twice the plain jump's.
pub const RUN_JUMP_AIR_SPEED: f32 = 0.24;
pub const AIR_EASE: f32 = 0.9;
pub const AIR_EASE_REST: f32 = 0.93;
pub const GROUND_FRICTION: f32 = 0.7;
/// The input handlers start the fall action `0xB` after 20 frames off the
/// ground (`0x14 < +0x764 +0x124`, `0x00C0EB60`); the fall clamps the
/// descent at 1 m a frame (`DAT_0163B73C`).
pub const OFF_GROUND_FALL_FRAMES: f32 = 20.0;
/// The long-fall re-jump: the fall `0xB` / `0xD` (`0x00BC03D0`) asks for the
/// jump after more than 120 frames without support (`+0x764 -> +0x120`),
/// with `+0x2C5C` = 7 (`DAT_0163D370`); the dive `0x5D` (`0x00C09520`) after
/// 60, with 20 (`DAT_0163CCD8`). The same test sits in the inputs of the
/// not-ported actions `0x9B`, `0xAD`, `0xAE`, `0xB3` (60 / 120 frames, 20).
pub const LONG_FALL_FRAMES: f32 = 120.0;
pub const LONG_FALL_FORCE: f32 = 7.0;
pub const LONG_FALL_DIVE_FRAMES: f32 = 60.0;
pub const LONG_FALL_DIVE_FORCE: f32 = 20.0;
pub const AIR_MAX_DESCENT: f32 = -1.0;
/// Landing units of the action `0xC` (`0x00BC0630`): `0x67` `0033`,
/// `0x6D` `0034` at ≤ −0.32 m a frame (`DAT_01649674`), `0x66` `0036`
/// running past 900, `0x6F` `0035` at ≤ −0.9 (`DAT_0163EF48`); drawn
/// `0x77` / `0x78` / `0x79` / `0x7A` (`0240` / `0241` / `0243` / `0242`);
/// blended over 3 frames (`DAT_0163D194`).
pub const LAND_LONG_SPEED: f32 = -0.32;
pub const LAND_HARD_SPEED: f32 = -0.9;

pub fn wrap_angle(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Rate ramp above the turn threshold (`0x0163D9D0`: 12/π per radian, full
/// rate 15° past the threshold).
pub const TURN_RAMP: f32 = 3.819_72;

/// The player's turn (`Pl0000` vtable +0x308, `0x00A984B0`, with `+0x4180`
/// rate / `+0x4184` threshold / `+0x417C` max): nothing within `threshold`;
/// past it the rate ramps in over 15°; then `rate` of the remaining angle,
/// at most `max` per tick (`0x00DDE210`); rate ≥ 1 with max ≥ π snaps.
pub fn turn_toward(yaw: f32, target: f32, rate: f32, max: f32, threshold: f32) -> f32 {
    let diff = wrap_angle(target - yaw);
    let mut rate = rate;
    if threshold > 0.0 {
        if diff.abs() < threshold {
            return yaw;
        }
        rate *= ((diff.abs() - threshold) * TURN_RAMP).clamp(0.0, 1.0);
    }
    if rate >= 1.0 && max >= std::f32::consts::PI {
        return wrap_angle(target);
    }
    wrap_angle(yaw + (diff * rate).clamp(-max, max))
}

impl Controller {
    /// `0x00B7A500`: Blade Mode is wanted this frame (LT held).
    pub fn blade_wanted(&self) -> bool {
        self.blade_wanted
    }
}

#[cfg(test)]
mod tests;
