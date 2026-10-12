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
//! | `Vault` | LowOverJump (0x15) `0x00BAC520`, MiddleOverJump (0x17) `0x00BAC920` | 166 `6090`; 168 `6060`, 170 `6061`, 171 / 172 `6062` / `6063`, 176 `6064` |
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

/// Animation map ids used by the controller.
pub mod anim {
    pub const IDLE: u32 = 4;
    pub const IDLE_DRAWN: u32 = 5;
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
    pub const NINJA_JUMP: u32 = 91;
    pub const NINJA_JUMP_AIR: u32 = 94;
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
    /// Zandatsu: grab and crush the spine (`8550`, map 0x115; `ZangekiDatsu*`).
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
/// The hand that takes the spine in the Zandatsu: bone `0x009`, his right
/// (sword) hand. The Zandatsu motion's own effect (`pl000f` EST 155, started
/// by `pl0010_8550`'s `EffectTrack`) puts the spine's blue glow (frames
/// 145..220) and the crush flash (frame 180 = the crush SE at 3.0 s) on bone
/// 9; bone `0x00D` (the left hand, used before) is empty-handed there.
pub const SPINE_HAND_BONE: i16 = 0x009;

/// Ninja run gear-up (`DashStatePl0010_execute`): `+0x44` counts the held
/// ninja run up to `_DAT_01645160` = 100 frames (1.667 s), then the gear goes
/// to 3 and `+0x48` waits 1 s.
pub const GEAR_UP_SECONDS: f32 = 100.0 / 60.0;
pub const GEAR_UP_WAIT: f32 = 1.0;
/// Released ninja run (`+0x38` = `_DAT_0163D214`, 10 frames) before it stops.
pub const DASH_RELEASE_SECONDS: f32 = 10.0 / 60.0;
/// The lean parameter eases 0.2 a frame (`DAT_0163B7D4` × the time scale).
pub const LEAN_EASE: f32 = 0.2;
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
}

/// An effect Raiden's states start this tick (`FUN_004039A0` +
/// `FUN_00A963E0` on his pack).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxEvent {
    pub est: u32,
    pub at: FxAt,
}

/// A stop of an effect Raiden's states started (`FUN_00A8C9B0(0, est,
/// fade, delay)` → his controller's `0x00EAA5B0`; frames).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxStop {
    pub est: u32,
    pub fade: f32,
    pub delay: f32,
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
    /// Lock-on held on a target.
    pub locked: bool,
    /// Enemies whose attack is coming at Raiden (their `AttackTrack No 0`
    /// area holds him).
    pub incoming: Vec<Vec3>,
    /// An exposed spine in reach (Zandatsu).
    pub zandatsu: Option<Vec3>,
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
    Jump { ninja: bool },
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
            Act::Jump { .. } => "Jump",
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
        matches!(self, Act::Jump { .. } | Act::Fall { .. } | Act::AirAttack { .. })
    }

    /// The free-run state machine is active (its gravity, `0x00BAAAD0`).
    fn freerun(&self) -> bool {
        matches!(self, Act::NinjaRun | Act::QuickTurn | Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap | Act::Jump { ninja: true } | Act::Fall { ninja: true })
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
    light_buffer: u32,
    strong_buffer: u32,
    jump_buffer: u32,
    /// The ninja run's sheathe layer after its slashes is playing.
    dash_sheathing: bool,
    /// Held in place by the boss module (a part QTE's free cut on RAY).
    pub pinned: bool,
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
    /// The tower run's work (action `0x3A`).
    tower: TowerWork,
    /// Raiden's up vector (`0x00B893E0`: the frame `+0xB0` and the proxy's
    /// up); +Y except on RAY's tower.
    pub up: Vec3,
    /// The body's roll about its forward axis (`+0x98`, the tower run's lean).
    pub roll: f32,
    /// The knock-flying reactions' velocity (`+0x890..+0x898`, m a frame).
    knock_vel: Vec3,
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
    /// `+0xF5C`: frames LT has been held inside a QTE area.
    lt_frames: u32,
    /// `0x00B7A500` this frame: Blade Mode wanted.
    blade_wanted: bool,
    /// Blade Mode (while `act` is `Blade`).
    pub blade: Option<Blade>,
    /// Slow motion (`Pl0000 + 0x341C`, `blade::slow`).
    pub slow: Slow,
    pub energy: Energy,
    pub blade_params: BladeParams,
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
    /// Frames since the parry stance started.
    pub guard_frames: f32,
    /// Invincible frames left after a hit.
    pub invincible: f32,
    /// Zandatsu: crushed yet.
    zandatsu_done: bool,
    /// The short Zandatsu (state 0x33) rather than the jump (0x32).
    zandatsu_short: bool,
    parry_side: usize,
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
    /// `+0x44`: seconds of held ninja run toward the next gear.
    gear_time: f32,
    /// `+0x48`: wait after a gear change.
    gear_wait: f32,
    /// `+0x50`: the ninja run's loop is playing (gear-up allowed).
    dash_loop: bool,
    /// `+0x38`: seconds left before a released ninja run stops.
    dash_release: f32,
    /// `+0x58`: the lean parameter (degrees, ±60).
    pub lean: f32,
    /// `context +0x34`: Raiden came into the ninja run moving (the loop
    /// starts at once) rather than from a standstill (the start motion).
    moving_ctx: bool,
    /// Effects of this tick (moved into `TickOut::fx`).
    fx: Vec<FxEvent>,
    /// Effect stops of this tick (moved into `TickOut::fx_stops`).
    fx_stops: Vec<FxStop>,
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
    /// The game's LCG for the random string (`0x00DDE2D0`).
    rng: super::combo::Lcg,
    /// Difficulty 0 Easy .. 4 Revengeance (`0x009C4BF0`): the perfect
    /// parry window.
    pub difficulty: u8,
    /// Frames the stick has been past `kLowerLimitOfWalk` (`+0x257C`), the
    /// parry buffer (`+0x2570`) and the stick's yaw at the press (`+0x1070`).
    stick_frames: u32,
    parry_buffer: u32,
    parry_dir: f32,
    /// The jump state's work (`JumpStatePl0010`, 0xA0 bytes).
    jump: JumpWork,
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
    /// `+0xE84`: frames the light attack has been held.
    light_held: f32,
    /// The directional attack's side (`+0xBF8`) and alternation (`+0xBF4`).
    dir_side: usize,
    dir_alt: usize,
    /// `+0xD30`: the stick's last world yaw.
    last_stick_yaw: Option<f32>,
    /// The ninja run's flick test (`0x00BDD4E0` `+0x70` last stick, `+0x80`
    /// latched stick with `+0x5C`, `+0x60` seconds since).
    qt_prev: Vec2,
    qt_latched: Option<Vec2>,
    qt_time: f32,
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

/// `JumpStatePl0010`'s fields (init `0x00BAB8B0`, enter `0x00BAB960`,
/// execute `0x00BDEE30`, post-motion `0x00BABA60`, ground check
/// `0x00BABBC0`).
#[derive(Debug, Clone, Copy, Default)]
pub struct JumpWork {
    /// `+0x90`: 1 take-off (`0x5C` / `0x5B`), 2 air (`0x5F` / `0x5E`), 3
    /// past the air motion's frame 15.
    pub phase: u8,
    /// `+0x3C`: seconds in the air phase.
    t: f32,
    /// `+0x30`: the height the jump started from.
    start_y: f32,
    /// `+0x80`: the height at this frame's execute.
    prev_y: f32,
    /// `+0x84`: Raiden has started to come down (> 1 mm below `+0x80`).
    pub descending: bool,
    /// `+0x94`: the air phase's first frame has run.
    air_started: bool,
    /// `+0x60`: seconds left of the gravity compensation.
    window: f32,
    /// `+0x64`: the compensation is added (Raiden was rising when the air
    /// phase began).
    rising: bool,
    /// `+0x54`: the compensation, metres per frame upward (the sum of
    /// `-g·dt²` while the window lasts; the proxy's gravity is negative).
    comp: f32,
    /// `+0x38`: the air motion ended (the ground check may land).
    motion_ended: bool,
}

/// `DAT_016A28D0`: 22 frames; the compensation window is this less the air
/// time, at most `DAT_0163D214` = 10 frames (`0x00BDEE30`).
pub const JUMP_WINDOW_FROM: f32 = 22.0 / 60.0;
pub const JUMP_WINDOW_MAX: f32 = 10.0 / 60.0;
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
    /// landing.
    pub step: u32,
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

/// The high jumps' state (`+0x30` angle, `+0x34` speed, `+0x38` / `+0x3C`
/// the last horizontal / vertical offsets, `+0x40` may land, `+0x48` time,
/// `+0x4C` the gravity's accumulated drop, `+0x50` let go, `+0x54` a cliff
/// is in range, `+0x58` the speed scale).
#[derive(Debug, Clone, Copy, Default)]
pub struct HighJumpWork {
    pub angle: f32,
    pub speed: f32,
    pub x: f32,
    pub y: f32,
    pub may_land: bool,
    pub t: f32,
    pub drop: f32,
    pub let_go: bool,
    pub cliff_near: bool,
    pub scale: f32,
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
}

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
pub const AIR_EASE: f32 = 0.9;
pub const AIR_EASE_REST: f32 = 0.93;
pub const GROUND_FRICTION: f32 = 0.7;
/// The input handlers start the fall action `0xB` after 20 frames off the
/// ground (`0x14 < +0x764 +0x124`, `0x00C0EB60`); the fall clamps the
/// descent at 1 m a frame (`DAT_0163B73C`).
pub const OFF_GROUND_FALL_FRAMES: f32 = 20.0;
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
    pub fn new(lib: MotionLib, pos: Vec3, yaw: f32) -> Controller {
        let blade_params = BladeParams::default();
        let mut c = Controller {
            blade: None,
            slow: Slow::default(),
            energy: Energy::new(false, &blade_params, 0),
            blade_params,
            lib,
            player: MotionPlayer::default(),
            act: Act::Idle,
            act_time: 0.0,
            yaw,
            body: Body::new(pos),
            drawn: false,
            prologue: false,
            sheath_in_hand: false,
            dash_sheathe_timer: -1.0,
            dash_slashing: false,
            deflect_hit: 0.0,
            deflect_now: false,
            deflecting: false,
            deflect_timer: 0.0,
            light_buffer: 0,
            strong_buffer: 0,
            jump_buffer: 0,
            dash_sheathing: false,
            pinned: false,
            air_vel: Vec3::ZERO,
            ground_vel: Vec3::ZERO,
            fall_from: pos.y,
            last_ground: pos,
            land_unit: None,
            fall_pending: None,
            air: ActionAir::default(),
            idle_turned: None,
            ground_drop: 0.0,
            vault: VaultWork::default(),
            air_attack: AirAttackWork::default(),
            cliff: CliffWork::default(),
            high: HighJumpWork::default(),
            surf: SurfaceWork::default(),
            wall: WallWork::default(),
            leap: LeapWork::default(),
            tower: TowerWork::default(),
            up: Vec3::Y,
            roll: 0.0,
            knock_vel: Vec3::ZERO,
            duel: false,
            duel_count: 0,
            wall_popped: false,
            root_off: false,
            homing: Vec3::ZERO,
            attack_hit: false,
            no_air_attacks: false,
            analysis: freerun::Analysis::default(),
            life: 1.0,
            tick: 0,
            qte_area: false,
            lt_frames: 0,
            blade_wanted: false,
            hp: MAX_HP,
            undying: false,
            lethal_hit: false,
            forced_knockback: false,
            combat: CombatIn::default(),
            guard_frames: 0.0,
            invincible: 0.0,
            zandatsu_done: false,
            zandatsu_short: false,
            parry_side: 0,
            cam_yaw: 0.0,
            hit_stop: 0.0,
            event_rate: 1.0,
            gear: 2,
            gear_time: 0.0,
            gear_wait: 0.0,
            dash_loop: false,
            dash_release: 0.0,
            lean: 0.0,
            moving_ctx: false,
            fx: Vec::new(),
            fx_stops: Vec::new(),
            combo_node: None,
            combo_pending: None,
            strong_state: -1,
            strong_x_link: false,
            strong_x_first: false,
            rush: (0, 0.0, 0.0, 0),
            rng: super::combo::Lcg(0),
            difficulty: 1,
            stick_frames: 0,
            parry_buffer: 0,
            parry_dir: 0.0,
            jump: JumpWork::default(),
            damage: super::damage::DamageWork::default(),
            damage_action: 0,
            damage_phase: 0,
            damage_pick: 0,
            damage_hold: 0.0,
            rumble: None,
            stick_cmd: super::combo::StickCommands::default(),
            skills: 0,
            light_held: 0.0,
            dir_side: 0,
            dir_alt: 0,
            last_stick_yaw: None,
            qt_prev: Vec2::ZERO,
            qt_latched: None,
            qt_time: 0.0,
        };
        c.player.blend_root = true;
        c.player.mirror_pairs = &MIRROR_PAIRS;
        c.play_id(anim::IDLE, 0.0);
        c
    }

    /// Plays animation map unit `id` (its loop flag, start frame, blend and
    /// mirror).
    fn play_id(&mut self, id: u32, default_fade: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("animation map id {id} missing");
            return false;
        };
        let fade = u.interpolate.unwrap_or(default_fade);
        self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror)
    }

    fn play_motion(&mut self, name: &str, looping: bool, fade: f32, start: f32, root_scale: Vec3) -> bool {
        self.play_motion_m(name, looping, fade, start, root_scale, false)
    }

    fn play_motion_m(&mut self, name: &str, looping: bool, fade: f32, start: f32, root_scale: Vec3, mirror: bool) -> bool {
        let Some(track) = self.track(name, looping, start, root_scale, mirror) else { return false };
        self.player.play(track, fade);
        self.root_off = false;
        true
    }

    fn track(&mut self, name: &str, looping: bool, start: f32, root_scale: Vec3, mirror: bool) -> Option<Track> {
        let motion = self.lib.motion(name)?;
        let seq = self.lib.seq(name);
        Some(Track { name: name.to_string(), motion, seq, frame: start.max(0.0), looping, loops: 0, root_scale, mirror })
    }

    /// A unit's track at its start frame (for the foot-phase choice).
    fn unit_track(&mut self, id: u32) -> Option<Track> {
        let u = self.lib.map.get(id).cloned()?;
        self.track(&u.motion, u.looping, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror)
    }

    /// Of two animation-map units, the one whose first pose leads with the
    /// same foot as Raiden now. The exe's foot phase (`0x00B8AFD0`, feet
    /// `0x012` / `0x016` in the character frame) picks between the members of
    /// these pairs (ninja run loops `0x3B` / `0x3C`, gear-up `0x3D` / `0x3E`,
    /// stops `8` / `9`, `10` / `11`), so the next motion continues the stride.
    fn by_foot_phase(&mut self, pair: [u32; 2]) -> u32 {
        let now = foot_lead(&self.lib.skeleton, &mut self.player);
        let lead = |c: &mut Self, id: u32| -> f32 {
            c.unit_track(id).map_or(0.0, |t| {
                let mut p = MotionPlayer::default();
                p.play(t, 0.0);
                foot_lead(&c.lib.skeleton, &mut p)
            })
        };
        let (a, b) = (lead(self, pair[0]), lead(self, pair[1]));
        if (a - now).abs() <= (b - now).abs() {
            pair[0]
        } else {
            pair[1]
        }
    }

    /// The ninja run's loop for the gear, on the foot phase, as the exe's
    /// blend node (`0x00BA9E10` picks the unit, `0x00BA9ED0` plays it: the
    /// loop at 0 with the lean motions at ±60 — `GearMin` `6001` with
    /// `6002` / `6003`, `GearMax` `6011` with `6012` / `6013` — blended in
    /// over `fade` frames).
    fn play_dash_loop(&mut self, fade: f32) {
        let (pair, leans) = if self.gear >= 3 { (anim::NINJA_GEAR_MAX, anim::NINJA_LEAN_MAX) } else { (anim::NINJA_GEAR_MIN, anim::NINJA_LEAN_MIN) };
        let id = self.by_foot_phase(pair);
        self.play_id(id, fade);
        let mirror = self.player.mirrored();
        let side = |c: &mut Self, id: u32| -> Option<Track> {
            let mut t = c.unit_track(id)?;
            t.mirror ^= mirror;
            t.looping = true;
            Some(t)
        };
        if let (Some(l), Some(r)) = (side(self, leans[0]), side(self, leans[1])) {
            // A mirrored node leans the other way with each side motion.
            let (left, right) = if mirror { (r, l) } else { (l, r) };
            self.player.lean = Some(super::motion::Lean { left, right, param: self.lean * LEAN_SIGN });
        }
        self.dash_loop = true;
    }

    fn set(&mut self, act: Act) {
        if self.act != act {
            debug!("player {} -> {} at tick {}", self.act.name(), act.name(), self.tick);
        }
        self.act = act;
        self.act_time = 0.0;
    }

    fn stick_dir(pad: &PadState, cam_yaw: f32) -> Option<Vec3> {
        if pad.left.length_squared() < 1e-6 {
            return None;
        }
        // Camera-relative: stick up (-y) = away from the camera.
        let fwd = Vec3::new(cam_yaw.sin(), 0.0, cam_yaw.cos());
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let d = right * pad.left.x + fwd * -pad.left.y;
        Some(d.normalize_or_zero())
    }

    fn moving(&self, pad: &PadState) -> bool {
        pad.stick_len2() > self.lib.constants.lower_limit_of_walk.powi(2)
    }

    /// Parry (`Pl0000_tryParry` `0x00B8CD60`): the parry buffer (`+0x2570`,
    /// set by `Pl0000_updatePadInput` `0x00A9A4C0` when the light attack is
    /// pressed while the stick has been past `kLowerLimitOfWalk` for 1–14
    /// frames, i.e. freshly pushed) and the target within 60°
    /// (`0x00B87DF0(π/3)`) of the stick's direction at the press; not during
    /// a hit stop (`+0x343C`).
    fn parry_wanted(&self, _pad: &PadState) -> bool {
        if self.parry_buffer == 0 || self.slow.hit_frames > 0.0 {
            return false;
        }
        let Some(p) = self.combat.target else { return false };
        let to = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        if to.length_squared() < 1e-6 {
            return false;
        }
        wrap_angle(to.x.atan2(to.z) - self.parry_dir).abs() <= PARRY_ANGLE
    }

    /// Yaw toward the auto-target if it is near (attacks home in on it).
    fn target_yaw(&self, max_dist: f32) -> Option<f32> {
        let p = self.combat.target?;
        let d = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        (d.length() <= max_dist && d.length() > 0.05).then(|| d.x.atan2(d.z))
    }

    /// An enemy attack reached Raiden (`Pl0000` hit check `0x00BE9840`):
    /// parried in the stance's window, else damage and a hit reaction.
    /// `from` = the attacker's position, `damage` in hit points.
    pub fn on_enemy_hit(&mut self, from: Vec3, damage: i32, spec: impl Into<super::damage::HitSpec>) -> (HitResult, Vec<(f32, String)>) {
        let spec = spec.into();
        let level = spec.level;
        let mut sounds = Vec::new();
        // Dead (`0xDA` playing): nothing more lands (*inferred*).
        if matches!(self.act, Act::Zandatsu | Act::Parry { .. }) || self.act.scripted() || self.invincible > 0.0 || self.hp <= 0 {
            return (HitResult::Ignored, sounds);
        }
        let to = Vec3::new(from.x - self.body.pos.x, 0.0, from.z - self.body.pos.z);
        let yaw_to = to.x.atan2(to.z);
        let (f0, f1) = self.player.flags();
        if self.act == Act::Guard && self.guard_frames <= GUARD_FRAMES && f0 & GUARD_WINDOW_FLAG0 != 0 {
            let perfect = f1 & perfect_parry_flag1(self.difficulty) != 0;
            self.set(Act::Parry { perfect });
            self.yaw = yaw_to;
            self.drawn = true;
            self.invincible = HIT_INVINCIBLE;
            // The parry's hit stop (`0x00B7AB80(15, 0.1)` in the hit check).
            self.slow.hit_stop(15.0, 0.1);
            if perfect {
                self.play_id(anim::PARRY_COUNTER, 2.0);
            } else {
                self.parry_side += 1;
                self.play_id(anim::PARRY[self.parry_side % 2], 2.0);
            }
            sounds.push((0.0, "core_se_grd_sword".into()));
            return (if perfect { HitResult::PerfectParry } else { HitResult::Parried }, sounds);
        }
        // The damage handler (`0x00C04430`, `player::damage`): hit points
        // (`vtable +0x30C`), then the reaction from the hit level.
        use super::damage::{self as dmg, HitIn};
        let forced = std::mem::take(&mut self.forced_knockback);
        self.hp = (self.hp - damage).max(if forced { 1 } else { 0 });
        if self.undying && self.hp == 0 {
            self.hp = 1;
            self.lethal_hit = true;
        }
        self.life = self.hp as f32 / MAX_HP as f32;
        sounds.push((0.0, "core_se_dmg_slash".into()));
        // `+0x30`: the attack's direction, from the attacker to Raiden.
        let dir = wrap_angle(yaw_to + std::f32::consts::PI);
        let armor = f0 & (1 << 8) != 0;
        let airborne = self.act.airborne() || (self.act == Act::Damage && matches!(self.damage_action, 0xD1 | 0xD2 | 0xD3 | 0xD5 | 0xD6));
        let mut r = self.damage.react(HitIn { level, dir, damage, f8c: spec.f8c, f90: spec.f90 }, armor, airborne, &mut self.rng);
        if forced {
            // `0x004213B0` → `FUN_00BF54E0(0xC9)`: the knock-back.
            r.action = Some(0xC9);
        }
        debug!("Raiden hit: level {level}, damage {damage}, reaction {:?}", r.action);
        self.rumble = r.rumble;
        if self.hp <= 0 {
            // Out of life: the hit stop (45 frames at 0.1) and death `0xDA`.
            self.slow.hit_stop(dmg::LOW_LIFE_STOP.0, dmg::LOW_LIFE_STOP.1);
            self.leave_blade(&mut sounds);
            self.start_reaction(0xDA, dir);
            return (HitResult::Damaged, sounds);
        }
        // Under 30 % the first time (`0x00B7CC20`, latch `+0x3924`): the
        // same hit stop.
        if self.hp * 10 < MAX_HP * 3 {
            if !self.damage.low_life {
                self.damage.low_life = true;
                self.slow.hit_stop(dmg::LOW_LIFE_STOP.0, dmg::LOW_LIFE_STOP.1);
            }
        } else {
            self.damage.low_life = false;
        }
        if let Some(action) = r.action {
            self.leave_blade(&mut sounds);
            self.start_reaction(action, dir);
        }
        (HitResult::Damaged, sounds)
    }

    /// A hit reaction ends Blade Mode (*inferred*: the exe's Zangeki states
    /// leave on the action change).
    fn leave_blade(&mut self, sounds: &mut Vec<(f32, String)>) {
        if self.act == Act::Blade {
            self.slow.end();
            self.blade = None;
            sounds.push((0.0, "core_se_btl_zangeki_out".into()));
            sounds.push((0.0, "bgm_Zangeki_Exit".into()));
        }
    }

    /// Starts reaction action `action` (behaviours `0x00BF33A0`..): its first
    /// unit, the invincibility it sets, the yaw toward the attacker for the
    /// knock-backs.
    fn start_reaction(&mut self, action: u32, dir: f32) {
        use super::damage as dmg;
        // `+0xB74`: the sheathed variants of the side units.
        let sheathed = !self.drawn;
        self.set(Act::Damage);
        self.damage_action = action;
        self.damage_phase = 0;
        let rel = dmg::relative(dir, self.yaw);
        let face = |c: &mut Self| c.yaw = wrap_angle(dir + std::f32::consts::PI);
        match action {
            0xC5 | 0xC6 => {
                let base = if action == 0xC5 { 0x414 } else { 0x41E };
                self.play_id_fade(dmg::side_unit(base, rel, sheathed), 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xC9 | 0xCA => {
                face(self);
                self.damage_pick = self.rng.range(0, 1) as usize;
                self.play_id_fade(dmg::KNOCK_BACK[self.damage_pick][0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xCB => {
                face(self);
                self.damage_pick = 0;
                self.play_id_fade(dmg::KNOCK_DOWN[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xD0 => {
                self.damage.weight = 0;
                self.damage.weight_timer = 0;
                self.play_id_fade(dmg::STAGGER[0], 0.0);
                self.invincible = 15.0;
            }
            0xD5 => {
                face(self);
                self.play_id_fade(dmg::AIR_DOWN[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
            }
            0xD1 => {
                // `0x00BF4070`: `0x448`, invincible 10, turned to the attack
                // + π, velocity (0, 0.432, 0) a frame (0.54 after a launch,
                // `+0x3BC0`: not tracked here), up vector +Y.
                face(self);
                self.play_id_fade(dmg::KNOCK_FLY[0], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                self.knock_vel = Vec3::new(0.0, dmg::KNOCK_FLY_UP[0], 0.0);
                self.set_up(Vec3::Y);
                self.body.grounded = false;
            }
            0xD3 => {
                // `0x00BF4480`: `0x44B`, invincible 10, velocity (0, −0.3, 0),
                // then −0.05 more a frame.
                self.play_id_fade(dmg::KNOCK_FLY[2], 0.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                self.knock_vel = Vec3::new(0.0, dmg::KNOCK_DOWN_FALL.0, 0.0);
                self.body.grounded = false;
            }
            0xD4 => {
                // `0x00BF4570`: `0x44C` (blend 1/6 s), invincible 2.
                self.play_id_fade(dmg::KNOCK_FLY[3], 10.0);
                self.invincible = 2.0;
            }
            0xD7 => {
                // `0x00BF4A00`: `0x44F` (blend 1/30 s), invincible 10, up +Y.
                self.play_id_fade(dmg::AIR_DOWN_LAND, 2.0);
                self.invincible = dmg::REACTION_INVINCIBLE;
                self.set_up(Vec3::Y);
            }
            0xCC => {
                // `0x00BC1640`: the quick get-up `0x434` (`0x435` sheathed,
                // blend 0.1 s), invincible 15, up +Y; its end → the action.
                let unit = if sheathed { dmg::QUICK_GET_UP[1] } else { dmg::QUICK_GET_UP[0] };
                self.play_id_fade(unit, 6.0);
                self.invincible = 15.0;
                self.set_up(Vec3::Y);
            }
            _ => {
                // 0xDA: death.
                self.damage_action = 0xDA;
                self.play_id_fade(dmg::DEATH, 2.0);
            }
        }
    }

    /// The duel's repel `0xF3` (`0x0041B990`): Sam's blow within the
    /// duel's first 700 frames (`0x004213B0`) does no damage; Raiden turns
    /// to Sam's yaw + π and plays unit `0x19F`, then idles (`+0x388`).
    pub fn duel_repel(&mut self, sam_yaw: f32) {
        self.set(Act::Damage);
        self.damage_action = 0xF3;
        self.damage_phase = 0;
        self.yaw = wrap_angle(sam_yaw + std::f32::consts::PI);
        self.play_id_fade(0x19F, 0.0);
        self.invincible = super::damage::REACTION_INVINCIBLE;
    }

    /// Whether an enemy's grab can take Raiden now (the same states the
    /// hit test ignores).
    pub fn can_be_grabbed(&self) -> bool {
        !(matches!(self.act, Act::Zandatsu | Act::Parry { .. }) || self.act.scripted() || self.invincible > 0.0)
    }

    /// The end of a grab by an enemy (Sam's `0x00419ED0` / `0x0041A0D0` /
    /// `0x0041C230`): the get-up `0xCD` / `0xCE` with life left, else the
    /// death (the exe's `0xDB`; the port's death reaction).
    pub fn end_grab(&mut self, get_up: u32) {
        use super::damage as dmg;
        self.event_rate = 1.0;
        if self.hp <= 0 {
            self.start_reaction(0xDA, self.yaw);
            return;
        }
        self.set(Act::Damage);
        self.damage_action = get_up;
        self.damage_phase = 0;
        let sheathed = usize::from(!self.drawn);
        self.play_id_fade(dmg::GET_UP[(get_up - 0xCD) as usize & 1][sheathed], 2.0);
        self.invincible = dmg::REACTION_INVINCIBLE;
    }

    /// The reaction behaviours' steps: the next unit when one ends, the
    /// get-ups, back to the normal action (`vtable +0x388(0)`) at the end.
    /// Returns true when the reaction is over.
    fn reaction_tick(&mut self) -> bool {
        use super::damage as dmg;
        let sheathed = usize::from(!self.drawn);
        let done = self.player.finished();
        match self.damage_action {
            0xC5 | 0xC6 | 0xCD | 0xCE | 0xF3 => done,
            0xC9..=0xCB => {
                if !done {
                    return false;
                }
                let pick = self.damage_pick;
                match self.damage_phase {
                    0 => {
                        let unit = if self.damage_action == 0xCB { dmg::KNOCK_DOWN[1] } else { dmg::KNOCK_BACK[pick][1] };
                        self.play_id_fade(unit, 2.0);
                        self.damage_phase = 1;
                    }
                    _ => {
                        // Get-up `0xCD` (even pick) / `0xCE` (odd), blend 1/30 s.
                        let up = if self.damage_action == 0xCB { 0 } else { pick & 1 };
                        self.damage_action = 0xCD + up as u32;
                        self.damage_phase = 0;
                        self.play_id_fade(dmg::GET_UP[up][sheathed], 2.0);
                        self.invincible = dmg::REACTION_INVINCIBLE;
                    }
                }
                false
            }
            0xD0 => {
                match self.damage_phase {
                    0 if done => {
                        // `0x444`, blend 0.1333 s, held 300 frames.
                        self.play_id_fade(dmg::STAGGER[1], 8.0);
                        self.damage_hold = dmg::STAGGER_HOLD;
                        self.damage_phase = 1;
                    }
                    1 => {
                        self.damage_hold -= 1.0;
                        if self.damage_hold < 0.0 {
                            self.play_id_fade(dmg::STAGGER[2 + sheathed], 8.0);
                            self.damage_phase = 2;
                        }
                    }
                    2 => return done,
                    _ => {}
                }
                false
            }
            0xD5 => {
                // `0x00BF46D0`: `0x44D`'s end (its first wrap) → `0xD6`; its
                // input `0x00B94400`: the landing (the step `vtable +0x320`)
                // → the quick get-up `0xCC`.
                if self.body.grounded {
                    self.damage.landed();
                    self.start_reaction(0xCC, self.yaw + std::f32::consts::PI);
                } else if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                    self.damage_action = 0xD6;
                    self.play_id_fade(dmg::AIR_DOWN[1], 10.0);
                    self.invincible = dmg::REACTION_INVINCIBLE;
                }
                false
            }
            0xD6 => {
                // `0x00BF4950` (`0x44E`); its input `0x00B94460`: the landing
                // → `0xD7`.
                if self.body.grounded {
                    self.damage.landed();
                    self.start_reaction(0xD7, self.yaw + std::f32::consts::PI);
                }
                false
            }
            0xD7 => {
                // `0x00BF4A00`: `0x44F` to its end (first wrap) → the get-up `0xCD`.
                if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                    let sheathed = usize::from(!self.drawn);
                    self.damage_action = 0xCD;
                    self.damage_phase = 0;
                    self.play_id_fade(dmg::GET_UP[0][sheathed], 2.0);
                    self.invincible = dmg::REACTION_INVINCIBLE;
                }
                false
            }
            0xCC => done,
            0xD1 => {
                // `0x448`'s end → `0xD2` (`0x00BF4280`): the fall `0x449`
                // (blend 1/6 s); the frame's push `+0x2800` (not tracked:
                // zero) would be added to the velocity.
                if done {
                    self.damage_action = 0xD2;
                    self.play_id_fade(dmg::KNOCK_FLY[1], 10.0);
                }
                false
            }
            0xD2 | 0xD3 => {
                // `0xD3` lowers its velocity by 0.05 a frame. Their inputs
                // (`0x00B94320` / `0x00B94380`) end them on landing (the
                // step `vtable +0x320`): `0xD2` → the quick get-up `0xCC`,
                // `0xD3` → `0xD4`.
                if self.damage_action == 0xD3 {
                    self.knock_vel.y += dmg::KNOCK_DOWN_FALL.1;
                }
                if self.body.grounded {
                    self.knock_vel = Vec3::ZERO;
                    self.damage.landed();
                    let next = if self.damage_action == 0xD3 { 0xD4 } else { 0xCC };
                    self.start_reaction(next, self.yaw + std::f32::consts::PI);
                }
                false
            }
            0xD4 => {
                // `0x44C` to its end (a looping unit: its first wrap, as the
                // exe's motion-end test `0x00A92F90`), 15 frames, then the
                // get-up `0xCD`.
                let wrapped = self.player.cur.as_ref().is_some_and(|t| t.loops > 0);
                match self.damage_phase {
                    0 if done || wrapped => {
                        self.damage_phase = 1;
                        self.damage_hold = dmg::KNOCK_LAND_WAIT;
                    }
                    1 => {
                        self.damage_hold -= 1.0;
                        if self.damage_hold < 0.0 {
                            let sheathed = usize::from(!self.drawn);
                            self.damage_action = 0xCD;
                            self.damage_phase = 0;
                            self.play_id_fade(dmg::GET_UP[0][sheathed], 2.0);
                            self.invincible = dmg::REACTION_INVINCIBLE;
                        }
                    }
                    _ => {}
                }
                false
            }
            _ => false,
        }
    }

    /// Zandatsu (`ZangekiDatsu*`, enter `0x00BCD390`): from Blade Mode, the
    /// grab-and-crush motion; the world nearly stops (`Pl0000_startSlow(180,
    /// 1, 0.01)`); life and energy refill at the crush.
    fn enter_zandatsu(&mut self, at: Vec3, out: &mut TickOut) {
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.blade = None;
        self.set(Act::Zandatsu);
        self.zandatsu_done = false;
        let d = Vec3::new(at.x - self.body.pos.x, 0.0, at.z - self.body.pos.z);
        if d.length() > 0.05 {
            self.yaw = d.x.atan2(d.z);
        }
        // `0x00BE6620`: on the ground with the spine at most 1.8 m above
        // the feet (`DAT_0163D2C8`) the short Zandatsu (state 0x33), else the
        // jump (0x32, `8550`).
        let h = at.y - self.body.pos.y;
        if self.body.grounded && h <= ZANDATSU_SHORT_HEIGHT {
            // `0x00BB2F50`: the "Datsu_Blend" node over `0x509` / `0x508`
            // / `0x507` by the height (0 below 0.6 m, ×1.25 up to 1.6 m,
            // else 2), or above 1.6 m in three of five the `0x525` grab.
            let p = if h < 0.6 {
                0.0
            } else if h <= 1.6 {
                h * 1.25
            } else {
                2.0
            };
            let r = self.rng.range(0, 0x7FFF) as f32 / 32767.0;
            self.zandatsu_short = true;
            if p <= 1.6 || r <= 0.4 {
                // The node's children sit at 0 (`0x509`), 1 (`0x508`) and 2
                // (`0x507`), the parameter `p` (`0x00A947E0`): played as the
                // 1-D node around `0x508` with the others at ∓60.
                self.play_id_fade(0x508, 10.0);
                if let (Some(left), Some(right)) = (self.unit_track(0x509), self.unit_track(0x507)) {
                    self.player.lean = Some(super::motion::Lean { left, right, param: (p - 1.0) * super::motion::LEAN_RANGE });
                }
            } else {
                self.play_id_fade(0x525, 10.0);
            }
        } else {
            self.zandatsu_short = false;
            self.play_id(anim::ZANDATSU, 2.0);
        }
        self.slow.start(180.0, 1.0, 0.01, false, 0.1);
        out.sounds.push((0.0, "core_se_btl_char_datsu_in".into()));
        out.sounds.push((0.0, "bgm_Datsu_Enter".into()));
    }

    /// A round deflected in the ninja run (`0x00BC4200`): `+0x2BFC` = 30,
    /// `+0x2BB4` = 1; the run draws the blade (`0x00C104B0`: `+0xB74` = 0
    /// while the deflect window is open in the Dash state).
    pub fn ninja_deflect(&mut self) {
        self.deflect_hit = DEFLECT_FRAMES;
        self.deflect_now = true;
        if self.act == Act::NinjaRun {
            self.drawn = true;
        }
    }

    /// The ninja run's sheathe (`0x00BA9BF0`; `entering` = called from the
    /// run's enter, its argument 1). Outside the prologue `0x482` on layer
    /// 3 (no blend); in the prologue `0x483` blended in over 5 frames, the
    /// hip layer `0x4D` on layer 5 (from the base motion's frame + 1, from 0
    /// when entering) and the sheath relinked to the left hand `0x701`;
    /// `0x146` on layer 2 in both. Context `+0x78` (`dash_sheathing`) is
    /// set while it plays.
    /// DEVIATION: outside the prologue the exe also loops `0x487` `4500` on
    /// layer 4; how layer 4 combines with the sheathe on layer 3 (same
    /// bones) was not traced, so it is not played.
    fn start_dash_sheathe(&mut self, entering: bool) {
        let main = if self.prologue { anim::SHEATHE_PROLOGUE } else { anim::SHEATHE };
        let Some(t) = self.unit_track(main) else {
            self.drawn = false;
            return;
        };
        self.player.play_overlay(t, if self.prologue { 5.0 } else { 0.0 });
        self.player.overlay_layer = 3;
        self.dash_sheathing = true;
        if self.prologue {
            let start = if entering { 0.0 } else { self.player.frame() + 1.0 };
            if let Some(mut h) = self.unit_track(anim::DASH_HIPS[0]) {
                h.frame = start.min(h.last_frame());
                self.player.play_aux(5, h, 0.0);
            }
            self.sheath_in_hand = true;
        }
        if let Some(h) = self.unit_track(anim::DASH_HELPER) {
            self.player.play_aux(2, h, 0.0);
        }
    }

    /// The sheathe's end (`0x00BAB570` / `0x00BDD4E0` when `0x482` / `0x483`
    /// ended, the run's / Idle's exits): `+0xB74` = 1, context `+0x78` = 0,
    /// layers 2..5 off, the prologue's sheath back on the hip (`0x711`).
    fn finish_sheathe(&mut self) {
        self.drawn = false;
        self.dash_sheathing = false;
        self.sheath_in_hand = false;
        self.player.fade_aux(2, 0.0);
        self.player.fade_aux(5, 6.0);
    }

    /// The ninja run's hip layer 5 for a slash (`0x00BA9A40`): `0x4F` during
    /// the gear-up (`0x3D` / `0x3E`), else `0x4D` below `GearMax`, `0x4E` at
    /// it; from the base motion's frame + 1, no blend.
    fn play_dash_hips(&mut self) {
        let name = self.player.name().to_string();
        let gearing_up = anim::NINJA_GEAR_UP.iter().any(|&u| self.lib.map.get(u).is_some_and(|m| m.motion == name));
        let unit = if gearing_up { anim::DASH_HIPS[2] } else if self.gear < 3 { anim::DASH_HIPS[0] } else { anim::DASH_HIPS[1] };
        let start = self.player.frame() + 1.0;
        if let Some(mut h) = self.unit_track(unit) {
            h.frame = start.min(h.last_frame());
            self.player.play_aux(5, h, 0.0);
        }
    }

    /// Ground action from the input, if any (the transitions shared by the
    /// ground states).
    fn ground_choice(&self, pad: &PadState) -> Option<Act> {
        // Blade Mode while the binding is held (LT / Shift).
        if self.blade_wanted && self.body.grounded {
            return Some(Act::Blade);
        }
        if self.jump_buffer > 0 {
            return Some(Act::Jump { ninja: self.moving(pad) && pad.held(action::NINJA_RUN) });
        }
        if self.duel && (self.light_buffer > 0 || self.strong_buffer > 0) {
            // `0x00C070A0` under `DAT_01BEA090 & 0x10`: a strong or light
            // press is `0x7B` (the parry is tested before the chooser).
            if self.light_buffer > 0 && self.parry_wanted(pad) {
                return Some(Act::Guard);
            }
            return Some(Act::Attack { chain: Chain::Duel, step: 0 });
        }
        if let Some(unit) = self.skill_attack(self.light_buffer > 0, self.strong_buffer > 0) {
            return Some(Act::Attack { chain: Chain::Skill, step: unit as usize });
        }
        if self.light_buffer > 0 {
            if self.parry_wanted(pad) {
                return Some(Act::Guard);
            }
            return Some(Act::Attack { chain: Chain::Light, step: 0 });
        }
        if self.strong_buffer > 0 {
            return Some(Act::Attack { chain: Chain::Strong, step: 0 });
        }
        if self.moving(pad) {
            if pad.held(action::NINJA_RUN) {
                return Some(Act::NinjaRun);
            }
            return Some(if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD { Act::Run } else { Act::Walk });
        }
        None
    }

    /// The handlers request the run (action 3) past 900 only without
    /// `DAT_01BEA090` bits 24 / 0x10 (0x10: Sam's duel; bit 24 not traced
    /// here), else the walk (`0x00C0EB60`, `0x00C0AD40`).
    fn run_allowed(&self) -> bool {
        !self.duel
    }

    /// Picks the attack an `Act::Attack` request stands for (`player::combo`):
    /// (action, map unit, blend frames). `step` carries the unit of a
    /// special.
    fn resolve_attack(&mut self, chain: Chain, step: u32) -> (Chain, u32, f32) {
        use super::combo::{pick_next, strong_map, strong_next, NODES, ROOTS, RUSH};
        match chain {
            Chain::Light | Chain::Link => {
                // `0x00C059E0`.
                let node = match self.combo_node {
                    None => ROOTS[self.rng.range(0, 2) as usize],
                    Some(cur) => match pick_next(cur, &mut self.rng) {
                        Some((next, branch)) => {
                            if let Some(link) = NODES[cur].link[branch] {
                                self.combo_pending = Some(next);
                                return (Chain::Link, link, 0.0);
                            }
                            next
                        }
                        None => ROOTS[self.rng.range(0, 2) as usize],
                    },
                };
                self.combo_node = Some(node);
                self.strong_state = -1;
                // The directional attack `0x61` replaces the node's request
                // when the target lies ≥ 50° off the facing and the stick
                // points to the side or behind (`0x00C059E0`).
                if let Some(side) = self.directional_side() {
                    self.dir_side = side;
                    let unit = super::combo::DIRECTIONAL[side][self.dir_alt & 1][0];
                    self.dir_alt += 1;
                    // Blend `DAT_0163CF70` (1/30 s).
                    return (Chain::Directional, unit, 2.0);
                }
                // Blend `DAT_0163D214` (1/6 s).
                (Chain::Light, NODES[node].map, 10.0)
            }
            Chain::Directional | Chain::Skill => (chain, step, 2.0),
            Chain::Duel => {
                // `0x00B9BFD0` step 0: `0x467` in the prologue (`DAT_01BEA090`
                // bit 31), else `0x474` / `0x475` every second (`+0x2628`);
                // blend `DAT_0163D214` (1/6 s).
                self.duel_count += 1;
                let unit = if self.prologue {
                    0x467
                } else if self.duel_count == 2 {
                    self.duel_count = 0;
                    0x475
                } else {
                    0x474
                };
                self.combo_node = None;
                self.strong_state = -1;
                (Chain::Duel, unit, 10.0)
            }
            Chain::Strong => {
                let s = strong_next(self.strong_state, self.strong_x_link, self.strong_x_first);
                self.strong_state = s;
                self.combo_node = None;
                (Chain::Strong, strong_map(s), 6.0)
            }
            Chain::Rush => {
                self.rush = (0, 0.0, 0.0, 0);
                self.strong_state = 9;
                (Chain::Rush, RUSH[0], 6.0)
            }
            Chain::Special => (Chain::Special, step, 4.0),
        }
    }

    /// Starts an attack's unit (the behaviours' state 0): blade drawn,
    /// buffers consumed, facing the target / stick.
    fn begin_attack(&mut self, chain: Chain, unit: u32, fade: f32, pad: &PadState, cam_yaw: f32) {
        self.act = Act::Attack { chain, step: unit as usize };
        self.drawn = true;
        self.light_buffer = 0;
        self.strong_buffer = 0;
        // Attacks start facing the target (`vtable +0x308(1, .., π)`, a
        // snap) when one is near, else the stick direction.
        let stick = Self::stick_dir(pad, cam_yaw).filter(|_| self.moving(pad));
        if chain == Chain::Directional {
            // `0x00B9A3D0` state 0: `0x00B7B270(1, 0.01°, 15°, offset)`, the
            // target kept behind / at the side.
            if let Some(t) = self.target_yaw(f32::MAX) {
                let goal = wrap_angle(t + super::combo::DIRECTIONAL_OFFSET[self.dir_side]);
                self.yaw = turn_toward(self.yaw, goal, 1.0, 0.261_799, 0.0);
            }
        } else {
            match (stick, self.target_yaw(6.0)) {
                (Some(d), Some(t)) if wrap_angle(d.x.atan2(d.z) - t).abs() < std::f32::consts::FRAC_PI_3 => self.yaw = t,
                (Some(d), _) => self.yaw = d.x.atan2(d.z),
                (None, Some(t)) => self.yaw = t,
                _ => {}
            }
        }
        if let Some(u) = self.lib.map.get(unit).cloned() {
            self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror);
        } else {
            warn!("attack unit {unit:#x} missing");
        }
    }

    /// The attack handlers' transitions (`0x00C088E0` light, `0x00C08B10`
    /// link, `0x00C0FFA0` + `0x00C08CA0` strong): the next attack, if any.
    fn attack_transition(&mut self, chain: Chain, w1: bool, w25: bool, x: bool, y: bool) -> Option<Act> {
        use super::combo::{strong_step, StrongStep, SPECIAL_X, SPECIAL_Y};
        match chain {
            Chain::Light | Chain::Link => {
                if w1 && x {
                    return Some(Act::Attack { chain: Chain::Light, step: 0 });
                }
                if w1 && y {
                    self.strong_state = -1;
                    self.strong_x_link = false;
                    self.strong_x_first = false;
                    return Some(Act::Attack { chain: Chain::Strong, step: 0 });
                }
                (chain == Chain::Light && w25 && x).then_some(Act::Attack { chain: Chain::Special, step: SPECIAL_X as usize })
            }
            Chain::Strong => {
                if self.strong_x_link && w1 && x {
                    self.combo_node = None;
                    return Some(Act::Attack { chain: Chain::Light, step: 0 });
                }
                match strong_step(self.strong_state, w25, w1, x, y)? {
                    StrongStep::Next { x_link, x_first } => {
                        self.strong_x_link = x_link;
                        self.strong_x_first = x_first;
                        Some(Act::Attack { chain: Chain::Strong, step: 0 })
                    }
                    StrongStep::Rush => Some(Act::Attack { chain: Chain::Rush, step: 0 }),
                    StrongStep::Special => Some(Act::Attack { chain: Chain::Special, step: SPECIAL_Y as usize }),
                }
            }
            // The follow-ups of `0x61` (its state 2) and the skill attacks'
            // inputs were not traced: they run to their end.
            // `0x00C0AD40` (input `0x7B`): the chooser on every frame, so a
            // press starts the next `0x7B` at once.
            Chain::Duel => (x || y).then_some(Act::Attack { chain: Chain::Duel, step: 0 }),
            Chain::Rush | Chain::Special | Chain::Directional | Chain::Skill => None,
        }
    }

    /// `0x00C059E0`'s directional test: the target alive and at least 50°
    /// off the facing, the stick's yaw relative to the facing in a side or
    /// back sector.
    fn directional_side(&self) -> Option<usize> {
        let p = self.combat.target?;
        let to = Vec3::new(p.x - self.body.pos.x, 0.0, p.z - self.body.pos.z);
        if to.length_squared() < 1e-6 {
            return None;
        }
        let off = wrap_angle(to.x.atan2(to.z) - self.yaw);
        if off * off < super::combo::DIRECTIONAL_MIN_ANGLE2 {
            return None;
        }
        let stick = self.last_stick_yaw?;
        super::combo::directional_side(wrap_angle(stick - self.yaw))
    }

    /// The skill attack the chooser (`0x00C070A0`) takes before the light /
    /// strong ones: a forward double tap / a reverse tap with X or Y, the
    /// light button held 25 frames. Each needs its skill.
    fn skill_attack(&self, light: bool, strong: bool) -> Option<u32> {
        use super::combo::*;
        let has = |m: u32| self.skills & m != 0;
        if strong {
            if self.stick_cmd.forward > 0 && has(skill::DASH_STRONG) {
                return Some(DASH_STRONG_UNIT);
            }
            if self.stick_cmd.reverse > 0 && has(skill::BACK_STRONG) {
                return Some(BACK_STRONG_UNIT);
            }
        }
        if light {
            if self.light_held > HOLD_FRAMES && has(skill::HOLD_LIGHT) {
                return Some(HOLD_LIGHT_UNIT);
            }
            if self.stick_cmd.forward > 0 && has(skill::DASH_LIGHT) {
                return Some(DASH_LIGHT_UNIT);
            }
            if self.stick_cmd.reverse > 0 && has(skill::BACK_LIGHT) {
                return Some(BACK_LIGHT_UNIT);
            }
        }
        None
    }

    /// Enters `act` and starts its motion.
    fn enter(&mut self, act: Act, pad: &PadState, cam_yaw: f32) {
        let prev = self.act;
        // `+0x507C` = 0 in Landing's enter (`0x00BABD30`) and the free-run
        // state's (`0x00BAAAD0`).
        if act == Act::Land || (act.freerun() && !prev.freerun()) {
            self.wall_popped = false;
        }
        // `0x00BAC460`: leaving the long cliff flips its unit pair.
        if prev == (Act::Cliff { long: true }) {
            self.cliff.long_pair = !self.cliff.long_pair;
        }
        if matches!(act, Act::Idle | Act::Walk | Act::Run | Act::Land | Act::Jump { ninja: false }) {
            self.reset_air_attacks();
        }
        // *Inferred*: a new action clears the hit flag `+0x27C0` (cleared by
        // `0x00AA2060` / `0x00BF2740`, not traced).
        self.attack_hit = false;
        if !matches!(act, Act::Attack { .. }) {
            // DEVIATION (inferred): a string ends when Raiden leaves the
            // attacks (the exe clears `+0x2644` / `+0x263C` in the attack
            // chooser `0x00C070A0`; the idle reset was not traced).
            self.combo_node = None;
            self.strong_state = -1;
            self.strong_x_link = false;
            self.strong_x_first = false;
        }
        if !matches!(act, Act::NinjaRun | Act::NinjaStop) && !(act == Act::Idle && self.dash_sheathing) {
            // The ninja run's layers belong to its state: its exit
            // (`0x00BAA250`) stops layers 2..5, and a sheathe still playing
            // ends at once (`+0x78` → `+0xB74` = 1). Into Idle the sheathe
            // goes on: Idle ends it when it has played (`0x00BAB570`).
            if self.dash_sheathing {
                self.finish_sheathe();
            }
            self.player.overlay = None;
            self.player.fade_all_aux(0.0);
            self.dash_slashing = false;
            self.sheath_in_hand = false;
            self.deflecting = false;
        }
        if act != Act::Blade && self.blade.take().is_some() {
            // Left Blade Mode without its exit (a fall): stop the slow.
            self.slow.end();
        }
        self.set(act);
        match act {
            Act::Idle => {
                // `IdleStatePl0010_enter` (`0x00BAB440`): context `+0x40` = 2;
                // the gear-up's EST 8 stops (`0x00A8C9B0(0, 8, 0.2, 0)`).
                self.fx_stops.push(FxStop { est: 8, fade: 0.2, delay: 0.0 });
                self.gear = 2;
                self.moving_ctx = false;
                // Out of a ninja-run stop Idle plays unit 5 `0200` whatever
                // the blade (`0x00BAB570`: `FUN_00AA9280(5)` when the stops
                // `8`..`11` end); else 5 drawn / 4 sheathed (`0x00BAB440`).
                let id = if self.drawn || prev == Act::NinjaStop { anim::IDLE_DRAWN } else { anim::IDLE };
                self.play_id(id, 5.0);
            }
            Act::Walk => {
                // `Pl0000` action 2 (`0x00BBEF10` step 0): the start, `0x1C`
                // drawn / `0x1D` sheathed, over 10 frames.
                self.moving_ctx = false;
                let id = if self.drawn { anim::WALK_START_DRAWN } else { anim::WALK_START };
                self.play_id_fade(id, MOVE_START_BLEND);
            }
            Act::Run => {
                // `RunStatePl0010_enter` (`0x00BB0D60`): context `+0x40` = 2;
                // the gear-up's EST 8 stops (`0x00A8C9B0(0, 8, 0.5, 0)`).
                self.fx_stops.push(FxStop { est: 8, fade: 0.5, delay: 0.0 });
                self.gear = 2;
                self.moving_ctx = true;
                let id = match prev {
                    Act::NinjaRun | Act::NinjaStop | Act::Land | Act::Vault => {
                        if self.drawn {
                            anim::RUN_LOOP_DRAWN
                        } else {
                            anim::RUN_LOOP
                        }
                    }
                    _ => {
                        // `Pl0000` action 3 (`0x00BD9660` step 0): `0x11`
                        // drawn / `0x12` sheathed over 10 frames.
                        let id = if self.drawn { anim::RUN_START_DRAWN } else { anim::RUN_START };
                        self.play_id_fade(id, MOVE_START_BLEND);
                        return;
                    }
                };
                self.play_id(id, 5.0);
            }
            Act::Stop => {
                // Step 4 of the walk / run actions: the stop by the blade and
                // the foot phase (`0x00B8AFD0`; *inferred* reading: the pair
                // member whose first pose has the same foot ahead).
                let (pair, fade) = match (prev, self.drawn) {
                    (Act::Walk, false) => (anim::WALK_STOPS, MOVE_START_BLEND),
                    (Act::Walk, true) => (anim::WALK_STOPS_DRAWN, MOVE_START_BLEND),
                    (_, false) => (anim::RUN_STOPS, 5.0),
                    (_, true) => (anim::RUN_STOPS_DRAWN, 5.0),
                };
                let id = self.by_foot_phase(pair);
                self.play_id_fade(id, fade);
            }
            Act::NinjaRun => {
                // `DashStatePl0010_enter` (`0x00BC9C70`): the blade sheathes;
                // out of a landing / vault (the map units it lists) or moving
                // (context `+0x34`) the gear's loop starts at once with a
                // 5-frame blend (`FUN_00BA9ED0(.., 5)`), from a standstill
                // the start motion `0x36` with EST 9 (the kick-off: sparks and
                // the ground dust call `0x7101`).
                // Drawn, the sheathe (`0x00BA9BF0` with 1); the blade goes
                // in when it ends. `DashStatePl0010` slot 8 (`0x00B90D00`)
                // clears the post-slash timer `+0x90`.
                self.dash_sheathe_timer = -1.0;
                self.dash_slashing = false;
                if self.drawn && !self.dash_sheathing {
                    self.start_dash_sheathe(true);
                }
                self.dash_release = 0.0;
                self.gear_time = 0.0;
                self.gear_wait = 0.0;
                self.lean = 0.0;
                let landing = matches!(prev, Act::Land | Act::Vault);
                if landing || self.moving_ctx || matches!(prev, Act::Jump { .. } | Act::Fall { .. } | Act::NinjaStop) {
                    self.play_dash_loop(5.0);
                } else {
                    self.dash_loop = false;
                    self.play_id(anim::NINJA_START, 3.0);
                    self.fx.push(FxEvent { est: 9, at: FxAt::Root });
                }
            }
            Act::NinjaStop => {
                // The run's exit to Idle (`0x00BAA250`): layers 5..2 stop,
                // the prologue's sheath goes back on the hip, and drawn, the
                // sheathe starts (`0x00BA9BF0` with 0) and runs on in Idle.
                if !self.dash_sheathing {
                    self.player.overlay = None;
                    self.player.fade_all_aux(0.0);
                    self.sheath_in_hand = false;
                    self.dash_slashing = false;
                    if self.drawn {
                        self.start_dash_sheathe(false);
                    }
                }
                // Idle after a ninja run (`0x00BAB310`): `GearMax` slides to a
                // stop (`6014` / `6015` with the dust EST `0x20` / `0x21`),
                // `GearMin` stops short (`603C` / `603D`), on the foot phase.
                if self.gear >= 3 {
                    let id = self.by_foot_phase(anim::NINJA_STOP_MAX);
                    self.play_id(id, 0.0);
                    self.fx.push(FxEvent { est: if id == anim::NINJA_STOP_MAX[0] { 0x20 } else { 0x21 }, at: FxAt::Root });
                } else {
                    let id = self.by_foot_phase(anim::NINJA_STOP_MIN);
                    self.play_id(id, 0.0);
                }
                self.gear = 2;
            }
            Act::Jump { ninja: false } => {
                // `Pl0000` action 4 (`0x00BBF670` step 0): the take-off
                // `0x5C` over 2 frames; the blade goes into the sheath
                // (`+0xB74` = 1), layers 2..8 fade, the prologue's sheath
                // back on the hip.
                self.moving_ctx = true;
                self.jump_buffer = 0;
                self.drawn = false;
                self.sheath_in_hand = false;
                self.player.overlay = None;
                self.player.fade_all_aux(1.0);
                self.air = ActionAir { step: 1, vel: Vec3::new(0.0, self.air.vel.y.min(0.0), 0.0), rising: true, off_ground: self.air.off_ground, ..Default::default() };
                self.play_id_fade(anim::JUMP, 2.0);
                self.air_vel = Vec3::ZERO;
                self.fall_from = self.body.pos.y;
            }
            Act::Jump { ninja } => {
                self.moving_ctx = true;
                self.jump_buffer = 0;
                // Init `0x00BAB8B0`: the start height, everything cleared;
                // enter `0x00BAB960`: the take-off `0x5C`, or `0x5B` with
                // the stick past `kLowerLimitOfWalk` and the ninja run held,
                // phase 1. The take-off has no vertical root motion: Raiden
                // stays on the ground until the air motion (`0031`) lifts
                // him by its root translation.
                self.jump = JumpWork { phase: 1, start_y: self.body.pos.y, prev_y: self.body.pos.y, ..Default::default() };
                self.play_id(if ninja { anim::NINJA_JUMP } else { anim::JUMP }, 2.0);
                self.air_vel = Vec3::ZERO;
                self.fall_from = self.body.pos.y;
            }
            Act::AirAttack { action: 0x5B } => {
                // `0x00B99330` step 0: the string's next unit (the string
                // ends after the fifth), 0.1 s blend, vertical velocity 0.03,
                // lift 0.06, flag bit 1, the air time −1.
                let i = self.air_attack.light_next.min(4);
                if self.air_attack.light_next > 4 {
                    self.air_attack.light_next = 0;
                    self.air_attack.light_done = true;
                }
                if i == 4 {
                    self.air_attack.light_done = true;
                }
                self.air_attack.light_next = i + 1;
                self.play_id_fade(AIR_LIGHT_UNITS[i as usize], 6.0);
                self.air.vel.y = AIR_LIGHT_RISE;
                self.air_attack.lift = AIR_LIGHT_LIFT;
                self.air_attack.flags |= 2;
                self.air.air_time = -1.0;
                self.drawn = true;
            }
            Act::AirAttack { action: 0x5D } => {
                // `0x00B99960` step 0: facing the target, `2420` (10
                // frames), vertical velocity 0.2, the homing's vertical part
                // 0, the light string's index + 1 (0 past 5), flag bit 3.
                if let Some(t) = self.combat.target {
                    let d = t - self.body.pos;
                    self.yaw = d.x.atan2(d.z);
                }
                self.play_id_fade(AIR_DIVE_UNITS[0], 10.0);
                self.air.vel.y = 0.2;
                self.homing.y = 0.0;
                self.air_attack.light_next += 1;
                if self.air_attack.light_next > 5 {
                    self.air_attack.light_next = 0;
                }
                self.air_attack.flags |= 8;
                self.air_attack.step = 1;
                self.drawn = true;
            }
            Act::AirAttack { .. } => {
                // `0x00B99680` step 0: `2410` (0.1 s), vertical velocity
                // 0.15, flag bit 2.
                self.play_id_fade(AIR_STRONG_UNIT, 6.0);
                self.air.vel.y = AIR_STRONG_RISE;
                self.air_attack.flags |= 4;
                self.drawn = true;
            }
            Act::Fall { ninja: false } => {
                // `Pl0000` action `0xB` (`0x00BC03D0` step 0): `0x75` `0032`
                // over 12 frames (`DAT_0163B7D4` 0.2 s).
                if !prev.airborne() {
                    self.fall_from = self.body.pos.y;
                }
                self.air.step = 1;
                self.air.rising = false;
                self.play_id_fade(anim::FALL, 12.0);
            }
            Act::Fall { ninja } => {
                // `FreeFallStatePl0010_enter` sets context `+0x34`.
                self.moving_ctx = true;
                if !prev.airborne() {
                    self.air_vel = self.ground_vel;
                    self.fall_from = self.body.pos.y;
                }
                let _ = ninja;
                // `FreeFallStatePl0010_enter` (`0x00BAA6C0`): `0x75` `0032`,
                // with the stick and the ninja-run button `0x73` `6022`,
                // blended over 7 frames (`DAT_016A2400` 0.1167 s); a motion
                // whose `cancelToFreeFall` is 0 plays on and the fall's unit
                // follows when it ends (`0x00BAA8A0`, also at once out of a
                // ninja-run blend node).
                let id = if self.moving(pad) && pad.held(action::NINJA_RUN) { anim::NINJA_FALL } else { anim::FALL };
                let cur = self.player.name().to_string();
                let keep = self.lib.map.units.values().any(|u| u.motion == cur && !u.cancel_to_free_fall) && self.player.lean.is_none();
                if keep {
                    self.fall_pending = Some(id);
                } else {
                    self.fall_pending = None;
                    self.play_id_fade(id, FALL_BLEND);
                }
            }
            Act::Land if matches!(prev, Act::Jump { ninja: false } | Act::Fall { ninja: false } | Act::AirAttack { .. }) => {
                // `Pl0000` action `0xC` (`0x00BC0630` step 0): the unit by
                // the landing speed / the stick / the blade, EST 15, the
                // velocity cleared.
                let speed = self.air.land_speed;
                let mut id = 0x67;
                self.air.land_run = false;
                if speed <= LAND_LONG_SPEED {
                    id = 0x6D;
                }
                if pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD {
                    id = 0x66;
                    self.air.land_run = true;
                }
                if speed <= LAND_HARD_SPEED {
                    id = 0x6F;
                }
                if self.drawn {
                    id = match id {
                        0x67 => 0x77,
                        0x6D => 0x78,
                        0x66 => 0x79,
                        _ => 0x7A,
                    };
                }
                self.air.action_land = true;
                self.air.vel = Vec3::ZERO;
                self.play_id_fade(id, 3.0);
                self.land_unit = Some(id);
                self.fx.push(FxEvent { est: 15, at: FxAt::Root });
            }
            Act::Land => {
                self.air.action_land = false;
                // `LandingStatePl0010_enter` (`0x00BABD30`): `0x67` `0033`;
                // stick and ninja-run button → `0x64` `6023`, else out of the
                // ninja air units (`0x73` / `0x5E`) `0x65` `0034`; a drop of
                // more than 1.5 m below the last ground → `0x6E` `6024`; out
                // of the parkour units: LowOverJump `0xA6`, `0x33` / `0x34`,
                // `0xA0` / `0xA1`, MiddleOverJump's `0xAB` / `0xAC` → `0x64`,
                // `0xC7` / `0x74` → `0x70`, `0xB0` → `0x6A`, `0xA2` → `0x6C`.
                // The hard landing with a wall within 3.5 m ahead (record 12)
                // → `0x6F` `0035`, without the stick → `0x65`. A unit whose
                // `cancelToLanding` is 0 keeps playing; `0x64` without the
                // stick and the button, or with the ledge edge within the
                // radius → `0x6D`; the ledge edge within 3.5 m also gives
                // `0x6F`; out of the long cliff `0x69`. Not ported: the other
                // previous states' cases (`0x2F` / `0x10` → `0x64`, `0xD` →
                // `0x6E`: their states are not), the context flag `+0x30` →
                // `0x6B`.
                let run_held = self.moving(pad) && pad.held(action::NINJA_RUN);
                let cur = self.player.name().to_string();
                let unit_of = |c: &Self, ids: &[u32]| ids.iter().any(|&u| c.lib.map.get(u).is_some_and(|m| m.motion == cur));
                let mut id = anim::LAND;
                if run_held {
                    id = anim::NINJA_LAND;
                } else if unit_of(self, &[0x73, 0x5E]) {
                    id = anim::LAND_HIGH;
                }
                // Out of the long cliff (state 0x14) `0x69`.
                if prev == (Act::Cliff { long: true }) {
                    id = 0x69;
                }
                if self.ground_drop < HARD_LANDING_DROP {
                    id = anim::LAND_HARD;
                }
                if prev == Act::Vault {
                    // (The map's motions are shared by several units: the
                    // over jump's own unit decides.)
                    id = match self.vault.unit {
                        anim::LOW_OVER_JUMP | anim::MIDDLE_JUMP_DOWN | anim::MIDDLE_JUMP_ONTO => anim::NINJA_LAND,
                        anim::MIDDLE_JUMP_RUN => 0x6A,
                        _ => id,
                    };
                } else if unit_of(self, &[0x33, 0x34, 0xA0, 0xA1]) {
                    id = anim::NINJA_LAND;
                } else if unit_of(self, &[0xC7, 0x74]) {
                    id = 0x70;
                } else if unit_of(self, &[0xA2]) {
                    id = 0x6C;
                }
                if id == anim::LAND_HARD {
                    let w = &self.analysis.wall;
                    if w.valid && w.dist <= 3.5 {
                        id = 0x6F;
                    }
                    // The ledge edge within 3.5 m too (`+0x4254` / `+0x4250`).
                    if self.analysis.edge.is_some_and(|d| d <= 3.5) {
                        id = 0x6F;
                    }
                    if !self.moving(pad) {
                        id = anim::LAND_HIGH;
                    }
                }
                let keep = self.lib.map.units.values().any(|u| u.motion == cur && !u.cancel_to_landing);
                if !keep {
                    if id == anim::NINJA_LAND && (!run_held || self.analysis.edge.is_some_and(|d| d <= freerun::RADIUS)) {
                        id = 0x6D;
                    }
                    self.play_id(id, 2.0);
                    // At the ledge edge (within the radius): the landing
                    // does not move Raiden on.
                    if self.analysis.edge.is_some_and(|d| d <= freerun::RADIUS) {
                        self.root_off = true;
                    }
                }
                // The landing's dust by its unit (`FUN_00AA92C0`): `0x67` →
                // 15, `0x6F` → 5, `0x6D` / `0x6B` → 6, `0x6E` → 8 (9 with the
                // stick and the button), the others 7.
                if !keep {
                    let est = match id {
                        anim::LAND => 15,
                        0x6F => 5,
                        0x6D | 0x6B => 6,
                        anim::LAND_HARD => if run_held { 9 } else { 8 },
                        _ => 7,
                    };
                    self.fx.push(FxEvent { est, at: FxAt::Root });
                }
                self.land_unit = if keep { None } else { Some(id) };
            }
            Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap => {}
            Act::Attack { chain, step } => {
                let (chain, unit, fade) = self.resolve_attack(chain, step as u32);
                self.begin_attack(chain, unit, fade, pad, cam_yaw);
            }
            Act::Guard => {
                self.drawn = true;
                self.light_buffer = 0;
                self.strong_buffer = 0;
                self.guard_frames = 0.0;
                self.parry_buffer = 0;
                // The stance (`0x00B96BD0` state 0): with the stick pushed, a
                // snap to the parry direction (`vtable +0x308(1, 0.1°, π)`).
                if self.moving(pad) {
                    self.yaw = self.parry_dir;
                }
                self.play_id_fade(anim::GUARD, 0.0);
            }
            Act::QuickTurn => {
                // `0x00BB0C10`: `0x48` by the foot phase, else `0x49`.
                let id = self.by_foot_phase(QUICK_TURN_UNITS);
                self.play_id(id, 3.0);
            }
            Act::Blade | Act::Parry { .. } | Act::Damage | Act::Zandatsu | Act::Event | Act::MissileRun | Act::TowerRun => {}
        }
    }

    /// Hands Raiden to a scripted event (`Act::Event` / `Act::MissileRun`):
    /// Blade Mode and slows end, the blade is drawn.
    pub fn start_scripted(&mut self, act: Act) -> Vec<(f32, String)> {
        let mut sounds = Vec::new();
        if self.blade.take().is_some() {
            sounds.push((0.0, "core_se_btl_zangeki_out".into()));
        }
        if self.slow.end() {
            sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.light_buffer = 0;
        self.strong_buffer = 0;
        self.jump_buffer = 0;
        self.hit_stop = 0.0;
        self.event_rate = 1.0;
        self.drawn = act == Act::Event;
        self.set(act);
        sounds
    }

    /// Plays a motion by name during a scripted act (the partner's paired
    /// motions, e.g. `Pl0010_9060` from RAY's DAT added to the library).
    pub fn script_motion(&mut self, name: &str, fade: f32, looping: bool) -> bool {
        self.play_motion(name, looping, fade, 0.0, Vec3::ONE)
    }

    /// Plays an animation map unit of Raiden's map during a scripted act.
    pub fn script_id(&mut self, id: u32, fade: f32) -> bool {
        self.play_id(id, fade)
    }

    /// Back to the player: on the ground (idle) or falling (`vel` horizontal
    /// m/s, `vel_y` up).
    pub fn end_scripted(&mut self, vel: Vec3, world: &CollisionWorld) {
        self.event_rate = 1.0;
        self.body.vel_y = vel.y;
        self.air_vel = Vec3::new(vel.x, 0.0, vel.z);
        self.fall_from = self.body.pos.y;
        let near = physics::ground_distance(world, self.body.pos, 0.3).is_some() && vel.y <= 0.0;
        self.body.grounded = near;
        self.act_time = 0.0;
        if near {
            self.act = Act::Idle;
            self.play_id(if self.drawn { anim::IDLE_DRAWN } else { anim::IDLE }, 5.0);
        } else {
            self.act = Act::Fall { ninja: true };
            self.play_id(anim::NINJA_FALL, 5.0);
        }
    }

    /// Blade Mode on a boss part (`ZangekiOnParts` phase 6): the ordinary
    /// Blade Mode entry, Raiden keeping his facing.
    pub fn start_part_blade(&mut self) -> Vec<(f32, String)> {
        let mut out = TickOut::default();
        let yaw = self.yaw;
        self.enter_blade(yaw, &mut out);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
        }
        out.sounds
    }

    /// An event action's Blade Mode press (`0x00548800` for RAY's left arm):
    /// `0x00B7DBE0` resets the slow (timer 5, every rate 1, the 斬 display
    /// off; the chance flag stays), `0x00B89C20` keeps the return action and
    /// sets action 0x46, whose handler (`0x00B896F0`) sets the kind
    /// `+0x40C8` = 8 and asks for `Zangeki`; the entry (`0x00BF1210`) picks
    /// `ZangekiEventQte` (0x34), whose enter (`0x00BCDBC0`, event `0x24`)
    /// starts the Blade Mode slow (`0x00BBC0E0`, ease 0.3) and asks for the
    /// stance: `0x00B93090` reads the context's `+0xDC`, which event `0x24`
    /// sets, so `ZangekiIdle` (0x3D), not the ready motion and its slows.
    /// Raiden keeps his facing.
    /// DEVIATION: the event's aim (`0x00BCF3E0`: around `Et000d`'s camera,
    /// ±30°) is the normal aim here.
    pub fn start_event_blade(&mut self, event: u32) -> Vec<(f32, String)> {
        self.slow.timer = blade::event_qte::WINDOW_KEEP;
        self.slow.target_world = 1.0;
        self.slow.target_player = 1.0;
        self.slow.world = 1.0;
        self.slow.player = 1.0;
        self.slow.zan_disp = false;
        let mut out = TickOut::default();
        let yaw = self.yaw;
        self.enter_blade(yaw, &mut out);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.event = Some(event);
            b.arm_slow(&self.blade_params, &mut self.slow, blade::event_qte::ENTER_EASE);
        }
        self.blade_idle();
        out.sounds
    }

    /// The event QTE's end (`0x00BFDBD0` once its target `Et000d` sets
    /// `+0x87C`): the slow stops (`0x00B7AA80`, then `0x00B85350(0, 1, 1)`),
    /// Blade Mode is left (`0x00D82510(0xB, 100)`; exit `0x00BCE980`: kind
    /// `+0x40C8` = 0) and `0x00B95140` puts Raiden back in the return action
    /// — the caller's scripted event.
    pub fn end_event_blade(&mut self) -> Vec<(f32, String)> {
        let mut sounds = Vec::new();
        if self.blade.is_some() {
            self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0 });
            self.player.angle_pose = None;
            self.player.rings.clear();
            sounds.push((0.0, "bgm_Zangeki_Exit".into()));
        }
        sounds.extend(self.start_scripted(Act::Event));
        sounds
    }

    /// Forces Blade Mode (the scripted free cut of a boss finish).
    pub fn force_blade(&mut self) {
        if self.act != Act::Blade {
            self.set(Act::Blade);
            self.blade = None;
        }
    }

    /// Enters Blade Mode (`ZangekiStatePl0010` enter `0x00BF1210`): the
    /// slow mode, the ready motion, Raiden turned to the view.
    fn enter_blade(&mut self, cam_yaw: f32, out: &mut TickOut) {
        self.set(Act::Blade);
        self.blade = Some(Blade::enter(&self.slow, &self.energy));
        // `ZangekiChance` enter (`0x00BCD270`): the Blade Mode slow at once
        // (ease 0.1), its timer kept as the one to hold (`0x00BBC2A0`).
        if let Some(b) = self.blade.as_mut() {
            if matches!(b.child, blade::Child::Chance { .. }) {
                b.arm_slow(&self.blade_params, &mut self.slow, 0.1);
                b.child = blade::Child::Chance { held: self.slow.timer };
            }
        }
        self.drawn = true;
        self.light_buffer = 0;
        self.strong_buffer = 0;
        // DEVIATION (inferred): Raiden faces the camera's view so the aim
        // camera sits behind him, or the auto-target when one is within
        // reach (subsystem 13; the exe's aim at a target was not traced).
        self.yaw = self.target_yaw(BLADE_TARGET_RANGE).unwrap_or(cam_yaw);
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = self.yaw;
        }
        self.play_id(blade::anim::READY, 3.0);
        // `ZangekiReady` enter (`0x00BB8000`): off the ground the context's
        // `+0x188` = 1 and the vertical velocity `+0x894` = 0.
        if !self.body.grounded {
            if let Some(b) = self.blade.as_mut() {
                b.air = true;
            }
            self.air.vel.y = 0.0;
            self.air.step = 3;
            self.air.rising = false;
        }
        out.sounds.push((0.0, "core_se_btl_zangeki_in".into()));
        out.sounds.push((0.0, "bgm_Zangeki_Enter".into()));
        debug!("blade mode: {:?}", self.blade.as_ref().map(|b| b.mode));
    }

    /// Leaves Blade Mode (`0x00BD2F70`): the slow stops at once; the slash
    /// effect (EST `0x5F`) fades out over 10 frames
    /// (`0x00A8C9B0(0, 0x5F, 10, 0)`).
    fn exit_blade(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0 });
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        // The action Blade Mode resumes (`0x00B8A040` / `0x00B8A140`: the
        // context's `+0x3EC`, set to the fall `0xB` by `ZangekiReady`'s enter
        // in the air and cleared by the landing's exit): the fall with the
        // velocity cleared, else idle.
        let resume_fall = self.blade.as_ref().is_some_and(|b| b.air) && !self.body.grounded;
        self.blade = None;
        self.player.angle_pose = None;
        self.player.rings.clear();
        out.sounds.push((0.0, "core_se_btl_zangeki_out".into()));
        out.sounds.push((0.0, "bgm_Zangeki_Exit".into()));
        if resume_fall {
            self.air.vel = Vec3::ZERO;
            self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
        } else {
            self.enter(Act::Idle, pad, cam_yaw);
        }
    }

    /// Starts a slash along a screen line (the enter of `ZangekiYoko`
    /// `0x00BE5C40`, `ZangekiTate` `0x00BE5280`, `ZangekiCut` `0x00BE1500`):
    /// the motion of the line's direction (`0x00BD3AF0`), the held angle
    /// from the line (`+0x3F8` = the line's angle − 90°), the gates reset
    /// (`+0x3C` / `+0x8C` / `+0x90`).
    fn start_slash_line(&mut self, kind: SlashKind, line: (Vec2, Vec2)) {
        let Some(b) = self.blade.as_mut() else { return };
        b.phase = Phase::Slash { kind, line, cut_done: false };
        b.hit_wait = 0.0;
        b.hit_gate = true;
        b.next = None;
        b.angle = (blade::line_angle(line.0, line.1).to_degrees() - 90.0).rem_euclid(360.0);
        let id = blade::slash_map_id(line.0, line.1);
        self.play_id(id, 2.0);
    }

    /// A button cut at `angle` degrees (`0x00B92AF0`'s line, alternating
    /// direction `+0x310`).
    fn start_slash(&mut self, kind: SlashKind, angle: f32) {
        let Some(b) = self.blade.as_mut() else { return };
        b.swap = !b.swap;
        let line = blade::screen_line(angle, b.swap);
        self.start_slash_line(kind, line);
    }

    /// `ZangekiIdle` enter (`0x00BE3E60`): the stance loop `8009`, the cut
    /// counters `+0x564` / `+0x570` cleared.
    fn blade_idle(&mut self) {
        if let Some(b) = self.blade.as_mut() {
            b.phase = Phase::Idle;
            b.stroke_cuts = 0;
            b.cut_count = 0;
        }
        // In the air the stance is `0x13E` (`0x00BD6370`).
        let air = self.blade.as_ref().is_some_and(|b| b.air) && !self.body.grounded;
        self.play_id(if air { blade::anim::AIR_IDLE } else { blade::anim::IDLE }, 5.0);
    }

    /// Blade Mode before the motion step (`ZangekiStatePl0010` `0x00BD2570`
    /// and its child of the moment): drain, exit, and the child's state
    /// requests. Requests carry a priority (`0x00D82510`: a request
    /// replaces the pending one when its priority is not lower), applied at
    /// the end of the frame.
    fn blade_pre(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        let Some(b) = self.blade.as_mut() else { return };
        b.ticks += 1;
        // `0x00BF24F0`: the energy drains every frame (not in the prologue),
        // times the equipment factor `0x00BC4C20` (1 without upgrades).
        if !self.energy.prologue {
            self.energy.consume(self.blade_params.drain);
        }
        let cutting = matches!(b.phase, Phase::Slash { cut_done: false, .. });
        // `ZangekiChance` (`0x00BF89B0`): left, forced, whatever runs, when
        // the energy is gone (not in the prologue: `0x00BDA020` = 0) or the
        // slow's timer `+0x341C` is out; else the timer is held at its start
        // value (`0x00BBC310`).
        if let (blade::Child::Chance { held }, None) = (b.child, b.event) {
            let empty = !self.energy.prologue && self.energy.total() <= 0.0;
            if empty || self.slow.timer <= 0.0 {
                self.exit_blade(pad, cam_yaw, out);
                return;
            }
            if held > 0.0 {
                self.slow.timer = held;
            }
        }
        // `0x00BD2570`: no life left (`+0x870` < 1) ends Blade Mode, forced,
        // except in an event QTE.
        if self.life <= 0.0 && b.event.is_none() {
            self.exit_blade(pad, cam_yaw, out);
            return;
        }
        // An event QTE (kind `+0x40C8` = 8, child 0x34, not `ZangekiChance`)
        // is ended by its event (`end_event_blade`), not by letting go of LT.
        if !pad.held(action::BLADE_MODE) && !cutting && b.event.is_none() {
            self.exit_blade(pad, cam_yaw, out);
            return;
        }
        // Zandatsu (`ZangekiDatsu*`, B / F): an exposed spine in reach.
        if pad.pressed(action::INTERACT) {
            out.zandatsu = true;
            if let Some(at) = self.combat.zandatsu {
                self.enter_zandatsu(at, out);
                return;
            }
        }
        let frame = self.player.frame();
        let (f0, _) = self.player.flags();
        let finished = self.player.finished();
        let step = self.slow.player_rate();
        let light = pad.pressed(action::LIGHT_ATTACK);
        let strong = pad.pressed(action::STRONG_ATTACK);
        let stick = blade::cut_stick(pad.right);
        let stick_out = stick.x.abs() + stick.y.abs() > blade::HOLD_STICK;
        let Some(b) = self.blade.as_mut() else { return };
        // `ZangekiNormal` (`0x00BF1190` → `0x00BD5F40`): the aim, and
        // Raiden facing it (`0x00BD2570`).
        if !pad.held(crate::input::pad::L3) {
            b.aim(pad.left);
        }
        let aim_yaw = b.aim_yaw;
        self.yaw = aim_yaw;
        let Some(b) = self.blade.as_mut() else { return };
        // The pending request: (priority, what).
        #[derive(Clone, Copy)]
        enum Req {
            Idle,
            Hold,
            Move,
            Forbid,
            /// `ZangekiLanding` (0x3F).
            Landing,
            Cut((Vec2, Vec2)),
            /// The stance's button cut along the held angle (`0x00BBAD20`).
            CutHeld,
            Yoko,
            Tate,
        }
        let mut req: Option<(u32, Req)> = None;
        let mut hold_pose: Option<(f32, f32)> = None;
        let mut move_pose: Option<(Vec<f32>, Vec<f32>, f32)> = None;
        // `0x00BD6CA0`: Idle (25) / Hold (50) enter the move with L3 held,
        // the aim stick's |x + y| above 100 and no lock-on target.
        // Its other test: standing (`0x00BBB570`) or not entered in the air
        // (the context's `+0x188`).
        let move_ok = pad.held(crate::input::pad::L3) && !self.combat.locked && (pad.left.x + pad.left.y).abs() > blade::moving::STICK_MIN && (b.landed || !b.air);
        let mut ask = |p: u32, r: Req| {
            if req.is_none_or(|(q, _)| p >= q) {
                req = Some((p, r));
            }
        };
        // Idle / Hold / Cut / Tate / Yoko (`0x00BE3F10`, `0x00BE2560`,
        // `0x00BE18E0`, `0x00BE5640`, `0x00BE6000`): the forbid request
        // `+0x56C` → `ZangekiForbid` at priority 100.
        if b.forbid && matches!(b.phase, Phase::Idle | Phase::Hold | Phase::Slash { .. }) {
            ask(100, Req::Forbid);
        }
        // `0x00BBB430` (Ready / Idle / Hold / Cut / Tate / Yoko, priority
        // 100): entered in the air and touched down, with no cut running
        // (`+0x2F4..+0x304`; *inferred*: a slash whose cut has been made) →
        // the landing.
        let cutting = matches!(b.phase, Phase::Slash { cut_done: false, .. });
        if b.air && b.landed && !cutting && !matches!(b.phase, Phase::Landing | Phase::Forbid | Phase::Move) {
            ask(100, Req::Landing);
        }
        match b.phase {
            Phase::Landing => {
                // `0x00BB6D20`: at the motion's end the stance (0x3D,
                // priority 0x19).
                if finished {
                    ask(0x19, Req::Idle);
                }
            }
            Phase::Ready => {
                // `0x00BE4D00`: cuts from frame 12 (with a slow, the ready
                // slow's end; without, `+0x40` = 12 or `Flag0` bit 1).
                let open = frame >= self.blade_params.ready_to || (b.mode == blade::SlowMode::Off && f0 & flag0::COMBO != 0);
                if open {
                    b.push_stick(pad.right);
                    if let Some((line, _)) = b.stroke_cut() {
                        ask(50, Req::Cut(line));
                    }
                    if strong {
                        ask(50, Req::Tate);
                    }
                    if light {
                        ask(50, Req::Yoko);
                    }
                    if stick_out {
                        ask(25, Req::Hold);
                    }
                }
                if finished {
                    ask(25, Req::Idle);
                }
            }
            Phase::Idle | Phase::Hold => {
                // `0x00BE3F10` / `0x00BE2560`: the stick sample, the hold,
                // the free cut, the button cut along the held angle.
                b.push_stick(pad.right);
                if b.phase == Phase::Hold {
                    if !b.hold_tick(pad.right) {
                        ask(25, Req::Idle);
                    }
                    hold_pose = Some((b.angle, b.hold));
                    if move_ok {
                        ask(50, Req::Move);
                    }
                } else {
                    if move_ok {
                        ask(25, Req::Move);
                    }
                    if stick_out {
                        ask(25, Req::Hold);
                    }
                }
                if let Some((line, _)) = b.stroke_cut() {
                    ask(50, Req::Cut(line));
                }
                if light || strong {
                    ask(50, Req::CutHeld);
                }
            }
            // `ZangekiForbid`: nothing until Blade Mode ends.
            Phase::Forbid => {}
            Phase::Move => {
                // `0x00BE4030`: the stick sample and the free cut, back to
                // the stance without L3 or with the aim stick near the
                // centre, the step, the held angle, the node's parameters,
                // then the button cut along the held angle.
                b.push_stick(pad.right);
                if let Some((line, _)) = b.stroke_cut() {
                    ask(50, Req::Cut(line));
                }
                let a = pad.left;
                if !pad.held(crate::input::pad::L3) || (a.x + a.y).abs() < blade::moving::STICK_MIN {
                    ask(25, Req::Idle);
                }
                let near = (1.0 - ((a * 0.001).length() - blade::moving::NEAR_START) * blade::moving::NEAR_SCALE).clamp(0.0, 1.0);
                // Raiden's local +Z / +X (`0x00A925A0` / `0x00A92640`).
                let rot = Quat::from_rotation_y(aim_yaw);
                let k = blade::moving::SPEED * (1.0 + near);
                b.move_delta = (rot * Vec3::Z * -a.y + rot * Vec3::X * -a.x) * k * step;
                let c = blade::cut_stick(pad.right);
                if c != Vec2::ZERO {
                    b.angle = c.x.atan2(-c.y).to_degrees();
                }
                let mut dir = if a != Vec2::ZERO { a.x.atan2(-a.y).to_degrees() } else { 0.0 };
                match blade::moving::SNAP.iter().find(|z| dir > z.0 && dir < z.1) {
                    Some(z) => {
                        let latch = b.move_frame > blade::moving::LATCH_FRAMES.0 && b.move_frame <= blade::moving::LATCH_FRAMES.1;
                        dir = match (latch, b.move_latch) {
                            (true, Some(l)) => l,
                            (true, None) => {
                                b.move_latch = Some(z.2);
                                z.2
                            }
                            (false, _) => z.2,
                        };
                    }
                    None => b.move_latch = None,
                }
                let row = (c.x * 0.001).clamp(-1.0, 1.0);
                b.move_frame += (blade::moving::RATE_BASE - blade::moving::RATE_NEAR * near) * step;
                let held = (180.0 - c.x.atan2(c.y - 1.0).to_degrees()).abs();
                let mut m = (c * 0.001).length().min(1.0);
                if m < blade::moving::CIRCLE_MIN {
                    m = 0.0;
                }
                let circle: Vec<(f32, f32, f32)> = blade::moving::CIRCLE.iter().map(|u| (u.0, u.1, 0.0)).collect();
                let legs: Vec<(f32, f32, f32)> = blade::moving::UNITS.iter().map(|u| (0.0, u.0, u.1)).collect();
                move_pose = Some((
                    crate::player::motion::ring_blend_weights(&circle, 1.0 - m, held, 0.0),
                    crate::player::motion::ring_blend_weights(&legs, near, dir, row),
                    b.move_frame,
                ));
                if light || strong {
                    ask(50, Req::CutHeld);
                }
            }
            Phase::Slash { kind, .. } => {
                // `0x00BE6000` / `0x00BE5640` / `0x00BE18E0`.
                if !b.hit_gate && b.hit_wait > 0.0 {
                    b.hit_wait -= step;
                    if b.hit_wait < 0.0 {
                        b.hit_gate = true;
                    }
                }
                let in_window = kind != SlashKind::Cut || (frame >= blade::CUT_STROKE_WINDOW.0 && frame <= blade::CUT_STROKE_WINDOW.1);
                if in_window {
                    b.push_stick(pad.right);
                }
                // The next action, decided once (`+0x54` / `+0x48` / `+0x4C`).
                if b.next.is_none() {
                    if kind == SlashKind::Cut && in_window {
                        if let Some((line, stroke)) = b.stroke_cut() {
                            b.next = Some(Next::Cut(line, stroke));
                        }
                    }
                    if b.next.is_none() && strong {
                        b.next = Some(Next::Tate);
                    } else if b.next.is_none() && light {
                        b.next = Some(Next::Yoko);
                    }
                }
                let gate = frame >= blade::NEXT_CUT_FRAME && b.hit_gate;
                if gate {
                    match b.next.take() {
                        Some(Next::Cut(line, stroke)) => {
                            if stroke {
                                b.stroke_cuts += 1;
                            }
                            b.cut_count += 1;
                            ask(60, Req::Cut(line));
                        }
                        Some(Next::Tate) => ask(80, Req::Tate),
                        Some(Next::Yoko) => ask(80, Req::Yoko),
                        None => {
                            if let Some((line, _)) = b.stroke_cut() {
                                ask(50, Req::Cut(line));
                            }
                        }
                    }
                }
                if (frame >= blade::NEXT_CUT_FRAME || f0 & flag0::MOVE_CANCEL != 0) && stick_out {
                    ask(25, Req::Hold);
                }
                if finished {
                    ask(25, Req::Idle);
                }
            }
        }
        // `ZangekiMove`: "ZangekiMoveCircle" (`8200`..`820A`, the whole
        // body) and "ZangekiMove" (`8300`..`8325`, hips and legs only) at one
        // frame. *Inferred*: the leg node (flags `0xC0200`) is laid over the
        // circle by its weight sum (`1 − near`); the engine's layer code was
        // not traced.
        match move_pose {
            Some((circle, legs, frame)) => {
                if self.player.rings.is_empty() {
                    let c: Option<Vec<_>> = blade::moving::CIRCLE.iter().map(|u| self.unit_track(u.2)).collect();
                    let l: Option<Vec<_>> = blade::moving::UNITS.iter().map(|u| self.unit_track(u.2)).collect();
                    if let (Some(c), Some(l)) = (c, l) {
                        self.player.rings = vec![
                            crate::player::motion::RingPose { tracks: c, weights: Vec::new(), frame: 0.0 },
                            crate::player::motion::RingPose { tracks: l, weights: Vec::new(), frame: 0.0 },
                        ];
                    }
                }
                if let [c, l] = &mut self.player.rings[..] {
                    c.weights = circle;
                    c.frame = frame;
                    l.weights = legs;
                    l.frame = frame;
                }
            }
            None => self.player.rings.clear(),
        }
        // `0x00BD6860`: the held blade's pose by angle while holding.
        match hold_pose {
            Some((angle, amount)) => {
                // Off the ground (or entered in the air and not yet down)
                // the air poses.
                let air = !self.body.grounded || self.blade.as_ref().is_some_and(|b| b.air && !b.landed);
                let (near_id, far_id) = if air { (blade::anim::AIR_HOLD_NEAR, blade::anim::AIR_HOLD_FAR) } else { (blade::anim::HOLD_NEAR, blade::anim::HOLD_FAR) };
                let want = self.lib.map.get(near_id).map(|u| u.motion.clone()).unwrap_or_default();
                if self.player.angle_pose.as_ref().is_some_and(|p| p.near.name != want) {
                    self.player.angle_pose = None;
                }
                if self.player.angle_pose.is_none() {
                    if let (Some(near), Some(far)) = (self.unit_track(near_id), self.unit_track(far_id)) {
                        self.player.angle_pose = Some(crate::player::motion::AnglePose { near, far, angle, amount });
                    }
                }
                if let Some(h) = self.player.angle_pose.as_mut() {
                    h.angle = angle;
                    h.amount = amount;
                }
            }
            None => self.player.angle_pose = None,
        }
        match req.map(|(_, r)| r) {
            None => {}
            Some(Req::Idle) => self.blade_idle(),
            Some(Req::Forbid) => {
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Forbid;
                }
            }
            Some(Req::Move) => {
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Move;
                    b.move_frame = 0.0;
                    b.move_latch = None;
                }
            }
            Some(Req::Hold) => {
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Hold;
                    b.hold = 0.0;
                }
                // The stance loop stays under the held blade's pose by
                // angle (`hold_pose` below, `0x00BD6860`).
                let idle = self.lib.map.get(blade::anim::IDLE).map(|u| u.motion.clone()).unwrap_or_default();
                if !self.player.is(&idle) {
                    self.play_id(blade::anim::IDLE, 5.0);
                }
            }
            Some(Req::Landing) => {
                // `0x00BB6C40`: `0x13F` over a frame, the velocity cleared;
                // the exit (`0x00BB6DA0`) clears `+0x188`.
                if let Some(b) = self.blade.as_mut() {
                    b.phase = Phase::Landing;
                    b.air = false;
                    b.landed = false;
                }
                self.air.vel = Vec3::ZERO;
                self.play_id_fade(blade::anim::AIR_LANDING, 1.0);
            }
            Some(Req::Cut(line)) => self.start_slash_line(SlashKind::Cut, line),
            Some(Req::CutHeld) => {
                let angle = self.blade.as_ref().map_or(90.0, |b| b.angle);
                self.start_slash(SlashKind::Cut, angle);
            }
            Some(Req::Yoko) => {
                let a = self.blade.as_mut().map_or(90.0, |b| b.next_yoko());
                self.start_slash(SlashKind::Yoko, a);
            }
            Some(Req::Tate) => {
                let a = self.blade.as_mut().map_or(0.0, |b| b.next_tate());
                self.start_slash(SlashKind::Tate, a);
            }
        }
    }

    /// A Blade Mode cut entered a target this frame (`EntryCutTarget` slot
    /// → `DAT_01D61AC4`): the current slash's next cut waits 5 frames
    /// (`+0x8C`, `0x00BE6000`).
    pub fn blade_cut_entered(&mut self) {
        if let Some(b) = self.blade.as_mut() {
            if matches!(b.phase, Phase::Slash { .. }) {
                b.hit_wait = blade::HIT_WAIT;
                b.hit_gate = false;
            }
        }
    }

    /// Blade Mode after the motion step: the ready slows, the cut at the end
    /// of the slash's cut window (`Flag0` 0x100).
    fn blade_post(&mut self, frame_before: f32, out: &mut TickOut) {
        let frame = self.player.frame();
        let (pos, yaw) = (self.body.pos, self.yaw);
        let Some(b) = self.blade.as_mut() else { return };
        match b.phase {
            Phase::Ready => b.ready_slows(&self.blade_params, &mut self.slow, frame_before, frame),
            Phase::Slash { kind, line, cut_done: false } if frame >= blade::CUT_FRAME => {
                // The request radius: 5 m in the event QTE (`0x00BFDBD0`),
                // else Zangeki enter's 3 m (`0x00BF1210`).
                let reach = if b.event.is_some() { crate::blade::pieces::CUTTER_REACH_WIDE } else { crate::blade::pieces::CUTTER_REACH };
                out.cuts.push(blade::cut_command_line(pos, yaw, line, b.pitch, reach));
                out.blade_slash = Some(line);
                b.phase = Phase::Slash { kind, line, cut_done: true };
                // `0x00BE6000`: every cut re-arms the Blade Mode slow.
                b.arm_slow(&self.blade_params, &mut self.slow, 0.3);
            }
            _ => {}
        }
    }

    /// `0x00B86B00` (Raiden's weapon kind 0, no Ripper Mode): the strong
    /// button (or its buffer) with `strong_ok` → `0x5C`, or `0x5D` after a
    /// strong this jump (flag bit 2, not bit 3) — not ported, nothing then;
    /// with the stick past 300 and skill `0x2000` the directional `0x5E` (the
    /// skill is not owned on a new save: not ported). Then the light button
    /// (or buffer) with `light_ok`, the string not ended, and no light this
    /// jump unless `again` → `0x5B`; a light from the jump / fall (`again`
    /// false) starts the string over.
    fn air_attack_choice(&self, pad: &PadState, light_ok: bool, again: bool, strong_ok: bool) -> Option<u32> {
        let w = self.air_attack;
        let strong = pad.pressed(action::STRONG_ATTACK) || self.strong_buffer > 0;
        let light = pad.pressed(action::LIGHT_ATTACK) || self.light_buffer > 0;
        if strong && strong_ok {
            if w.flags & 4 == 0 {
                return Some(0x5C);
            }
            if w.flags & 8 == 0 {
                return Some(0x5D);
            }
        }
        if light && light_ok && !w.light_done && (w.flags & 2 == 0 || again) {
            return Some(0x5B);
        }
        None
    }

    /// Starts the aerial attack `a` the choice gave (the buffers taken; a
    /// strong, or a light from the jump / fall, starts the string over).
    fn start_air_attack(&mut self, a: u32, again: bool, pad: &PadState, cam_yaw: f32) {
        if a == 0x5C || a == 0x5D {
            self.strong_buffer = 0;
            self.air_attack.light_next = 0;
        } else {
            self.light_buffer = 0;
            if !again {
                self.air_attack.light_next = 0;
            }
        }
        self.enter(Act::AirAttack { action: a }, pad, cam_yaw);
    }

    /// `0x00B8CED0(reach, stop, vrate, vmax)`: toward the attack target's
    /// point (turn 0.2 / 0.1° / 30°); in the `Flag0` bit-5 window, a metre
    /// lower (turn 0.1 / 0.01° / 5°), and when it is between the lowest and
    /// the highest (`+0x26CC` / `+0x26D0`) above Raiden's waist (+0.5 m) and
    /// within `reach · +0x26C4` horizontally: the displacement toward it,
    /// (horizontal distance − `stop`) · 0.15 · `+0x26C4` long, its vertical
    /// part the height difference · `vrate · +0x26C8` within ±`vmax ·
    /// +0x26C8`. *Inferred*: the target's `+0x1380` / `+0x1384` (radius and
    /// reach of its part) taken as 0; the target is the auto / lock-on
    /// target's point.
    fn attack_homing(&mut self, target: Vec3, reach: f32, stop: f32, vrate: f32, vmax: f32) {
        let [r198, r199, hi, lo] = self.blade_params.homing;
        self.homing = Vec3::ZERO;
        let me = self.body.pos + Vec3::Y * 0.5;
        let d0 = target - self.body.pos;
        self.yaw = turn_toward(self.yaw, d0.x.atan2(d0.z), 0.2, 0.523_598_8, 0.001_745_329_2);
        let (f0, _) = self.player.flags();
        if f0 & FLAG_HOMING == 0 {
            return;
        }
        let p = target - Vec3::Y;
        let d = p - me;
        self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), 0.1, 0.087_266_46, 0.000_174_532_92);
        let reach = reach * r198;
        if !(d.y <= hi && d.y > lo) || d.x * d.x + d.z * d.z > reach * reach {
            return;
        }
        let vy = (d.y * vrate * r199).clamp(-vmax * r199, vmax * r199);
        let s = Vec2::new(d.x, d.z).length() - stop;
        if s <= 0.0 {
            return;
        }
        let n = Vec3::new(d.x, vy, d.z).normalize_or_zero() * (s * 0.15 * r198);
        self.homing = Vec3::new(n.x, vy, n.z);
    }

    /// The aerial attacks' turn: the homing on the target when there is one
    /// in front of the stick (`0x00B86410`: within ±60° of the stick's
    /// direction, or the stick at rest), else toward the stick past 300
    /// (0.3, 0.1°, 16°).
    fn air_attack_turn(&mut self, pad: &PadState, target_yaw: Option<f32>, h: (f32, f32, f32, f32)) {
        let target = self.combat.target.filter(|t| {
            let d = *t - self.body.pos;
            let a = wrap_angle(d.x.atan2(d.z) - self.last_stick_yaw.unwrap_or(self.yaw));
            !(a.abs() > 1.047_197_6 && pad.stick_len2() > 90000.0)
        });
        if let Some(t) = target {
            self.attack_homing(t, h.0, h.1, h.2, h.3);
        } else if pad.stick_len2() > 90000.0 {
            if let Some(t) = target_yaw {
                self.yaw = turn_toward(self.yaw, t, 0.3, 0.279_252_68, 0.001_745_329_2);
            }
        }
    }

    /// `0x00B94ED0` (the ground actions' and the jump's enter): the
    /// aerial-attack flags and the string cleared.
    fn reset_air_attacks(&mut self) {
        // (*Inferred*: the homing displacement, decayed by the object update
        // in every state, is dropped on the ground; the port applies it in
        // the air only.)
        self.homing = Vec3::ZERO;
        self.air_attack.flags = 0;
        self.air_attack.light_done = false;
        self.air_attack.light_next = 0;
    }

    /// `0x00B8B610` + `0x00BB8AE0`: the parkour kind of this frame's
    /// analysis when the stick is past `kLowerLimitOfWalk` and the ninja-run
    /// button is held; only the kinds whose state is ported (3 middle wall
    /// pop, 7 two-stage jump, 0xC downward cliff are not; their records are
    /// not analysed either, DEVIATION).
    fn parkour_kind(&self, pad: &PadState) -> Option<u32> {
        if !(self.moving(pad) && pad.held(action::NINJA_RUN)) {
            return None;
        }
        let k = self.analysis.kind();
        matches!(
            k,
            freerun::kind::LOW_OVER_JUMP
                | freerun::kind::MIDDLE_OVER_JUMP
                | freerun::kind::SHORT_CLIFF
                | freerun::kind::LONG_CLIFF
                | freerun::kind::HIGH_OVER_JUMP
                | freerun::kind::ANYWAY_HIGH_JUMP
                | freerun::kind::SLIDING
                | freerun::kind::DIVE_ROLL
                | freerun::kind::MIDDLE_CAT_LEAP
                | freerun::kind::UNEVEN_CLIFF
                | freerun::kind::CAT_LEAP
        )
        .then_some(k)
    }

    /// The parkour after the dive roll / slide (their posts' switch over
    /// `0x00B8B610`): the same kinds less `skip` (a state does not restart
    /// itself; the anyway-high jump and the two-stage jump are not in it).
    fn parkour_after(&self, pad: &PadState, skip: u32) -> Option<u32> {
        self.parkour_kind(pad).filter(|&k| k != skip && k != freerun::kind::ANYWAY_HIGH_JUMP)
    }

    /// `0x00BD3620`'s tests (with the free-run button held): the grab from
    /// over (`0x00B8B920`: falling, the wall's top `kMin/MaxHeightOfWallEdgeGrabFromOver`
    /// above the feet, no ground within `GroundTest`, within
    /// `kDistanceOfWallEdgeGrabFromOver`), from below (`0x00B8B9C0`: the
    /// same rising, the `FromBelow` constants), the wall pop (`0x00B8B840`:
    /// not in the prologue (`DAT_01BEA090` bit 31), once an air time,
    /// falling; no ground: the top more than `kMaxHeightOfWallEdgeGrabFromOver`
    /// up and the wall within 0.75 m; with ground: the top above −that, the
    /// ground at least 0.5 m down and the wall within 0.5 m).
    fn wall_candidate(&self, pad: &PadState, world: &CollisionWorld) -> Option<WallKind> {
        if !pad.held(action::NINJA_RUN) {
            return None;
        }
        let k = &self.lib.constants;
        let w = self.analysis.wall;
        if !w.valid {
            return None;
        }
        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        let vy = self.body.vel_y;
        let grab = |side: &str, rising: bool| {
            let (lo, hi) = (k.freerun(&format!("kMinHeightOfWallEdgeGrab{side}"), 1.0), k.freerun(&format!("kMaxHeightOfWallEdgeGrab{side}"), 1.0));
            (vy >= 0.0) == rising && lo <= w.height && w.height <= hi && ground.is_none() && w.dist <= k.freerun(&format!("kDistanceOfWallEdgeGrab{side}"), 1.0)
        };
        if grab("FromOver", false) {
            return Some(WallKind::Over);
        }
        if grab("FromBelow", true) {
            return Some(WallKind::Below);
        }
        let max_over = k.freerun("kMaxHeightOfWallEdgeGrabFromOver", 1.0);
        if self.prologue || self.wall_popped || vy >= 0.0 {
            return None;
        }
        let pop = match ground {
            None => w.height_signed > max_over && w.dist <= 0.75,
            Some(d) => w.height_signed > -max_over && d >= 0.5 && w.dist <= 0.5,
        };
        pop.then_some(WallKind::Pop)
    }

    /// The pre-moves (`0x00BB92F0` / `0x00BB93E0` / `0x00BB94D0`): the
    /// collision off, the velocity zeroed, moved in Raiden's frame up to the
    /// wall: the pop (0, 0, distance − 0.75, 0.5 with ground under); the
    /// grabs (0, height − `kAbosrbHeight…`, distance − `kAbsorbDistance…`).
    /// (The current unit's root flag 0x80 is moot here: the wall state's
    /// unit starts at once.)
    fn wall_pre_move(&mut self, kind: WallKind, world: &CollisionWorld) {
        let k = &self.lib.constants;
        let w = self.analysis.wall;
        let local = match kind {
            WallKind::Pop => {
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                Vec3::new(0.0, 0.0, w.dist - if ground.is_some() { 0.5 } else { 0.75 })
            }
            WallKind::Over => Vec3::new(0.0, w.height - k.freerun("kAbosrbHeightOfWallEdgeGrabFromOver", 1.0), w.dist - k.freerun("kAbsorbDistanceOfWallEdgeGrabFromOver", 1.0)),
            WallKind::Below => Vec3::new(0.0, w.height - k.freerun("kAbosrbHeightOfWallEdgeGrabFromBelow", 1.0), w.dist - k.freerun("kAbsorbDistanceOfWallEdgeGrabFromBelow", 1.0)),
        };
        self.vault.collide = false;
        self.body.vel_y = 0.0;
        self.air_vel = Vec3::ZERO;
        self.body.pos += Quat::from_rotation_y(self.yaw) * local;
    }

    /// The enters: WallPop (`0x00BB29C0`) `0xC0`, `0xC1` for a wall over
    /// 2 m, once an air time (`+0x507C`); the grabs (`0x00BB2870` /
    /// `0x00BB2720`) `0xC4` / `0xC5`. All with the collision off. (The pop's
    /// effect `0x22` with the button held is not ported.)
    fn start_wall(&mut self, kind: WallKind) {
        let unit = match kind {
            WallKind::Pop => {
                self.set(Act::WallPop);
                self.wall_popped = true;
                if self.analysis.wall.height > 2.0 { WALL_POP_UNITS[1] } else { WALL_POP_UNITS[0] }
            }
            WallKind::Over => {
                self.set(Act::WallGrab { over: true });
                WALL_GRAB_UNITS[0]
            }
            WallKind::Below => {
                self.set(Act::WallGrab { over: false });
                WALL_GRAB_UNITS[1]
            }
        };
        self.wall = WallWork { unit, ..Default::default() };
        self.vault.collide = false;
        self.play_id(unit, 2.0);
    }

    /// `0x00BD3620`: a wall state when one of the tests holds (its pre-move,
    /// then its state).
    fn wall_request(&mut self, pad: &PadState, world: &CollisionWorld) -> bool {
        let Some(kind) = self.wall_candidate(pad, world) else { return false };
        self.wall_pre_move(kind, world);
        self.start_wall(kind);
        true
    }

    /// `0x00BB90C0`, the parkour end check: the collision back; FreeFall
    /// (100) when not grounded and no ground within `kNeedHeightFreeFall`;
    /// Landing (100) with ground within 0.36 m or grounded; else nothing.
    fn parkour_end_check(&mut self, world: &CollisionWorld) -> Option<Act> {
        if !self.vault.collide {
            self.vault.collide = true;
            self.body.pos = physics::depenetrate(world, self.body.pos);
        }
        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        let need = self.lib.constants.need_height_free_fall;
        if !self.body.grounded && ground.is_none_or(|d| d >= need) {
            return Some(Act::Fall { ninja: true });
        }
        if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
            return Some(Act::Land);
        }
        None
    }

    /// `MiddleCatLeapStatePl0010_enter` (`0x00BAC720`): record 8's
    /// thickness / height / distance; `0xAD` (then `0xAF`); the collision
    /// off. DEVIATION: a record with `+0x28` (the collidable flag, not
    /// analysed) would play `0xB1` scaled at once.
    fn start_middle_cat_leap(&mut self) {
        self.set(Act::MiddleCatLeap);
        let r = self.analysis.middle_cat;
        self.leap = LeapWork { unit: MIDDLE_CAT_LEAP_UNITS[0], next: MIDDLE_CAT_LEAP_UNITS[2], height: r.height, dist: r.dist, thickness: r.thickness, ..Default::default() };
        self.vault.collide = false;
        self.play_vault_unit(MIDDLE_CAT_LEAP_UNITS[0], Vec3::ONE, 0.0);
    }

    /// `UnevenCliffOverJumpStatePl0010_enter` (`0x00BB21F0`): record 4's
    /// height / `kBaseHeightOfUnevenCliff` and distance /
    /// `kBaseDistanceOfUnevenCliff` scale the jump, played at 1 / the z
    /// scale (at least 0.8); with the ledge edge under 0.5 m the jump `0x9F`
    /// at once with the collision off, else the run-up `0x9E` (z from the
    /// distance − 0.5); the landing `0xA1` when the far side is high and
    /// thicker than 2 m, else `0xA0`.
    fn start_uneven_cliff(&mut self) {
        self.set(Act::UnevenCliff);
        let k = &self.lib.constants;
        let r = self.analysis.uneven;
        let base_d = k.freerun("kBaseDistanceOfUnevenCliff", 1.5);
        let y = r.height / k.freerun("kBaseHeightOfUnevenCliff", 1.0);
        let near = self.analysis.edge.is_some_and(|e| e < 0.5);
        let z = if near { r.dist / base_d } else { (r.dist - 0.5) / base_d };
        let rate = (1.0 / z).max(0.8);
        let next = if r.far_high && r.thickness > 2.0 { UNEVEN_CLIFF_UNITS[3] } else { UNEVEN_CLIFF_UNITS[2] };
        self.leap = LeapWork { next, thickness: r.thickness, scale: Vec3::new(1.0, y, z), rate, ..Default::default() };
        if near {
            self.leap.unit = UNEVEN_CLIFF_UNITS[1];
            self.vault.collide = false;
            self.play_vault_unit(UNEVEN_CLIFF_UNITS[1], self.leap.scale, 0.0);
        } else {
            self.leap.unit = UNEVEN_CLIFF_UNITS[0];
            self.vault.collide = true;
            self.play_vault_unit(UNEVEN_CLIFF_UNITS[0], Vec3::ONE, 0.0);
        }
    }

    /// `CatLeapStatePl0010_enter` (`0x00BA9690`): `0xCA`; the launch is
    /// fixed at 50° and 17 m/s (the `0x00D83250` result it computes first is
    /// overwritten); the start height kept. The collision stays on.
    fn start_cat_leap(&mut self) {
        self.set(Act::CatLeap);
        self.leap = LeapWork { unit: CAT_LEAP_UNITS[0], angle: 50f32.to_radians(), speed: 17.0, start_y: self.body.pos.y, ..Default::default() };
        self.vault.collide = true;
        self.play_vault_unit(CAT_LEAP_UNITS[0], Vec3::ONE, 0.0);
    }

    /// `0x00B893E0`: Raiden's up vector (normalised; +Y when it is not a
    /// direction). The exe builds the frame `+0xB0` as the rotation from +Y
    /// to it and hands it to the proxy (`0x008E29C0`).
    pub fn set_up(&mut self, up: Vec3) {
        self.up = up.try_normalize().unwrap_or(Vec3::Y);
    }

    /// Raiden's world rotation: the up frame, the yaw, the lean
    /// (`+0xB0` × the rotation `+0x90..+0x98`).
    pub fn body_rotation(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.up) * Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.roll)
    }

    /// The face under `pos` the pa15 scripts look for before the fall and
    /// the run (`0x00D59630` / `0x00D59E90`: `0x0090B130` from 1 m above to
    /// 5 m below, mask "Player"): its normal.
    pub fn tower_face_up(world: &CollisionWorld, pos: Vec3) -> Option<Vec3> {
        world.raycast_except(pos + Vec3::Y, Vec3::NEG_Y, 6.0, CollisionWorld::invisible_wall).map(|h| h.normal)
    }

    /// The tower fall (`0x00D59630` after phase event 3): Raiden placed at
    /// `pos` / `yaw` (the script's (259.23, 191.64, 270.53), 135°), his up
    /// from the face under him (`up`, from [`Self::tower_face_up`]; kept
    /// when none), `pl0010_908a` (`pha/pa15.dat`, add it to the library
    /// first) played directly as a scripted act. Returns the sounds.
    pub fn start_tower_fall(&mut self, pos: Vec3, yaw: f32, up: Option<Vec3>) -> Vec<(f32, String)> {
        let sounds = self.start_scripted(Act::Event);
        self.body.pos = pos;
        self.yaw = yaw;
        if let Some(u) = up {
            self.tower.face = u;
            self.set_up(u);
        }
        self.script_motion("pl0010_908a", 0.0, false);
        sounds
    }

    /// The tower run (`0x00D59E90` → `0x00B7FC20`: action `0xF9`, whose end
    /// (`0x00549250`) sets action `0x3A`): Raiden at `pos` / `yaw` with the
    /// face normal `up` as his up vector (`+0x3EC0` / `+0x3ED0`). The caller
    /// plays `0xF9`'s paired motion first (RAY's map, a scripted act).
    pub fn start_tower_run(&mut self, pos: Vec3, yaw: f32, up: Vec3) -> Vec<(f32, String)> {
        let sounds = self.start_scripted(Act::TowerRun);
        self.body.pos = pos;
        self.body.vel_y = 0.0;
        self.air_vel = Vec3::ZERO;
        self.yaw = yaw;
        self.roll = 0.0;
        self.set_up(up);
        self.tower = TowerWork { face: self.up, ..Default::default() };
        sounds
    }

    /// Off the tower (`0x00B8FB40`, action `0x3D`'s enter: up (0, 1, 0)).
    pub fn end_tower(&mut self) {
        self.set_up(Vec3::Y);
        self.roll = 0.0;
    }

    /// One frame of action `0x3A` (`0x00BA5250`; `dt` in frames, `+0x910`).
    /// Step 0 plays `0x4B2`; steps 1 / 3 move Raiden in his up frame
    /// (`0x00B7CF60`: up frame × yaw × (0, 0, d)) with the proxy's gravity
    /// off: forward 0.15 × 1.05 a frame, slowed by the stick pulled back past
    /// 200 (× (s − 200) · 0.00125 · 0.037 / 0.035 · 1.05) and sped up by it
    /// pushed past −200 (× 0.05 · 1.05); sideways along yaw + 90° by the
    /// stick's x past ±200 (× ∓0.05 · 1.05, step 3 ∓0.06); step 1 ends with
    /// the unit (`0x00A94CE0(0)`), step 2 plays `0x4B4`; in step 3 the lean
    /// `+0x928` eases (0.3 a frame) to (x − 200) · 0.00125 · −0.4363 (the
    /// body's roll). Every frame the up vector follows the face
    /// (`0x00B8F840(0.05)`). *Inferred*: the units' own root motion is not
    /// applied (the state moves Raiden itself).
    fn tower_run(&mut self, pad: &PadState, world: &CollisionWorld, dt: f32) {
        const SCALE: f32 = 1.05; // `DAT_018A80E0`
        let fy = pad.left.y.max(-1000.0);
        let sx = pad.left.x;
        match self.tower.step {
            0 => {
                self.play_id(TOWER_RUN_UNITS[0], 2.0);
                self.tower.lean = 0.3;
                self.tower.step = 1;
            }
            2 => {
                self.play_id(TOWER_RUN_UNITS[1], 2.0);
                self.tower.step = 3;
                self.tower.side = 0.0;
                self.roll = 0.0;
                self.tower.lean = 0.0;
            }
            _ => {}
        }
        if self.tower.step == 1 || self.tower.step == 3 {
            let last = self.tower.step == 3;
            self.tower_follow_face(world, 0.05, dt);
            let mut s = 0.15 * SCALE;
            if fy > 200.0 {
                s -= (fy - 200.0) * 0.00125 * if last { 0.035 } else { 0.037 } * SCALE;
            }
            if fy < -200.0 {
                s += (fy + 200.0) * -0.00125 * 0.05 * SCALE;
            }
            self.tower.speed = s;
            let (kr, kl) = if last { (-0.06, 0.06) } else { (-0.05, 0.05) };
            let mut side = 0.0;
            if sx > 200.0 {
                side = (sx - 200.0) * 0.00125 * kr * SCALE;
            }
            if sx < -200.0 {
                side += (sx + 200.0) * -0.00125 * kl * SCALE;
            }
            self.tower.side = side;
            let frame = Quat::from_rotation_arc(Vec3::Y, self.up);
            let fwd = frame * Quat::from_rotation_y(self.yaw) * Vec3::Z;
            let left = frame * Quat::from_rotation_y(wrap_angle(self.yaw + std::f32::consts::FRAC_PI_2)) * Vec3::Z;
            self.tower_move(world, fwd * (dt * s) + left * (side * dt));
            if last {
                let target = (sx - 200.0) * 0.00125 * -0.436_332_3;
                self.tower.lean += (target - self.tower.lean) * 0.3;
                self.roll = self.tower.lean;
            } else if self.player.cur.as_ref().is_some_and(|t| t.loops > 0 || t.finished()) {
                self.tower.step = 2;
            }
        }
        self.root_off = true;
    }

    /// The proxy on the tower: its capsule stands along the up vector (the
    /// exe turns the proxy, `0x008E29C0`); ours is vertical, so the body is
    /// moved as its foot sphere (radius 0.35, centred 0.35 up the up vector)
    /// swept with the displacement and sliding (*inferred*).
    fn tower_move(&mut self, world: &CollisionWorld, delta: Vec3) {
        let r = freerun::RADIUS;
        let mut c = self.body.pos + self.up * r;
        let mut rest = delta;
        for _ in 0..4 {
            if rest.length_squared() < 1e-10 {
                break;
            }
            match world.sweep_sphere_except(c, r, rest, CollisionWorld::invisible_wall) {
                None => {
                    c += rest;
                    break;
                }
                Some(h) => {
                    let len = rest.length();
                    let go = (h.t * len - 0.01).max(0.0) / len;
                    c += rest * go;
                    rest *= 1.0 - go;
                    rest -= h.normal * rest.dot(h.normal);
                }
            }
        }
        self.body.pos = c - self.up * r;
        self.body.vel_y = 0.0;
        self.body.grounded = false;
    }

    /// `0x00B8F840(rate)`: a ray along the up vector from 1 m above the feet
    /// to 0.3 m below ("player sliding"); its normal (else the face found at
    /// the start, `+0x3EC0`) pulls the up vector `+0x3ED0` toward it: the
    /// angle × rate^dt, at most dt degrees (`0x00DE2BC0`), then
    /// `0x00B893E0`.
    fn tower_follow_face(&mut self, world: &CollisionWorld, rate: f32, dt: f32) {
        let u = self.up;
        let n = world.raycast_except(self.body.pos + u, -u, 1.3, CollisionWorld::invisible_wall).map(|h| h.normal).unwrap_or(self.tower.face);
        let n = n.try_normalize().unwrap_or(Vec3::Y);
        let axis = u.cross(n);
        if axis.length_squared() > 0.001 {
            let angle = (u.dot(n).clamp(-1.0, 1.0).acos() * rate.powf(dt)).min(dt * 0.017_453_292);
            self.set_up(Quat::from_axis_angle(axis.normalize(), angle) * u);
        }
    }

    /// `0x00BB8D00(25)`: the ninja run with the stick and button, else Idle.
    fn dash_or_idle(&mut self, pad: &PadState, cam_yaw: f32) {
        let next = if self.moving(pad) && pad.held(action::NINJA_RUN) { Act::NinjaRun } else { Act::Idle };
        self.enter(next, pad, cam_yaw);
    }

    /// `DiveRollStatePl0010_enter` (`0x00BAA3F0`): `0x30`, the proxy's
    /// collision off (`+0x764` `+0x104` = 1), the turn parameters saved.
    fn start_dive_roll(&mut self) {
        self.set(Act::DiveRoll);
        self.surf = SurfaceWork { unit: DIVE_ROLL_UNITS[0], decay: 1.0, ..Default::default() };
        self.vault.collide = false;
        self.play_id(DIVE_ROLL_UNITS[0], 2.0);
    }

    /// `SlidingStatePl0010_enter` (`0x00BB17C0`): `0x2C`, the turn
    /// parameters saved (the collision stays on).
    fn start_sliding(&mut self) {
        self.set(Act::Sliding);
        self.surf = SurfaceWork { unit: SLIDING_UNITS[0], decay: 1.0, ..Default::default() };
        self.vault.collide = true;
        self.play_id(SLIDING_UNITS[0], 2.0);
    }

    /// One 60 Hz tick.
    pub fn tick(&mut self, pad: &PadState, cam_yaw: f32, world: &CollisionWorld) -> TickOut {
        let dt = 1.0 / FRAMES_PER_SECOND;
        self.tick += 1;
        self.act_time += dt;
        self.cam_yaw = cam_yaw;
        if self.invincible > 0.0 {
            self.invincible -= 1.0;
        }
        // The damage handler's per-frame window (`+0x2848`).
        self.damage.tick();
        let mut out = TickOut::default();
        // Input buffers (`0x00A9A4C0`).
        self.light_buffer = self.light_buffer.saturating_sub(1);
        self.strong_buffer = self.strong_buffer.saturating_sub(1);
        self.jump_buffer = self.jump_buffer.saturating_sub(1);
        self.parry_buffer = self.parry_buffer.saturating_sub(1);
        // `0x00B7A500`: Blade Mode is wanted while LT is held; inside a QTE
        // area only once LT has been held for 15 frames (the area's own LT
        // press goes first). Not read: the `+0x3860` block.
        let lt = pad.held(action::BLADE_MODE);
        if std::mem::take(&mut self.qte_area) {
            self.lt_frames = if lt { self.lt_frames + 1 } else { 0 };
            self.blade_wanted = self.lt_frames > 14;
        } else {
            self.lt_frames = 0;
            self.blade_wanted = lt;
        }
        if self.moving(pad) {
            self.stick_frames += 1;
        } else {
            self.stick_frames = 0;
        }
        // `+0xD30` and the stick commands (`0x00B84E50`).
        if let Some(d) = Self::stick_dir(pad, cam_yaw) {
            self.last_stick_yaw = Some(d.x.atan2(d.z));
        }
        self.stick_cmd.update(pad.stick_len2(), pad.left.x.atan2(-pad.left.y), self.last_stick_yaw.unwrap_or(self.yaw));
        self.light_held = if pad.held(action::LIGHT_ATTACK) { self.light_held + 1.0 } else { 0.0 };
        if pad.pressed(action::LIGHT_ATTACK) {
            self.light_buffer = BUFFER_TICKS;
            if (1..15).contains(&self.stick_frames) {
                if let Some(d) = Self::stick_dir(pad, cam_yaw) {
                    self.parry_buffer = BUFFER_TICKS;
                    self.parry_dir = d.x.atan2(d.z);
                }
            }
        }
        if pad.pressed(action::STRONG_ATTACK) {
            self.strong_buffer = BUFFER_TICKS;
        }
        if pad.pressed(action::JUMP) {
            self.jump_buffer = BUFFER_TICKS;
        }
        // Hit-stop: the pose holds (inputs keep buffering).
        if self.hit_stop > 0.0 {
            self.hit_stop -= 1.0;
            return out;
        }
        // Authored hit stops (`0x00ABB5E8`): `Flag0` bits 14 / 15 / 16 hold
        // every time group at 0.01 / 0.05 / 0.1 (2 frames, renewed while
        // the window lasts). Raiden's ordinary slashes carry none.
        let (f0_now, _) = self.player.flags();
        for (bit, rate) in [(0x4000u32, 0.01f32), (0x8000, 0.05), (0x10000, 0.1)] {
            if f0_now & bit != 0 {
                self.slow.hit_stop(2.0, rate);
            }
        }
        // `Pl0010::GroundTest` (`0x00B95720`): a hit within 0.5 m below
        // the feet keeps its point; without one the signed distance to the
        // last point (negative below it) — the landing reads it.
        match physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH) {
            Some(d) => self.last_ground = self.body.pos - Vec3::Y * d,
            None => {
                let v = self.body.pos - self.last_ground;
                self.ground_drop = if v.y < 0.0 { -v.length() } else { v.length() };
            }
        }
        // `0x00B95B30` (`Pl0000` +0x54): the free-run analysis
        // (DEVIATION: every frame, not only in free-run mode — only the
        // free-run states read it).
        self.analysis = freerun::Query { world, k: &self.lib.constants, pos: self.body.pos, fwd: Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()) }.analyze();
        // `0x00BC4200`: the deflect timer `+0x2BFC` runs down every frame.
        if self.deflect_hit > 0.0 {
            self.deflect_hit -= dt * FRAMES_PER_SECOND;
        }
        let k = self.lib.constants.clone();
        let moving = self.moving(pad);
        let dir = Self::stick_dir(pad, cam_yaw).filter(|_| moving);
        let target_yaw = dir.map(|d| d.x.atan2(d.z));
        // States the jump requests (`StateMachineContext_requestState`):
        // they take over after this frame's movement.
        let mut jump_request: Option<Act> = None;

        // --- State logic (before the motion step) ---
        match self.act {
            Act::Idle => {
                // `IdleStatePl0010` (`0x00BCA750` / `0x00BAB570`): the exe
                // never sheathes here by itself (no timer); a sheathe the
                // ninja run started ends when its motion has played.
                if self.dash_sheathing && self.player.overlay.is_none() {
                    self.finish_sheathe();
                }
                // The free-run Idle's turn request (`0x00BB8DD0`, priority
                // 75 over the ninja run's 25): with the stick and RT and the
                // stick 45° or more off the facing, `TurnStatePl0010` (0x29:
                // `0x00BB1EB0` / `0x00BCCAD0`) snaps the facing to the stick
                // for a frame (no motion); the run starts the frame after.
                let turn = match (self.ground_choice(pad), target_yaw) {
                    (Some(Act::NinjaRun), Some(t)) if self.idle_turned != Some(self.tick) => wrap_angle(t - self.yaw).abs() >= std::f32::consts::FRAC_PI_4,
                    _ => false,
                };
                if turn {
                    self.yaw = target_yaw.unwrap_or(self.yaw);
                    self.idle_turned = Some(self.tick + 1);
                } else if let Some(next) = self.ground_choice(pad) {
                    self.enter(next, pad, cam_yaw);
                }
            }
            Act::Walk | Act::Run => {
                // The walk / run input handlers (`0x00C0ED60` / `0x00C0EEF0`):
                // jumps, attacks, the ninja run and Blade Mode take over at
                // once; a walk goes on past 250 and turns into a run past
                // 900; a run goes on past 850, else both stop.
                let len2 = pad.stick_len2();
                match self.ground_choice(pad) {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    _ => {
                        if self.act == Act::Walk && self.run_allowed() && len2 > RUN_THRESHOLD * RUN_THRESHOLD {
                            self.enter(Act::Run, pad, cam_yaw);
                        } else if len2 <= if self.act == Act::Walk { WALK_KEEP2 } else { RUN_KEEP2 } {
                            self.enter(Act::Stop, pad, cam_yaw);
                        }
                    }
                }
                // Start motion → loop (steps 1 → 2: under 2 frames left).
                if matches!(self.act, Act::Walk | Act::Run) && self.player.cur.as_ref().is_some_and(|t| !t.looping && t.last_frame() - t.frame < 2.0) {
                    let id = match (self.act, self.drawn) {
                        (Act::Walk, false) => anim::WALK_LOOP,
                        (Act::Walk, true) => anim::WALK_LOOP_DRAWN,
                        (_, false) => anim::RUN_LOOP,
                        (_, true) => anim::RUN_LOOP_DRAWN,
                    };
                    self.play_id_fade(id, MOVE_LOOP_BLEND);
                }
                if let Some(t) = target_yaw {
                    self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
                }
            }
            Act::Stop => {
                // The stop (step 4..5): jumps / attacks / the ninja run take
                // over; past 900 the run starts again; at its end the action
                // ends (back to idle, `vtable +0x388`).
                match self.ground_choice(pad) {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    _ if self.run_allowed() && pad.stick_len2() > RUN_THRESHOLD * RUN_THRESHOLD => self.enter(Act::Run, pad, cam_yaw),
                    _ if self.player.finished() => self.enter(Act::Idle, pad, cam_yaw),
                    _ => {}
                }
            }
            Act::Land if !self.air.action_land => {
                // `LandingStatePl0010` (`0x00BDF1A0` / `0x00BCAA10`): with the
                // stick and the ninja-run button the run starts at once out
                // of `0x67` / `0x65` (not `0x64` / `0x6E`: at their end);
                // `0x64` without them goes to idle at once. Without the
                // button (Raiden is back in the actions: the landing action's
                // input `0x00C0F180`) attacks / jumps / Blade Mode take over
                // any time, movement at the move-cancel window or the unit's
                // cancel frame.
                let run_held = moving && pad.held(action::NINJA_RUN);
                let ended = self.player.finished() || self.land_unit.is_none();
                // `0x00BCAA10`: the run and a parkour may start at once out of
                // every unit but `0x64` / `0x66` / `0x68` / `0x69` / `0x6E`
                // (at their end); a parkour out of those at the unit's
                // cancel frame too.
                let quick = !matches!(self.land_unit, Some(0x64) | Some(0x66) | Some(0x68) | Some(0x69) | Some(0x6E));
                let (f0, _) = self.player.flags();
                let move_ok = f0 & flag0::MOVE_CANCEL != 0 || self.cancel_frame_reached();
                let parkour = (quick || ended || self.cancel_frame_reached()).then(|| self.parkour_kind(pad)).flatten();
                if let Some(kind) = parkour {
                    self.start_over_jump(kind);
                } else if run_held && (quick || ended) {
                    self.enter(Act::NinjaRun, pad, cam_yaw);
                } else if self.land_unit == Some(anim::NINJA_LAND) && !run_held {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if let Some(next) = self.ground_choice(pad).filter(|n| *n != Act::NinjaRun && (!matches!(n, Act::Walk | Act::Run) || move_ok)) {
                    self.enter(next, pad, cam_yaw);
                } else if ended {
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::NinjaStop => {
                let (f0, _) = self.player.flags();
                let unit_cancel = self.cancel_frame_reached();
                if (f0 & flag0::MOVE_CANCEL != 0 || unit_cancel || self.act_time > 0.25) && self.ground_choice(pad).is_some() {
                    let next = self.ground_choice(pad).unwrap();
                    self.enter(next, pad, cam_yaw);
                } else if self.player.finished() && !(self.act == Act::NinjaStop && self.prologue && self.drawn && self.player.overlay.is_some()) {
                    // (`0x00BAB570`: in the prologue the stop's end waits
                    // for the sheathe on layer 3 to end, or the blade in.)
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::NinjaRun => {
                let held = moving && pad.held(action::NINJA_RUN);
                // `DashStatePl0010_execute` (`0x00BDD4E0`): a release starts
                // the 10-frame timer `+0x38`; the run stops only when it runs
                // out with the input still released.
                let mut leave = false;
                if held {
                    self.dash_release = 0.0;
                } else {
                    if self.dash_release <= 0.0 {
                        self.dash_release = DASH_RELEASE_SECONDS;
                    }
                    self.dash_release -= dt;
                    leave = self.dash_release <= 0.0;
                }
                // The post-slash timer `+0x90` (`0x00BDD4E0`): counting down
                // (frozen while the deflect state `+0x1078` is 5: not in the
                // port), at 0 the blade sheathes (`0x00BA9BF0` with 0). The
                // deflect's end `+0x2C00` sheathes at once too (no deflect
                // stance in the port).
                let mut sheathe_now = false;
                // The deflect machine (`0x00B7D1B0`), only while a loop of
                // either gear plays (`0x3B` / `0x3C` / `0x40` / `0x41`).
                let frames = dt * FRAMES_PER_SECOND;
                let in_loop = self.dash_loop && !self.player.name().ends_with("_6010") && !self.player.name().ends_with("_6018");
                if self.deflecting {
                    // The hip layer follows the run's frame.
                    let f = self.player.frame() + frames;
                    if let Some(a) = self.player.aux.iter_mut().find(|a| a.layer == 2) {
                        a.track.frame = f.min(a.track.last_frame());
                    }
                    self.deflect_timer -= frames;
                    if self.deflect_now {
                        self.deflect_timer = DEFLECT_FRAMES;
                    }
                    if self.deflect_timer < 0.0 || !in_loop {
                        self.deflecting = false;
                        self.player.fade_aux(1, 4.0);
                        self.player.fade_aux(2, 4.0);
                        sheathe_now = true;
                    }
                } else if in_loop && self.deflect_hit > 0.0 {
                    // State 4 → 5: the pose (blend 2 frames, flags
                    // `0x40200`), the hips (blend 8 frames, the run's frame
                    // + 1), the prologue's sheath back on the hip.
                    // DEVIATION: the exe swaps `0x4A5` / `0x4A6` (two
                    // near-equal constant hip poses) on layer 2 every frame
                    // through `+0x10A0`; `0x4A5` is held. Its event
                    // `vtable +0x3E0(0x2B)` and the rumble on a renewal
                    // (`0x00DDA360`) are not ported.
                    self.deflecting = true;
                    self.deflect_timer = DEFLECT_FRAMES;
                    if let Some(t) = self.unit_track(0x49F) {
                        self.player.play_aux(1, t, 2.0);
                    }
                    let f = self.player.frame() + frames;
                    if let Some(mut h) = self.unit_track(0x4A5) {
                        h.frame = f.min(h.last_frame());
                        self.player.play_aux(2, h, 8.0);
                    }
                    self.sheath_in_hand = false;
                }
                self.deflect_now = false;
                // (The post-slash timer is frozen while the pose plays.)
                if self.dash_sheathe_timer > 0.0 && !self.deflecting {
                    self.dash_sheathe_timer -= dt;
                    if self.dash_sheathe_timer <= 0.0 {
                        self.dash_sheathe_timer = -1.0;
                        sheathe_now = true;
                    }
                }
                if sheathe_now {
                    if self.drawn && !self.dash_sheathing {
                        self.start_dash_sheathe(false);
                    }
                } else {
                    // X slashes without leaving the run (the X bit of
                    // `+0xCFC`, not during the start motion `0x36` / `0x37`):
                    // `0x29A` / `0x29B` on layer 4 (blend 4 frames), `0x146`
                    // on layer 3 and the gear's hip layer on 5
                    // (`0x00BA9A40`), alternating: the other one while one
                    // plays. The blade is drawn (`+0xB74` = 0), a sheathe
                    // stops (`+0x78` = 0), the prologue's sheath goes back
                    // on the hip, the timer is off.
                    // A slash playing takes the next one only in its `Flag0`
                    // bit-1 window (`FUN_00A8C760(1)`; `3F60` from 0.25 s,
                    // `3F61` from 0.18 s), which caps how fast presses
                    // slash; until then the press waits in its buffer.
                    let slash_ready = self.player.overlay.as_ref().is_none_or(|t| !(t.name.ends_with("_3f60") || t.name.ends_with("_3f61")) || t.seq.flags_at(t.seconds()).0 & flag0::COMBO != 0);
                    let pressed = self.light_buffer > 0 && slash_ready && !self.player.name().ends_with("_6000");
                    // A slash ended without a new press: the blade stays
                    // drawn, the timer starts (2 s) and layers 4 / 5 fade
                    // over 5 frames.
                    if self.dash_slashing && self.player.overlay.is_none() && !pressed {
                        self.dash_slashing = false;
                        self.dash_sheathe_timer = DASH_SHEATHE_DELAY;
                        self.player.fade_aux(5, 5.0);
                    }
                    if pressed {
                        self.light_buffer = 0;
                        let id = if self.player.overlay_name().is_some_and(|n| n.ends_with("_3f60")) { anim::DASH_SLASH[1] } else { anim::DASH_SLASH[0] };
                        if let Some(t) = self.unit_track(id) {
                            // `0x00BDD4E0` also restarts layer 3 for a buffered
                        // combo accepted during either slash's Flag0 window.
                        let fresh = !self.dash_slashing || self.player.overlay_name().is_some_and(|n| n.ends_with("_3f60") || n.ends_with("_3f61"));
                            self.player.play_overlay(t, 4.0);
                            self.player.overlay_layer = 4;
                            if fresh {
                                if let Some(h) = self.unit_track(anim::DASH_HELPER) {
                                    self.player.play_aux(3, h, 0.0);
                                }
                            }
                            self.play_dash_hips();
                            self.drawn = true;
                            self.dash_sheathing = false;
                            self.dash_slashing = true;
                            self.sheath_in_hand = false;
                            self.dash_sheathe_timer = -1.0;
                        }
                    }
                    // A sheathe on layer 3 that has played (`0x482` /
                    // `0x483` ended): the blade is in.
                    if self.dash_sheathing && self.player.overlay.is_none() {
                        self.finish_sheathe();
                    }
                }
                if self.jump_buffer > 0 {
                    self.enter(Act::Jump { ninja: true }, pad, cam_yaw);
                } else if self.strong_buffer > 0 {
                    self.enter(Act::Attack { chain: Chain::Strong, step: 0 }, pad, cam_yaw);
                } else if leave {
                    let next = if moving { Act::Run } else { Act::NinjaStop };
                    self.enter(next, pad, cam_yaw);
                } else {
                    // Gear-up: `+0x44` counts the held run while the loop
                    // plays; at 100 frames the gear goes to 3 through
                    // `0x3D` / `0x3E` (EST 9 and 8 with it), `+0x48` waits 1 s.
                    if self.dash_loop && held {
                        if self.gear_wait <= 0.0 {
                            if self.gear < 3 {
                                self.gear_time += dt;
                                if self.gear_time >= GEAR_UP_SECONDS {
                                    self.gear = 3;
                                    self.gear_time = 0.0;
                                    self.gear_wait = GEAR_UP_WAIT;
                                    self.dash_loop = false;
                                    let id = self.by_foot_phase(anim::NINJA_GEAR_UP);
                                    self.play_id(id, 0.0);
                                    self.fx.push(FxEvent { est: 9, at: FxAt::Root });
                                    self.fx.push(FxEvent { est: 8, at: FxAt::Root });
                                }
                            }
                        } else {
                            self.gear_wait = (self.gear_wait - dt).max(0.0);
                        }
                    }
                    // `FUN_00BAA0F0`: the start motion or the gear-up ended →
                    // the gear's loop.
                    if !self.dash_loop && self.player.finished() {
                        self.play_dash_loop(5.0);
                    }
                    // The lean (`+0x58`): the remaining turn angle (`+0x9F0`,
                    // degrees) less `kThresholdAngleOfRotation` outside it,
                    // clamped to ±60, eased 0.2 a frame into the blend node.
                    let remaining = target_yaw.map_or(0.0, |t| wrap_angle(t - self.yaw).to_degrees());
                    let thr = k.threshold_angle_of_rotation;
                    let mut a = remaining;
                    if a >= thr {
                        a -= thr;
                    } else if a <= -thr {
                        a += thr;
                    }
                    let a = a.clamp(-super::motion::LEAN_RANGE, super::motion::LEAN_RANGE);
                    self.lean += (a - self.lean) * LEAN_EASE;
                    let lean = self.lean * LEAN_SIGN;
                    if let Some(l) = self.player.lean.as_mut() {
                        l.param = lean;
                    }
                    if let Some(t) = target_yaw {
                        // `DashStatePl0010_execute` (`0x00BDD4E0`): during the
                        // start motions (map 0x36 / 0x37) rate 0.3, max π, no
                        // threshold; then constant +0x168 / +0x16C° /
                        // threshold +0x154°.
                        let starting = self.lib.map.get(anim::NINJA_START).is_some_and(|u| self.player.is(&u.motion));
                        let (rate, max, thr) = if starting {
                            (0.3, std::f32::consts::PI, 0.0)
                        } else {
                            (k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), k.threshold_angle_of_rotation.to_radians())
                        };
                        // Reversals by a stick flick are the QuickTurn below;
                        // a slow swing turns at the run's rate.
                        self.yaw = turn_toward(self.yaw, t, rate, max, thr);
                    }
                    // `0x00BDE458`: no slash (`0x29A` / `0x29B`) playing →
                    // the parkour request (`0x00BB8AE0`, priority 100).
                    if let Some(kind) = self.parkour_kind(pad).filter(|_| !self.dash_slashing) {
                        self.start_over_jump(kind);
                    } else if self.quick_turn_wanted(pad, dt) {
                        self.enter(Act::QuickTurn, pad, cam_yaw);
                    }
                }
            }
            Act::QuickTurn => {
                // `0x00BCC570`: at the unit's end `Pl0010_requestDashOrIdle`.
                if self.player.finished() {
                    let next = if moving && pad.held(action::NINJA_RUN) { Act::NinjaRun } else { Act::Idle };
                    self.enter(next, pad, cam_yaw);
                }
            }
            Act::HighJump { anyway } => {
                // `0x00BDEB40` / `0x00BDCC40` and `0x00BCA620` /
                // `0x00BC9690`.
                let dt = dt;
                let run_held = moving && pad.held(action::NINJA_RUN);
                if !self.high.air && self.player.finished() {
                    // The take-off's end: the air unit (flag 0x80).
                    self.high.air = true;
                    self.play_id(HIGH_JUMP_UNITS[1], 2.0);
                    self.root_off = true;
                }
                let air = self.high.air;
                if air {
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                    }
                    self.high.t += dt;
                }
                let speed_rate = k.freerun("kSpeedRateOfHighObstacle", 1.5) * self.high.scale;
                // A gap jump in range stops the high jump's hold (the high
                // jump only past 0.1 s).
                if (anyway || self.high.t > 0.1) && (self.analysis.short_cliff.in_range || self.analysis.long_cliff.in_range) {
                    self.high.cliff_near = true;
                }
                // At the air unit's frame 8 the wall request (`0x00BD3620`,
                // 100).
                let mut leave = false;
                if air && !self.high.wall_checked && self.player.frame() >= 8.0 {
                    self.high.wall_checked = true;
                    leave = self.wall_request(pad, world);
                }
                if !anyway && !leave {
                    if !air || self.high.t <= 1.0 {
                        self.high.let_go = !moving || self.high.cliff_near;
                    }
                    if self.high.let_go && self.high.step.y < 0.0 {
                        // `0x00BB91F0`: the collision back; FreeFall without
                        // ground within 0.36 m, else Landing.
                        self.vault.collide = true;
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        } else {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        }
                        leave = true;
                    }
                }
                if !leave && air {
                    // The flight: (cos a, sin a) · speed · t · rate, the
                    // gravity's drop `+0x4C` += g · dt² · rate² a frame.
                    let t = self.high.t;
                    let x = self.high.angle.cos() * self.high.speed * t * speed_rate;
                    let y = self.high.angle.sin() * self.high.speed * t * speed_rate;
                    self.high.drop -= physics::FREERUN_GRAVITY * dt * dt * speed_rate * speed_rate;
                    self.high.step = Vec3::new(0.0, (y - self.high.y) + self.high.drop, x - self.high.x);
                    self.high.x = x;
                    self.high.y = y;
                    if t > if anyway { 1.0 / 3.0 } else { 1.0 } {
                        self.high.may_land = true;
                    }
                }
                if !leave {
                    let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                    if self.high.may_land && (ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded) && self.high.step.y <= 0.0 {
                        self.vault.collide = true;
                        self.enter(Act::Land, pad, cam_yaw);
                    } else if air && self.player.finished() {
                        // `0x00BB90C0`.
                        self.vault.collide = true;
                        let free_fall = ground.is_none_or(|d| d >= k.need_height_free_fall);
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::Cliff { long } => {
                // The executes (`0x00BDF390` / `0x00BE0C60`): the parkour
                // turn; the short cliff stops turning in `Flag0` bit 28 and
                // notes a released stick / button (`0x00BB9020`).
                let (f0, _) = self.player.flags();
                let turning = long || f0 & (1 << 28) == 0;
                if let (true, Some(t)) = (turning, target_yaw) {
                    self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                }
                let run_held = moving && pad.held(action::NINJA_RUN);
                if !long {
                    self.cliff.released = !run_held;
                }
                if long {
                    // `0x00BCAC70`: the first unit's end → the second (rate,
                    // root scale, collision off); its end → FreeFall /
                    // Landing (`0x00BB90C0`).
                    if !self.cliff.second && self.player.finished() {
                        self.cliff.second = true;
                        let s = self.cliff.scale;
                        let unit = self.cliff.second_unit;
                        self.cliff.rate = if 1.0 / s < 1.0 { 1.0 } else { 1.0 / s };
                        self.play_vault_unit(unit, Vec3::new(s, 1.0, s), 0.0);
                        self.vault.collide = false;
                    } else if self.cliff.second && self.player.finished() {
                        // (The proxy resolves its penetration when it is
                        // back: `depenetrate` stands in.)
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        let free_fall = ground.is_none_or(|d| d >= k.need_height_free_fall);
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                } else if self.player.finished() {
                    // `0x00BCC5F0` at the unit's end: another hop while the
                    // second-hop record holds and the stick and button do;
                    // else the collision back, FreeFall without ground in
                    // reach, the ninja run / Idle (50) and a parkour (100).
                    let rec = self.analysis.second_cliff;
                    if rec.valid && !self.cliff.released {
                        let fade = 2.0;
                        self.play_cliff_hop(rec, false, fade);
                    } else {
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        let free_fall = ground.is_none_or(|d| d >= k.need_height_free_fall);
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if let Some(kind) = self.parkour_kind(pad) {
                            self.start_over_jump(kind);
                        } else if run_held {
                            self.enter(Act::NinjaRun, pad, cam_yaw);
                        } else {
                            self.enter(Act::Idle, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::DiveRoll => {
                // `DiveRollStatePl0010` execute (`0x00BDE500`): when `0x30`
                // passes frame 6, the dive-roll turn (`kTurnRateForDiveRoll`,
                // `kTurnMaxAngleForDiveRoll` taken as radians, unconverted
                // like the exe) and the stick yaw, once. (Before it the
                // saved parameters and the stale yaw: no turn here,
                // *inferred*. The foot effects are not ported.)
                if self.surf.unit == DIVE_ROLL_UNITS[0] && !self.surf.turned && self.player.frame() >= 6.0 {
                    self.surf.turned = true;
                    if target_yaw.is_some() {
                        self.surf.target = target_yaw;
                    }
                }
                if let (true, Some(t)) = (self.surf.turned, self.surf.target) {
                    self.yaw = turn_toward(self.yaw, t, k.freerun("kTurnRateForDiveRoll", 0.1), k.freerun("kTurnMaxAngleForDiveRoll", 0.05), 0.0);
                }
                // The post (`0x00BCA190`).
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let near = self.body.grounded || ground.is_some_and(|d| d < k.need_height_free_fall);
                let mut step_done = false;
                let mut next: Option<Act> = None;
                if self.surf.unit == DIVE_ROLL_UNITS[0] && self.player.finished() {
                    // The roll's end: the collision back; on (or near) the
                    // ground the landing, else the fall with the velocity
                    // of the moment (`+0x560`; here the roll's last
                    // displacement / dt, *inferred*).
                    self.vault.collide = true;
                    self.body.pos = physics::depenetrate(world, self.body.pos);
                    if near {
                        self.surf.unit = DIVE_ROLL_UNITS[2];
                    } else {
                        self.surf.vel = self.surf.last_vel;
                        self.air_vel = Vec3::new(self.surf.vel.x, 0.0, self.surf.vel.z);
                        self.surf.unit = DIVE_ROLL_UNITS[1];
                    }
                    let u = self.surf.unit;
                    self.play_id(u, 2.0);
                    step_done = true;
                }
                if self.surf.unit == DIVE_ROLL_UNITS[2] && self.player.finished() {
                    // Dash / idle (25); FreeFall (100) without ground near.
                    next = Some(if near { Act::Idle } else { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } });
                    step_done = true;
                }
                if step_done {
                    if let Some(kind) = self.parkour_after(pad, freerun::kind::DIVE_ROLL) {
                        if !matches!(next, Some(Act::Fall { .. })) {
                            self.start_over_jump(kind);
                            next = None;
                        }
                    }
                }
                match next {
                    Some(Act::Idle) => self.dash_or_idle(pad, cam_yaw),
                    Some(a) => self.enter(a, pad, cam_yaw),
                    None => {}
                }
                if self.act == Act::DiveRoll && self.surf.unit == DIVE_ROLL_UNITS[1] {
                    // In the air: the stored horizontal speed along the
                    // facing (`0x00B8AD30`), decaying by
                    // `kDeclineRateForFreeFall` a frame; near the ground the
                    // landing.
                    if near {
                        self.surf.unit = DIVE_ROLL_UNITS[2];
                        self.play_id(DIVE_ROLL_UNITS[2], 2.0);
                        self.air_vel = Vec3::ZERO;
                    } else {
                        self.surf.decay *= k.decline_rate_for_free_fall;
                        let speed = Vec2::new(self.surf.vel.x, self.surf.vel.z).length();
                        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
                        self.air_vel = fwd * speed * self.surf.decay;
                    }
                }
            }
            Act::MiddleCatLeap => {
                // Execute (`0x00BDF590`): `0xAD`'s end → `0xAE` scaled by
                // (distance, height, distance); `0xAE`'s end → the last unit;
                // outside `0xAE` the wall request (100).
                self.air_vel = Vec3::ZERO;
                let ended = self.player.finished();
                let mut done = false;
                if self.leap.unit == MIDDLE_CAT_LEAP_UNITS[0] && ended {
                    self.leap.unit = MIDDLE_CAT_LEAP_UNITS[1];
                    let s = Vec3::new(self.leap.dist, self.leap.height, self.leap.dist);
                    self.play_vault_unit(MIDDLE_CAT_LEAP_UNITS[1], s, 0.0);
                } else if self.leap.unit == MIDDLE_CAT_LEAP_UNITS[1] && ended {
                    self.leap.last = true;
                    self.leap.unit = self.leap.next;
                    let u = self.leap.unit;
                    self.play_vault_unit(u, Vec3::ONE, 0.0);
                }
                if self.leap.unit != MIDDLE_CAT_LEAP_UNITS[1] && self.wall_request(pad, world) {
                    done = true;
                }
                // Post (`0x00BCAEE0`, slot 6 `0x00BCB030`): the last unit's end:
                // off the ground the end check, on it a parkour (100) then
                // the ninja run / Idle (100, later: it wins); in its cancel
                // window the parkour turn, a parkour (100) and the ninja run
                // only (100, later).
                if !done && self.leap.last {
                    let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                    let on = ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded;
                    if self.player.finished() || self.leap.ended {
                        self.leap.ended = true;
                        if on {
                            self.dash_or_idle(pad, cam_yaw);
                        } else if let Some(a) = self.parkour_end_check(world) {
                            let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                            self.enter(a, pad, cam_yaw);
                        }
                    } else if self.cancel_frame_reached() {
                        if let Some(t) = target_yaw {
                            self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                        }
                        if moving && pad.held(action::NINJA_RUN) {
                            self.enter(Act::NinjaRun, pad, cam_yaw);
                        } else if let Some(kind) = self.parkour_kind(pad) {
                            self.start_over_jump(kind);
                        }
                    }
                }
            }
            Act::UnevenCliff => {
                // Execute (`0x00BE0E30`).
                self.air_vel = Vec3::ZERO;
                let ended = self.player.finished();
                let frame = self.player.frame();
                let mut next: Option<Act> = None;
                if self.leap.unit == UNEVEN_CLIFF_UNITS[0] && ended {
                    // The run-up's end: the jump at the rate, scaled, the
                    // collision off.
                    self.leap.unit = UNEVEN_CLIFF_UNITS[1];
                    self.vault.collide = false;
                    let s = self.leap.scale;
                    self.play_vault_unit(UNEVEN_CLIFF_UNITS[1], s, 0.0);
                } else if self.leap.unit == UNEVEN_CLIFF_UNITS[1] && ended {
                    // The jump's end: the landing, or `0xA2` running on.
                    if self.leap.run_on {
                        self.leap.next = UNEVEN_CLIFF_UNITS[4];
                    }
                    self.leap.unit = self.leap.next;
                    let u = self.leap.unit;
                    self.play_vault_unit(u, Vec3::ONE, 0.0);
                } else if self.leap.unit == self.leap.next && ended {
                    next = self.parkour_end_check(world);
                }
                let unit = self.leap.unit;
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                if unit == UNEVEN_CLIFF_UNITS[2] && frame >= 20.0 && next.is_none() && (ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded) {
                    // From `0xA0`'s frame 20: Landing (50; slot 6 `0x00BB23E0` the same).
                    if !self.vault.collide {
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                    }
                    next = Some(Act::Land);
                }
                if unit == UNEVEN_CLIFF_UNITS[2] && frame <= 5.0 && self.leap.thickness > 0.35 {
                    // A parkour ahead in `0xA0`'s first 5 frames: run on from here.
                    if let Some(kind) = self.parkour_kind(pad) {
                        if kind != 0xC {
                            self.leap.at = frame;
                            self.leap.run_on = true;
                            self.leap.found = true;
                        }
                    }
                }
                if matches!(unit, 0xA0 | 0xA1) {
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                    }
                    if self.leap.run_on && next.is_none() {
                        self.leap.unit = UNEVEN_CLIFF_UNITS[4];
                        self.leap.next = UNEVEN_CLIFF_UNITS[4];
                        let at = self.leap.at;
                        self.play_vault_unit(UNEVEN_CLIFF_UNITS[4], Vec3::ONE, at);
                    }
                }
                let unit = self.leap.unit;
                let frame = self.player.frame();
                let early = matches!(unit, 0x9E | 0x9F) || (matches!(unit, 0xA0 | 0xA1) && frame <= 5.0);
                if early {
                    // `+0x38`: the stick released, or a parkour ahead.
                    self.leap.run_on = !moving || self.leap.found;
                }
                if next.is_none() && (!matches!(unit, 0x9E | 0x9F) || frame <= 5.0) && self.wall_request(pad, world) {
                    // The wall state took over.
                } else if let Some(a) = next {
                    let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                    self.enter(a, pad, cam_yaw);
                }
            }
            Act::CatLeap => {
                // Execute (`0x00BDD2F0`): the wall request (100) every frame;
                // in the air unit the turn (ninja-run rate / angle, the
                // rotation threshold), the flight (cos, sin)(50°) · 17 · t in
                // Raiden's frame under the proxy's gravity; may land once
                // descending after 1/30 s. (Its FreeFall below the start
                // height is tied to `0x5E`'s end, a jump unit, so never here.)
                if self.wall_request(pad, world) {
                    // The wall state took over.
                } else {
                    self.air_vel = Vec3::ZERO;
                    if self.leap.air {
                        if let Some(t) = target_yaw {
                            self.yaw = turn_toward(self.yaw, t, k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), k.threshold_angle_of_rotation.to_radians());
                        }
                        let t = self.leap.t;
                        let x = self.leap.angle.cos() * self.leap.speed * t;
                        let y = self.leap.angle.sin() * self.leap.speed * t;
                        self.leap.step = Vec3::new(0.0, y - self.leap.y, x - self.leap.x);
                        self.leap.x = x;
                        self.leap.y = y;
                        if t > 1.0 / 30.0 && self.body.vel_y < 0.0 {
                            self.leap.may_land = true;
                        }
                        self.leap.t += dt;
                    }
                    // Post (`0x00BA97C0`): `0xCA` → `0xCB` → the air unit `0xCC`
                    // (root flag 0x80); may land: the stick yaw, ground within
                    // 0.36 m or grounded → Landing (100).
                    let ended = self.player.finished();
                    if self.leap.unit == CAT_LEAP_UNITS[0] && ended {
                        self.leap.unit = CAT_LEAP_UNITS[1];
                        self.play_vault_unit(CAT_LEAP_UNITS[1], Vec3::ONE, 0.0);
                    } else if self.leap.unit == CAT_LEAP_UNITS[1] && ended && !self.leap.air {
                        self.leap.air = true;
                        self.leap.unit = CAT_LEAP_UNITS[2];
                        self.play_vault_unit(CAT_LEAP_UNITS[2], Vec3::ONE, 0.0);
                        self.root_off = true;
                    }
                    if self.leap.may_land {
                        let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                        if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::WallPop => {
                // Execute (`0x00BE1450`): velocities 0, the stick yaw (the
                // turn with the parameters in force is not ported). Post
                // (`0x00BCD000`): the unit's end → the end check; past
                // frame 35 ground within 0.36 m or grounded → Landing (100,
                // after it).
                self.air_vel = Vec3::ZERO;
                let mut next = None;
                if self.player.finished() {
                    next = self.parkour_end_check(world);
                }
                if self.player.frame() >= 35.0 {
                    let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                    if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                        if !self.vault.collide {
                            self.vault.collide = true;
                            self.body.pos = physics::depenetrate(world, self.body.pos);
                        }
                        next = Some(Act::Land);
                    }
                }
                if let Some(a) = next {
                    let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                    self.enter(a, pad, cam_yaw);
                }
            }
            Act::WallGrab { over } => {
                // Execute (`0x00BE1300` / `0x00BE11B0`): velocities 0; a gap
                // jump in range marks `+0x3C`; during the first unit and
                // `0xC6`'s frames 0..21 `+0x34` = stick released or `+0x3C`.
                self.air_vel = Vec3::ZERO;
                if self.analysis.short_cliff.in_range || self.analysis.long_cliff.in_range {
                    self.wall.gap = true;
                }
                let first = if over { WALL_GRAB_UNITS[0] } else { WALL_GRAB_UNITS[1] };
                let frame = self.player.frame();
                if self.wall.unit == first || (self.wall.unit == WALL_GRAB_UNITS[2] && frame <= 21.0) {
                    self.wall.let_go = !moving || self.wall.gap;
                }
                // Post (`0x00BCCEE0` / `0x00BCCDC0`): the first unit's end →
                // `0xC6` when not let go and `+0x38` (never set: `0xC7` in
                // practice), else `0xC7`.
                let ended = self.player.finished();
                if self.wall.unit == first && ended {
                    self.wall.unit = WALL_GRAB_UNITS[3];
                    self.play_id(WALL_GRAB_UNITS[3], 0.0);
                } else if matches!(self.wall.unit, 0xC6 | 0xC7) && ended {
                    // The execute's wall request (100), then the post's end
                    // check (100, later: it wins when it asks).
                    let wall = self.wall_candidate(pad, world);
                    if let Some(kind) = wall {
                        self.wall_pre_move(kind, world);
                    }
                    match self.parkour_end_check(world) {
                        Some(a) => {
                            let a = if let Act::Fall { .. } = a { Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) } } else { a };
                            self.enter(a, pad, cam_yaw);
                        }
                        None => {
                            if let Some(kind) = wall {
                                self.start_wall(kind);
                            }
                        }
                    }
                }
            }
            Act::Sliding => {
                // `SlidingStatePl0010` execute (`0x00BB1870`): the stick yaw
                // every frame, the turn at `kTurnRateForSliding` /
                // `kTurnMaxAngleForSliding` degrees.
                if target_yaw.is_some() {
                    self.surf.target = target_yaw;
                }
                if let Some(t) = self.surf.target {
                    self.yaw = turn_toward(self.yaw, t, k.freerun("kTurnRateForSliding", 0.1), k.freerun("kTurnMaxAngleForSliding", 0.04).to_radians(), 0.0);
                }
                // The post (`0x00BCC900`).
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let near = self.body.grounded || ground.is_some_and(|d| d < k.need_height_free_fall);
                let mut left = false;
                if self.surf.unit == SLIDING_UNITS[0] && self.player.finished() {
                    self.surf.unit = SLIDING_UNITS[1];
                    self.play_id(SLIDING_UNITS[1], 2.0);
                    self.surf.sliding = true;
                }
                if matches!(self.surf.unit, 0x2E | 0x2F) && self.player.finished() {
                    if near {
                        self.dash_or_idle(pad, cam_yaw);
                    } else {
                        self.enter(Act::Fall { ninja: moving && pad.held(action::NINJA_RUN) }, pad, cam_yaw);
                    }
                    left = true;
                }
                if !left && self.surf.sliding && self.analysis.slide_room {
                    // Out from under: the end, `0x2F` airborne (`0x00B7E4F0`),
                    // else `0x2E` (a request of the unit already playing
                    // does not restart it, *inferred*), and a parkour ahead
                    // (100).
                    let end = if near { SLIDING_UNITS[2] } else { SLIDING_UNITS[3] };
                    if self.surf.unit != end {
                        self.surf.unit = end;
                        self.play_id(end, 2.0);
                    }
                    if let Some(kind) = self.parkour_after(pad, freerun::kind::SLIDING) {
                        self.start_over_jump(kind);
                    }
                }
            }
            Act::Vault => {
                // Both execute: the turn toward the stick at
                // `kParkourInterpolateTurnRate` / `MaxAngle` (`+0x4180` /
                // `+0x417C`, no threshold; `0x00B8AF00` only with the stick
                // past `kLowerLimitOfWalk`).
                if let Some(t) = target_yaw {
                    self.yaw = turn_toward(self.yaw, t, k.parkour_turn_rate, k.parkour_turn_max_angle.to_radians(), 0.0);
                }
                let frame = self.player.cur.as_ref().map_or(0.0, |t| t.frame);
                let run_held = moving && pad.held(action::NINJA_RUN);
                let ground = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
                let free_fall = !self.body.grounded && ground.is_none_or(|d| d >= k.need_height_free_fall);
                // `0x00BDF6E0`: the wall request (100) every frame with no
                // request pending (and at `0xAB` frame 20).
                let walled = self.vault.middle && self.wall_request(pad, world);
                if walled {
                    // The wall state took over.
                } else if !self.vault.middle {
                    // `0x00BDF470`: the proxy collides again from frame 10;
                    // `0x00BCADE0` at the unit's end: FreeFall (100) without
                    // ground within `kNeedHeightFreeFall`, else the ninja run
                    // or Idle (`0x00BB8D00`, 50).
                    if frame >= 10.0 && !self.vault.collide {
                        // (The proxy resolves its penetration when it is
                        // back: `depenetrate` stands in.)
                        self.vault.collide = true;
                        self.body.pos = physics::depenetrate(world, self.body.pos);
                    }
                    if self.player.finished() {
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if run_held {
                            self.enter(Act::NinjaRun, pad, cam_yaw);
                        } else {
                            self.enter(Act::Idle, pad, cam_yaw);
                        }
                    }
                } else {
                    // `0x00BDF6E0`.
                    let v = self.vault;
                    if v.unit == anim::MIDDLE_JUMP_OFF && self.player.finished() {
                        self.vault.unit = anim::MIDDLE_JUMP_OVER;
                        self.play_vault_unit(anim::MIDDLE_JUMP_OVER, Vec3::new(1.0, v.height_scale, 1.0), 0.0);
                    } else if v.unit == anim::MIDDLE_JUMP_OVER && self.player.finished() {
                        self.vault.last = true;
                        let next = if v.run_on { anim::MIDDLE_JUMP_RUN } else { v.next_unit() };
                        self.vault.unit = next;
                        self.play_vault_unit(next, Vec3::ONE, 0.0);
                    }
                    let v = self.vault;
                    let down = v.last && v.unit == anim::MIDDLE_JUMP_DOWN;
                    if down && frame <= 5.0 && v.thickness > 0.35 {
                        // A parkour ahead within its first 5 frames: run on
                        // at this frame (`0x00B8B610` ≠ 0 / `0xC`).
                        if self.moving(pad) && pad.held(action::NINJA_RUN) && !matches!(self.analysis.kind(), freerun::kind::NONE) {
                            self.vault.switch_frame = frame;
                            self.vault.run_on = true;
                            self.vault.found = true;
                        }
                    }
                    if v.last && matches!(v.unit, anim::MIDDLE_JUMP_DOWN | anim::MIDDLE_JUMP_ONTO) && self.vault.run_on {
                        self.vault.unit = anim::MIDDLE_JUMP_RUN;
                        let at = self.vault.switch_frame;
                        self.play_vault_unit(anim::MIDDLE_JUMP_RUN, Vec3::ONE, at);
                    }
                    let early = !v.last || frame <= 5.0;
                    if early && self.vault.unit != anim::MIDDLE_JUMP_RUN {
                        self.vault.run_on = self.moving(pad) || self.vault.found;
                    }
                    // `0x00BCB0F0` / `0x00BACA50`: the last unit's end →
                    // FreeFall as above, else Landing when the ground is
                    // within 0.36 m or the proxy stands.
                    if self.vault.last && self.player.finished() {
                        self.vault.ended = true;
                        self.vault.collide = true;
                        if free_fall {
                            self.enter(Act::Fall { ninja: run_held }, pad, cam_yaw);
                        } else if ground.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
                            self.enter(Act::Land, pad, cam_yaw);
                        }
                    }
                }
            }
            Act::Jump { ninja: false } | Act::Fall { ninja: false } if self.blade_wanted => {
                // The jump / fall inputs (`0x00BBF3B0` / `0x00BC02D0`): Blade
                // Mode (`0x00B89E20` → `0x00B7E090`) in the air too.
                self.enter(Act::Blade, pad, cam_yaw);
            }
            // The aerial attacks (`0x00B86B00(1, 1, 1)`): from the jump past
            // step 2 when not rising and more than 7 frames in the air
            // (`+0x940` / `+0x928`), from the fall any time.
            Act::Jump { ninja: false } | Act::Fall { ninja: false }
                if (self.act == (Act::Fall { ninja: false }) || (!self.no_air_attacks && self.air.step >= 3 && !self.air.rising && self.air.air_time > 7.0))
                    && self.air_attack_choice(pad, true, false, true).is_some() =>
            {
                if let Some(a) = self.air_attack_choice(pad, true, false, true) {
                    self.start_air_attack(a, false, pad, cam_yaw);
                }
            }
            Act::AirAttack { action: a } => {
                // The behaviours `0x00B99330` / `0x00B99680` and their inputs
                // `0x00B8D240` / `0x00B8D2F0`.
                let r = self.slow.player_rate();
                let (f0, _) = self.player.flags();
                let frame = self.player.cur.as_ref().map_or(0.0, |t| t.frame);
                if a == 0x5B {
                    let dxz = AIR_LIGHT_DAMP_XZ.powf(r as f64) as f32;
                    let dy = AIR_LIGHT_DAMP_Y.powf(r as f64) as f32;
                    self.air.vel.x *= dxz;
                    self.air.vel.z *= dxz;
                    self.air.vel.y *= dy;
                    if f0 & FLAG0_AIR_SINK != 0 {
                        self.air.vel.y -= AIR_ATTACK_SINK * r;
                    }
                    self.air.lift_step = self.air_attack.lift * r;
                    self.air_attack.lift = self.air_attack.lift * dy - AIR_LIGHT_LIFT_FALL * r;
                } else {
                    if frame < AIR_STRONG_HOLD_FRAMES {
                        self.air.vel.y += AIR_STRONG_HOLD * r;
                    }
                    if f0 & FLAG0_AIR_SINK != 0 {
                        self.air.vel.y -= AIR_ATTACK_SINK;
                    }
                }
                // The turn: homing `0x00B8CED0(4, 0.8, 0.08, 0.08)` for the
                // light, `(4, 1.5, 0.1, 0.3)` for the strong.
                let h = if a == 0x5B { (4.0, 0.8, 0.08, 0.08) } else { (4.0, 1.5, 0.1, 0.3) };
                if a != 0x5D {
                    self.air_attack_turn(pad, target_yaw, h);
                }
                // `0x00B8D2F0`: a blow of the strong landed (`+0x27C0`) →
                // vertical velocity 0.3.
                if a == 0x5C && self.attack_hit {
                    self.air.vel.y = 0.3;
                }
                if a == 0x5D {
                    // `0x00B99960`: the dive. Rising (steps 0 / 1) and its
                    // loop (3): horizontal × 0.97, vertical × 0.994; outside
                    // `Flag0` bit 18 the homing's vertical part − 0.1 r;
                    // inside it vertical − 0.005 and the homing
                    // `(4, 1.5, 0.1, 0.3)`; the start's end → the loop
                    // `2421`; the loop's landing → `2422`, its end → idle.
                    let st = self.air_attack.step;
                    if st <= 3 {
                        self.air.vel.x *= 0.97;
                        self.air.vel.z *= 0.97;
                        self.air.vel.y *= 0.994;
                        if f0 & FLAG0_AIR_SINK == 0 || st == 3 {
                            self.homing.y -= 0.1 * r;
                        } else {
                            self.air.vel.y -= 0.005;
                            self.air_attack_turn(pad, target_yaw, (4.0, 1.5, 0.1, 0.3));
                        }
                    }
                    if st <= 1 && self.player.finished() {
                        self.air_attack.step = 3;
                        self.play_id_fade(AIR_DIVE_UNITS[1], 2.0);
                    } else if st == 5 && self.player.finished() {
                        self.enter(Act::Idle, pad, cam_yaw);
                    }
                    if st == 5 {
                        // The landing's input (`0x00C09520`): ground moves
                        // at its move-cancel window.
                        let (f0b, _) = self.player.flags();
                        if let Some(next) = self.ground_choice(pad).filter(|n| !matches!(n, Act::Walk | Act::Run) || f0b & flag0::MOVE_CANCEL != 0) {
                            self.enter(next, pad, cam_yaw);
                        }
                    }
                }
                if self.blade_wanted {
                    self.enter(Act::Blade, pad, cam_yaw);
                } else if a != 0x5D && f0 & flag0::COMBO != 0 {
                    // In the combo window `0x00B86B00(1, 0, 1)` (the light
                    // goes on) / `(1, 1, 1)` (the strong).
                    let again = a == 0x5B;
                    if let Some(next) = self.air_attack_choice(pad, true, again, true) {
                        self.start_air_attack(next, again, pad, cam_yaw);
                    }
                }
                if matches!(self.act, Act::AirAttack { action: 0x5B | 0x5C }) && self.player.finished() {
                    // The unit's end: the fall `0xB`.
                    self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
                }
            }
            Act::Jump { ninja: false } => {
                // `0x00BBF670`: the take-off ends → the air unit `0x5F` and
                // the rise; then every frame the rise and the steering.
                if self.air.step == 1 && self.player.finished() {
                    self.play_id_fade(anim::JUMP_AIR, 2.0);
                    self.air.vel = Vec3::new(0.0, JUMP_RISE, 0.0);
                    if let Some(d) = dir {
                        self.air.vel += d * AIR_SPEED;
                    }
                    self.air.rise_left = JUMP_RISE_FRAMES;
                    self.air.rising = true;
                    self.air.step = 3;
                    self.drawn = false;
                    self.body.grounded = false;
                }
                if self.air.step >= 3 {
                    self.air.air_time += 1.0;
                    // The rise: the button released with fewer than 3 frames
                    // left, or the frames used up, ends it.
                    if !pad.held(action::JUMP) && self.air.rise_left < JUMP_RISE_MIN_LEFT {
                        self.air.rising = false;
                    }
                    if self.air.rise_left <= 0.0 {
                        self.air.rising = false;
                    } else {
                        self.air.rise_left -= 1.0;
                        if self.air.rising && self.air.rise_left < 0.0 {
                            self.air.rising = false;
                            self.air.vel.y += (self.air.rise_left + 1.0) * JUMP_RISE;
                        }
                    }
                    if self.air.rising {
                        self.air.vel.y += JUMP_RISE;
                    }
                }
                self.action_air_steer(dir, target_yaw);
            }
            Act::Fall { ninja: false } => {
                self.action_air_steer(dir, target_yaw);
                if self.air.vel.y <= AIR_MAX_DESCENT {
                    self.air.vel.y = AIR_MAX_DESCENT;
                }
            }
            Act::Land => {
                // `0x00BC0630` step 1 / input `0x00C0F180`: jumps, attacks
                // and Blade Mode any time; past the move-cancel window the
                // stick walks (≤ 900) or runs; the run landing `0x66` runs on
                // at its end (`+0x9A4`: the run without its start), stops
                // when the stick drops to 250; else idle at the end. Turning
                // toward the stick outside `Flag0` bit 11.
                let (f0, _) = self.player.flags();
                let len2 = pad.stick_len2();
                if f0 & (1 << 11) == 0 {
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
                    }
                }
                match self.ground_choice(pad) {
                    Some(next) if !matches!(next, Act::Walk | Act::Run) => self.enter(next, pad, cam_yaw),
                    Some(next) if f0 & flag0::MOVE_CANCEL != 0 => self.enter(next, pad, cam_yaw),
                    _ if self.air.land_run && len2 <= WALK_KEEP2 => self.enter(Act::Idle, pad, cam_yaw),
                    _ if self.player.finished() => {
                        if self.air.land_run && len2 > WALK_KEEP2 {
                            self.enter(Act::Run, pad, cam_yaw);
                        } else {
                            self.enter(Act::Idle, pad, cam_yaw);
                        }
                    }
                    _ => {}
                }
            }
            Act::Jump { ninja } => {
                // `JumpStatePl0010_execute` (`0x00BDEE30`).
                self.jump.prev_y = self.body.pos.y;
                if self.jump.phase >= 2 {
                    self.jump.t += dt;
                    self.steer_air(dir, pad, ninja, &k, target_yaw);
                    if !self.jump.air_started {
                        // First air frame: the proxy's velocity is cleared
                        // (`0x008E0BE0`), the window set.
                        self.jump.air_started = true;
                        self.body.vel_y = 0.0;
                        self.jump.comp = 0.0;
                        self.jump.window = (JUMP_WINDOW_FROM - self.jump.t).clamp(0.0, JUMP_WINDOW_MAX);
                        if !self.jump.descending {
                            self.jump.rising = true;
                        }
                    }
                    self.jump.window -= dt;
                    if self.jump.window >= 0.0 && !self.jump.descending {
                        // `-(dt · g · dt)` along Raiden's up (`0x00A8BAC0`);
                        // the proxy's gravity `+0xF4` is negative.
                        let g = if self.act.freerun() { physics::FREERUN_GRAVITY } else { physics::GRAVITY };
                        self.jump.comp += g * dt * dt;
                    }
                } else {
                    // The turn constants are set every frame (`+0x168` /
                    // `+0x16C`°, no threshold), the take-off included.
                    if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), 0.0);
                    }
                }
                if self.jump.descending {
                    jump_request = self.jump_landing(world, false);
                }
            }
            Act::Fall { ninja } => {
                if let Some(id) = self.fall_pending {
                    if self.player.finished() {
                        self.fall_pending = None;
                        self.play_id_fade(id, FALL_BLEND);
                    }
                }
                self.steer_air(dir, pad, ninja, &k, target_yaw);
            }
            Act::Attack { chain, .. } => {
                let (f0, _) = self.player.flags();
                let (w1, w25) = (f0 & flag0::COMBO != 0, f0 & FLAG_SPECIAL != 0);
                let (x, y) = (self.light_buffer > 0, self.strong_buffer > 0);
                // Homing in the bit-5 window (the behaviours' state 1): toward
                // the target (`0x00B7B270(0.3, .., 8°)`), else the stick
                // (`vtable +0x308(0.3, 0.1°, 16°)`).
                if f0 & FLAG_HOMING != 0 && chain == Chain::Duel {
                    // `0x00B9BFD0` step 1: toward the target (`0x00B7B270(0.05,
                    // 0.01°, 2°)`), else the stick past 300 (`vtable +0x308(0.05,
                    // 0.1°, 2°)`).
                    if let Some(t) = self.target_yaw(f32::MAX) {
                        self.yaw = turn_toward(self.yaw, t, 0.05, 0.034_906_585, 0.000_174_532_92);
                    } else if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, 0.05, 0.034_906_585, 0.001_745_329_2);
                    }
                } else if f0 & FLAG_HOMING != 0 && chain == Chain::Directional {
                    // `0x00B9A3D0`: `vtable +0x308(0.3, 0.01°, 10°, offset)`
                    // toward the target with the side's offset.
                    if let Some(t) = self.target_yaw(f32::MAX) {
                        let goal = wrap_angle(t + super::combo::DIRECTIONAL_OFFSET[self.dir_side]);
                        self.yaw = turn_toward(self.yaw, goal, 0.3, 0.174_533, 0.000_174_533);
                    }
                } else if f0 & FLAG_HOMING != 0 {
                    if let Some(t) = self.target_yaw(6.0) {
                        self.yaw = turn_toward(self.yaw, t, 0.3, 0.139_626, 0.0);
                    } else if let Some(t) = target_yaw {
                        self.yaw = turn_toward(self.yaw, t, 0.3, 0.279_253, 0.001_745_33);
                    }
                }
                let parry = self.light_buffer > 0 && f0 & (flag0::COMBO | flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 && self.parry_wanted(pad);
                let next = if parry || (self.blade_wanted && self.body.grounded && f0 & (flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0) {
                    None
                } else {
                    self.attack_transition(chain, w1, w25, x, y)
                };
                if chain == Chain::Rush {
                    self.rush_tick(pad);
                }
                if self.blade_wanted && self.body.grounded && f0 & (flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 {
                    self.enter(Act::Blade, pad, cam_yaw);
                } else if self.light_buffer > 0 && f0 & (flag0::COMBO | flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 && self.parry_wanted(pad) {
                    // Parry out of an attack (`0x00B8CD60` from the attack steps).
                    self.enter(Act::Guard, pad, cam_yaw);
                } else if let Some(n) = next {
                    self.enter(n, pad, cam_yaw);
                } else if chain == Chain::Link && self.player.finished() {
                    // `0x00B97F00` end: the pending node through `0x4F`
                    // (blend `DAT_0163B71C`, 4 frames).
                    if let Some(n) = self.combo_pending.take() {
                        self.combo_node = Some(n);
                        self.begin_attack(Chain::Light, super::combo::NODES[n].map, 4.0, pad, cam_yaw);
                    } else {
                        self.enter(Act::Idle, pad, cam_yaw);
                    }
                } else if chain == Chain::Rush && self.rush.0 < 2 {
                    // The rush runs its own phases (`rush_tick`).
                } else if self.jump_buffer > 0 && f0 & (flag0::ACTION_CANCEL | flag0::MOVE_CANCEL) != 0 {
                    self.enter(Act::Jump { ninja: false }, pad, cam_yaw);
                } else if f0 & flag0::MOVE_CANCEL != 0 && moving {
                    let next = self.ground_choice(pad).unwrap_or(Act::Idle);
                    self.enter(next, pad, cam_yaw);
                } else if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::Blade => {
                if self.blade.is_some() {
                    self.blade_pre(pad, cam_yaw, &mut out);
                }
            }
            Act::Guard => {
                self.guard_frames += 1.0;
                let (f0, _) = self.player.flags();
                if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if self.guard_frames > GUARD_FRAMES * 0.5 && f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 {
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Damage => {
                let (f0, _) = self.player.flags();
                // `0x00B94140` (inputs `0xC9` / `0xCA`): lying (step 1) in the
                // motion's `Flag0` bit-0 window, a run-button (`+0xE48`) or
                // jump (`+0xE18`) press gets up at once (`0xCC`).
                if matches!(self.damage_action, 0xC9 | 0xCA) && self.damage_phase == 1 && f0 & flag0::MOVE_CANCEL != 0 && pad.pressed(action::NINJA_RUN | action::JUMP) {
                    self.start_reaction(0xCC, self.yaw + std::f32::consts::PI);
                }
                if self.reaction_tick() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if matches!(self.damage_action, 0xC5 | 0xC6 | 0xCD | 0xCE)
                    && (f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 || self.cancel_frame_reached())
                {
                    // The units' own cancel windows (motion data).
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Parry { .. } => {
                let (f0, _) = self.player.flags();
                // The parry behaviour (`0x00B96FA0`): in its bit-11 window
                // the slow `Pl0000_startSlow(45, 1, 0.1)`.
                if matches!(self.act, Act::Parry { .. }) && f0 & GUARD_WINDOW_FLAG0 != 0 {
                    self.slow.start(45.0, 1.0, 0.1, false, 0.1);
                }
                if self.player.finished() {
                    self.enter(Act::Idle, pad, cam_yaw);
                } else if (f0 & (flag0::MOVE_CANCEL | flag0::ACTION_CANCEL) != 0 || self.cancel_frame_reached()) && self.act_time > 0.2 {
                    if let Some(next) = self.ground_choice(pad) {
                        self.enter(next, pad, cam_yaw);
                    }
                }
            }
            Act::Zandatsu => {
                // The crush (`core_se_btl_datsu_crush` of `8550` at 3.0 s):
                // hit points and energy back to full.
                // The short one crushes at its `Flag0` bit-11 window
                // (`0x00BF0530`); the jump at `8550`'s crush SE (3.0 s).
                let crush = if self.zandatsu_short { self.player.flags().0 & (1 << 11) != 0 } else { self.player.seconds() >= 3.0 };
                if !self.zandatsu_done && crush {
                    self.zandatsu_done = true;
                    out.zandatsu_crush = true;
                    self.hp = MAX_HP;
                    self.life = 1.0;
                    self.energy.refill();
                    out.sounds.push((0.0, "core_se_btl_char_zandatsu".into()));
                }
                if self.player.finished() {
                    if self.slow.end() {
                        out.sounds.push((0.0, "core_se_btl_slow_out".into()));
                    }
                    out.sounds.push((0.0, "core_se_btl_char_datsu_out".into()));
                    out.sounds.push((0.0, "bgm_Datsu_Exit".into()));
                    self.enter(Act::Idle, pad, cam_yaw);
                }
            }
            Act::Event | Act::MissileRun => {}
            Act::TowerRun => self.tower_run(pad, world, dt * FRAMES_PER_SECOND),
        }
        if self.act == Act::Blade && self.blade.is_none() {
            self.enter_blade(cam_yaw, &mut out);
        }

        // --- Motion step: root motion, sounds ---
        // Raiden's motions run at the player's rate during a slow.
        let rate = match self.act {
            Act::Blade => self.slow.player_rate(),
            Act::Event | Act::MissileRun => self.slow.player_rate() * self.event_rate,
            // The cliff units' playback rate (`0x00A96030`).
            Act::Cliff { .. } => self.cliff.rate,
            // `0x00A96030` on the uneven cliff's jump.
            Act::UnevenCliff if self.leap.unit == UNEVEN_CLIFF_UNITS[1] => self.leap.rate,
            _ => 1.0,
        };
        let frame_before = self.player.frame();
        // *Inferred*: the parkour units' root motion is scaled to land on
        // the analysed spot, so a cross-fade must not eat into it: their
        // root follows the incoming unit alone.
        self.player.blend_root = !matches!(self.act, Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::MiddleCatLeap | Act::UnevenCliff | Act::CatLeap);
        let root: RootDelta = self.player.step(rate, &mut out.sounds);
        if self.act == Act::Blade {
            self.blade_post(frame_before, &mut out);
        }
        self.foot_effects(pad, frame_before);
        if let Act::Jump { ninja } = self.act {
            self.jump_post_motion(ninja, pad, &k);
        }
        out.sword_active = self.player.sword_active();
        self.yaw = wrap_angle(self.yaw + root.yaw);
        let rot = Quat::from_rotation_y(self.yaw);
        let mut delta = rot * root.translation;
        if self.root_off {
            delta = Vec3::ZERO;
        }
        if self.act == Act::Blade {
            if let Some(b) = self.blade.as_mut() {
                delta += std::mem::take(&mut b.move_delta);
            }
        }

        // --- Physics ---
        let gravity = if self.act.freerun() { physics::FREERUN_GRAVITY } else { physics::GRAVITY };
        let before = self.body.pos;
        match self.act {
            // Placed by the boss module (the partner's locator / the missile).
            Act::Event | Act::MissileRun => {}
            // Moved by its own step (`tower_run`).
            Act::TowerRun => {}
            Act::Damage if matches!(self.damage_action, 0xD1 | 0xD2 | 0xD3) => {
                // The knock-flying velocity (m a frame) through the proxy
                // with its gravity (*inferred*: the exe's integration of
                // `+0x890` for these actions was not traced; `0xD3` sets its
                // own fall, so no gravity there).
                if self.damage_action == 0xD3 {
                    self.body.vel_y = self.knock_vel.y * FRAMES_PER_SECOND;
                    physics::move_body(world, &mut self.body, Vec3::new(self.knock_vel.x, 0.0, self.knock_vel.z), dt, 0.0);
                } else {
                    if self.knock_vel.y != 0.0 {
                        self.body.vel_y = self.knock_vel.y * FRAMES_PER_SECOND;
                        self.knock_vel.y = 0.0;
                    }
                    physics::move_body(world, &mut self.body, Vec3::new(self.knock_vel.x, 0.0, self.knock_vel.z), dt, gravity);
                }
            }
            // Held on a boss part by the boss module (`ZangekiOnParts`'s
            // free cut): no physics.
            _ if self.pinned => {
                self.body.vel_y = 0.0;
                self.body.grounded = true;
            }
            Act::HighJump { .. } if !self.vault.collide => {
                // The take-off's root motion and the flight (`vtable +0x70`)
                // through the proxy with its gravity off (`+0x104` = 1: no
                // `g·dt²`, still colliding, `0x008E9360`).
                let step = std::mem::take(&mut self.high.step);
                physics::move_free(world, &mut self.body, delta + rot * step);
                self.body.vel_y = step.y / dt;
                self.body.grounded = false;
                self.high.step = step;
            }
            Act::CatLeap => {
                // The proxy with the flight's displacement and its gravity.
                let step = std::mem::take(&mut self.leap.step);
                if step.y > 0.0 {
                    self.body.grounded = false;
                }
                physics::move_body(world, &mut self.body, delta + rot * step, dt, gravity);
            }
            Act::Vault | Act::Cliff { .. } | Act::DiveRoll | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff if !self.vault.collide => {
                // The motion carries the body over the obstacle through the
                // proxy with its gravity off (`+0x764` `+0x104` = 1, which the
                // update `0x008E9360` reads as "no gravity"; it still
                // collides).
                physics::move_free(world, &mut self.body, delta);
                if self.act == Act::DiveRoll {
                    self.surf.last_vel = delta / dt;
                }
            }
            Act::DiveRoll if self.surf.unit == DIVE_ROLL_UNITS[1] => {
                // The fall: the proxy with the state's horizontal velocity.
                delta.y = 0.0;
                let r = physics::move_body(world, &mut self.body, delta + self.air_vel * dt, dt, gravity);
                if r.wall != Vec3::ZERO {
                    self.air_vel -= r.wall * self.air_vel.dot(r.wall).min(0.0);
                }
            }
            Act::Vault | Act::Cliff { .. } | Act::HighJump { .. } | Act::DiveRoll | Act::Sliding | Act::WallPop | Act::WallGrab { .. } | Act::MiddleCatLeap | Act::UnevenCliff => {
                // The proxy again: the root motion (its lift included) and
                // the proxy's gravity (*inferred*: how the exe's proxy
                // integrates a root motion's vertical part was not traced).
                physics::move_body(world, &mut self.body, delta, dt, gravity);
            }
            Act::Blade if self.blade.as_ref().is_some_and(|b| b.air) => {
                // Aerial Blade Mode: `Pl0000`'s integrator at Raiden's time
                // rate (`+0x910`), the proxy, the landing test (`0x00BBB500`).
                let rate = self.slow.player_rate();
                let v = &mut self.air.vel;
                if v.y > 0.0 {
                    v.y = (v.y - AIR_FALL * rate).max(0.0);
                } else {
                    v.y = (v.y - AIR_FALL * rate) * AIR_DAMP.powf(rate);
                }
                self.body.grounded = false;
                self.body.vel_y = self.air.vel.y / dt;
                let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z) * rate;
                let r = physics::move_body(world, &mut self.body, mv, dt * rate, gravity);
                let landed = self.air.vel.y <= 0.0 && (r.landed || self.body.grounded);
                if let Some(b) = self.blade.as_mut() {
                    b.landed = landed;
                }
                if landed {
                    self.air.vel = Vec3::new(0.0, -0.01, 0.0);
                }
            }
            Act::Jump { ninja: false } | Act::Fall { ninja: false } | Act::AirAttack { .. } => {
                // The aerial attacks add the light's lift to the position
                // (`+0x54`) first.
                self.body.pos.y += std::mem::take(&mut self.air.lift_step);
                // `0x00ABB300`: the homing displacement, then × 0.7^r.
                let hr = self.slow.player_rate();
                delta += self.homing * hr;
                self.homing *= 0.7f32.powf(hr);
                // The integrator `0x00B7ADE0` (rising: −0.01 a frame, the
                // apex at 0; falling: −0.01 then × 0.999) and the proxy:
                // its velocity is the work's, plus its own gravity this
                // frame (`0x008E9360`), plus the motion's root displacement.
                let v = &mut self.air.vel;
                if v.y > 0.0 {
                    v.y -= AIR_FALL;
                    if v.y < 0.0 {
                        v.y = 0.0;
                    }
                } else {
                    v.y = (v.y - AIR_FALL) * AIR_DAMP;
                }
                if self.air.step <= 1 && self.act == (Act::Jump { ninja: false }) {
                    // The take-off stands.
                    self.air.vel.y = 0.0;
                    delta.y = 0.0;
                    let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z);
                    physics::move_body(world, &mut self.body, mv, dt, gravity);
                } else {
                    if self.air.vel.y > 0.0 {
                        self.body.grounded = false;
                    }
                    self.body.vel_y = self.air.vel.y / dt;
                    let mv = delta + Vec3::new(self.air.vel.x, 0.0, self.air.vel.z);
                    let r = physics::move_body(world, &mut self.body, mv, dt, gravity);
                    if r.wall != Vec3::ZERO {
                        let w = r.wall;
                        self.air.vel -= w * self.air.vel.dot(w).min(0.0);
                    }
                    // The landing test (`0x00B86EA0`, the inputs `0x00BBF3B0`
                    // past step 2 when not rising / `0x00BC02D0`).
                    let can = if self.act == (Act::Jump { ninja: false }) { self.air.step > 2 && !self.air.rising } else { true };
                    let dive = self.act == (Act::AirAttack { action: 0x5D });
                    if dive && self.air_attack.step == 3 && (r.landed || self.body.grounded) {
                        // `0x00C09520` step 3: the landing test → `2422`.
                        self.air.vel = Vec3::ZERO;
                        self.homing = Vec3::ZERO;
                        self.air_attack.step = 5;
                        self.play_id_fade(AIR_DIVE_UNITS[2], 2.0);
                    } else if !dive && can && self.air.vel.y <= 0.0 && (r.landed || self.body.grounded) {
                        self.air.land_speed = self.air.vel.y;
                        self.air.vel = Vec3::new(0.0, -0.01, 0.0);
                        jump_request = Some(Act::Land);
                    }
                }
                if self.body.grounded {
                    self.air.vel.x *= GROUND_FRICTION;
                    self.air.vel.z *= GROUND_FRICTION;
                }
            }
            Act::Jump { .. } if self.jump.phase <= 1 => {
                // The take-off stands on the ground.
                delta.y = 0.0;
                physics::move_body(world, &mut self.body, delta, dt, gravity);
            }
            Act::Jump { .. } => {
                // The air motion's root translation (its rise) plus the
                // state's displacement (`Pl0000` vtable +0x70 → the motion
                // root accumulator, `0x00A7CEC0`): the horizontal jump
                // velocity and the gravity compensation.
                if self.jump.rising {
                    delta.y += self.jump.comp;
                }
                let air = Vec3::new(delta.x, delta.y, delta.z) + self.air_vel * dt;
                // The proxy leaves its support as soon as it is displaced
                // upward (our snap would hold it to the ground).
                if air.y > 0.0 {
                    self.body.grounded = false;
                }
                let r = physics::move_body(world, &mut self.body, air, dt, gravity);
                if std::env::var_os("MGRR_JUMP_LOG").is_some() {
                    eprintln!("jump phase {} frame {:.1} root_y {:.4} comp {:.4} vel_y {:.3} y {:.3} desc {} grounded {}", self.jump.phase, self.player.frame(), delta.y, self.jump.comp, self.body.vel_y, self.body.pos.y, self.jump.descending, self.body.grounded);
                }
                if r.wall != Vec3::ZERO {
                    self.air_vel -= r.wall * self.air_vel.dot(r.wall).min(0.0);
                }
                // The ground check (`0x00BABBC0`).
                if self.jump.prev_y - self.body.pos.y > 0.001 {
                    self.jump.descending = true;
                }
                if self.jump.motion_ended {
                    if let Some(next) = self.jump_landing(world, true) {
                        jump_request = Some(next);
                    }
                }
            }
            Act::Fall { .. } => {
                delta.y = 0.0;
                let air = Vec3::new(delta.x, 0.0, delta.z) + self.air_vel * dt;
                let r = physics::move_body(world, &mut self.body, air, dt, gravity);
                if r.wall != Vec3::ZERO {
                    self.air_vel -= r.wall * self.air_vel.dot(r.wall).min(0.0);
                }
                if r.landed || self.body.grounded {
                    self.enter(Act::Land, pad, cam_yaw);
                }
            }
            _ => {
                delta.y = 0.0;
                physics::move_body(world, &mut self.body, delta, dt, gravity);
                if self.body.grounded {
                    self.air.off_ground = 0.0;
                } else {
                    self.air.off_ground += 1.0;
                }
                if !self.body.grounded && self.act != Act::Damage {
                    if self.act.freerun() {
                        // The free-run states (`0x00BCC... ground checks`):
                        // FreeFall when the ground is far enough.
                        let near = physics::ground_distance(world, self.body.pos, k.need_height_free_fall).is_some();
                        if !near {
                            self.enter(Act::Fall { ninja: true }, pad, cam_yaw);
                        }
                    } else if self.air.off_ground > OFF_GROUND_FALL_FRAMES {
                        // The actions' input handlers: the fall action `0xB`
                        // after 20 frames off the ground.
                        self.air.vel.y = self.body.vel_y * dt;
                        self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
                    }
                }
            }
        }
        if let (Some(next), Act::Jump { .. } | Act::Fall { ninja: false } | Act::AirAttack { .. }) = (jump_request, self.act) {
            self.enter(next, pad, cam_yaw);
        }
        let moved = self.body.pos - before;
        self.ground_vel = Vec3::new(moved.x, 0.0, moved.z) / dt;
        // `Pl0000_updateSlow` (`0x00BC27A0`), after the states (which re-arm
        // the slow before it runs out).
        match self.slow.tick(1.0) {
            Some(true) => out.sounds.push((1.0, "core_se_btl_slow_in".into())),
            Some(false) => out.sounds.push((1.0, "core_se_btl_slow_out".into())),
            None => {}
        }
        out.fx = std::mem::take(&mut self.fx);
        out.fx_stops = std::mem::take(&mut self.fx_stops);
        out
    }

    /// Effects of the feet (the exe's state executes): a foot touching down
    /// (`+0x594` / `+0x598` = 1, here the motion's footstep events) in the
    /// ninja run, a landing or a vault starts EST 10 at the contact
    /// (`FUN_00BD39D0(.., 0xA)`) and, with the ninja run held, EST 10 / 11 on
    /// the knee bones they name (`FUN_00BD3910(.., 0xB, 0xA)`): blue sparks.
    /// The run's own contact effect is EST 12 (`RunStatePl0010_execute`),
    /// empty in the retail pack; walk and idle start none. The start motion
    /// adds EST 10 at frame 16 (`DashStatePl0010_execute`).
    /// The rush (`0x52`, `0x00B986A0` + input `0x00C09080`): Y presses after
    /// frame 10 of the start (`+0x948`) lead into the loop (else straight
    /// to the finish); the loop lasts 60 frames, 30 more per Y while its
    /// 120-frame budget lasts, then the finish.
    fn rush_tick(&mut self, pad: &PadState) {
        use super::combo::RUSH;
        let y = pad.pressed(action::STRONG_ATTACK);
        match self.rush.0 {
            0 => {
                if y && self.player.frame() > 10.0 {
                    self.rush.3 += 1;
                }
                if self.player.finished() {
                    if self.rush.3 == 0 {
                        self.rush.0 = 2;
                        self.play_id_fade(RUSH[2], 2.0);
                    } else {
                        self.rush = (1, 60.0, 120.0, self.rush.3);
                        self.play_id_fade(RUSH[1], 2.0);
                    }
                }
            }
            1 => {
                if y && self.rush.2 > 0.0 {
                    self.rush.1 = 30.0;
                }
                self.rush.1 -= 1.0;
                self.rush.2 -= 1.0;
                if self.rush.1 < 0.0 {
                    self.rush.0 = 2;
                    self.play_id_fade(RUSH[2], 2.0);
                }
            }
            _ => {}
        }
    }

    /// Plays map unit `id` with an explicit blend (the attack behaviours pass
    /// theirs to `Behavior_requestAnimationByMap`).
    fn play_id_fade(&mut self, id: u32, fade: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else { return false };
        self.play_motion_m(&u.motion, u.looping, fade, u.start_frame.unwrap_or(0.0), Vec3::ONE, u.mirror)
    }

    fn foot_effects(&mut self, pad: &PadState, frame_before: f32) {
        let held = pad.held(action::NINJA_RUN);
        // The parkour states' executes call the foot effects (`0x00BD3910(0xB,
        // 10)` with the button, `0x00BD39D0(10)` at the contact points; the
        // other contact pair `+0x59C` / `+0x5A0` with 0xC / 0xD is not
        // tracked); MiddleCatLeap only with the button (`0x00BDF590`).
        let parkour = matches!(self.act, Act::DiveRoll | Act::WallPop | Act::WallGrab { .. } | Act::UnevenCliff | Act::CatLeap) || (self.act == Act::MiddleCatLeap && held);
        if parkour || matches!(self.act, Act::NinjaRun | Act::Land | Act::Vault) {
            for foot in std::mem::take(&mut self.player.steps_fired) {
                self.fx.push(FxEvent { est: 10, at: FxAt::Contact(foot) });
                if held {
                    self.fx.push(FxEvent { est: if foot == 0 { 10 } else { 11 }, at: FxAt::Root });
                }
            }
        }
        let start = [anim::NINJA_START, anim::NINJA_START_MIRROR].iter().any(|&id| self.lib.map.get(id).is_some_and(|u| self.player.is(&u.motion)));
        if self.act == Act::NinjaRun && start && frame_before < 16.0 && self.player.frame() >= 16.0 {
            self.fx.push(FxEvent { est: 10, at: FxAt::Contact(if self.player.mirrored() { 1 } else { 0 }) });
        }
    }

    /// The ninja run's flick test (`DashStatePl0010_execute` `0x00BDD4E0`;
    /// not during the start motion `0x36`). Updates the last stick.
    fn quick_turn_wanted(&mut self, pad: &PadState, dt: f32) -> bool {
        let cur = Vec2::new(pad.left.x, -pad.left.y);
        let prev = self.qt_prev;
        self.qt_prev = cur;
        let starting = self.lib.map.get(anim::NINJA_START).is_some_and(|u| self.player.is(&u.motion));
        if starting || cur == Vec2::ZERO || prev == Vec2::ZERO {
            return false;
        }
        if self.qt_latched.is_none() && prev.length() - cur.length() >= QUICK_TURN_DROP {
            self.qt_latched = Some(prev);
            self.qt_time = 0.0;
        }
        let Some(latched) = self.qt_latched else { return false };
        self.qt_time += dt;
        if self.qt_time >= QUICK_TURN_WINDOW {
            self.qt_latched = None;
            return false;
        }
        if cur.length() >= QUICK_TURN_PUSH && cur.normalize_or_zero().dot(latched.normalize_or_zero()) <= QUICK_TURN_DOT {
            self.qt_latched = None;
            return true;
        }
        false
    }

    /// `Pl0000_jumpVelocity` (`0x00B8AE90`): with the stick past
    /// `kLowerLimitOfWalk`, |stick| · kMaxVelocityOfJump · 0.001 · 1.5 per
    /// frame along the facing (`0x00B8AD30`), else zero. In m/s.
    fn jump_velocity(&self, pad: &PadState, k: &super::motion::Constants) -> Vec3 {
        if !self.moving(pad) {
            return Vec3::ZERO;
        }
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        fwd * pad.left.length() * k.max_velocity_of_jump * 0.001 * 1.5 * FRAMES_PER_SECOND
    }

    /// `0x00BABA60` (the jump's post-motion slot): the take-off's end hands
    /// the jump velocity to the proxy (its y = 0) and plays the air motion
    /// (`0x5F`, or `0x5E` with the stick past the walk limit and the ninja
    /// run held), phase 2; the air motion's end allows the landing
    /// (`+0x38`), its frame 15 is phase 3.
    fn jump_post_motion(&mut self, ninja: bool, pad: &PadState, k: &super::motion::Constants) {
        let take_off = if ninja { anim::NINJA_JUMP } else { anim::JUMP };
        let playing = |c: &Self, id: u32| c.lib.map.get(id).is_some_and(|u| c.player.is(&u.motion));
        if self.jump.phase == 1 && playing(self, take_off) && self.player.finished() {
            self.air_vel = self.jump_velocity(pad, k);
            self.body.vel_y = 0.0;
            self.body.grounded = false;
            let ninja_now = self.moving(pad) && pad.held(action::NINJA_RUN);
            self.play_id(if ninja_now { anim::NINJA_JUMP_AIR } else { anim::JUMP_AIR }, 2.0);
            self.jump.phase = 2;
        }
        if playing(self, anim::JUMP_AIR) || playing(self, anim::NINJA_JUMP_AIR) {
            if self.player.finished() {
                self.jump.motion_ended = true;
            }
            if self.jump.phase == 2 && self.player.frame() >= 15.0 {
                self.jump.phase = 3;
            }
        }
    }

    /// The jump's landing tests (`0x00BDEE30` while descending, `0x00BABBC0`
    /// once the air motion ended): Landing (`0x13`) when `GroundTest` found
    /// ground within 0.36 m or the proxy stands; FreeFall (`0xE`) below the
    /// start height. Both are requested at priority 100; the landing is kept
    /// when both are (inferred: the context's tie rule was not traced).
    fn jump_landing(&self, world: &CollisionWorld, _post: bool) -> Option<Act> {
        let probe = physics::ground_distance(world, self.body.pos, GROUND_TEST_DEPTH);
        if probe.is_some_and(|d| d <= JUMP_LAND_PROBE) || self.body.grounded {
            return Some(Act::Land);
        }
        if self.body.pos.y < self.jump.start_y {
            let ninja = matches!(self.act, Act::Jump { ninja: true });
            return Some(Act::Fall { ninja });
        }
        None
    }

    /// The actions' air steering (`0x00BBF670` / `0x00BC03D0` tails): the
    /// turn toward the locked target (`0x00B87C60`, 0.3 / 0.3° / 30°) or
    /// the stick (0.3 / 0.1° / 30°), and the horizontal velocity eased
    /// toward 0.12 m a frame along the stick (0.9), or toward rest (0.93).
    fn action_air_steer(&mut self, dir: Option<Vec3>, target_yaw: Option<f32>) {
        let lock = if self.combat.locked { self.combat.target.map(|t| {
            let d = t - self.body.pos;
            d.x.atan2(d.z)
        }) } else { None };
        if let Some(t) = lock {
            self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, 0.005_235_988);
        } else if let Some(t) = target_yaw {
            self.yaw = turn_toward(self.yaw, t, TURN_RATE, TURN_MAX, MOVE_TURN_THRESHOLD);
        }
        let (goal, k) = match dir {
            Some(d) => (d * AIR_SPEED, AIR_EASE),
            None => (Vec3::ZERO, AIR_EASE_REST),
        };
        self.air.vel.x = self.air.vel.x * k + goal.x * (1.0 - k);
        self.air.vel.z = self.air.vel.z * k + goal.z * (1.0 - k);
    }

    fn steer_air(&mut self, dir: Option<Vec3>, pad: &PadState, ninja: bool, k: &super::motion::Constants, target_yaw: Option<f32>) {
        // The jump (`0x00BDEE30`) takes the jump velocity with the stick,
        // else keeps 0.8 of the last a frame; the free fall (`0x00BDE9A0`)
        // takes the jump velocity (zero without stick: the proxy clears x / z
        // every update, `0x008E9360`), or out of the free-run (context
        // `+0x14`) keeps its speed × kDeclineRateForFreeFall along the facing.
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        if ninja && matches!(self.act, Act::Fall { .. }) {
            let speed = Vec3::new(self.air_vel.x, 0.0, self.air_vel.z).length() * k.decline_rate_for_free_fall;
            self.air_vel = fwd * speed;
        } else if dir.is_some() {
            self.air_vel = self.jump_velocity(pad, k);
        } else if matches!(self.act, Act::Jump { .. }) {
            self.air_vel *= 0.8;
        } else {
            self.air_vel = Vec3::ZERO;
        }
        if let Some(t) = target_yaw {
            // `FreeFallStatePl0010_execute` (`0x00BDE9A0`): constant +0x168 /
            // +0x16C°, no threshold (used for jumps too; inferred).
            self.yaw = turn_toward(self.yaw, t, k.ninja_run_turn_rate, k.ninja_run_turn_max_angle.to_radians(), 0.0);
        }
    }

    fn cancel_frame_reached(&self) -> bool {
        let Some(t) = &self.player.cur else { return false };
        self.lib.map.units.values().find(|u| u.motion == t.name).is_some_and(|u| u.cancel_start >= 0 && t.frame >= u.cancel_start as f32)
    }

    /// Plays an over-jump unit with its blend and a root-motion scale.
    fn play_vault_unit(&mut self, id: u32, scale: Vec3, start: f32) {
        let Some(u) = self.lib.map.get(id).cloned() else { return };
        let start = if start > 0.0 { start } else { u.start_frame.unwrap_or(0.0) };
        self.play_motion(&u.motion, false, u.interpolate.unwrap_or(3.0), start, scale);
    }

    /// `0x00BB1110(first)`: the short cliff's unit by the record's height
    /// (`+0xC` at least `kSwitchHeightOfShortCliff` → up, `+0x10` ≤ −0.3 →
    /// down, else the "CliffOverShort" node) and the foot phase
    /// (`0x00B8AFD0`; the pair member by `by_foot_phase`, *inferred*): the
    /// first hop `0x82` / `0x83` up, `0x84` / `0x85` down, the second
    /// `0x87` / `0x88`, `0x89` / `0x8A`; the node `0x8C` / `0x8D`.
    fn cliff_short_unit(&mut self, rec: freerun::Cliff, first: bool) -> u32 {
        let k = &self.lib.constants;
        let up = k.freerun("kSwitchHeightOfShortCliff", 0.3) <= rec.height;
        let down = rec.signed <= -0.3;
        let pair = if down {
            if first { [0x84, 0x85] } else { [0x89, 0x8A] }
        } else if up {
            if first { [0x82, 0x83] } else { [0x87, 0x88] }
        } else {
            [0x8C, 0x8D]
        };
        self.by_foot_phase(pair)
    }

    /// `0x00BB1050`: the distance scale of a cliff unit (the record's
    /// distance over `kBaseDistanceOfShortCliff` for the hop units, over
    /// `kBaseDistanceOfCliff` for the node, else `kBaseDistanceOfLongCliff`).
    fn cliff_scale(&self, unit: u32, dist: f32) -> f32 {
        let k = &self.lib.constants;
        match unit {
            0x82..=0x85 | 0x87..=0x8A => dist / k.freerun("kBaseDistanceOfShortCliff", 2.0),
            0x8C | 0x8D => dist / k.freerun("kBaseDistanceOfCliff", 6.0),
            _ => dist / k.freerun("kBaseDistanceOfLongCliff", 5.0),
        }
    }

    /// A short cliff's hop (`0x00BB14D0` / `0x00BCC5F0`): the scale and
    /// rate `1 / scale` within 0.85..1.15, the height scale `|h| /
    /// kBaseHeightOfCliff` (1 below `kSwitchHeightOfShortCliff` unless going
    /// down), the root motion scaled (scale, height, scale); the node plays
    /// its child at `scale · 6` (DEVIATION: the nearest child, not the
    /// blend). The proxy's collision is off.
    fn play_cliff_hop(&mut self, rec: freerun::Cliff, first: bool, fade: f32) {
        let k = self.lib.constants.clone();
        let unit = self.cliff_short_unit(rec, first);
        let scale = self.cliff_scale(unit, rec.dist);
        let mut yscale = rec.height / k.freerun("kBaseHeightOfCliff", 1.0);
        if !(k.freerun("kSwitchHeightOfShortCliff", 0.3) <= rec.height) && rec.signed > -0.3 {
            yscale = 1.0;
        }
        let rate = (1.0 / scale).clamp(0.85, 1.15);
        self.cliff.unit = unit;
        if unit == 0x8C || unit == 0x8D {
            let node = CLIFF_SHORT_NODE[(unit - 0x8C) as usize];
            let i = ((scale * 6.0).round() as i32).clamp(1, 6) as usize - 1;
            self.cliff.rate = 1.0;
            self.play_vault_unit(node[i], Vec3::ONE, 0.0);
        } else {
            self.cliff.rate = rate;
            if let Some(u) = self.lib.map.get(unit).cloned() {
                self.play_motion(&u.motion, false, fade, u.start_frame.unwrap_or(0.0), Vec3::new(scale, yscale, scale));
            }
        }
        self.vault.collide = false;
    }

    /// `HighOverJumpStatePl0010_enter` (`0x00BAB090`) /
    /// `AnywayHighJumpStatePl0010_enter` (`0x00BA8CD0`): `0xB3`, the
    /// collision off, the parkour turn; the speed scale `+0x58` 0.8 (its
    /// init `0x00B81620`, `DAT_0163BAD8`), 0.5 with the wall ahead nearer
    /// than 1 m; the launch peaking (the record's height, at most 3 m) +
    /// the radius up after the record's distance (the anyway jump: 3 m and
    /// 3 m) under the proxy's gravity (free run: the world's × 5).
    fn start_high_jump(&mut self, anyway: bool) {
        self.set(Act::HighJump { anyway });
        // (The anyway jump takes the wall's height only for the `_hvk_4m`
        // bodies of phase 0x710, `+0x490`: not R-00.)
        let (dist, h) = if anyway {
            (3.0, 3.0)
        } else {
            (self.analysis.high.dist, self.analysis.high.height.min(3.0))
        };
        let (angle, speed) = ballistic_launch(dist, h + freerun::RADIUS, physics::FREERUN_GRAVITY);
        let near = self.analysis.wall.valid && self.analysis.wall.dist < 1.0;
        self.high = HighJumpWork { angle, speed, scale: if near { 0.5 } else { 0.8 }, ..Default::default() };
        self.vault.collide = false;
        self.play_id(HIGH_JUMP_UNITS[0], 3.0);
    }

    /// `ShortCliffOverJumpStatePl0010_enter` (`0x00BB14D0`) /
    /// `LongCliffOverJumpStatePl0010_enter` (`0x00BAC320`): the parkour turn;
    /// the long cliff's units `0x99` → `0x9A` (or `0x9B` → `0x9C`, the pair
    /// alternating, `+0x110`), the second scaled by (d / 4, 1, d / 4) at the
    /// rate 4 / d (at least 1).
    fn start_cliff(&mut self, long: bool) {
        let pair = self.cliff.long_pair;
        self.set(Act::Cliff { long });
        self.cliff = CliffWork { long_pair: pair, rate: 1.0, ..Default::default() };
        if long {
            let (a, b) = if pair { (0x9B, 0x9C) } else { (0x99, 0x9A) };
            self.cliff.unit = a;
            self.cliff.second_unit = b;
            self.cliff.scale = self.analysis.long_cliff.dist * 0.25;
            self.vault.collide = true;
            self.play_vault_unit(a, Vec3::ONE, 0.0);
            // Past the edge already: no take-off travel.
            self.root_off = self.analysis.edge.is_some_and(|d| d <= 0.0);
        } else {
            let rec = self.analysis.short_cliff;
            self.play_cliff_hop(rec, true, 0.0);
            self.cliff.second = true;
        }
    }

    /// `LowOverJumpStatePl0010_enter` (`0x00BAC520`): `0xA6` with its root
    /// lift scaled by the record's height / `kBaseHeightOfLowObstacle`; the
    /// proxy's collision off (`+0x764` `+0x104`) until frame 10.
    /// `MiddleOverJumpStatePl0010_enter` (`0x00BAC920`): `0xA8`, then `0xAA`
    /// lifted by height / `kBaseHeightOfMiddleObstacle`, then `0xAC` when the
    /// ground a hop past the face is still high and the obstacle is thicker
    /// than 2 m (`DAT_0163B740`), else `0xAB`. Both save the turn
    /// parameters and set them to the parkour constants.
    fn start_over_jump(&mut self, kind: u32) {
        match kind {
            freerun::kind::MIDDLE_CAT_LEAP => return self.start_middle_cat_leap(),
            freerun::kind::UNEVEN_CLIFF => return self.start_uneven_cliff(),
            freerun::kind::CAT_LEAP => return self.start_cat_leap(),
            _ => {}
        }
        if kind == freerun::kind::DIVE_ROLL {
            self.start_dive_roll();
            return;
        }
        if kind == freerun::kind::SLIDING {
            self.start_sliding();
            return;
        }
        if kind == freerun::kind::SHORT_CLIFF || kind == freerun::kind::LONG_CLIFF {
            self.start_cliff(kind == freerun::kind::LONG_CLIFF);
            return;
        }
        if kind == freerun::kind::HIGH_OVER_JUMP || kind == freerun::kind::ANYWAY_HIGH_JUMP {
            self.start_high_jump(kind == freerun::kind::ANYWAY_HIGH_JUMP);
            return;
        }
        let k = &self.lib.constants;
        let middle = kind == freerun::kind::MIDDLE_OVER_JUMP;
        let rec = if middle { self.analysis.middle } else { self.analysis.low };
        let base = if middle { k.freerun("kBaseHeightOfMiddleObstacle", 1.0) } else { k.freerun("kBaseHeightOfLowObstacle", 0.5) };
        let scale = rec.height / base;
        self.set(Act::Vault);
        self.vault = VaultWork { middle, thickness: rec.thickness, height_scale: scale, ..Default::default() };
        if middle {
            self.vault.unit = anim::MIDDLE_JUMP_OFF;
            self.play_vault_unit(anim::MIDDLE_JUMP_OFF, Vec3::ONE, 0.0);
            self.vault.onto = rec.far_high && rec.thickness > 2.0;
        } else {
            self.vault.unit = anim::LOW_OVER_JUMP;
            self.vault.last = true;
            self.play_vault_unit(anim::LOW_OVER_JUMP, Vec3::new(1.0, scale, 1.0), 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ninja run's paired units: the gear loops are mirror pairs, the
    /// gear-up and the stops a motion per leading foot (what `by_foot_phase`
    /// picks by), the lean side units the same stride leaning both ways.
    /// Ninja-running at a 2.5 m gap to a long slab: the long cliff, landing
    /// on the far slab.
    #[test]
    #[ignore]
    fn ninja_run_jumps_a_gap() {
        gap_run((12.5, 40.0), Some(true));
    }

    /// A 2 m gap to a 1 m beam: the short cliff.
    #[test]
    #[ignore]
    fn ninja_run_hops_to_a_beam() {
        gap_run((12.0, 13.0), Some(false));
    }

    /// Boxes as convex bodies (faces out), one body each.
    fn box_world(boxes: &[(Vec3, Vec3)]) -> CollisionWorld {
        use crate::collision::Tri;
        let mut w = CollisionWorld::default();
        for (body, &(lo, hi)) in boxes.iter().enumerate() {
            let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            let v = [c(lo.x, lo.y, lo.z), c(hi.x, lo.y, lo.z), c(hi.x, hi.y, lo.z), c(lo.x, hi.y, lo.z), c(lo.x, lo.y, hi.z), c(hi.x, lo.y, hi.z), c(hi.x, hi.y, hi.z), c(lo.x, hi.y, hi.z)];
            for f in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]] {
                for (a, b, cc) in [(f[0], f[1], f[2]), (f[0], f[2], f[3])] {
                    let mut n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                    if n.dot((v[a] + v[b] + v[cc]) / 3.0 - (lo + hi) * 0.5) < 0.0 {
                        n = -n;
                    }
                    w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body: body as u32, solid: true });
                }
            }
            w.bodies.push(crate::collision::BodyInfo { name: format!("b{body}"), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        }
        w.build();
        w
    }

    /// Ninja-running at a wall `h` high and 1 m thick: the high / anyway-high
    /// jump, ending on its top or past it, above the floor.
    fn wall_run(h: f32, want_anyway: bool) {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0)), (Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, h, 6.0))]);
        let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -10.0), 0.0);
        let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
        let mut jumped = false;
        let mut top = f32::MIN;
        for _ in 0..240 {
            c.tick(&pad, 0.0, &w);
            jumped |= c.act == (Act::HighJump { anyway: want_anyway });
            top = top.max(c.body.pos.y);
        }
        assert!(jumped, "no high jump: {:?} at {:?}", c.act, c.body.pos);
        assert!(top > h - 0.5 && c.body.pos.y > -0.1, "top {top} end {:?} {:?}", c.act, c.body.pos);
    }

    /// Ninja-running at a 0.5 m thick slab at z 5 between heights `y`
    /// flagged `bit`: the dive roll / the slide, after which Raiden is on
    /// the floor in another state (`past`: beyond the slab), never inside it.
    fn surface_run(bit: u32, y: (f32, f32), want: Act, past: bool) {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let mut w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 200.0)), (Vec3::new(-10.0, y.0, 5.0), Vec3::new(10.0, y.1, 5.5))]);
        w.bodies[1].attr_flags = bit;
        let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -5.0), 0.0);
        let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
        let (mut entered, mut after) = (false, false);
        for _ in 0..300 {
            c.tick(&pad, 0.0, &w);
            entered |= c.act == want;
            after |= entered && c.act != want && (!past || c.body.pos.z > 6.0) && c.body.pos.y > -0.1;
            let p = c.body.pos;
            let inside = p.z > 5.0 - 0.3 && p.z < 5.5 + 0.3 && p.y < y.1 - 0.1 && p.y + 1.8 > y.0 + 0.1;
            assert!(!inside, "inside the slab: {:?} at {p:?}", c.act);
        }
        assert!(entered, "no {want:?}: {:?} at {:?}", c.act, c.body.pos);
        assert!(after, "{:?} at {:?}", c.act, c.body.pos);
    }

    /// Ninja-running from `start` (z) through `boxes`: `want` happens and
    /// Raiden ends past `z` at least `y` up in another state.
    fn leap_run(boxes: &[(Vec3, Vec3)], start: f32, want: Act, (z, y): (f32, f32)) {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let w = box_world(boxes);
        let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, start), 0.0);
        let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
        let (mut entered, mut after, mut seen) = (false, false, Vec::new());
        for _ in 0..300 {
            c.tick(&pad, 0.0, &w);
            if seen.last() != Some(&c.act.name()) {
                seen.push(c.act.name());
            }
            entered |= c.act == want;
            after |= entered && c.act != want && c.body.pos.z > z && c.body.pos.y > y;
        }
        assert!(entered && after, "{want:?}: {seen:?} end {:?}", c.body.pos);
    }

    /// A 1.5 m block 1.2 m ahead: the middle cat leap onto it.
    #[test]
    #[ignore]
    fn ninja_run_middle_cat_leap() {
        let floor = (Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0));
        leap_run(&[floor, (Vec3::new(-10.0, 0.0, 1.2), Vec3::new(10.0, 1.5, 6.0))], 0.0, Act::MiddleCatLeap, (1.3, 1.3));
    }

    /// A 2 m gap to a slab 1 m higher: the uneven cliff.
    #[test]
    #[ignore]
    fn ninja_run_uneven_cliff() {
        leap_run(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0)), (Vec3::new(-10.0, -5.0, 12.0), Vec3::new(10.0, 1.0, 40.0))], -10.0, Act::UnevenCliff, (12.0, 0.9));
    }

    /// A 4 m gap to a ledge 2.5 m higher: the cat leap.
    #[test]
    #[ignore]
    fn ninja_run_cat_leap() {
        leap_run(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0)), (Vec3::new(-10.0, -5.0, 14.0), Vec3::new(10.0, 2.5, 40.0))], -10.0, Act::CatLeap, (14.0, -10.0));
    }

    /// The tower run on a face leaning 15° (normal n): Raiden stays on the
    /// face (within 2 cm), keeps n as his up vector and covers ground at
    /// about 0.1575 m a frame with the stick forward.
    #[test]
    #[ignore]
    fn tower_run_on_a_leaning_face() {
        use crate::collision::Tri;
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let n = Vec3::new(0.0, 15f32.to_radians().sin(), -15f32.to_radians().cos());
        let (a, b) = (Vec3::X, n.cross(Vec3::X).normalize());
        let corner = |i: f32, j: f32| a * i * 100.0 + b * j * 300.0;
        let mut w = CollisionWorld::default();
        for (p, q, r) in [(corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)), (corner(-1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0))] {
            w.tris.push(Tri { a: p, b: q, c: r, n, body: 0, solid: false });
        }
        w.bodies.push(crate::collision::BodyInfo { name: "face".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        w.build();
        let start = b * 50.0;
        let mut c = Controller::new(lib, start, 0.0);
        let up = Controller::tower_face_up(&w, start + n * 0.5).unwrap_or(n);
        c.start_tower_run(start, 0.0, up);
        let pad = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
        for _ in 0..120 {
            c.tick(&pad, 0.0, &w);
            assert_eq!(c.act, Act::TowerRun);
            assert!(c.body.pos.dot(n).abs() < 0.02, "off the face: {:?}", c.body.pos);
        }
        assert!(c.up.abs_diff_eq(n, 1e-3), "{:?}", c.up);
        let moved = (c.body.pos - start).length();
        assert!(moved > 15.0 && moved < 40.0, "moved {moved}");
    }

    /// Sam's duel: X is `0x7B` (`a0e4` in the prologue) and the stick
    /// walks, never runs.
    #[test]
    #[ignore]
    fn duel_attack() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0))]);
        let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
        c.duel = true;
        c.prologue = true;
        c.tick(&PadState::default(), 0.0, &w);
        let x = PadState { held: action::LIGHT_ATTACK, pressed: action::LIGHT_ATTACK, ..Default::default() };
        c.tick(&x, 0.0, &w);
        assert_eq!(c.act, Act::Attack { chain: Chain::Duel, step: 0x467 });
        assert!(c.player.is("pl0010_a0e4"));
        for _ in 0..200 {
            c.tick(&PadState::default(), 0.0, &w);
        }
        let run = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
        for _ in 0..30 {
            c.tick(&run, 0.0, &w);
            assert_ne!(c.act, Act::Run);
        }
        assert_eq!(c.act, Act::Walk);
    }

    /// A jump hit by the Gekko's attack 8 (`+0x90` bit 24): `0xD3` drives
    /// Raiden down, the landing goes on to `0xD4`, the get-up and Idle.
    #[test]
    #[ignore]
    fn knocked_down_from_the_air() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0))]);
        let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
        let jump = PadState { held: action::JUMP, pressed: action::JUMP, ..Default::default() };
        c.tick(&jump, 0.0, &w);
        for _ in 0..20 {
            c.tick(&PadState::default(), 0.0, &w);
        }
        assert!(c.act.airborne() && c.body.pos.y > 0.3, "{:?} {:?}", c.act, c.body.pos);
        let spec = super::super::damage::HitSpec { level: 7, f8c: 0, f90: 0x100_0000 };
        c.on_enemy_hit(Vec3::new(0.0, 0.0, 3.0), 10, spec);
        assert_eq!((c.act, c.damage_action), (Act::Damage, 0xD3));
        let mut seen = Vec::new();
        for _ in 0..400 {
            c.tick(&PadState::default(), 0.0, &w);
            if seen.last() != Some(&c.damage_action) {
                seen.push(c.damage_action);
            }
            if c.act == Act::Idle {
                break;
            }
        }
        assert_eq!(c.act, Act::Idle, "{seen:x?}");
        assert!(seen.contains(&0xD4) && seen.contains(&0xCD), "{seen:x?}");
    }

    #[test]
    #[ignore]
    fn ninja_run_dive_roll() {
        // The proxy keeps colliding in the roll (only its gravity is off,
        // `0x008E9360`): Raiden rolls up to the slab, not through it.
        surface_run(freerun::attr::DIVE_ROLL, (1.0, 3.0), Act::DiveRoll, false);
    }

    #[test]
    #[ignore]
    fn ninja_run_slide() {
        surface_run(freerun::attr::SLIDING, (0.05, 0.25), Act::Sliding, true);
    }

    /// Falling with the stick and button by a wall whose top is 0.95 m above
    /// the feet and 0.8 m ahead: the grab from over (`0x00B8B920`), pulled to
    /// the absorb point, `0xC4` → `0xC7`, then the end check lands Raiden
    /// on the wall's top.
    #[test]
    #[ignore]
    fn wall_grab_from_over() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0)), (Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, 3.95, 8.0))]);
        let mut c = Controller::new(lib, Vec3::new(0.0, 3.0, 4.2), 0.0);
        let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
        c.body.vel_y = -1.0;
        c.body.grounded = false;
        c.analysis = freerun::Query { world: &w, k: &c.lib.constants, pos: c.body.pos, fwd: Vec3::Z }.analyze();
        assert_eq!(c.wall_candidate(&pad, &w), Some(WallKind::Over), "{:?}", c.analysis.wall);
        assert!(c.wall_request(&pad, &w));
        assert_eq!(c.act, Act::WallGrab { over: true });
        let mut seen_c7 = false;
        for _ in 0..240 {
            c.tick(&pad, 0.0, &w);
            seen_c7 |= c.wall.unit == WALL_GRAB_UNITS[3];
            if !matches!(c.act, Act::WallGrab { .. }) {
                break;
            }
        }
        assert!(seen_c7 && !matches!(c.act, Act::WallGrab { .. }), "{:?} at {:?}", c.act, c.body.pos);
        assert!(c.body.pos.y > 3.5 && c.body.pos.z > 5.0, "{:?} at {:?}", c.act, c.body.pos);
    }

    #[test]
    #[ignore]
    fn ninja_run_high_jump() {
        wall_run(3.0, false);
    }

    /// The exe's wall request at `0xB5` frame 8 (`0x00BDCC40`) finds
    /// Raiden still rising about 1.8 m from the wall (the grabs need it
    /// within 1 m, the pop falling): a 5 m wall is not climbed — the anyway
    /// jump peaks at 3 m + the radius. Kept to show the run; not an exe
    /// expectation.
    #[test]
    #[ignore = "the exe makes no wall state here (see above)"]
    fn ninja_run_anyway_high_jump() {
        wall_run(5.0, true);
    }

    fn gap_run(far: (f32, f32), want_long: Option<bool>) {
        use crate::collision::Tri;
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let mut w = CollisionWorld::default();
        let mut slab = |lo: Vec3, hi: Vec3, body: u32| {
            let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            let v = [c(lo.x, lo.y, lo.z), c(hi.x, lo.y, lo.z), c(hi.x, hi.y, lo.z), c(lo.x, hi.y, lo.z), c(lo.x, lo.y, hi.z), c(hi.x, lo.y, hi.z), c(hi.x, hi.y, hi.z), c(lo.x, hi.y, hi.z)];
            for f in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]] {
                for (a, b, cc) in [(f[0], f[1], f[2]), (f[0], f[2], f[3])] {
                    let mut n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                    if n.dot((v[a] + v[b] + v[cc]) / 3.0 - (lo + hi) * 0.5) < 0.0 {
                        n = -n;
                    }
                    w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body, solid: true });
                }
            }
        };
        slab(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0), 0);
        slab(Vec3::new(-10.0, -5.0, far.0), Vec3::new(10.0, 0.0, far.1), 1);
        w.bodies.push(crate::collision::BodyInfo { name: "a".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        w.bodies.push(crate::collision::BodyInfo { name: "b".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        w.build();
        let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -10.0), 0.0);
        let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
        let mut cliff = false;
        let mut landed = false;
        for _ in 0..200 {
            c.tick(&pad, 0.0, &w);
            cliff |= matches!(c.act, Act::Cliff { long } if want_long.is_none_or(|w| w == long));
            landed |= !matches!(c.act, Act::Cliff { .. } | Act::Fall { .. } | Act::Jump { .. }) && c.body.pos.z > far.0 && c.body.pos.y > -0.05;
        }
        assert!(cliff, "no gap jump: {:?} at {:?}", c.act, c.body.pos);
        assert!(landed, "fell: {:?} at {:?}", c.act, c.body.pos);
    }

    #[test]
    #[ignore]
    fn ninja_run_unit_pairs() {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let mut lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        let mut probe = |id: u32| -> (bool, f32, f32) {
            let u = lib.map.get(id).cloned().unwrap();
            let m = lib.motion(&u.motion).unwrap();
            let seq = lib.seq(&u.motion);
            let mut p = MotionPlayer::default();
            p.play(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror }, 0.0);
            let lead = foot_lead(&lib.skeleton, &mut p);
            let mut pose = mgrr_anim::Pose::default();
            p.pose(&lib.skeleton, &mut pose);
            let mut w = Vec::new();
            lib.skeleton.world_matrices(&pose, &mut w);
            (u.mirror, lead, w[lib.skeleton.index_of(0x005).unwrap()].w_axis.x)
        };
        for pair in [anim::NINJA_GEAR_MIN, anim::NINJA_GEAR_MAX] {
            let (a, b) = (probe(pair[0]), probe(pair[1]));
            assert_ne!(a.0, b.0, "{pair:?}: one of the pair is mirrored");
            assert!((a.1 + b.1).abs() < 0.02 && a.1.abs() > 0.02, "{pair:?}: foot leads {} / {}", a.1, b.1);
        }
        for pair in [anim::NINJA_GEAR_UP, anim::NINJA_STOP_MAX, anim::NINJA_STOP_MIN] {
            let (a, b) = (probe(pair[0]), probe(pair[1]));
            assert!(a.1 * b.1 < 0.0, "{pair:?}: foot leads {} / {}", a.1, b.1);
        }
        for pair in [anim::NINJA_LEAN_MIN, anim::NINJA_LEAN_MAX] {
            let (l, r) = (probe(pair[0]), probe(pair[1]));
            assert!((l.1 - r.1).abs() < 0.01 && l.2 * r.2 < 0.0, "{pair:?}: {l:?} / {r:?}");
        }
    }

    #[test]
    fn turning() {
        // 0.3 of the remaining angle, at most 30° a tick.
        let y = turn_toward(0.0, 1.0, 0.3, TURN_MAX, 0.0);
        assert!((y - 0.3).abs() < 1e-6);
        let y = turn_toward(0.0, 3.0, 0.3, TURN_MAX, 0.0);
        assert!((y - TURN_MAX).abs() < 1e-6);
        // Within the threshold nothing happens; wrap-around takes the short way.
        assert_eq!(turn_toward(0.0, 0.1, 0.5, 1.0, 0.12), 0.0);
        // Past the threshold the rate ramps in: 0.08 rad past → 0.306 of it.
        let y = turn_toward(0.0, 0.2, 0.5, 1.0, 0.12);
        assert!((y - 0.2 * 0.5 * 0.08 * TURN_RAMP).abs() < 1e-5, "{y}");
        // Rate 1 with max π snaps.
        assert!((turn_toward(0.0, 2.5, 1.0, std::f32::consts::PI, 0.0) - 2.5).abs() < 1e-6);
        // 3.0 → -3.0 is 0.28 rad through ±π, reached in one step.
        let y = turn_toward(3.0, -3.0, 1.0, 1.0, 0.0);
        assert!((y + 3.0).abs() < 1e-5, "{y}");
        let y = turn_toward(3.0, -3.0, 0.5, 1.0, 0.0);
        assert!(y > 3.0, "{y}");
    }
}
