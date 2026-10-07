//! `Em0010`: the cyborg soldier (R-00's `em0142`), its action machine as the
//! exe runs it (`docs/enemies.md`).
//!
//! The exe keeps the current action at `+0x618` and a step counter at
//! `+0x61C` (`Behavior::setState` `0x00A8CAF0`, the soldier's wrapper
//! `Em0010_requestAction` `0x00B39F00`); every frame the dispatcher
//! `Em0010_executeAction` (`0x00B5F290`) calls the action's handler, which
//! plays its animation-map motion on step 0 and advances it on the next
//! steps. When an action is done it calls `SetWait` (vtable +0x34C,
//! `Em0010_setWait` `0x00B45C60`) which goes back to the weapon's combat wait
//! (`0xE` for the blade), where the combat brain (`Em0010_thinkBlade`
//! `0x00B54DB0`) picks the next action. Actions (ids from the exe; motions are
//! animation-map ids of `Em0010_animationMap.bxm`):
//!
//! | Id | Handler | Does |
//! |---|---|---|
//! | `0x100003` | `0x00B29370` | `SetRtn` 6 start: the walk loop (`+0x197E` = 0x245 `0016`) |
//! | `4` | `0x00B42230` | noticed something: turn-look `0x28..0x2B` by the side it came from, "nortice" voice, run there (`0x2C`) |
//! | `0xE` | `0x00B29FA0` | combat wait: stance `+0x197C` (0x241 `0100`), wait 1–3 s; the brain runs |
//! | `0x13` | `0x00B37650` | run at the target (`0x24E..0x250` `0026..0028`, speed 0.8–1.2) for 3–6 s |
//! | `0x14` | `0x00B377E0` | run to a point (until within 1.5 m) |
//! | `0x10..0x12` | `0x00B42FD0`.. | strafe walk (`0x25A` / `0x25D` / `0x260`) 2–3 s (back 3–6 s), then 1 in 4 a jump slash |
//! | `0x16..0x18` | `0x00B5D5A0`.. | turn (`0x263` / `0x264` / `0x265`) |
//! | `0x19..0x1B` | `0x00B5D750`.. | step away (`0x253` / `0x254` / `0x255`) |
//! | `0x10000` | `0x00B44640` | slash `0x1E8` (`2100`) |
//! | `0x10001` | `0x00B574D0` | slash `0x1E9` (`2101`) |
//! | `0x10002` | `0x00B44850` | jump-in slash `+0x19A4` (`0x1EA` `2102`), speed scaled to the distance |
//! | `0x10004` | `0x00B44B20` | three-hit combo `0x1F0` (`2110`) |
//! | `0x10005` | `0x00B44640` | turning slash `0x1F3` (`2105`) |
//! | `0xA0000` | `0x00B50B00` | light hit: `0x195..0x197` front, `0x198/9` back, `0x19A/B` / `0x19C/D` sides |
//! | `0xA0001` | `0x00B3CC60` | heavy hit `0x19F..0x1A2` |
//! | `0xA0002` | `0x00B3CE80` | knocked back (parried) |
//! | `0xA0004` | `0x00B3D300` | knocked down `0x4C3..0x4C5` / `0x4C7..0x4C9` |
//! | `0xB0000` | `0x00B3F320` | death `0x1B0..0x1B2`, sparks, vanish after 180 frames |
//! | `0x110001` | `0x00B29E20` | guard stance `+0x199A` (`0x481`) for 60..90 frames, then `SetWait` |
//! | `0x110002` | `0x00B42D20` | blocked a blow: `+0x199C` (`0x481`) 60 frames, then `0x110001` |
//! | `0x110003` | `0x00B42E90` | guard counter: `+0x199E` (`0x483`) facing the target; flag 10 → `0x10003` |
//! | `0x10003` | `0x00B44850` | the counter's jump slash `+0x19A2` (`0x48C`) |
//! | `0xA000B` | `0x00B3DFA0` | guard broken `0x1DF` → `0xA0015` step 2 |
//! | `0xA0015` | `0x00B36970` | knocked down `0x1DF` → `0x1E0` → up `0x1E1`, "awake" voice |
//! | `0xA000C` / `0xA000F` / `0xA0014` / `0xA0017` / `0xA0018` | `0x00B3E070`.. | one reaction motion (`0x1AD` / `0x1D9` / `0x1DB` / `0x191` / `0x192`), then get up |
//! | `0xA0012` | `0x00B3D760` | launched `0x1A7` → `0x1A8` in the air → `0xA0009` landing `0x1A9` |
//! | `0xA0019` | `0x00B3E740` | blown away `0x4CB` → `0x4CC` → `0x4CD` |
//! | `0xA0010` / `0xA0011` | `0x00B3E5B0` | get up `0x1AB` / `0x1AA`, then a close counter slash |
//!
//! Perception (the engine's `cEnemyCautionStateManager` at `+0xC10`, state at
//! `+0x3C` = `+0xC4C`): the soldier's `SetInfo` sight cones (`ReflexView`:
//! 60°, ±15°, 15 m; `ScoutView`: 60°, ±20°, 25 m). Its callbacks on the
//! soldier: notice (`0x00B48ED0`, vtable 167) → action 4, found / battle
//! (`0x00B48F90`, 169) → `SetWait` + "found" voice. The state machine's own
//! update was not traced (*inferred*: inside the reflex cone = found at once,
//! inside the scout cone = notice, then found when the notice motion ends).

use super::assets::{param_float, param_int};
use crate::player::controller::turn_toward;
use crate::player::motion::{AttackSeq, Lean, MotionLib, MotionPlayer, Track, LEAN_RANGE};
use crate::player::physics::{self, Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;

/// The soldier's capsule (`CharacterControl_create(this, 1.9, 0.5, ..)` in
/// `0x00B53390`).
pub const CAPSULE: CapsuleShape = CapsuleShape { height: 1.9, radius: 0.5 };
/// Its gravity: the Havok world's × 5 (`0x008EBCD0`) × 0.5 (`+0xF4 *= 0.5`
/// after the create; *inferred* to be the gravity factor).
pub const GRAVITY: f32 = physics::WORLD_GRAVITY * 5.0 * 0.5;

/// Action ids (`+0x618`).
pub mod action {
    pub const WAIT_NO_WEAPON: u32 = 0xB;
    pub const NOTICE: u32 = 4;
    pub const COMBAT_WAIT: u32 = 0xE;
    pub const STRAFE: [u32; 3] = [0x10, 0x11, 0x12];
    pub const RUN: u32 = 0x13;
    pub const RUN_TO: u32 = 0x14;
    pub const TURN: [u32; 3] = [0x16, 0x17, 0x18];
    pub const STEP: [u32; 3] = [0x19, 0x1A, 0x1B];
    /// Back steps (`0x00B572D0` / `0x00B573E0`): `0x256` / `0x257`.
    pub const BACK_STEP: [u32; 2] = [0x1C, 0x1D];
    /// Slash `0x1F8` (`0x00B44D10`), from the back-strafe think.
    pub const SLASH_3: u32 = 0x10008;
    /// Running slash `0x1F4` (`0x00B308E0`), from the run think.
    pub const RUN_SLASH: u32 = 0x10009;
    pub const SLASH: u32 = 0x10000;
    pub const SLASH_2: u32 = 0x10001;
    pub const JUMP_SLASH: u32 = 0x10002;
    pub const COMBO: u32 = 0x10004;
    pub const TURN_SLASH: u32 = 0x10005;
    pub const HIT_LIGHT: u32 = 0xA0000;
    pub const HIT_HEAVY: u32 = 0xA0001;
    /// The other light hit (`0x00B3DDB0`): `0x1CD` / `0x1CE`, every second
    /// light hit (`+0x13D4` odd, `0x00B4DDD0`).
    pub const HIT_LIGHT_2: u32 = 0xA000A;
    pub const PARRIED: u32 = 0xA0002;
    pub const KNOCKDOWN: u32 = 0xA0004;
    /// Reeling, open to the Zandatsu (`0x00B3D760`): `0x1A7` `5143`, then the
    /// loop `0x1A8` `5144` until its timer (param `0x47` = 10, *inferred*
    /// seconds) runs out → `0xA0009`.
    pub const STUN: u32 = 0xA0005;
    /// Hit while reeling (`0x00B3D940`): `0x1E3` / `0x1E4` (`5230` / `5231`)
    /// at random → `0xA0008`.
    pub const STUN_HIT: u32 = 0xA0006;
    /// Reeling on (`0x00B3DBC0`) until the timer runs out → `0xA0009`.
    pub const STUN_AGAIN: u32 = 0xA0008;
    pub const DEATH: u32 = 0xB0000;
    /// The guard stance (`0x00B29E20`): unit `+0x199A` (`0x481`), 10-frame
    /// blend, 60..90 frames, then `SetWait`. Requested by the step-away
    /// think (1 in 4), the guard chance of the light hits' thinks
    /// (`0x00B3AF80`) and `Em0010_onHit`'s guard roll.
    pub const GUARD: u32 = 0x110001;
    /// A blow blocked in the stance (`0x00B42D20`): unit `+0x199C`
    /// (`0x481`), 60 frames, invincible 5 frames, then `0x110001`.
    pub const GUARD_BLOCK: u32 = 0x110002;
    /// The guard's counter (`0x00B42E90`): unit `+0x199E` (`0x483`),
    /// turned to the target at once, invincible 5 frames; at its end `SetWait`, its
    /// flag 10 → `0x10003`.
    pub const GUARD_TURN: u32 = 0x110003;
    /// The counter slash (`0x00B44850`, the jump slash's handler): unit
    /// `+0x19A2` (`0x48C`).
    pub const COUNTER_SLASH: u32 = 0x10003;
    /// Guard broken (`0x00B3DFA0`): `0x1DF`, then `0xA0015` from step 2.
    pub const GUARD_BROKEN: u32 = 0xA000B;
    /// Knocked down and up (`0x00B36970`): `0x1DF` → `0x1E0` (lying) →
    /// `0x1E1`, the attack timer, `SetWait`, `em0010_vo_line_action_awake`.
    pub const DOWN_UP: u32 = 0xA0015;
    /// Thrown (`0x00B3E070`): `0x1AD`, then the get-up from a hold.
    pub const THROWN: u32 = 0xA000C;
    /// Hit by kinds 0x34 / 0x40 (`0x00B3E4C0`): `0x1D9`, then get up.
    pub const HIT_LOW: u32 = 0xA000F;
    /// Get up (`0x00B3E5B0`): `0x1AB` from a hold (`0xA0010`), `0x1AA`.
    pub const GET_UP_HOLD: u32 = 0xA0010;
    pub const GET_UP: u32 = 0xA0011;
    /// Launched (`0x00B3D760`, shared with `0xA0005`): `0x1A7`, vertical
    /// speed parameter `0x53`, invincible 8 frames, `0x1A8` in the air, landing →
    /// `0xA0009`.
    pub const LAUNCHED: u32 = 0xA0012;
    /// Landing (`0x00B3DC20`): `0x1A9`, the attack timer, then get up.
    pub const LANDING: u32 = 0xA0009;
    /// Lifted (`0x00B3EAC0`): `0x1DB`, then get up.
    pub const LIFTED: u32 = 0xA0014;
    /// `0x00B3ECC0` / `0x00B3ED70`: `0x191` / `0x192`, then the get-up
    /// from a hold.
    pub const HIT_A0017: u32 = 0xA0017;
    pub const HIT_A0018: u32 = 0xA0018;
    /// Blown away (`0x00B3E740`): `0x4CB` (turned from the hit) →
    /// `0x4CC` in the air → `0x4CD` on the ground, then get up.
    pub const BLOWN: u32 = 0xA0019;
    pub const START_WALK: u32 = 0x100003;
    /// `MSG_START_ATTACK`'s run (`0x00B29440`): the run motion of the
    /// variation (`+0x198A` by `+0xAB4` mod 3; `0x4D` / `0x121` for the
    /// rifle / RPG), speed 0.8..1.2, blend 8 frames, a 3..6 s timer,
    /// turning to the target (vtable `+0x308`: rate 0.1, 0.1°..5°). It has
    /// no end of its own: the caution callbacks (found → `SetWait`) end it.
    pub const START_ATTACK: u32 = 0xA;
    /// Assault rifle (`SetWait` → `0x20000` "ASS WAIT", `0x00B2AB60`): the
    /// wait with its think `0x00B57760` (burst fire `0x00B46D20`), side walks
    /// `0x20003` / `0x20004` ("ASS WALK" `0x00B2AC70`), the approach run
    /// `0x20005` (`0x00B2AE30`), the reload `0x2000E`.
    pub const RIFLE_WAIT: u32 = 0x20000;
    pub const RIFLE_WALK: [u32; 2] = [0x20003, 0x20004];
    /// Forward / back walks (`0x00B2AC70`: centre `0x43` / `0x59`).
    pub const RIFLE_WALK_FWD: u32 = 0x20001;
    pub const RIFLE_WALK_BACK: u32 = 0x20002;
    /// Turns (`0x00B46500`: `0x61` / `0x62` / `0x63`).
    pub const RIFLE_TURN: [u32; 3] = [0x20006, 0x20007, 0x20008];
    /// RPG walks (`0x00B2B0D0` "RPG WALK": `0x11B` / `0x125` / `0x126` /
    /// `0x127`) and turns (`0x00B472D0`: `0x12D` / `0x12E` / `0x12F`).
    pub const RPG_WALK: [u32; 4] = [0x30001, 0x30002, 0x30003, 0x30004];
    pub const RPG_TURN: [u32; 3] = [0x30006, 0x30007, 0x30008];
    pub const RIFLE_RUN: u32 = 0x20005;
    pub const RIFLE_RELOAD: u32 = 0x2000E;
    /// RPG (`0x30000` "RPG WAIT" `0x00B2AFC0`, think `0x00B57F20`): fire
    /// `0x3000B` ("RPG FIRE" `0x00B477B0`), reload `0x3000C`, run `0x30005`.
    pub const RPG_WAIT: u32 = 0x30000;
    pub const RPG_RUN: u32 = 0x30005;
    pub const RPG_FIRE: u32 = 0x3000B;
    pub const RPG_RELOAD: u32 = 0x3000C;
    /// Ours: a limb cut off (the cut kinds of `0x00B392C0` pick reaction
    /// actions not traced): a heavy hit for an arm, the knock-down for a leg.
    pub const LIMB_CUT: u32 = 0xFFFF_0002;
    /// A cut piece's reaction (`0x00B4C530` → `0xA001A` legs `0x00B3EE20`,
    /// `0xA001B` / `0xA001C` arms `0x00B3F0B0`, `0xA001D` `0x00B2F830`,
    /// `0xA001E` feet `0x00B2FAA0`, `0xA001F` belt `0x00B2FB40`): one motion
    /// by the kind (`+0xDC8`), then `SetWait` in the limbless mode.
    pub const LEG_CUT: u32 = 0xA001A;
    pub const ARM_CUT: u32 = 0xA001B;
    pub const ARM_CUT_MIRRORED: u32 = 0xA001C;
    pub const LEGLESS_CUT: u32 = 0xA001D;
    pub const FOOT_CUT: u32 = 0xA001E;
    pub const BELT_CUT: u32 = 0xA001F;
    /// Ours: cut apart in Blade Mode (the exe hands the body to its cut
    /// objects; the soldier is gone).
    pub const CUT: u32 = 0xFFFF_0001;
}

/// Gun motions (`Em0010_animationMap.bxm`). The waits and the side walks
/// are 1-D blend nodes over three units at −1 / 0 / +1 (`FUN_00A9F4C0` +
/// `FUN_00A9F600`, the 4th argument the child's position) driven by the aim
/// `+0x1590` (`FUN_00A947E0`): "ASS WAIT" `0x00B2AB60` (`2405` / `2402` /
/// `2404`), "ASS WALK" `0x00B2AC70` (`2435` / the walk / `2434`), "RPG
/// WAIT" `0x00B2AFC0` (`6005` / `6002` / `6004`). Each round restarts the
/// shot's arm motion on layer 2 (`Soldier::shot_layer`: `0x325` `2440`,
/// the RPG's `0x327` `6030`).
pub mod gun {
    /// (−1, 0, +1) of the rifle wait.
    pub const RIFLE_WAIT: [u32; 3] = [0x36, 0x32, 0x35];
    pub const RIFLE_WALK: [u32; 2] = [0x5A, 0x5B]; // `2433` / `2432`
    /// (−1, +1) around the walk.
    pub const RIFLE_WALK_AIM: [u32; 2] = [0x39, 0x38];
    pub const RIFLE_RUN: u32 = 0x4D; // `2419`
    /// "ASS WALK" centres by action `0x20001..0x20004`.
    pub const RIFLE_WALK_ALL: [u32; 4] = [0x43, 0x59, 0x5A, 0x5B];
    pub const RIFLE_TURN: [u32; 3] = [0x61, 0x62, 0x63];
    pub const RIFLE_RELOAD: u32 = 0x3B;
    pub const RPG_WALK: [u32; 4] = [0x11B, 0x125, 0x126, 0x127];
    pub const RPG_WALK_AIM: [u32; 2] = [0x115, 0x114];
    pub const RPG_TURN: [u32; 3] = [0x12D, 0x12E, 0x12F];
    pub const RPG_RELOAD: u32 = 0x117;
    /// The shots' partial arm motions on layer 2 (`0x00B46D20` /
    /// `0x00B51680`: rifle round `0x325`; "RPG FIRE" `0x00B477B0`: rocket
    /// `0x327`).
    pub const RIFLE_SHOT: u32 = 0x325;
    pub const RPG_SHOT: u32 = 0x327;
    /// (−1, 0, +1) of the RPG wait.
    pub const RPG_WAIT: [u32; 3] = [0x112, 0x10E, 0x111];
    pub const RPG_RUN: u32 = 0x121; // `6014`
}

/// `0x00B295A0` / `0x00B297B0`: the aim's scale (4/π: ±45° → ±1,
/// `DAT_0163EB00`) and its ease a frame (`DAT_0163B728`).
pub const AIM_SCALE: f32 = 4.0 / std::f32::consts::PI;
pub const AIM_EASE: f32 = 0.1;
/// The aim's source bone (`FUN_00A12210(5)`).
pub const AIM_BONE: i16 = 0x005;

/// The default motion table at `+0x197C` (`Em0010_setMotionTable(0)`
/// `0x00B2E5F0`): u16 animation-map ids by offset.
pub mod table {
    pub const STANCE: u32 = 0x241; // +0x197C `0100`
    pub const WALK: u32 = 0x245; // +0x197E `0016`
    pub const STRAFE: [u32; 3] = [0x25A, 0x25D, 0x260]; // +0x1984 / 86 / 88
    pub const RUN: [u32; 3] = [0x24E, 0x24F, 0x250]; // +0x198A / 8C / 8E
    pub const TURN: [u32; 3] = [0x263, 0x264, 0x265]; // +0x19A0, +0x1990, +0x1992
    pub const STEP: [u32; 3] = [0x253, 0x254, 0x255]; // +0x1994 / 96 / 98
    pub const JUMP_SLASH: u32 = 0x1EA; // +0x19A4 `2102`
    pub const BACK_STEP: [u32; 2] = [0x256, 0x257];
    pub const SLASH_3: u32 = 0x1F8;
    pub const RUN_SLASH: u32 = 0x1F4;
    /// The guard units (`Em0010_startup` words `+0x199A` = `0x4810481`,
    /// `+0x199E` = `0x47D0483`): stance, block, counter.
    pub const GUARD: u32 = 0x481; // +0x199A
    pub const GUARD_BLOCK: u32 = 0x481; // +0x199C
    pub const GUARD_TURN: u32 = 0x483; // +0x199E
    /// `+0x19A2` (`0x48C048C`): the counter slash.
    pub const COUNTER_SLASH: u32 = 0x48C;
}

/// What a class's handler did with one of Raiden's blows, and the result
/// word it relays back to him (vt +0x198 → Raiden's hit callback
/// `0x00BDA310`, which stores it in his `+0x27D0`); `None` when the
/// handler relays nothing (ignored kinds, invincibility, grabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitReply {
    pub outcome: HitOutcome,
    pub word: Option<u32>,
}

/// What `Soldier::on_hit` did with a blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitOutcome {
    /// Not taken (dead already, or a kind the handler ignores).
    Ignored,
    /// Blocked in the guard stance (no damage).
    Blocked,
    Hit,
    Killed,
}

/// Caution states (`+0xC4C`; 4 = battle, the BGM director's "in combat"
/// test `0x00C3CB10` also needs flag `0x2000000` of `+0xD44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Caution {
    Normal = 0,
    Notice = 2,
    Battle = 4,
}

/// Small deterministic RNG (the exe's `0x00DDE2D0` / `0x00DDE2A0` /
/// `0x00DDE300` draw from the game's generator; ours is per soldier so
/// captures repeat).
#[derive(Debug, Clone, Copy)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    /// Integer in `lo..=hi` (`0x00DDE2D0`).
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u32() % (hi - lo + 1) as u32) as i32
    }
    /// Float in `lo..hi` (`0x00DDE300`).
    pub fn float(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next_u32() % 10_000) as f32 / 10_000.0 * (hi - lo)
    }
}

/// What the brain knows about its target (`+0xA84..+0xAA0`, refreshed by
/// `BehaviorEmBase_updateTargetInfo` `0x00AC4490`).
#[derive(Debug, Clone, Copy, Default)]
pub struct TargetInfo {
    pub present: bool,
    pub pos: Vec3,
    /// `+0xA8C` 3-D distance², `+0xA90` horizontal distance², `+0xA94` dy.
    pub dist2: f32,
    pub hdist2: f32,
    pub dy: f32,
    /// `+0xA9C` yaw to the target relative to the facing (wrapped), `+0xAA0` its size.
    pub rel_yaw: f32,
    pub abs_rel_yaw: f32,
    /// The target is attacking this soldier (`+0x13C4`, the player's attack
    /// list `0x00AA9120`).
    pub attacking_me: bool,
    /// The target's facing (its `+0x94` yaw) and whether it is in an attack
    /// at all (Raiden's `+0xB78`, read by Sam's dodge test `0x0041D7E0`).
    pub yaw: f32,
    pub attacking: bool,
    /// The target is in a ninja run (Raiden's vtable `+0x330`, read by
    /// `0x00AC8470`: the guns' reload delays / magazine).
    pub ninja_run: bool,
}

/// Per-tick input the world gives a soldier.
pub struct TickIn<'a> {
    pub target: TargetInfo,
    /// Another soldier holds the attack (in a `0x1xxxx` action, or nearer
    /// the target) — `Em0010_canAttack` `0x00B52800`.
    pub other_attacking: bool,
    /// The shared attack cooldown (`BattleSituation +0x44`, `0x00C15850`).
    pub global_cooldown: f32,
    pub world: &'a crate::collision::CollisionWorld,
    /// World time scale (Blade Mode / Zandatsu slows).
    pub time: f32,
    /// Corps members flagged for the sight sharing (`+0xDD8` 0x200000;
    /// *inferred*: those in battle), their feet. Empty when another enemy
    /// already shared this frame (`DAT_01D64270`).
    pub comrades: &'a [Vec3],
    /// Raiden's life 0..1 (Sam's finish, `FUN_00B7C970` / `FUN_00B7C980`).
    pub target_life: f32,
    /// The game camera's yaw (the camera's `+0x1E4`, read by Sam's
    /// `0x0041BE30`; *inferred* to be its rotation y).
    pub camera_yaw: f32,
    /// The other live enemies' feet (the line-of-fire check).
    pub others: &'a [Vec3],
}

/// What a tick produced.
#[derive(Default)]
pub struct TickOut {
    /// (offset into the tick 0..1, event).
    pub sounds: Vec<(f32, String)>,
    /// Seconds for the shared attack cooldown (`0x00C27260`), if armed.
    pub arm_cooldown: Option<f32>,
    /// The soldier finished vanishing (remove it).
    pub remove: bool,
    /// ESTs of the enemy's own effect pack to start at its chest
    /// (vtable +0x358: `0x00B345B0` effect 2 at death, `0x00B346D0` 3 at
    /// the vanish; the Gekko's 1 / 2).
    pub effects: Vec<u32>,
    /// ESTs of the enemy's own pack to start at a world position (RAY's
    /// `0x00AFAF90(est, bone position)`).
    pub effects_at: Vec<(u32, Vec3)>,
    /// Own effects to stop (EST id, fade frames; `Effects::stop_id`).
    pub effects_stop: Vec<(u32, f32)>,
    /// The body blew up (the Gekko's death, `0x00B67710`): the core
    /// explosion at the chest.
    pub explode: bool,
    /// Shots fired this tick.
    pub shots: Vec<ShotKind>,
    /// The group message this enemy sends (`0x00A85670`, corps `+0xB9C`):
    /// 1 = notice (level 2 entered), 2 = battle (level 4).
    pub group_msg: Option<u8>,
    /// This enemy found Raiden through a comrade (`0x00A88C40`): the
    /// frame's one sharing is used (`DAT_01D64270`).
    pub shared_sight: bool,
    /// The class drop (vtable `+0x364`, `0x00ACF6E0`) is called this tick:
    /// the soldier's vanish `0x00B346D0` (after the death `0xB0000`, or at
    /// once for a body cut apart, `0xB0002`), the Gekko's death explosion
    /// `0x00B67710` (`enemy::item`).
    pub drop_item: bool,
}

/// What a gun soldier fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    /// Assault rifle round (`EffectBullet` / `SeBullet` BulletId 25: `wp0040`).
    Rifle,
    /// RPG rocket (`Em0010RPGBullet`, BulletId 84: `wp1003` / `wp1000` sounds).
    Rocket,
    /// RAY's arm-pod bullets on the roof (BulletId `0x41`, behaviour kind
    /// `0xB` / `0xA`, `0x00ADAA00`; `0x00556010` / `0x00557130`).
    Pod,
}

/// The soldier.
pub struct Soldier {
    pub lib: MotionLib,
    pub motion: MotionPlayer,
    pub body: Body,
    pub yaw: f32,
    pub action: u32,
    pub step: u32,
    pub prev_action: u32,
    /// `+0x920` / `+0x924` action timers (frames).
    pub timer: f32,
    pub timer2: f32,
    /// Own attack cooldown `+0x1088` (frames) and interval `+0x18E4` (s).
    pub attack_cooldown: f32,
    pub attack_interval: f32,
    /// Motion speed of the current action (`FUN_00AC80A0`'s rate).
    pub speed: f32,
    /// Turn target (`0x00A8E880`).
    pub face: Option<Vec3>,
    pub caution: Caution,
    pub hp: i32,
    pub max_hp: i32,
    /// Weapon slots `+0x13DC` / `+0x13E0` (1 blade, 2 rifle, 3 RPG ...).
    pub weapons: [i32; 2],
    /// Blade in the hand (`+0xF74`).
    pub drawn: bool,
    /// `SetFlag` (`+0x4A8`).
    pub set_flag: u32,
    pub set_rtn: i32,
    /// `InitialRtn` (`+0x1710`, from the set record `+0xD4` by `0x00B3FC40`).
    pub initial_rtn: i32,
    /// Sight (yaw half-angle, pitch, distance), radians / metres.
    pub reflex: (f32, f32, f32),
    pub scout: (f32, f32, f32),
    /// The caution manager (`+0xC10`, `enemy::caution`).
    pub caution_mgr: super::caution::CautionManager,
    pub rng: Rng,
    /// Variation index `+0xAB4` (picks the run motion).
    pub variation: i32,
    /// Hit direction relative to the facing (`+0x914`).
    pub hit_dir: f32,
    /// Hits taken (`+0x13D4`, alternates the light reactions).
    pub hits: u32,
    /// Death variant (`+0x13CC`).
    pub death_kind: i32,
    /// The last attack windows that hit Raiden (one hit per window).
    pub hit_done: Vec<(String, u32, u32)>,
    pub params: std::sync::Arc<BattleParams>,
    /// Frames since spawn (sight starts after the first frame).
    pub age: u32,
    /// Frames left in the stun reaction (`0xA0005`.., param `0x47` × 60).
    pub stunned: f32,
    /// Stagger gauge (`+0x174C`, 30): hit levels above 4 wear it down.
    pub stagger: i32,
    /// Rounds left in the magazine (`+0x12D0`, battle parameter `0x9B`) and
    /// the burst timer (`+0x15B8`: param `0x8E` + random up to `0x8F`
    /// frames to the first shot, then 6 frames between rounds).
    pub ammo: i32,
    pub fire_timer: f32,
    /// Limbs cut off (mesh name prefixes `R_arm_` / `L_arm_` / `R_leg_` /
    /// `L_leg_` / `head`), set by `combat`.
    pub severed: Vec<&'static str>,
    /// `+0xDC8`: the last cut kind (`enemy::cutinfo`).
    pub cut_kind: u32,
    /// `+0xDC8`.. the soldier's box states after its cuts (`None` until
    /// the first cut).
    pub boxes: Option<crate::enemy::cutinfo::BoxStates>,
    pub difficulty: u32,
    /// The datsu target's bone (`0x00B34E20`: entry type 2 "gut" on bone
    /// `0x002` or `0x003` at random, no offset, size 10 → the cut must pass
    /// within 0.1 m of it).
    pub datsu_bone: i16,
    /// The gun's vertical aim −1..1 (`+0x1590`, `0x00B295A0`).
    pub aim: f32,
    /// Room to move (`0x00B37D40`): every 60 frames one of four 3 m sphere
    /// casts (r 0.5, `"Em0010MoveArea"` `0x00B30BF0`) from bone 0 along the
    /// body's axes, read a step later (`0x00B34510`): `+0xFA8` +X, `+0xFAC`
    /// −Z (behind), `+0xFB0` −X, `+0xFB4` +X; true = nothing in the way.
    pub room: [bool; 4],
    probe_step: u8,
    probe_timer: f32,
    probe_pending: bool,
    /// `+0x1948`: frames the wall check (`0x00B33DE0`, `"Em0010WallCheck"`)
    /// has hit; 30 or more sets `+0xDD4` bit 4 (`blocked`, `0x00B50E00`).
    wall_frames: f32,
    pub blocked: bool,
    /// `+0x1824`: 30 frames from `SetWait`, counting down.
    wait_left: f32,
    /// `+0x940`: the run's roll 0..2 (`0x00B37650`), read by its think.
    run_roll: i32,
    /// The burst's state `+0xFC0` (`0x00B46D20`).
    fire_state: u8,
    /// `+0x19DC`: frames before the gun may fire again (set by the
    /// reloads, counted down by the update `0x00B50E00`).
    fire_delay: f32,
    /// `+0x1970`: the side walk's time left (`0x00B51D50`).
    walk_left: f32,
    /// `+0x1B60` (`0x00B50E00` every frame, by the difficulty
    /// `0x00AC4780`): Hard 1, Very Hard / Revengeance 2, else 0. The guard
    /// rolls and the guard's block limit read it.
    pub guard_rank: u32,
    /// `+0x1740`: blows blocked in the stance (cleared by the combat wait
    /// `0x00B29FA0` and the item release `0x00B30B70`).
    pub guards: i32,
    /// `+0x1ACC` / `+0x1AC8`: the guard chance's count and its period
    /// (parameters `0x69` + rand(`0x6A`), `Em0010_startup`).
    guard_count: i32,
    guard_every: i32,
    /// `+0xDD4` bit 0x8000000: the last hit's level was above 5 (the hit
    /// intake `0x00B5CCC0` clears it, `Em0010_onHit` sets it).
    big_hit: bool,
    /// `+0x4E4`: dying (hit points gone while open to the Zandatsu).
    pub dying: bool,
    /// `+0x8D8` (`BehaviorAppBase` vt +0x220 sets it, +0x328 counts it
    /// down): frames the hit intake (`0x00B5CCC0`) ignores blows.
    invuln: f32,
    /// The hit stop (`Behavior` vt +0x214 `0x00A97EF0` through vt +0x21C):
    /// frames left at the rate 0.01.
    pub hit_stop: f32,
    /// `+0x15A0`: a push (m a frame) the update `0x00B60310` adds to the
    /// position and decays by 0.7 a frame.
    push: Vec3,
    /// `+0x15BC` / `+0x15C0` (`0x00B345B0`): frames to the vanish of a
    /// dying soldier.
    vanish: Option<f32>,
    /// `0x00B345B0`'s death spark and sound, to post on the next tick.
    die_fx: bool,
    /// The last blow's result word (`HitReply::word`).
    word: u32,
    /// `+0xDD4` bit 22, "the target point is straight ahead" (`0x00B3FF10`,
    /// every frame from `0x00B50E00`): the thinks turn, strafe for a lost
    /// target and walk off only while it is set; else they run to it.
    direct: bool,
    /// `+0x196C`: the last line-of-fire cast hit another enemy
    /// (`0x00B34080`).
    line_blocked: bool,
}

/// The step a dying soldier's reaction holds at (`+0x61C` + 1 in the exe).
const HOLD: u32 = 100;

/// Room indices (`Soldier::room`).
const ROOM_BACK: usize = 1;
const ROOM_NX: usize = 2;
const ROOM_PX: usize = 3;

fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

impl Soldier {
    /// `Em0010_startup` (`0x00B53390`) for what R-00 uses: hit points from
    /// the battle parameters (ids 0x37 / 0x38, or 0x33 / 0x34 with `SetFlag`
    /// 0x2000: base + random up to the second), the weapons by `SetType`, the
    /// attack interval (id 0xB1, +2 s with `SetFlag` 0x40), the start routine.
    pub fn new(lib: MotionLib, params: std::sync::Arc<BattleParams>, info: &super::set::SetInfo, seed: u64, difficulty: u32) -> Soldier {
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let (base_id, rand_id) = if info.set_flag & 0x2000 != 0 { (0x33, 0x34) } else { (0x37, 0x38) };
        // Column 4 of the int block holds these values (55 / 10 on Normal),
        // the per-difficulty floats the others.
        let hp = if info.hp > 0 {
            info.hp
        } else {
            super::assets::param_hp(&params, base_id, difficulty) + rng.int(0, super::assets::param_hp(&params, rand_id, difficulty))
        };
        let weapons = match info.set_type {
            1 => [2, 0],
            2 => [3, 0],
            3 => [1, 2],
            4 => [1, 3],
            6 | 10 | 0xE => [2, 1],
            7 | 0x10 => [3, 1],
            8 => [0, 0],
            0xF => [1, 4],
            0x11 => [6, 0],
            0x12 => [6, 2],
            0x13 => [2, 6],
            _ => [1, 0],
        };
        let mut attack_interval = param_float(&params, 0xB1);
        if info.set_flag & 0x40 != 0 {
            attack_interval += 2.0;
        }
        let d = |v: (f32, f32, f32)| (v.0.to_radians(), v.1.to_radians(), v.2);
        let mut s = Soldier {
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: 0,
            step: 0,
            prev_action: 0,
            timer: 0.0,
            timer2: 0.0,
            attack_cooldown: 0.0,
            attack_interval,
            speed: 1.0,
            face: None,
            caution: Caution::Normal,
            hp,
            max_hp: hp,
            weapons,
            drawn: false,
            set_flag: info.set_flag,
            set_rtn: info.set_rtn,
            initial_rtn: info.initial_rtn,
            reflex: d(info.reflex_view),
            scout: d(info.scout_view),
            caution_mgr: super::caution::CautionManager::new(Some(info.reflex_view), Some(info.scout_view)),
            variation: 0,
            hit_dir: 0.0,
            hits: 0,
            death_kind: 0,
            hit_done: Vec::new(),
            params,
            age: 0,
            stunned: 0.0,
            stagger: 30,
            rng,
            ammo: 0,
            fire_timer: 0.0,
            severed: Vec::new(),
            cut_kind: 0,
            boxes: None,
            difficulty,
            // The exe draws from the game's generator; a stream of its own
            // here so the soldier's other draws stay as they were.
            datsu_bone: if Rng(seed.rotate_left(21) | 1).next_u32() & 1 == 0 { 0x002 } else { 0x003 },
            aim: 0.0,
            room: [false; 4],
            probe_step: 0,
            probe_timer: 0.0,
            probe_pending: false,
            wall_frames: 0.0,
            blocked: false,
            wait_left: 0.0,
            run_roll: 0,
            fire_state: 0,
            fire_delay: 0.0,
            walk_left: 0.0,
            line_blocked: false,
            guard_rank: match difficulty {
                2 => 1,
                3 | 4 => 2,
                _ => 0,
            },
            guards: 0,
            guard_count: 0,
            guard_every: 0,
            big_hit: false,
            dying: false,
            invuln: 0.0,
            hit_stop: 0.0,
            push: Vec3::ZERO,
            vanish: None,
            die_fx: false,
            word: 0,
            direct: true,
        };
        s.ammo = s.magazine();
        s.variation = s.rng.int(0, 2);
        s.guard_every = super::assets::param_hp(&s.params, 0x69, difficulty) + s.rng.int(0, super::assets::param_hp(&s.params, 0x6A, difficulty));
        // `SetRtn` 6: blade drawn (`0x00B3A190`), the walk; others stand.
        match info.set_rtn {
            6 => {
                s.drawn = true;
                s.request(action::START_WALK);
            }
            _ => {
                s.drawn = s.weapons[0] == 1;
                s.set_wait();
            }
        }
        s
    }

    /// Rounds per magazine (battle parameter `0x9B`, `0x00B4D140`).
    pub fn magazine(&self) -> i32 {
        param_int(&self.params, 0x9B, 4).max(1)
    }

    /// The assault rifle (weapon type 2) or the RPG (3) in the main slot.
    pub fn gun(&self) -> Option<ShotKind> {
        match self.weapons[0] {
            2 => Some(ShotKind::Rifle),
            3 => Some(ShotKind::Rocket),
            _ => None,
        }
    }

    /// `Em0010_requestAction` (`0x00B39F00` → `0x00A8CAF0`): the new action
    /// starts at step 0 (the last request of a frame wins).
    pub fn request(&mut self, a: u32) {
        if self.action == action::CUT || (self.action == action::DEATH && a != action::DEATH) {
            return;
        }
        trace!("Em0010 request {:#x} -> {a:#x} (step {}, age {})", self.action, self.step, self.age);
        self.prev_action = self.action;
        self.action = a;
        self.step = 0;
    }

    /// The soldier's time rate: 0.01 during a hit stop (`0x00A97EF0`).
    pub fn time_scale(&self) -> f32 {
        if self.hit_stop > 0.0 {
            0.01
        } else {
            1.0
        }
    }

    /// `Em0010_requestAction` with a start step.
    fn request_step(&mut self, a: u32, step: u32) {
        self.request(a);
        if self.action == a {
            self.step = step;
        }
    }

    pub fn alive(&self) -> bool {
        self.action != action::DEATH && self.action != action::CUT
    }

    pub fn attacking(&self) -> bool {
        self.action & 0xFFFF_0000 == 0x10000
    }

    /// Plays animation-map unit `id` (`Behavior_requestAnimationByMap`
    /// `0x00AA4080`: id, blend seconds, playback speed).
    fn play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        self.play_flags(id, blend, speed, false)
    }

    /// `play` with the play flag `0x40` (mirrored).
    fn play_flags(&mut self, id: u32, blend: f32, speed: f32, mirrored: bool) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0010 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror != mirrored };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        true
    }

    fn finished(&self) -> bool {
        self.motion.finished()
    }

    /// The motion's root-motion scale (`FUN_00AC80A0`'s first argument).
    fn root_scale(&mut self, s: f32) {
        if let Some(c) = self.motion.cur.as_mut() {
            c.root_scale = Vec3::splat(s);
        }
    }

    /// `+0x18F0`: the target is in sight (the caution manager's suspicion
    /// bit, `+0x134` bit 25).
    fn visible(&self) -> bool {
        self.caution_mgr.suspicious
    }

    /// `+0xBE8`: no jump slash (`SetFlag` 0x10).
    fn no_jump(&self) -> bool {
        self.set_flag & 0x10 != 0
    }

    /// `0x00A82E80`: the caution state is 3 or 4.
    fn searching(&self) -> bool {
        matches!(self.caution_mgr.level, 3 | 4)
    }

    /// `+0x13C8`: the target faces this soldier (its yaw more than 135° from
    /// ours; *inferred* from the field's readers).
    fn faced(&self, t: &TargetInfo) -> bool {
        wrap(t.yaw - self.yaw).abs() > 135f32.to_radians()
    }

    /// `0x00B3FF10`'s `+0xDD4` bit 22. Set first; cleared when the target
    /// is out of sight and the navigation has not arrived at the target
    /// point (`0x00AA09C0` with radius 1.5, `0x00A8D380`), or in sight
    /// beyond 20 m (`+0xA8C` > 400) or with a navigation route in the way.
    /// DEVIATION: the port has no navigation mesh: the route is the straight
    /// line (arrived = within 1.5 m) and the route test (`0x00A8D3D0(6)`,
    /// `+0x1920`) is taken as false.
    fn update_direct(&mut self, t: &TargetInfo) {
        if !t.present {
            return;
        }
        self.direct = if self.visible() { t.dist2 <= 400.0 } else { t.dist2 < 2.25 };
    }

    /// `0x00B37D40` (see `room`) and the wall check of `0x00B50E00`.
    fn probe(&mut self, world: &crate::collision::CollisionWorld, dt: f32) {
        let hips = self.lib.skeleton.bones.iter().find(|b| b.id == 0).map_or(Vec3::Y, |b| b.bind_world);
        let rot = Quat::from_rotation_y(self.yaw);
        let from = self.body.pos + rot * hips;
        let free = |v: Vec3, r: f32| world.sweep_sphere_except(from, r, rot * v, crate::collision::CollisionWorld::invisible_wall).is_none();
        // DEVIATION: the wall check's cast is read as a 1 m forward sphere
        // of 0.1 m from bone 0 (its vectors were not fully decoded); the
        // `+0xDD4` bit 2 gate is not modelled.
        if !free(Vec3::Z, 0.1) && self.alive() {
            self.wall_frames += dt;
            if self.wall_frames >= 30.0 {
                self.blocked = true;
            }
        } else {
            self.wall_frames = 0.0;
            self.blocked = false;
        }
        self.probe_timer -= dt;
        if self.probe_timer > 0.0 {
            return;
        }
        let step = self.probe_step;
        if step > 0 {
            self.room[(step - 1) as usize] = self.probe_pending;
            self.probe_timer = 60.0;
        }
        let next = match step {
            0 => Some(Vec3::X * 3.0),
            1 => Some(Vec3::Z * -3.0),
            2 => Some(Vec3::X * -3.0),
            3 => Some(Vec3::X * 3.0),
            _ => None,
        };
        match next {
            Some(v) => {
                self.probe_pending = free(v, 0.5);
                self.probe_step += 1;
            }
            None => self.probe_step = 0,
        }
    }

    /// Plays `centre` as a blend node with `minus` / `plus` at −1 / +1
    /// (`FUN_00A9F4C0` + `FUN_00A9F600`), weighted by the aim.
    fn play_aim(&mut self, centre: u32, minus: u32, plus: u32, blend: f32, speed: f32) {
        if !self.play(centre, blend, speed) {
            return;
        }
        let side = |s: &mut Self, id: u32| -> Option<Track> {
            let u = s.lib.map.get(id).cloned()?;
            let m = s.lib.motion(&u.motion)?;
            let seq = s.lib.seq(&u.motion);
            Some(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror })
        };
        if let (Some(left), Some(right)) = (side(self, minus), side(self, plus)) {
            self.motion.lean = Some(Lean { left, right, param: self.aim * LEAN_RANGE });
        }
    }

    /// `0x00B295A0` (rifle) / `0x00B297B0` (RPG): the aim eases 0.1 a frame
    /// toward the pitch from bone 5 to the target × 4/π, clamped to ±1, and
    /// drives the blend node (`FUN_00A947E0`). DEVIATION: bone 5 is taken at
    /// its bind height above the root, the target point at Raiden's feet +
    /// 1.2 m (the exe's `+0x1ABC` / `+0x1AC0` target bone is not traced).
    fn update_aim(&mut self, input: &TickIn) {
        let t = input.target;
        if !t.present {
            return;
        }
        let bone = self.lib.skeleton.bones.iter().find(|b| b.id == AIM_BONE).map_or(Vec3::Y * 1.2, |b| b.bind_world);
        let from = self.body.pos + Quat::from_rotation_y(self.yaw) * bone;
        let d = t.pos + Vec3::Y * 1.2 - from;
        let pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
        let want = (pitch * AIM_SCALE).clamp(-1.0, 1.0);
        self.aim += (want - self.aim) * AIM_EASE;
        if let Some(lean) = self.motion.lean.as_mut() {
            lean.param = self.aim * LEAN_RANGE;
        }
    }

    /// `FlagsTrack` bit test of the current motion (`0x00A8C760`).
    pub fn flag(&self, bit: u32) -> bool {
        let (f0, f1) = self.motion.flags();
        if bit < 32 {
            f0 & (1 << bit) != 0
        } else {
            f1 & (1 << (bit - 32)) != 0
        }
    }

    /// The vtable +0x308 turn (`0x00A984B0`, as Raiden's) toward `face`.
    fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        if let Some(p) = self.face {
            let d = p - self.body.pos;
            if d.x * d.x + d.z * d.z > 1e-6 {
                self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), rate, max, threshold);
            }
        }
    }

    /// Current attack windows (bones resolved by the caller).
    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        let Some(t) = &self.motion.cur else { return Vec::new() };
        let s = t.seconds();
        t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end).map(|a| (*a, t.name.clone())).collect()
    }

    /// `SetWait` (vtable +0x34C, `0x00B45C60`): `+0x1824` = 30, the plain
    /// wait `0xB`, then (the weapon not lost, `+0xFA4`) the weapon's wait:
    /// `0xE` for types 1 / 5 / 6 / 7, `0x20000` rifle, `0x30000` RPG. The
    /// modes `+0x1744` 1 / 2 (`0x60000` / `0x50000`) and the `+0xDDC`
    /// 0x8000 branch (`0x70000`) are not R-00's.
    fn set_wait(&mut self) {
        // A soldier without legs stays down (ours: the severed-leg state).
        if self.legless() {
            self.request(action::LIMB_CUT);
            self.step = 3;
            return;
        }
        self.wait_left = 30.0;
        self.request(action::WAIT_NO_WEAPON);
        match self.weapons[0] {
            1 | 5 | 6 | 7 => self.request(action::COMBAT_WAIT),
            2 => self.request(action::RIFLE_WAIT),
            3 => self.request(action::RPG_WAIT),
            _ => {}
        }
    }

    /// A leg cut off above the foot (a lost foot alone, `R_leg_C`, keeps
    /// the soldier up: kinds 0x11 / 0x12).
    pub fn legless(&self) -> bool {
        self.severed.iter().any(|s| s.contains("_leg_") && !s.ends_with('C'))
    }

    /// Re-arms the soldier's own attack cooldown after an action
    /// (`+0x1088 = +0x18E4 · 60`).
    fn arm_attack_cooldown(&mut self) {
        self.attack_cooldown = self.attack_interval * 60.0;
        // `SetFlag` 0x40: 120 frames more (`0x00B44640` and the others).
        if self.set_flag & 0x40 != 0 {
            self.attack_cooldown += 120.0;
        }
    }

    /// `Em0010_canAttack` (`0x00B52800`): own cooldown over and the target
    /// in sight (or within 1.5 m), the jump slash allowed (`+0xBE8`), no
    /// other enemy attacking or nearer. DEVIATION (*inferred*): the gate
    /// `+0xDAE` > 4 / `+0xDB0` is taken as "in battle", the on-screen test
    /// `+0x18E8` as true; the `+0x1B60` = 2 shortcut is not R-00's.
    fn can_attack(&self, t: &TickIn) -> bool {
        if self.caution != Caution::Battle || self.no_jump() {
            return false;
        }
        let ok = (self.attack_cooldown <= 0.0 && self.visible()) || t.target.dist2 < 2.25;
        ok && !t.other_attacking
    }

    /// One 60 Hz tick: sight, the action, motion + root motion, the capsule.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        // Real frames (the time scale only slows the soldier).
        let frame = dt / self.time_scale();
        if self.hit_stop > 0.0 {
            self.hit_stop -= frame;
        }
        if self.invuln > 0.0 {
            self.invuln -= dt;
        }
        if self.die_fx {
            self.die_fx = false;
            out.sounds.push((0.0, "em0010_se_dmg_spark_death".into()));
            out.effects.push(2);
        }
        // `0x00B346D0`: the vanish when the dying timer runs out.
        if let Some(v) = self.vanish.as_mut() {
            *v -= dt;
            if *v <= 0.0 && self.action != action::CUT {
                self.vanish = None;
                out.sounds.push((0.0, "em0010_se_dmg_vanish".into()));
                out.sounds.push((0.0, "em0010_se_dmg_spark_explosion".into()));
                out.effects.push(3);
                out.drop_item = true;
                out.remove = true;
                self.request(action::DEATH);
                self.step = 4;
            }
        }
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        self.wait_left -= dt;
        if self.fire_delay > 0.0 {
            self.fire_delay -= dt;
        }
        if self.alive() {
            self.perceive(input, &mut out);
            self.probe(input.world, dt);
            self.update_direct(&input.target);
        }
        // The blade's thinks (`0x00B5F130` → `0x00B5D0A0`, by the action)
        // run before the action (they test step 0 = the action's first
        // frame).
        if self.alive() && self.weapons[0] == 1 {
            self.think(input, &mut out);
        }
        if self.alive() && self.gun().is_some() {
            self.line_blocked = self.line_of_fire_blocked(input);
            self.think_gun(input, &mut out);
        }
        self.execute(input, &mut out);
        if self.alive() && self.gun().is_some() {
            self.update_aim(input);
        }
        // Motion step (root motion moves and turns the body).
        let mut sounds = Vec::new();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        out.sounds.extend(sounds);
        if self.motion.aux.iter().any(|a| a.layer == 2 && a.track.finished()) {
            self.motion.fade_aux(2, 0.0);
        }
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        if self.action != action::CUT {
            let push = self.push * dt;
            self.push *= 0.7f32.powf(dt);
            physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x + push.x, 0.0, delta.z + push.z), dt / 60.0, GRAVITY);
        }
        // Dead and gone, or cut (its halves are pieces now).
        if (self.action == action::DEATH && self.step >= 4) || self.action == action::CUT {
            out.remove = true;
            // A body cut apart: the cut message → `0xB0002` (`0x00B3B110`),
            // whose first step (`0x00B3F940`) vanishes and drops at once.
            if self.action == action::CUT {
                out.drop_item = true;
            }
        }
        out
    }

    /// Sight → caution state and the callbacks (`0x00B48ED0` notice,
    /// `0x00B48F90` found).
    fn perceive(&mut self, input: &TickIn, out: &mut TickOut) {
        use super::caution::{CautionEvent, Sight, TARGET_HEIGHT};
        let t = &input.target;
        if !t.present || self.age < 2 {
            return;
        }
        // The eye (*inferred*: 1.6 m above the feet at the body's yaw; the
        // exe uses its head bone `+0x44` and that bone's yaw) and the line of
        // sight to the middle of the target's body.
        let eye = self.body.pos + Vec3::Y * 1.6;
        let mid = t.pos + Vec3::Y * (TARGET_HEIGHT * 0.5);
        let d = mid - eye;
        let len = d.length();
        let visible = len < 0.01 || input.world.raycast_except(eye, d / len, len, crate::collision::CollisionWorld::invisible_wall).is_none();
        let sight = Sight { eye, yaw: self.yaw, pitch: 0.0, target: t.pos, visible };
        if self.caution == Caution::Battle {
            // In battle only the sight bit changes (`0x00A89560` at level 4).
            self.caution_mgr.update(&sight, input.time);
            return;
        }
        // `0x00A88C40` (sight sharing, owner `SetFlag` 0x8000): a flagged
        // comrade inside a cone (its feet to 1.7 m up, line of sight) →
        // battle (`0x00A88080(1)`).
        if self.set_flag & 0x8000 != 0 && self.caution_mgr.level < 4 {
            for &c in input.comrades {
                let m = c + Vec3::Y * 0.85;
                let d = m - eye;
                let len = d.length();
                let vis = len < 0.01 || input.world.raycast_except(eye, d / len, len, crate::collision::CollisionWorld::invisible_wall).is_none();
                let s = Sight { eye, yaw: self.yaw, pitch: 0.0, target: c, visible: vis };
                if self.caution_mgr.sees(&s, super::caution::COMRADE_HEIGHT) {
                    out.shared_sight = true;
                    self.caution_mgr.battle();
                    self.found(out);
                    return;
                }
            }
        }
        match self.caution_mgr.update(&sight, input.time) {
            Some(CautionEvent::Notice) => {
                // `Em0010_onNotice` (`0x00B48ED0`): action 4; the level-2
                // entry (`0x00A87430`) tells the corps (message 1).
                self.caution = Caution::Notice;
                self.face = Some(t.pos);
                self.request(action::NOTICE);
                out.group_msg = Some(1);
            }
            Some(CautionEvent::Alert) => self.caution = Caution::Notice,
            Some(CautionEvent::Battle) => self.found(out),
            None => {}
        }
    }

    /// The found / battle callback (`0x00B48F90`): `SetWait` into the combat
    /// wait, the "found" voice.
    pub fn found(&mut self, out: &mut TickOut) {
        if self.caution == Caution::Battle || !self.alive() {
            return;
        }
        self.caution = Caution::Battle;
        self.caution_mgr.set_level(4);
        if self.action & 0xFFFF_0000 != 0xA0000 {
            self.set_wait();
        }
        out.sounds.push((0.0, "em0010_vo_line_found_1st".into()));
        // The level-4 entry (`0x00A87550` with its send flag) tells the
        // corps (message 2, `0x00A85670` + `0x00A85780`).
        out.group_msg = Some(2);
    }

    /// The group message 1 (`0x00B403F0` → `0x00A883F0(2)` →
    /// `0x00A88180`): a soldier below notice goes to level 2 and looks at
    /// the sender's point (`Em0010_onNotice`); no message is passed on.
    /// `MSG_START_ATTACK` (0xA) in the message handler `0x00B403F0`: by
    /// `InitialRtn` the caution stack gets (4, 600) for 1 / 3 or (3, 600)
    /// for 2, then (5, forever); the soldier runs at the target (action
    /// 0xA). Dead soldiers ignore it (the gate on `+0x4E4`). The `em0150` /
    /// `em0152` branch (`InitialRtn` 6 → `0xD0001`) is not R-00's; the
    /// effect reset `0x00B30B70` is not needed (no effects run then).
    pub fn start_attack(&mut self) {
        if !self.alive() {
            return;
        }
        match self.initial_rtn {
            1 | 3 => self.caution_mgr.search.push(4, 600.0),
            2 => self.caution_mgr.search.push(3, 600.0),
            _ => {}
        }
        self.caution_mgr.search.push(5, -1.0);
        self.request(action::START_ATTACK);
    }

    pub fn notice_from(&mut self, at: Vec3) {
        if !self.alive() || self.caution != Caution::Normal || self.caution_mgr.level >= 2 {
            return;
        }
        self.caution_mgr.set_level(2);
        self.caution = Caution::Notice;
        self.face = Some(at);
        self.request(action::NOTICE);
    }

    fn execute(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if t.present {
            self.face = Some(t.pos);
        }
        let dt = input.time;
        match self.action {
            action::START_WALK => {
                if self.step == 0 {
                    self.play(table::WALK, 0.3, 1.0);
                    self.step = 1;
                }
                if t.present && self.caution == Caution::Battle {
                    self.turn(1.0, 0.1f32.to_radians(), 5f32.to_radians());
                }
            }
            action::WAIT_NO_WEAPON => self.wait_no_weapon(dt),
            action::NOTICE => self.notice(&t, out),
            action::COMBAT_WAIT => {
                // `0x00B29FA0`: the stance; `+0x920` = 1..3 s (a 3..6 draw
                // first, overwritten), `+0x924` counts up. No turn here.
                if self.step == 0 {
                    self.play(table::STANCE, 0.3, 1.0);
                    self.guards = 0;
                    let _ = self.rng.int(3, 6);
                    self.step = 1;
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 0.0;
                } else {
                    self.timer -= dt;
                    self.timer2 += dt;
                }
            }
            action::START_ATTACK => {
                if self.step == 0 {
                    let id = match self.weapons[0] {
                        2 => 0x4D,
                        3 => 0x121,
                        _ => table::RUN[(self.variation % 3) as usize],
                    };
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 8.0 / 60.0, sp);
                    self.timer = self.rng.int(3, 6) as f32 * 60.0;
                    let _ = self.rng.int(0, 2);
                    self.step = 1;
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RUN => {
                // `0x00B37650`: the run of the variation, speed 0.8..1.2,
                // blend 8 frames, 3..6 s, `+0x924` = 0, `+0x940` = 0..2.
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 8.0 / 60.0, sp);
                    self.timer = self.rng.int(3, 6) as f32 * 60.0;
                    self.step = 1;
                    self.timer2 = 0.0;
                    self.run_roll = self.rng.int(0, 2);
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RUN_TO => {
                // `0x00B377E0`: until within 1.5 m of the point `+0x16C0`
                // (the target's position, `0x00B3FF10`) or the path's end
                // `+0x1718` (navigation not modelled).
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 1.0 / 6.0, sp);
                    self.step = 1;
                } else if t.dist2 < 2.25 {
                    self.set_wait();
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::STRAFE.contains(&a) => {
                // `0x00B42FD0` / `0x00B43190`: 2..3 s; `0x00B2A210` (back):
                // 3..6 s. The side ones end with a 1-in-4 jump slash.
                let i = (a - action::STRAFE[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::STRAFE[i], 0.3, sp);
                    self.timer = if i == 2 { self.rng.int(3, 6) } else { self.rng.int(2, 3) } as f32 * 60.0;
                    if i != 2 {
                        self.timer2 = 0.0;
                    }
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                        if i != 2 && self.rng.int(0, 3) == 0 && input.global_cooldown <= 0.0 && !self.no_jump() {
                            self.request(action::JUMP_SLASH);
                        }
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::TURN.contains(&a) => {
                // `0x00B5D5A0` (around, root × 1.5, ≤ 4°) / `0x00B56AF0` /
                // `0x00B56C50` (sides, ≤ 2°): turn on flag 0; at the end
                // `SetWait`, the after-turn attack, a run or a run-to.
                let i = (a - action::TURN[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::TURN[i], 8.0 / 60.0, sp);
                    self.root_scale(if i == 0 { 1.5 } else { 1.0 });
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    if self.turn_attack(input, out) {
                        return;
                    }
                    if i == 0 && t.dist2 > 64.0 && t.abs_rel_yaw < 30f32.to_radians() && self.rng.int(0, 1) != 0 {
                        self.request(action::RUN);
                        return;
                    }
                    if self.searching() && !self.visible() && t.dist2 > 12.25 {
                        self.request(action::RUN_TO);
                        return;
                    }
                }
                if self.flag(0) {
                    self.turn(0.2, 0.1f32.to_radians(), if i == 0 { 4f32 } else { 2f32 }.to_radians());
                }
            }
            a if action::STEP.contains(&a) || action::BACK_STEP.contains(&a) => {
                // Steps `0x00B5D750` (root × 1.5, speed 0.8..1.2),
                // `0x00B56FF0` / `0x00B57160`; back steps `0x00B572D0` /
                // `0x00B573E0` (≤ 1°). Flag 0: the step attack; flag 15 or
                // the end: `SetWait`; after the first step a run.
                let back = action::BACK_STEP.contains(&a);
                if self.step == 0 {
                    let (id, sp, rs) = if back {
                        (table::BACK_STEP[(a - action::BACK_STEP[0]) as usize], 1.0, 1.0)
                    } else if a == action::STEP[0] {
                        (table::STEP[0], self.rng.float(0.8, 1.2), 1.5)
                    } else {
                        (table::STEP[(a - action::STEP[0]) as usize], 1.0, 1.0)
                    };
                    self.play(id, 2.0 / 60.0, sp);
                    self.root_scale(rs);
                    self.step = 1;
                } else {
                    if !back && self.flag(0) {
                        self.step_attack(input, out);
                    }
                    if !back && self.flag(0xF) {
                        self.set_wait();
                    }
                    if self.finished() {
                        self.set_wait();
                        if self.step_attack(input, out) {
                            return;
                        }
                        if a == action::STEP[0] && t.dist2 > 64.0 && t.abs_rel_yaw < 30f32.to_radians() && self.rng.int(0, 1) != 0 {
                            self.request(action::RUN);
                            return;
                        }
                    }
                }
                if back {
                    self.turn(0.1, 0.1f32.to_radians(), 1f32.to_radians());
                } else {
                    self.turn(0.2, 0.1f32.to_radians(), 10f32.to_radians());
                }
            }
            action::RIFLE_WAIT | action::RPG_WAIT => {
                // "ASS WAIT" `0x00B2AB60` / "RPG WAIT" `0x00B2AFC0`: the
                // aim blend node, `+0x920` = (1..3 + 1) s; no turn (the
                // thinks turn by the turn actions).
                if self.step == 0 {
                    let [m, c, p] = if self.action == action::RIFLE_WAIT { gun::RIFLE_WAIT } else { gun::RPG_WAIT };
                    self.play_aim(c, m, p, 8.0 / 60.0, 1.0);
                    self.timer = (self.rng.int(1, 3) as f32 + 1.0) * 60.0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
            }
            a if a == action::RIFLE_WALK_FWD || a == action::RIFLE_WALK_BACK || action::RIFLE_WALK.contains(&a) || action::RPG_WALK.contains(&a) => {
                // "ASS WALK" `0x00B2AC70` / "RPG WALK" `0x00B2B0D0`: the
                // walk unit between the aim's −1 / +1 units, blend 16
                // frames, `+0x920` = 1..3 s (read by nothing here); turning
                // to the target in sight (rifle 0.1, 0.1°..5°; RPG 0.1,
                // 0.01°..0.5°). Their thinks end them.
                let rpg = action::RPG_WALK.contains(&a);
                if self.step == 0 {
                    let blend = 16.0 / 60.0;
                    if rpg {
                        let i = (a - action::RPG_WALK[0]) as usize;
                        self.play_aim(gun::RPG_WALK[i], gun::RPG_WALK_AIM[0], gun::RPG_WALK_AIM[1], blend, 1.0);
                    } else {
                        let i = (a - action::RIFLE_WALK_FWD) as usize;
                        if !rpg {
                            let _ = self.rng.int(3, 6);
                        }
                        self.play_aim(gun::RIFLE_WALK_ALL[i], gun::RIFLE_WALK_AIM[0], gun::RIFLE_WALK_AIM[1], blend, 1.0);
                    }
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 0.0;
                    self.step = 1;
                }
                if t.present {
                    if rpg {
                        self.turn(0.1, 0.01f32.to_radians(), 0.5f32.to_radians());
                    } else {
                        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                    }
                }
            }
            a if action::RIFLE_TURN.contains(&a) || action::RPG_TURN.contains(&a) => {
                // `0x00B46500` / `0x00B472D0`: the turn unit, the burst
                // reset, back to the wait at its end; on flag 0 turning
                // (0.1, 0.1°..1.5°).
                let rpg = action::RPG_TURN.contains(&a);
                if self.step == 0 {
                    let id = if rpg { gun::RPG_TURN[(a - action::RPG_TURN[0]) as usize] } else { gun::RIFLE_TURN[(a - action::RIFLE_TURN[0]) as usize] };
                    self.play(id, 8.0 / 60.0, 1.0);
                    self.aim = 0.0;
                    self.fire_state = 0;
                    self.step = 1;
                } else if self.finished() {
                    self.request(if rpg { action::RPG_WAIT } else { action::RIFLE_WAIT });
                }
                if t.present && self.flag(0) {
                    self.turn(0.1, 0.1f32.to_radians(), 1.5f32.to_radians());
                }
            }
            action::RIFLE_RUN | action::RPG_RUN => {
                // `0x00B2AE30` / `0x00B2B270`: the run (`0x4D` / `0x121`),
                // blend 10 frames; its think ends it.
                if self.step == 0 {
                    let id = if self.action == action::RIFLE_RUN { gun::RIFLE_RUN } else { gun::RPG_RUN };
                    self.play(id, 1.0 / 6.0, 1.0);
                    self.step = 1;
                }
                if t.present {
                    self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                }
            }
            action::RIFLE_RELOAD | action::RPG_RELOAD => {
                // `0x00B46AB0` / `0x00B47AE0`: own cooldown 120 frames (240
                // with `SetFlag` 0x40), the fire delay `+0x19DC` = param
                // `0x92` + rand `0x93` s (in a ninja run `0x97` / `0x98`;
                // RPG `0x94` / `0x95`), every frame; the magazine refilled
                // (param `0x9B`, `0x9C` in a ninja run; the RPG its maximum)
                // and the reload motion; its end → the wait.
                let rpg = self.action == action::RPG_RELOAD;
                self.attack_cooldown = if self.set_flag & 0x40 != 0 { 240.0 } else { 120.0 };
                let (a_id, b_id) = match (rpg, t.ninja_run) {
                    (true, _) => (0x94, 0x95),
                    (false, true) => (0x97, 0x98),
                    (false, false) => (0x92, 0x93),
                };
                self.fire_delay = param_float(&self.params, a_id) * 60.0 + self.rng.float(0.0, param_float(&self.params, b_id)) * 60.0;
                if self.step == 0 {
                    self.play(if rpg { gun::RPG_RELOAD } else { gun::RIFLE_RELOAD }, 8.0 / 60.0, 1.0);
                    self.ammo = if rpg { 1 } else { self.magazine_for(t.ninja_run) };
                    self.fire_state = 0;
                    self.step = 1;
                } else if self.finished() {
                    self.request(if rpg { action::RPG_WAIT } else { action::RIFLE_WAIT });
                }
            }
            action::RPG_FIRE => self.rpg_fire(input, out),
            action::LIMB_CUT => self.limb_cut(),
            action::LEG_CUT | action::ARM_CUT | action::ARM_CUT_MIRRORED | action::LEGLESS_CUT | action::FOOT_CUT | action::BELT_CUT => self.cut_reaction(),
            action::SLASH | action::SLASH_2 | action::TURN_SLASH | action::JUMP_SLASH | action::COMBO | action::SLASH_3 | action::RUN_SLASH => self.attack(input, out),
            action::HIT_LIGHT | action::HIT_HEAVY | action::PARRIED => self.hit_reaction(input),
            action::HIT_LIGHT_2 => {
                // `0x00B3DDB0`: `0x1CD` / `0x1CE`, speed 0.6..1.2 (a 0.6..1
                // draw for its 4th argument); at the end the own cooldown and
                // `SetWait`. Its frame-10 counter `0x00B3CA50` is `em0150`'s.
                if self.step == 0 {
                    let id = if self.rng.int(0, 1) == 0 { 0x1CD } else { 0x1CE };
                    let sp = self.rng.float(0.6, 1.2);
                    let _ = self.rng.float(0.6, 1.0);
                    self.play(id, 0.0, sp);
                    self.step = 1;
                } else if self.finished() {
                    self.arm_attack_cooldown();
                    self.set_wait();
                }
            }
            action::STUN | action::STUN_HIT | action::STUN_AGAIN => self.stun(),
            action::KNOCKDOWN => self.knockdown(),
            action::GUARD | action::GUARD_BLOCK | action::GUARD_TURN => self.guard(input),
            action::COUNTER_SLASH => self.attack(input, out),
            action::GUARD_BROKEN | action::DOWN_UP => self.down_up(out),
            action::THROWN | action::HIT_LOW | action::LIFTED | action::HIT_A0017 | action::HIT_A0018 => self.one_reaction(),
            action::LAUNCHED | action::LANDING | action::BLOWN => self.launched(),
            action::GET_UP | action::GET_UP_HOLD => self.get_up(input),
            action::DEATH => self.death(out),
            action::CUT => {}
            _ => self.set_wait(),
        }
    }

    /// Action 4 (`0x00B42230`). DEVIATION: the exe then runs to the place
    /// (`0x2C`, `0x2D`) and the caution manager decides; here the soldier is
    /// "found" when the look ends (*inferred*).
    fn notice(&mut self, t: &TargetInfo, out: &mut TickOut) {
        match self.step {
            0 => {
                // The look motion by where the target is: 0x28 front, 0x29
                // left/right... (`local_50` 0x28..0x2B by the dot products).
                let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
                let right = Vec3::new(fwd.z, 0.0, -fwd.x);
                let to = (t.pos - self.body.pos).normalize_or_zero();
                let side = to.dot(right);
                let idx = if side > 0.5 {
                    1
                } else if side < -0.5 {
                    2
                } else if to.dot(fwd) <= 0.0 {
                    3
                } else {
                    0
                };
                self.play(0x28 + idx, 8.0 / 60.0, 1.0);
                self.step = 1;
                // `0x00B42230`: one of two lines (bit 0 of `0x00DDE2A0(1, 1000)`).
                let line = if self.rng.next_u32() & 1 == 0 { "em0010_vo_line_nortice1" } else { "em0010_vo_line_action_nortice" };
                out.sounds.push((0.0, line.into()));
            }
            1 if self.finished() || self.motion.seconds() > 1.2 => {
                self.step = 2;
                self.found(out);
            }
            _ => {}
        }
        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
    }

    /// The blade's think by action (`0x00B5D0A0`): `0xE` → `0x00B54DB0`,
    /// `0x10` / `0x11` → `0x00B55850` / `0x00B55C60`, `0x12` → `0x00B56070`,
    /// `0x13` → `0x00B56420`, `0x14` → `0x00B567C0`. The others (`0xF`,
    /// `0xA`, `0xB`, 4) are not R-00's blade fight.
    ///
    /// Not modelled (no R-00 counterpart in the port): grenades
    /// (`0x00B34DA0` → `0x19`), navigation links (`0x00B2EA70` /
    /// `0x00B2E920` / `0x00B2E9B0` → `0x12000x`, `0x00AC4D60` → `0x26` /
    /// `0x27`), the comrade slots (`0x00B52C90` → `0x10008`, `0x00B529E0`
    /// → `0xA0021`, `0x00B52B60` → `0x1000C`), the weapon switch
    /// `0x00B3AD10` and the `+0xDDA` bit 0 mode; `+0xDD4` bit 22 is
    /// `direct` (`0x00B3FF10`).
    fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        match self.action {
            action::COMBAT_WAIT => self.think_blade(input, out),
            a if a == action::STRAFE[0] => self.think_strafe(input, out, ROOM_NX),
            a if a == action::STRAFE[1] => self.think_strafe(input, out, ROOM_PX),
            a if a == action::STRAFE[2] => self.think_back(input, out),
            action::RUN => self.think_run(input, out),
            // `0x00B3CA20` / `0x00B3DD80`: on the first frame a guard
            // chance → the stance.
            action::HIT_LIGHT | action::HIT_LIGHT_2 => {
                if self.step == 0 && self.guard_chance(&input.target) {
                    self.request(action::GUARD);
                }
            }
            action::RUN_TO => {
                // `0x00B567C0`: blocked → a side strafe.
                if self.step != 0 && self.blocked {
                    self.blocked = false;
                    let a = if self.rng.int(0, 1) != 0 { action::STRAFE[0] } else { action::STRAFE[1] };
                    self.request(a);
                }
            }
            _ => {}
        }
    }

    /// The slashes by distance (the last request wins): jump slash, combo
    /// under 3.5 m (`0x00B54DB0`; the strafes: slash under 2 m), the turning
    /// slashes under 2.5 m.
    fn attack_choice(&mut self, t: &TargetInfo, out: &mut TickOut, combo: bool) {
        self.request(action::JUMP_SLASH);
        if combo && t.dist2 < 12.25 {
            self.request(action::COMBO);
        }
        out.arm_cooldown = Some(self.attack_interval);
        if t.dist2 < 4.0 {
            self.request(action::SLASH);
            if !combo && t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
        if t.dist2 < 6.25 {
            if t.abs_rel_yaw > 60f32.to_radians() {
                self.request(action::SLASH_2);
            }
            if t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
    }

    /// Hit while in sight: a step away, then (faced) a back step or, 1 in
    /// 4, the guard stance `0x110001` (`0x00B54DB0` and the strafes'
    /// thinks).
    fn step_away(&mut self, t: &TargetInfo) {
        let i = self.rng.int(0, 2) as usize;
        self.request(action::STEP[i]);
        if self.faced(t) {
            let j = self.rng.int(0, 1) as usize;
            self.request(action::BACK_STEP[j]);
            if self.rng.int(0, 3) == 1 {
                self.request(action::GUARD);
            }
        }
    }

    /// The combat wait's think (`Em0010_thinkBlade` `0x00B54DB0`).
    fn think_blade(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if self.step == 0 || !t.present {
            return;
        }
        let deg = |d: f32| d.to_radians();
        if self.blocked {
            match self.rng.int(0, 100) % 3 {
                0 if self.room[ROOM_BACK] => return self.request(action::STRAFE[2]),
                1 if self.room[ROOM_NX] => return self.request(action::STRAFE[0]),
                2 if self.room[ROOM_PX] => return self.request(action::STRAFE[1]),
                _ => {}
            }
        }
        // Lost from sight (or no straight way) while searching: run to it.
        if self.searching() && self.wait_left < 0.0 && t.dist2 > 12.25 && (!self.visible() || !self.direct) {
            return self.request(action::RUN_TO);
        }
        if self.can_attack(input) && t.dist2 < 25.0 {
            return self.attack_choice(&t, out, true);
        }
        if t.dist2 <= 36.0 && self.visible() {
            if self.rng.int(0, 1) == 0 {
                if self.room[ROOM_PX] {
                    self.request(action::STRAFE[1]);
                }
            } else if self.room[ROOM_NX] {
                self.request(action::STRAFE[0]);
            }
        }
        if !self.no_jump() && t.dist2 <= 4.0 {
            let i = self.rng.int(0, 2) as usize;
            self.request(action::STEP[i]);
        }
        if self.visible() && ((t.dist2 > 36.0 && t.abs_rel_yaw < deg(30.0)) || (t.dist2 > 100.0 && t.abs_rel_yaw < deg(45.0))) {
            return self.request(action::RUN);
        }
        if self.direct && t.rel_yaw > deg(45.0) {
            return self.request(action::TURN[2]);
        }
        if self.direct && t.rel_yaw < deg(-45.0) {
            return self.request(action::TURN[1]);
        }
        if t.attacking_me && self.visible() {
            return self.step_away(&t);
        }
        if self.direct && (self.timer < 0.0 || !self.visible()) {
            if self.rng.int(0, 1) == 0 {
                if self.room[ROOM_PX] {
                    return self.request(action::STRAFE[1]);
                }
            } else if self.room[ROOM_NX] {
                return self.request(action::STRAFE[0]);
            }
        }
        if self.timer2 >= 120.0 {
            self.timer2 = 0.0;
        }
    }

    /// The side strafes' think (`0x00B55850` / `0x00B55C60`): no room on
    /// that side → `SetWait`; lost from sight → run to it; the attack
    /// within 6 m; hit → step away; unseen for a second → a step.
    fn think_strafe(&mut self, input: &TickIn, out: &mut TickOut, room: usize) {
        let t = input.target;
        let dt = input.time;
        if self.step != 0 {
            if !self.room[room] {
                return self.set_wait();
            }
            if t.present {
                if self.searching() && !self.visible() && self.wait_left < 0.0 && t.dist2 > 12.25 {
                    return self.request(action::RUN_TO);
                }
                if self.can_attack(input) && t.dist2 < 36.0 {
                    return self.attack_choice(&t, out, false);
                }
                if t.attacking_me && self.visible() {
                    return self.step_away(&t);
                }
                if self.visible() {
                    self.timer2 = (self.timer2 - dt).max(0.0);
                } else {
                    self.timer2 += dt;
                    if self.timer2 > 60.0 {
                        if self.rng.int(0, 1) != 0 && self.room[ROOM_NX] {
                            self.request(action::STEP[1]);
                        } else if self.room[ROOM_PX] {
                            self.request(action::STEP[2]);
                        }
                    }
                }
            }
        }
        if self.step != 0 && t.dist2 > 100.0 && !self.blocked {
            self.set_wait();
        }
    }

    /// The back strafe's think (`0x00B56070`): as the side ones with the
    /// attack within 5 m, back to the wait beyond 5 m; faced in sight at
    /// 2.5..4.5 m within 45° → the slash `0x10008`.
    fn think_back(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if self.step != 0 {
            if !self.room[ROOM_BACK] {
                return self.set_wait();
            }
            if t.present {
                if self.searching() && !self.visible() && self.wait_left < 0.0 && t.dist2 > 12.25 {
                    return self.request(action::RUN_TO);
                }
                if self.can_attack(input) && t.dist2 < 25.0 {
                    return self.attack_choice(&t, out, false);
                }
                if t.attacking_me && self.visible() {
                    return self.step_away(&t);
                }
            }
            if t.dist2 > 25.0 && !self.blocked {
                return self.set_wait();
            }
        }
        if self.visible() && self.faced(&t) && t.dist2 < 20.25 && t.dist2 > 6.25 && t.abs_rel_yaw < 45f32.to_radians() {
            self.request(action::SLASH_3);
        }
    }

    /// The run's think (`0x00B56420`): the running slash (`0x10009`, 1 in
    /// 2 within 5 m), else by the run's roll `+0x940` a jump slash under
    /// 4 m (roll 1) or the combo under 2.5 m; lost from sight for half a
    /// second → a side strafe; blocked → a side strafe; back to the wait in
    /// sight within 3.5 m and 80°. The search stack's top 2 stops it.
    fn think_run(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        if self.caution_mgr.search.top() == Some(2) {
            return;
        }
        if self.step != 0 {
            if t.present && self.can_attack(input) {
                let odd = self.rng.int(0, 100) & 1 != 0;
                let a = if t.dist2 < 25.0 && odd {
                    Some(action::RUN_SLASH)
                } else if self.run_roll == 1 {
                    (t.dist2 < 16.0).then_some(action::JUMP_SLASH)
                } else {
                    (t.dist2 < 6.25).then_some(action::COMBO)
                };
                if let Some(a) = a {
                    self.request(a);
                    out.arm_cooldown = Some(self.attack_interval);
                    return;
                }
            }
            if !self.visible() {
                self.timer2 += dt;
                if self.timer2 > 30.0 && self.direct {
                    let a = if self.rng.int(0, 1) == 0 { action::STRAFE[1] } else { action::STRAFE[0] };
                    self.request(a);
                }
            } else {
                self.timer2 = (self.timer2 - dt).max(0.0);
            }
            if self.blocked {
                self.blocked = false;
                let a = if self.rng.int(0, 1) == 0 { action::STRAFE[1] } else { action::STRAFE[0] };
                return self.request(a);
            }
        }
        if self.visible() && t.dist2 < 12.25 && t.abs_rel_yaw < 80f32.to_radians() {
            self.set_wait();
        }
    }

    /// After a turn (`0x00B56940`): 1 in 4 within 5 m on screen a jump
    /// slash, plus the combo under 3 m (`+0xDDC` = 0: the soldiers of R-00).
    fn turn_attack(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let t = &input.target;
        if self.no_jump() || self.weapons[0] != 1 || !t.present || t.dist2 >= 25.0 {
            return false;
        }
        if self.rng.int(0, 3) != 0 {
            return false;
        }
        self.request(action::JUMP_SLASH);
        if t.dist2 < 9.0 {
            self.request(action::COMBO);
        }
        out.arm_cooldown = Some(self.attack_interval);
        true
    }

    /// During / after a step (`0x00B56DB0`): the same draw within 30°, but
    /// the slash needs `+0xDDC` bit 0x80 or 0x20, which R-00's soldiers do
    /// not have (`SetType` 0xC / 0xD set them): the draw only.
    fn step_attack(&mut self, input: &TickIn, _out: &mut TickOut) -> bool {
        let t = &input.target;
        if self.no_jump() || self.weapons[0] != 1 || !t.present || t.dist2 >= 25.0 || t.abs_rel_yaw >= 30f32.to_radians() {
            return false;
        }
        let _ = self.rng.int(0, 3);
        false
    }

    /// `0xB` (`0x00B29A70`): the idle `4`, 1 in 3 `5`, 1 in 50 one of
    /// `7` / `8` / `9`, the rifle's `0x30`; `+0x920` = 10, `+0x924` =
    /// 3..6 s (1 in 4: 1..1.5 s); replayed when it ends. The rifle's second
    /// idle (`0x2E3` / `0x2E5`, 1 in 20 `0x2E4`) after `+0x924`.
    fn wait_no_weapon(&mut self, dt: f32) {
        match self.step {
            0 => {
                let mut id = 4;
                if self.rng.int(0, 100) % 3 == 0 {
                    id = 5;
                }
                if self.rng.int(0, 1000) % 50 == 0 {
                    id = [7, 8, 9][self.rng.int(0, 2) as usize];
                }
                if self.weapons[0] == 2 {
                    id = 0x30;
                }
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 1;
                self.timer = 10.0;
                self.timer2 = self.rng.int(0, 3) as f32 * 60.0 + 180.0;
                if self.rng.int(0, 3) == 2 {
                    self.timer2 = self.rng.int(0, 30) as f32 + 60.0;
                }
            }
            1 => {
                if self.weapons[0] != 2 || self.timer2 > 0.0 {
                    if self.finished() {
                        self.step = 0;
                    }
                } else {
                    self.step = 2;
                }
            }
            2 => {
                let mut id = [0x2E3, 0x2E5][self.rng.int(0, 1) as usize];
                if self.rng.int(0, 100) % 20 == 0 {
                    id = 0x2E4;
                }
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 3;
            }
            _ => {
                if self.finished() {
                    self.step = 0;
                }
            }
        }
        if self.timer > 0.0 {
            self.timer -= dt;
        }
        if self.timer2 > 0.0 {
            self.timer2 -= dt;
        }
    }

    /// `+0x196C` (`0x00B34080`, the update's line-of-fire cast toward the
    /// target): another enemy in the way. DEVIATION (*inferred*): the cast's
    /// shape is taken as a 0.5 m sphere from 1.2 m up to the target's 1.2 m,
    /// against the other enemies' feet-to-1.8 m bodies.
    fn line_of_fire_blocked(&self, input: &TickIn) -> bool {
        let t = &input.target;
        if !t.present {
            return false;
        }
        let a = self.body.pos + Vec3::Y * 1.2;
        let b = t.pos + Vec3::Y * 1.2;
        input.others.iter().any(|&o| crate::combat::segment_distance2(a, b, o, o + Vec3::Y * 1.8) < 0.5 * 0.5)
    }

    /// May fire (`0x00B30D00`): the target in sight, the fire delay
    /// `+0x19DC` over, `+0xBE8` clear, no enemy in the line of fire; when
    /// not, the burst resets (`+0xFC0` = 0). The global flags
    /// (`DAT_01BEA060`) and the player test `0x00AC8410` (Raiden's
    /// `+2000` object) are not modelled.
    fn can_shoot(&mut self) -> bool {
        let ok = self.visible() && self.fire_delay <= 0.0 && !self.no_jump() && !self.line_blocked;
        if !ok {
            self.fire_state = 0;
        }
        ok
    }

    /// The magazine (`0x9B`, or `0x9C` while the target is in a ninja run).
    fn magazine_for(&self, ninja_run: bool) -> i32 {
        if ninja_run {
            param_int(&self.params, 0x9C, 4).max(1)
        } else {
            self.magazine()
        }
    }

    /// The gun thinks by action (`0x00B5D990` rifle / `0x00B5DD90` RPG):
    /// the waits `0x00B57760` / `0x00B57F20`, the walks `0x00B51D50` /
    /// `0x00B47100`, the runs `0x00B57C10` / `0x00B583C0`, the RPG's fire
    /// `0x00B47610`. Not modelled: patrol paths (`+0xB08`, caution 1), the
    /// lost weapon `0x23`, navigation links, the comrade slot `0x1000C`, the
    /// blade switch `0x2000A` (`SetType` 6 / 7) and the weapon switch
    /// `0x00B3AD10`; `+0xDD8` flags taken as clear; `+0xDD4` bit 22 = `direct`.
    fn think_gun(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let rpg = self.gun() == Some(ShotKind::Rocket);
        let (wait, walk, run, turn) = if rpg { (action::RPG_WAIT, &action::RPG_WALK, action::RPG_RUN, &action::RPG_TURN) } else { (action::RIFLE_WAIT, &[action::RIFLE_WALK_FWD, action::RIFLE_WALK_BACK, action::RIFLE_WALK[0], action::RIFLE_WALK[1]], action::RIFLE_RUN, &action::RIFLE_TURN) };
        let deg = |d: f32| d.to_radians();
        let a = self.action;
        if a == wait {
            if self.step == 0 || !t.present {
                return;
            }
            if self.can_shoot() {
                if rpg {
                    return self.request(action::RPG_FIRE);
                }
                if self.burst(input, out) {
                    return;
                }
            }
            if (t.dist2 <= 64.0 && t.abs_rel_yaw < deg(80.0)) || self.line_blocked {
                if !self.line_blocked {
                    if self.room[ROOM_BACK] && self.rng.int(0, 2) == 0 {
                        return self.request(walk[1]);
                    }
                } else {
                    self.walk_left = self.rng.float(1.0, 2.0) * 60.0;
                }
                if self.room[ROOM_NX] && self.rng.int(0, 2) == 0 {
                    return self.request(walk[3]);
                }
                if self.room[ROOM_PX] && self.rng.int(0, 2) == 0 {
                    return self.request(walk[2]);
                }
            }
            // `+0x20008` / `+0x30008` are tested after ±60° and never
            // reached (the exe's order); only with `+0xDD4` bit 22.
            if self.direct && t.rel_yaw > deg(60.0) {
                return self.request(turn[0]);
            }
            if self.direct && t.rel_yaw < deg(-60.0) {
                return self.request(turn[1]);
            }
            if rpg {
                if !self.visible() && t.dist2 <= 2500.0 {
                    self.request(run);
                }
            } else if t.dist2 > 36.0 && ((!self.visible() && t.dist2 <= 2500.0) || (self.visible() && t.dist2 > 900.0)) {
                self.request(run);
            }
        } else if walk.contains(&a) {
            if self.step == 0 {
                return;
            }
            if self.can_shoot() {
                if rpg {
                    return self.request(action::RPG_FIRE);
                }
                if self.burst(input, out) {
                    return;
                }
            }
            if !rpg && t.dist2 > 49.0 && !self.blocked && ((!self.visible() && t.dist2 <= 1600.0) || (self.visible() && t.dist2 > 900.0)) {
                self.request(run);
            }
            if self.walk_left > 0.0 {
                self.walk_left -= input.time;
            }
            let no_room = (a == walk[1] && !self.room[ROOM_BACK]) || (a == walk[3] && !self.room[ROOM_NX]) || (a == walk[2] && !self.room[ROOM_PX]);
            if (self.walk_left <= 0.0 && t.dist2 > 100.0) || no_room {
                self.request(wait);
            }
        } else if a == run {
            if self.caution_mgr.search.top() == Some(2) {
                return;
            }
            if self.step != 0 && self.blocked {
                self.blocked = false;
                let s = if self.rng.int(0, 1) == 0 { walk[2] } else { walk[3] };
                return self.request(s);
            }
            if (rpg || self.visible()) && t.dist2 <= 36.0 && t.abs_rel_yaw < deg(80.0) {
                self.set_wait();
            }
        } else if a == action::RPG_FIRE && self.step != 0 && self.ammo <= 0 {
            // `0x00B47610`: out of rockets → the reload.
            self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0 + if self.set_flag & 0x40 != 0 { 120.0 } else { 0.0 };
            self.request(action::RPG_RELOAD);
        }
    }

    /// The rifle's burst (`0x00B46D20`, states `+0xFC0`): the first round
    /// after param `0x8E` + rand `0x8F` frames, then one every 6 frames
    /// (8 after the target's vtable `+0x1FC`, not modelled), facing the
    /// target; empty → own cooldown 60..180 (+120 with `SetFlag` 0x40),
    /// the reload `0x2000E` and true. Each round plays `0x325` on layer 2.
    fn burst(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let dt = input.time;
        let mut shared = true;
        match self.fire_state {
            0 => {
                self.fire_timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
                self.fire_state = 1;
            }
            2 | 3 => {
                self.fire_state = 3;
                shared = false;
                self.fire_timer -= dt;
                if self.fire_timer <= 0.0 && self.ammo > 0 {
                    self.shot_layer(gun::RIFLE_SHOT);
                    out.shots.push(ShotKind::Rifle);
                    self.ammo -= 1;
                    self.fire_timer = 8.0;
                }
            }
            _ => {}
        }
        if shared {
            self.fire_timer -= dt;
            if self.fire_timer <= 0.0 && self.ammo > 0 {
                self.shot_layer(gun::RIFLE_SHOT);
                out.shots.push(ShotKind::Rifle);
                self.ammo -= 1;
                self.fire_timer = 6.0;
            }
        }
        if input.target.present {
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        }
        if self.ammo <= 0 && self.fire_timer <= 0.0 {
            self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0 + if self.set_flag & 0x40 != 0 { 120.0 } else { 0.0 };
            self.request(action::RIFLE_RELOAD);
            self.ammo = self.magazine_for(input.target.ninja_run);
            self.fire_state = 0;
            return true;
        }
        false
    }

    /// "RPG FIRE" (`0x00B477B0`): the aim blend node, the warning line, the
    /// rocket after param `0x8E` + rand `0x8F` frames (`0x00B38500` at the
    /// target), then 60 frames (the think's reload comes first, the
    /// magazine being empty). The rocket plays `0x327` on layer 2.
    fn rpg_fire(&mut self, input: &TickIn, out: &mut TickOut) {
        match self.step {
            0 => {
                let [m, c, p] = gun::RPG_WAIT;
                self.play_aim(c, m, p, 8.0 / 60.0, 1.0);
                let _ = self.rng.int(3, 6);
                self.timer2 = self.rng.int(1, 3) as f32 * 60.0;
                self.timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
                out.sounds.push((0.0, "em0010_vo_line_caution_rpg".into()));
                self.step = 1;
                self.rpg_fire_step(input, out);
            }
            1 => self.rpg_fire_step(input, out),
            2 => {
                self.step = 3;
                self.timer = 60.0;
                self.rpg_fire_wait(input);
            }
            _ => self.rpg_fire_wait(input),
        }
        if input.target.present {
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        }
    }

    /// A shot's arm motion on layer 2: the layer cleared
    /// (`0x00A94BC0(2, 0)`) and the unit started on it with no blend
    /// (`0x00AA4080(unit, 2, 0, 1, 0x8000010, ..)`). *Inferred*: the
    /// layer ends with its motion (`tick`; the flag 0x10 was not decoded).
    fn shot_layer(&mut self, id: u32) {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0010 animation map id {id:#x} missing");
            return;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: false, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.fade_aux(2, 0.0);
        self.motion.play_aux(2, track, 0.0);
    }

    fn rpg_fire_step(&mut self, input: &TickIn, out: &mut TickOut) {
        self.timer -= input.time;
        if self.timer <= 0.0 && input.target.present {
            self.shot_layer(gun::RPG_SHOT);
            out.shots.push(ShotKind::Rocket);
            self.ammo -= 1;
            self.step = 2;
        }
    }

    fn rpg_fire_wait(&mut self, input: &TickIn) {
        self.timer -= input.time;
        if self.timer <= 0.0 {
            self.request(action::RPG_RELOAD);
        }
    }

    /// A limb cut off (ours): an arm → a heavy hit, then on without it (the
    /// weapon arm drops the weapon); a leg → thrown down to stay down.
    /// The cut reactions (`action::LEG_CUT` ..): the kind's motion (blend 2
    /// frames for legs / arms when `0x00AC82F0`, 10 for the others), then
    /// `SetWait` (vtable `+0x34C`) in the legless (`+0x1744` = 1) or armless
    /// (2) mode — ours: `set_wait` with the severed segments.
    fn cut_reaction(&mut self) {
        match self.step {
            0 => {
                let k = self.cut_kind;
                let (id, blend, mirrored) = match self.action {
                    // 0x364; kinds 8 / 9 0x48F (8 mirrored).
                    action::LEG_CUT => (if matches!(k, 8 | 9) { 0x48F } else { 0x364 }, 2.0, k == 8),
                    action::ARM_CUT => (0x379, 2.0, false),
                    action::ARM_CUT_MIRRORED => (0x379, 2.0, true),
                    action::LEGLESS_CUT => (0x4E9, 10.0, false),
                    action::FOOT_CUT => (if k == 0x12 { 0x4EB } else { 0x4EC }, 10.0, false),
                    _ => (0x4EE, 10.0, false),
                };
                self.play_flags(id, blend / 60.0, 1.0, mirrored);
                self.step = 1;
            }
            1 if self.finished() => {
                // Legs / arms: `+0x1088` = attack interval × 60 (+120 with
                // `SetFlag` 0x40). DEVIATION: the leg reaction's
                // `0x00B3B110` reaction-time test is not ported.
                if matches!(self.action, action::LEG_CUT | action::ARM_CUT | action::ARM_CUT_MIRRORED) {
                    self.arm_attack_cooldown();
                }
                self.set_wait();
            }
            _ => {}
        }
    }

    /// A cut piece's kind applied (`0x00B4C530`, the piece that goes on as
    /// the soldier): `segments` are the limb segments it lost (drawn with
    /// the debris), `dir` the cut's direction. Kinds 4..9, 0xE, 0xF, 0x11,
    /// 0x12, 0x1B, 0x1E; the death kinds and the Zandatsu go through
    /// `Brain::set_cut`.
    pub fn cut_reaction_for(&mut self, kind: u32, segments: &[&'static str], dir: f32) {
        if !self.alive() {
            return;
        }
        for s in segments {
            if !self.severed.contains(s) {
                self.severed.push(s);
            }
        }
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir - self.yaw);
        if segments.iter().any(|s| s.starts_with("R_arm_")) {
            // The gun-type weapons drop (`0x00B3EE20` / `0x00B3F0B0`: weapon
            // types 3, 5, 6, 7; ours: the weapon arm).
            self.drawn = false;
            self.weapons[0] = 0;
        }
        let previous = self.cut_kind;
        self.cut_kind = kind;
        let a = match kind {
            // The same leg kind again: no new reaction.
            4 | 5 | 8 | 9 if previous == kind => return,
            4 | 5 | 8 | 9 => action::LEG_CUT,
            6 => action::ARM_CUT,
            7 => action::ARM_CUT_MIRRORED,
            0xE => {
                // Legless already: `SetWait` (else `0x60007`, not ported).
                self.set_wait();
                return;
            }
            0xF => action::LEGLESS_CUT,
            0x11 | 0x12 => action::FOOT_CUT,
            0x1B => action::BELT_CUT,
            // 0x1E: the light hit `0xA0000`; 0x1C (`0xA0020`) as one
            // (DEVIATION: `0xA0020` not traced).
            _ => {
                self.take_hit(0, dir, false, false);
                return;
            }
        };
        self.request(a);
    }

    fn limb_cut(&mut self) {
        let back = self.hit_dir * self.hit_dir < 2.467_4;
        match self.step {
            0 => {
                if self.legless() {
                    self.play(if back { 0x4C7 } else { 0x4C3 }, 2.0 / 60.0, 1.0);
                    self.step = 1;
                } else {
                    self.play(0x1A0, 2.0 / 60.0, 1.0);
                    self.step = 10;
                }
            }
            1 if self.finished() => {
                self.play(if back { 0x4C8 } else { 0x4C4 }, 0.0, 1.0);
                self.step = 3;
            }
            10 if self.finished() => self.set_wait(),
            _ => {}
        }
    }

    /// The slash actions: `0x10000` / `0x10005` (`0x00B44640`), `0x10001`
    /// (`0x00B574D0`), `0x10002` (`0x00B44850`), `0x10004` (`0x00B44B20`),
    /// `0x10008` (`0x00B44D10`), `0x10009` (`0x00B308E0`). The first frame
    /// faces the target and arms the shared cooldown (`0x00C27260`); at the
    /// end the own cooldown, `SetWait` and the follow-ups within 2.5 m (the
    /// shared cooldown over): beyond 60° the second slash, beyond 120° the
    /// turning slash; after the second slash 1 in 4 a jump slash within 6 m
    /// beyond 90°. The jump slash's root motion is scaled by the distance
    /// (√d² × 0.2222, 0.2..1.3).
    fn attack(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = &input.target;
        let a = self.action;
        // Turn limits on flag 0 (the first frame uses the same rate).
        let max = match a {
            action::JUMP_SLASH | action::COUNTER_SLASH => 1f32,
            action::SLASH_3 => 10f32,
            action::RUN_SLASH => 3f32,
            _ => 5f32,
        };
        if self.step == 0 {
            let (id, blend) = match a {
                action::SLASH => (0x1E8, 0.1),
                action::TURN_SLASH => (0x1F3, 0.1),
                action::SLASH_2 => (0x1E9, 0.1),
                action::COMBO => (0x1F0, 0.1),
                action::SLASH_3 => (table::SLASH_3, 2.0 / 60.0),
                action::RUN_SLASH => (table::RUN_SLASH, 2.0 / 60.0),
                action::COUNTER_SLASH => (table::COUNTER_SLASH, 0.1),
                _ => (table::JUMP_SLASH, 0.1),
            };
            self.play(id, blend, 1.0);
            if matches!(a, action::JUMP_SLASH | action::COUNTER_SLASH) && t.present {
                self.root_scale((t.dist2.sqrt() * 0.222_222_22).clamp(0.2, 1.3));
            }
            self.step = 1;
            if a != action::RUN_SLASH {
                out.arm_cooldown = Some(self.attack_interval);
                let first = if matches!(a, action::JUMP_SLASH | action::COUNTER_SLASH) { 10f32 } else { 5f32 };
                if a != action::SLASH_3 {
                    self.turn(0.1, 0.1f32.to_radians(), first.to_radians());
                }
            }
            return;
        }
        let rate = if a == action::SLASH_3 { 0.2 } else { 0.1 };
        if self.flag(0) || a == action::SLASH_3 {
            self.turn(rate, 0.1f32.to_radians(), max.to_radians());
        }
        if !self.finished() {
            return;
        }
        if a == action::SLASH_3 || a == action::RUN_SLASH {
            self.set_wait();
            return;
        }
        self.arm_attack_cooldown();
        self.set_wait();
        if !t.present || input.global_cooldown > 0.0 || self.weapons[0] != 1 {
            return;
        }
        if a == action::SLASH_2 && self.no_jump() {
            return;
        }
        if t.dist2 < 6.25 {
            if t.abs_rel_yaw > 60f32.to_radians() {
                self.request(action::SLASH_2);
            }
            if t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
        if a == action::SLASH_2 && t.dist2 < 36.0 && t.abs_rel_yaw > 90f32.to_radians() && self.rng.int(0, 3) == 0 {
            self.request(action::JUMP_SLASH);
            // Faced at once (rate 1, up to 180°).
            self.turn(1.0, 0.1f32.to_radians(), std::f32::consts::PI);
        }
    }

    /// Damage: `Em0010_onHit` (`0x00B4DDD0`, the parts R-00 needs): hit
    /// points, the reaction action by the hit's strength, death at 0.
    /// `dir` = yaw the attack travels along (attacker → soldier).
    pub fn take_hit(&mut self, damage: i32, dir: f32, heavy: bool, launch: bool) {
        if !self.alive() {
            return;
        }
        self.hit_dir = wrap(dir - self.yaw);
        self.hp -= damage;
        self.caution = Caution::Battle;
        // `Em0010_onHit`: a Zandatsu-able soldier (vtable +0x1D8, `+0x68C`)
        // does not die at 0 hit points, it reels again (`0xA0006`) and stays
        // open to the Zandatsu.
        if self.datsu_able() {
            self.hp = self.hp.max(0);
            self.request(action::STUN_HIT);
            return;
        }
        if self.hp <= 0 {
            self.hp = 0;
            self.death_kind = self.rng.int(0, 2);
            self.request(action::DEATH);
            return;
        }
        if self.legless() {
            return;
        }
        if launch {
            self.request(action::KNOCKDOWN);
        } else if heavy {
            self.request(action::HIT_HEAVY);
        } else {
            // `0x00B4DDD0`: `0xA0000`, the count `+0x13D4` up, odd →
            // `0xA000A`.
            self.request(action::HIT_LIGHT);
            self.hits += 1;
            if self.hits & 1 == 1 {
                self.request(action::HIT_LIGHT_2);
            }
        }
    }

    /// `Em0010_onHit` (`0x00B4DDD0`) for one of Raiden's hit records
    /// (`crate::raiden_hits`); `dir` = the yaw the blow travels along
    /// (Raiden → soldier). The guard stance blocks; else the guard roll,
    /// the damage, death, and the reaction the record's kind and `+0x8C` /
    /// `+0x90` bits ask for (the last request wins, as in the exe).
    ///
    /// Not ported: the armour strip (kind `0x92`, `+0x8C` bit 2: the
    /// armoured ids), the shield guard (`+0x377` bit 0x8000), the
    /// attacker's callback / grab (`+0x184` = 9), the
    /// kill record `0x00B354B0` and the dead soldiers' reactions
    /// (`0x00B3C880`), the legless variants `0x6000x`, `0xA0002` step 2
    /// (kind `0x4F` while parried), `0xA000D` (`+0x8C` bit 0x20000 or kind
    /// `0x54`: no record of Raiden's carries them), `0xA0007`, the
    /// `0x110000` / `+0x13A8` guard breaks (nothing of the port requests
    /// `0x110000`).
    ///
    /// The result word (`local_4`, `HitReply`): 1; `+0x8C` bit 0x10000 (the
    /// cut flag) adds 0x40 when Raiden's energy is usable (`0x00BDA170`,
    /// `energy`); `+0x8C` 0x8000 or kind 0x92 turn 0x40 into 0x20; a rolled
    /// guard is 2; the lift `0xA0014` adds 0x20000 (0x20040 with the cut
    /// flag); death adds 0x80.
    pub fn on_hit(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, energy: bool) -> HitReply {
        let o = self.on_hit_inner(hit, dir, energy);
        HitReply { outcome: o, word: if o == HitOutcome::Ignored { None } else { Some(self.word) } }
    }

    fn on_hit_inner(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, energy: bool) -> HitOutcome {
        if !self.alive() || self.invuln > 0.0 || matches!(hit.kind, 0 | 1 | 2 | 0x1B0 | 0x147) {
            return HitOutcome::Ignored;
        }
        self.word = 1;
        if hit.f8c & 0x1_0000 != 0 && energy {
            self.word |= 0x40;
        }
        if hit.f8c & 0x8000 != 0 || hit.kind == 0x92 {
            self.word = (self.word & !0x40) | 0x20;
        }
        // The intake (`0x00B5CCC0`) clears `+0xDD4` bit 0x8000000; a level
        // above 5 sets it.
        self.big_hit = hit.level > 5;
        let mut damage = hit.damage;
        if hit.kind == 0x9D || hit.f8c & 0x10 != 0 {
            damage = 0;
        }
        let cur = self.action;
        // vt+0x1D8 as the blow lands.
        let datsu = self.datsu_able();
        self.caution = Caution::Battle;
        // The guard stance (`+0x13B8` is set by the startup): facing
        // Raiden, the block (`0x110002`) up to the limit (1 at rank 2, else
        // 2 blows), then the counter (`0x110003`).
        let guarding = matches!(cur, action::GUARD | action::GUARD_BLOCK | action::GUARD_TURN);
        if self.hp >= 1 {
            // Raiden's blow: the record's hit stop (`+0x10`, rate 0.01) and
            // 2 invincible frames.
            if hit.stop > 0 {
                self.hit_stop = f32::from(hit.stop);
            }
            self.invuln = 2.0;
        }
        if self.hp >= 1 && guarding && !datsu && hit.f8c & 0x2000 == 0 && (self.guard_rank == 2 || hit.level < 6) {
            self.yaw = wrap(dir + std::f32::consts::PI);
            let limit = if self.guard_rank == 2 { 1 } else { 2 };
            // DEVIATION: Raiden's busy tests (`0x00A8E2B0` / `0x00AC82F0`
            // with `0x00AC8350`: guard broken `0xA000B`, or always the
            // block) are taken as false.
            if self.guards < limit {
                self.request(action::GUARD_BLOCK);
            } else {
                self.request(action::GUARD_TURN);
            }
            self.guards += 1;
            // The block's hit stop: battle parameter `0x56` (`HitStopTime`).
            self.hit_stop = param_int(&self.params, 0x56, 3) as f32;
            return HitOutcome::Blocked;
        }
        self.hit_dir = wrap(dir - self.yaw);
        // The guard roll: kinds 0x4A..0x4C always at rank 2, 1 in 2 at
        // rank 1; kinds 0x10 / 0x30 / 0x32..0x35 1 in 2 at rank 2, 1 in 4
        // at rank 1. Not with a gun in hand, legless, or in `0xA000D` /
        // `0xA0015`. A rolled guard takes no damage.
        let mut guard = false;
        if matches!(hit.kind, 0x4A..=0x4C) && (self.guard_rank == 2 || (self.guard_rank == 1 && self.rng.int(1, 1000) & 1 != 0)) {
            guard = true;
        }
        if matches!(hit.kind, 0x10 | 0x30 | 0x32..=0x35) {
            match self.guard_rank {
                2 if self.rng.int(1, 1000) & 1 != 0 => guard = true,
                1 if self.rng.int(1, 1000) & 3 == 2 => guard = true,
                _ => {}
            }
        }
        if matches!(self.weapons[0], 2 | 3) || self.legless() || cur == action::DOWN_UP {
            guard = false;
        }
        if guard {
            damage = 0;
        }
        self.hp -= damage;
        // `+0x90` bit 0x1000: killed outright.
        if hit.f90 & 0x1000 != 0 {
            self.hp = 0;
        }
        if self.hp < 1 {
            self.hp = 0;
            self.dying = true;
            self.word |= 0x80;
            if !datsu {
                self.death_kind = self.rng.int(0, 2);
                self.request(action::DEATH);
                return HitOutcome::Killed;
            }
            // Open to the Zandatsu: `0x00B345B0` — the death spark, and the
            // vanish 240..360 frames later.
            if self.vanish.is_none() {
                self.die_fx = true;
                self.vanish = Some(240.0 + self.rng.float(0.0, 120.0));
            }
        }
        // `0x00B2E880`: the motion's guard bits (`+0xDD4` 0x400 / 0x200 from
        // flags 5 / 6, `0x00B5F290`) keep the light reaction off.
        let light = !(self.flag(5) || self.flag(6));
        // `+0x174C` (30) loses levels above 4; nothing reads it.
        if hit.level > 4 {
            self.stagger -= i32::from(hit.level);
        }
        if self.legless() {
            // The legless reactions (`0x6000x`) are not ported.
            return HitOutcome::Hit;
        }
        if !self.flag(0x10) && light {
            self.request(action::HIT_LIGHT);
            self.hits += 1;
            if self.hits & 1 == 1 {
                self.request(action::HIT_LIGHT_2);
            }
        }
        if matches!(hit.kind, 0x42 | 0x63 | 0x44) {
            self.request(action::HIT_LIGHT_2);
        }
        if hit.kind == 0x3B {
            self.request(action::HIT_A0017);
        }
        if hit.kind == 0x3E {
            self.request(action::HIT_A0018);
        }
        if hit.kind == 0x46 || hit.f90 & 0x800_0000 != 0 {
            self.request(action::LAUNCHED);
        }
        if matches!(hit.kind, 0x34 | 0x40) {
            self.request(action::HIT_LOW);
        }
        if hit.f90 & 0x200_0000 != 0 {
            self.request(action::KNOCKDOWN);
            self.stagger = crate::combat::STAGGER;
            // Turned toward Raiden (`vt+0x308(0.97, ..)`).
            let to = wrap(dir + std::f32::consts::PI - self.yaw);
            self.yaw = wrap(self.yaw + to * 0.97);
            self.hit_dir = wrap(dir - self.yaw);
        }
        if hit.f90 & 0x80_0000 != 0 {
            self.stagger = crate::combat::STAGGER;
            self.request(action::STUN);
        }
        if hit.f90 & 0x100_0000 != 0 {
            self.stagger = crate::combat::STAGGER;
            self.request(action::THROWN);
        }
        if matches!(hit.kind, 0x4B | 0x4C) {
            if guard {
                self.request(action::GUARD);
                self.word = 2;
            } else {
                self.stagger = 8;
                self.request(action::LIFTED);
                self.word |= if hit.f8c & 0x1_0000 != 0 && energy { 0x2_0040 } else { 0x2_0000 };
            }
        }
        if cur != action::DOWN_UP && hit.f8c & 0x800 != 0 {
            self.request(action::DOWN_UP);
        }
        if hit.f90 & 0x8000_0000 != 0 {
            self.request(action::HIT_A0017);
        }
        if hit.f90 & 0x4000_0000 != 0 {
            self.request(action::HIT_A0018);
        }
        if hit.f90 & 0x2000_0000 != 0 {
            self.request(action::BLOWN);
        }
        if hit.f90 & 0x8_0000 != 0 {
            self.request(action::HIT_HEAVY);
        }
        if guard && matches!(hit.kind, 0x4A | 0x10 | 0x30 | 0x32..=0x35) {
            self.request(action::GUARD);
            self.word = 2;
        }
        // Open to the Zandatsu: reeling again, unless the record throws it.
        if datsu {
            self.request(action::STUN_HIT);
            if hit.f90 & 0x200_0000 != 0 {
                self.request(action::KNOCKDOWN);
            }
            if hit.f90 & 0x4000_0000 != 0 {
                self.request(action::HIT_A0018);
            }
            if hit.f90 & 0x2000_0000 != 0 {
                self.request(action::BLOWN);
            }
            if hit.f90 & 0x8000_0000 != 0 {
                self.request(action::HIT_A0017);
            }
        }
        HitOutcome::Hit
    }

    /// `0x00B3AF80`: the guard chance of the light hits' thinks — a blade
    /// soldier (types 1 / 5 / 6 / 7) without `SetFlag` 0x800, faced
    /// (`+0x13C8`), not after a big hit at rank 0: every `guard_every`-th
    /// time (parameters `0x69` + rand(`0x6A`) again). DEVIATION: Raiden is
    /// taken as not busy (`0x00AC82F0`, his vt+0x32C; busy: a 1-in-
    /// parameter-`0x62` roll); `+0xFA4`, `+0xDD8` 0x400 / 0x2000000 and the
    /// global 0x20000 are not modelled.
    fn guard_chance(&mut self, t: &TargetInfo) -> bool {
        if !matches!(self.weapons[0], 1 | 5 | 6 | 7) || self.set_flag & 0x800 != 0 || !self.faced(t) || (self.guard_rank == 0 && self.big_hit) {
            return false;
        }
        self.guard_count += 1;
        if self.guard_count == self.guard_every {
            self.guard_count = 0;
            let d = self.difficulty;
            self.guard_every = super::assets::param_hp(&self.params, 0x69, d) + self.rng.int(0, super::assets::param_hp(&self.params, 0x6A, d));
            return true;
        }
        false
    }

    /// The guard stance `0x110001` (`0x00B29E20`), the block `0x110002`
    /// (`0x00B42D20`) and the counter `0x110003` (`0x00B42E90`).
    /// DEVIATION: the stance's world-slow sound stop (`+0xDD8` 0x2000) is
    /// not ported.
    fn guard(&mut self, input: &TickIn) {
        if self.step == 0 {
            match self.action {
                action::GUARD => {
                    self.play(table::GUARD, 10.0 / 60.0, 1.0);
                    self.timer = 60.0 + self.rng.float(0.0, 0.5) * 60.0;
                }
                action::GUARD_BLOCK => {
                    self.play(table::GUARD_BLOCK, 10.0 / 60.0, 1.0);
                    self.timer = 60.0;
                    // `+0x15A0` = (0, 0, −0.2) turned by the yaw.
                    self.push = Quat::from_rotation_y(self.yaw) * Vec3::new(0.0, 0.0, -0.2);
                    self.invuln = 5.0;
                }
                _ => {
                    self.play(table::GUARD_TURN, 10.0 / 60.0, 1.0);
                    // vt+0x308(1, 0.01°, 180°): faced at once.
                    if input.target.present {
                        self.face = Some(input.target.pos);
                    }
                    self.turn(1.0, 0.01f32.to_radians(), std::f32::consts::PI);
                    self.invuln = 5.0;
                }
            }
            self.step = 1;
        }
        match self.action {
            action::GUARD | action::GUARD_BLOCK => {
                self.timer -= input.time;
                if self.timer < 0.0 {
                    if self.action == action::GUARD {
                        self.set_wait();
                    } else {
                        self.request(action::GUARD);
                    }
                }
            }
            _ => {
                if self.finished() {
                    self.set_wait();
                }
                if self.flag(10) {
                    self.set_wait();
                    self.request(action::COUNTER_SLASH);
                }
            }
        }
    }

    /// Guard broken `0xA000B` (`0x00B3DFA0`) and `0xA0015` (`0x00B36970`):
    /// down `0x1DF`, lying `0x1E0` (one loop, *inferred* end of the looping
    /// unit), up `0x1E1`, the attack timer, `SetWait`, the "awake" line.
    fn down_up(&mut self, out: &mut TickOut) {
        match (self.action, self.step) {
            (action::GUARD_BROKEN, 0) => {
                self.play(0x1DF, 0.0, 1.0);
                self.guards = 0;
                self.step = 1;
            }
            (action::GUARD_BROKEN, _) => {
                if self.finished() {
                    self.request_step(action::DOWN_UP, 2);
                }
            }
            (_, 0) => {
                self.play(0x1DF, 2.0 / 60.0, 1.0);
                self.step = 1;
            }
            (_, 1) => {
                if self.finished() {
                    self.step = 2;
                }
            }
            (_, 2) => {
                self.play(0x1E0, 0.0, 1.0);
                self.step = 3;
            }
            (_, 3) => {
                if self.loop_done() {
                    self.step = 4;
                }
            }
            (_, 4) => {
                self.play(0x1E1, 0.0, 1.0);
                self.step = 5;
            }
            _ => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.set_wait();
                    out.sounds.push((0.0, "em0010_vo_line_action_awake".into()));
                }
            }
        }
    }

    /// The current unit ended, or a looping one went round once.
    fn loop_done(&self) -> bool {
        self.motion.cur.as_ref().is_none_or(|t| t.finished() || t.loops > 0)
    }

    /// The end of a reaction (`0x00B3B400` "get up"): `0xA0011`, or the
    /// legless state. A dying soldier (`+0x4E4`) holds its last step until
    /// the vanish timer of `0x00B345B0` ends it.
    fn reaction_end(&mut self, from_hold: bool) {
        if self.dying {
            self.step = HOLD;
            return;
        }
        if self.legless() {
            self.set_wait();
        } else if from_hold {
            // `0x00B3B440`: `0xA0010`.
            self.request(action::GET_UP_HOLD);
        } else {
            self.request(action::GET_UP);
        }
    }

    /// One reaction motion, then get up: `0xA000C` thrown `0x1AD`
    /// (`0x00B3E070`), `0xA000F` `0x1D9` (`0x00B3E4C0`), `0xA0014` lifted
    /// `0x1DB` (`0x00B3EAC0`, with the attack timer), `0xA0017` / `0xA0018`
    /// `0x191` / `0x192`. The cut-kind reactions `0x00B3B110` (cut kind
    /// 0x10 only) are not ported; the lift's rise (`0x00A8E520`) neither.
    fn one_reaction(&mut self) {
        if self.step == 0 {
            let (id, blend) = match self.action {
                action::THROWN => (0x1AD, 0.0),
                action::HIT_LOW => (0x1D9, 0.0),
                action::LIFTED => (0x1DB, 2.0 / 60.0),
                action::HIT_A0017 => (0x191, 2.0 / 60.0),
                _ => (0x192, 2.0 / 60.0),
            };
            self.play(id, blend, 1.0);
            if matches!(self.action, action::THROWN | action::HIT_LOW | action::LIFTED) {
                self.guards = 0;
            }
            self.step = 1;
            return;
        }
        if self.step == 1 && self.finished() {
            if self.action == action::LIFTED {
                self.arm_attack_cooldown();
            }
            let hold = matches!(self.action, action::THROWN | action::HIT_A0017 | action::HIT_A0018);
            self.reaction_end(hold);
        }
    }

    /// Launched `0xA0012` (`0x00B3D760`): `0x1A7` with the vertical speed
    /// `+0x894` = parameter `0x53` (0.13, *inferred* metres a frame) and
    /// 8 invincible frames, `0x1A8` until it lands → `0xA0009` (`0x00B3DC20`:
    /// `0x1A9`, the attack timer, get up). Blown away `0xA0019`
    /// (`0x00B3E740`): `0x4CB` turned from the hit → `0x4CC` while in the
    /// air → `0x4CD`, the attack timer, get up. Not ported: `+0xA20` /
    /// `+0xA24` (parameter `0x52`), the effect `0x3D`, vt+0x1D4 / +0x314 /
    /// +0x318.
    fn launched(&mut self) {
        let on_ground = self.body.grounded;
        match (self.action, self.step) {
            (action::LAUNCHED, 0) => {
                self.play(0x1A7, 0.0, 1.0);
                self.body.vel_y = param_float(&self.params, 0x53) * 60.0;
                self.body.grounded = false;
                self.invuln = 8.0;
                self.guards = 0;
                self.step = 1;
            }
            (action::LAUNCHED, 1) => {
                if self.finished() {
                    self.step = 2;
                }
            }
            (action::LAUNCHED, 2) => {
                self.play(0x1A8, 0.1, 1.0);
                self.step = 3;
            }
            (action::LAUNCHED, _) => {
                if on_ground {
                    self.request(action::LANDING);
                }
            }
            (action::LANDING, 0) => {
                self.play(0x1A9, 1.0 / 60.0, 1.0);
                self.guards = 0;
                self.step = 1;
            }
            (action::LANDING, _) => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.reaction_end(false);
                }
            }
            (_, 0) => {
                self.play(0x4CB, 2.0 / 60.0, 1.0);
                self.yaw = wrap(self.yaw + self.hit_dir + std::f32::consts::PI);
                // The blow now comes from straight ahead.
                self.hit_dir = -std::f32::consts::PI;
                self.step = 1;
            }
            (_, 1) => {
                if self.finished() {
                    self.step = if on_ground { 4 } else { 2 };
                }
            }
            (_, 2) => {
                self.play(0x4CC, 2.0 / 60.0, 1.0);
                self.step = 3;
            }
            (_, 3) => {
                if on_ground {
                    self.step = 4;
                }
            }
            (_, 4) => {
                self.play(0x4CD, 2.0 / 60.0, 1.0);
                self.step = 5;
            }
            _ => {
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.reaction_end(false);
                }
            }
        }
    }

    /// Get up `0xA0010` (`0x1AB`) / `0xA0011` (`0x1AA`) (`0x00B3E5B0`): at
    /// the end the attack timer and `SetWait`; a blade soldier within
    /// 2.5 m with the shared cooldown over strikes back — `0x10001` beyond
    /// 60°, `0x10005` beyond 120°.
    fn get_up(&mut self, input: &TickIn) {
        if self.step == 0 {
            let id = if self.action == action::GET_UP_HOLD { 0x1AB } else { 0x1AA };
            self.play(id, 2.0 / 60.0, 1.0);
            self.step = 1;
            return;
        }
        if self.finished() {
            self.arm_attack_cooldown();
            self.set_wait();
            let t = &input.target;
            if self.weapons[0] == 1 && t.present && input.global_cooldown <= 0.0 && t.dist2 < 6.25 {
                if t.abs_rel_yaw > 60f32.to_radians() {
                    self.request(action::SLASH_2);
                }
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
        }
    }

    /// A limb cut off in Blade Mode (`limb` = the mesh prefix): the cut's
    /// damage (battle parameter `0x7A`, `0x00B392C0`), the weapon dropped
    /// with the right arm, death with the head; else `LIMB_CUT`.
    pub fn sever(&mut self, limb: &'static str, damage: i32, dir: f32) {
        if !self.alive() || self.severed.contains(&limb) {
            return;
        }
        self.severed.push(limb);
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir - self.yaw);
        if limb.starts_with("R_arm_") {
            self.drawn = false;
            self.weapons[0] = 0;
        }
        self.hp -= damage;
        if self.hp <= 0 || limb == "head" {
            self.hp = 0;
            self.death_kind = self.rng.int(0, 2);
            self.request(action::DEATH);
            return;
        }
        self.request(action::LIMB_CUT);
    }

    /// The soldier's attack was parried (`0xA0002`; `perfect` = the counter
    /// stuns it: `0xA0005`, *inferred* to be what the counter's hit flag
    /// `0x800000` requests in `Em0010_onHit`).
    pub fn parried(&mut self, perfect: bool) {
        if !self.alive() {
            return;
        }
        if perfect {
            self.request(action::STUN);
        } else {
            self.request(action::PARRIED);
        }
    }

    /// Open to the Zandatsu (`Em0010` vtable +0x1D8 → `+0x68C`): the dispatchers
    /// (`0x00B52E40`, `0x00B5D0A0`, ...) clear the flag each frame and set it
    /// only in the reeling reactions `0xA0005`..`0xA0008`, `0xA0012`,
    /// `0xA0014` (ours: `0xA0007` is not ported). A Blade Mode cut through the body of such a soldier is the
    /// cut kind `0x10` of `Em0010_cutEvaluate` (`0x00B392C0`): the spine.
    pub fn datsu_able(&self) -> bool {
        self.alive() && matches!(self.action, action::STUN | action::STUN_HIT | action::STUN_AGAIN | action::LAUNCHED | action::LIFTED)
    }

    /// Reeling (`0xA0005` `0x00B3D760`, `0xA0006` `0x00B3D940`, `0xA0008`
    /// `0x00B3DBC0`): open to the Zandatsu until the timer runs out
    /// (`stunned`, frames), then back to the wait (`0xA0009`).
    fn stun(&mut self) {
        match (self.action, self.step) {
            (action::STUN, 0) => {
                self.play(0x1A7, 0.0, 1.0);
                // Param 0x47 (10; *inferred* to be seconds) arms the timer.
                self.stunned = param_float(&self.params, 0x47).max(1.0) * 60.0;
                self.step = 1;
            }
            (action::STUN, 1) if self.finished() => {
                self.play(0x1A8, 0.0, 1.0);
                self.step = 2;
            }
            (action::STUN_HIT, 0) => {
                let id = if self.rng.int(0, 1) == 0 { 0x1E3 } else { 0x1E4 };
                self.play(id, 0.0, 1.0);
                self.step = 1;
            }
            (action::STUN_HIT, 1) if self.finished() => self.request(action::STUN_AGAIN),
            (action::STUN_AGAIN, 0) => {
                self.play(0x1A8, 2.0 / 60.0, 1.0);
                self.step = 1;
            }
            _ => {}
        }
        if matches!((self.action, self.step), (action::STUN, 2) | (action::STUN_AGAIN, 1)) && self.stunned <= 0.0 {
            self.stunned = 0.0;
            if self.dying {
                self.step = HOLD;
            } else {
                self.set_wait();
            }
        }
    }

    /// `0xA0000` / `0xA0001` / `0xA0002` (`0x00B50B00`, `0x00B3CC60`,
    /// `0x00B3CE80`).
    fn hit_reaction(&mut self, input: &TickIn) {
        if self.step == 0 {
            let d = self.hit_dir;
            // The exe's side windows: 45°..135° either side.
            const Q: f32 = std::f32::consts::FRAC_PI_4;
            const Q3: f32 = 3.0 * std::f32::consts::FRAC_PI_4;
            let id = match self.action {
                action::HIT_LIGHT => {
                    let front = [0x195, 0x196, 0x197][self.rng.int(0, 2) as usize];
                    if d * d < 0.616_85 {
                        if self.rng.int(0, 1) == 0 {
                            0x198
                        } else {
                            0x199
                        }
                    } else if d > Q && d < Q3 {
                        if self.rng.int(0, 1) == 0 {
                            0x19A
                        } else {
                            0x19B
                        }
                    } else if d < -Q && d > -Q3 {
                        if self.rng.int(0, 1) == 0 {
                            0x19C
                        } else {
                            0x19D
                        }
                    } else {
                        front
                    }
                }
                action::HIT_HEAVY => {
                    if d * d >= 2.467_4 {
                        0x19F
                    } else if d > Q && d < Q3 {
                        0x1A1
                    } else if d < -Q && d > -Q3 {
                        0x1A2
                    } else {
                        0x1A0
                    }
                }
                // Parried: knocked back (`0x1D5` `5010`).
                _ => 0x1D5,
            };
            self.play(id, 2.0 / 60.0, 1.0);
            self.step = 1;
            return;
        }
        if self.finished() {
            // The light / heavy hits (`0x00B50B00` / `0x00B3CC60`) step
            // away and counter; the parried recoil (`0x00B3CE80`) only
            // re-arms the cooldown and waits.
            let was_light = self.action != action::PARRIED;
            self.arm_attack_cooldown();
            self.set_wait();
            // Close and in front: step away (`sVar2 + 0x19`).
            let t = &input.target;
            if was_light && t.present && t.dist2 < 30.25 && t.abs_rel_yaw < 60f32.to_radians() {
                let i = self.rng.int(0, 2) as usize;
                self.request(action::STEP[i]);
            }
            // The light hit's counter (`0x00B3CB30`): a blade soldier within
            // 2.5 m, 1 in 2 → the second slash (beyond 120° the turning one).
            if was_light && !self.no_jump() && matches!(self.weapons[0], 1 | 5 | 6 | 7) && t.present && t.dist2 < 6.25 && self.rng.int(0, 1) != 0 {
                self.request(action::SLASH_2);
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
        }
    }

    /// `0xA0004` (`0x00B3D300`): thrown down, lie, get up.
    fn knockdown(&mut self) {
        let back = self.hit_dir * self.hit_dir < 2.467_4;
        match self.step {
            0 => {
                self.play(if back { 0x4C7 } else { 0x4C3 }, 2.0 / 60.0, 1.0);
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.play(if back { 0x4C8 } else { 0x4C4 }, 0.0, 1.0);
                    self.timer = 40.0;
                    self.step = 2;
                }
            }
            2 => {
                self.timer -= 1.0;
                if self.timer <= 0.0 {
                    self.play(if back { 0x4C9 } else { 0x4C5 }, 5.0 / 60.0, 1.0);
                    self.step = 3;
                }
            }
            _ => {
                if self.finished() && self.step != HOLD {
                    self.arm_attack_cooldown();
                    // `0x00B3D300`: a dying soldier holds.
                    if self.dying {
                        self.step = HOLD;
                    } else {
                        self.set_wait();
                    }
                }
            }
        }
    }

    /// `0xB0000` (`0x00B3F320`): the death motion by variant (`0x1B0..0x1B2`
    /// `41a0..41a2`), "spark death" at once, then after the motion and up to
    /// 1 s more, 180 frames until the body vanishes with
    /// `em0010_se_dmg_vanish` / `spark_explosion` (`0x00B346D0`).
    fn death(&mut self, out: &mut TickOut) {
        match self.step {
            0 => {
                let speed = self.rng.float(0.9, 1.2);
                self.play(0x1B0 + self.death_kind.clamp(0, 2) as u32, 1.0 / 60.0, speed);
                out.sounds.push((0.0, "em0010_se_dmg_spark_death".into()));
                out.effects.push(2);
                self.timer = self.rng.float(0.0, 60.0);
                self.step = 1;
            }
            1 => {
                if self.finished() {
                    self.timer -= 1.0;
                    if self.timer <= 0.0 {
                        self.step = 2;
                    }
                }
            }
            2 => {
                self.timer = 180.0;
                self.step = 3;
            }
            3 => {
                self.timer -= 1.0;
                if self.timer <= 0.0 {
                    out.sounds.push((0.0, "em0010_se_dmg_vanish".into()));
                    out.sounds.push((0.0, "em0010_se_dmg_spark_explosion".into()));
                    out.effects.push(3);
                    // `0x00B346D0` → vtable `+0x364(0x20010)`.
                    out.drop_item = true;
                    self.step = 4;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_ranges() {
        let mut r = Rng(12345);
        for _ in 0..1000 {
            let v = r.int(1, 3);
            assert!((1..=3).contains(&v));
            let f = r.float(0.8, 1.2);
            assert!((0.8..1.2).contains(&f));
        }
    }

    #[test]
    fn wraps() {
        assert!((wrap(3.5) - (3.5 - std::f32::consts::TAU)).abs() < 1e-6);
        assert!((wrap(-3.5) - (-3.5 + std::f32::consts::TAU)).abs() < 1e-6);
    }
}
