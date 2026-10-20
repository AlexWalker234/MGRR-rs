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
//! | `0xB0000` | `0x00B3F320` | death `0x1B0..0x1B2`, vanish after the motion + 0..60 frames or when the 240..360-frame dying timer (from the kill) runs out |
//! | `0x110001` | `0x00B29E20` | guard stance `+0x199A` (`0x481`) for 60..90 frames, then `SetWait` |
//! | `0x110002` | `0x00B42D20` | blocked a blow: `+0x199C` (`0x481`) 60 frames, then `0x110001` |
//! | `0x110003` | `0x00B42E90` | guard counter: `+0x199E` (`0x483`) facing the target; flag 10 → `0x10003` |
//! | `0x10003` | `0x00B44850` | the counter's jump slash `+0x19A2` (`0x48C`) |
//! | `0xA000B` | `0x00B3DFA0` | guard broken `0x1DF` → `0xA0015` step 2 |
//! | `0xA0015` | `0x00B36970` | knocked down `0x1DF` → `0x1E0` → up `0x1E1`, "awake" voice |
//! | `0xA000E` | `0x00B36870` | vaulted over (message 0x24 from Raiden's AvoidMiddleOverJump): `0x1D7`, battle, then `SetWait` |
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

mod base;
mod tick;
mod execute;
mod think;
mod guns;
mod cuts;
mod damage;
mod reactions;
mod limbless;
mod knockback;
mod hang;
mod director;
mod post;
mod entry;
mod ledge;
pub mod stun_hold;
pub mod b2_helpers;
pub mod b3_helpers;
pub mod b34_request;
pub mod b37_request;
pub mod b34_weapons;
pub mod b38_steps;
pub mod b34_misc;
pub mod b3b_chains;
pub mod b30_helpers;
pub mod vault_over;
pub mod eff;
pub mod b3e_death;
pub mod b41_gates;
pub mod b59_thinks;
pub mod b5c_dispatch;
pub mod b29_vtable;
pub mod b2e_actions;
pub mod b2e_helpers;
pub mod b47_misc;
pub mod b47_armor;
pub mod b46_attack;
pub mod b3f_request;
pub mod b42_patrol;
pub mod b43_grabs;
pub mod b44_steps;
pub mod b45_misc;
pub mod b4b_steps;
pub mod b4c_startup;
pub mod b52_startup2;
pub mod b4a_legless;
pub mod b2c_mode2;
pub mod magazine;
pub mod b3b_misc;
pub mod b3b_box;
pub mod b3d_react;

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
    /// The held stun (`0x00B3E180`, `stun_hold.rs`): `0x1BE`, `0x1BF`, `0x1C0`.
    pub const STUN_HOLD: u32 = 0xA000D;
    /// Vaulted over by Raiden's AvoidMiddleOverJump (message 0x24,
    /// `0x00B36870`, `vault_over.rs`): `0x1D7`, then `SetWait`.
    pub const VAULTED_OVER: u32 = 0xA000E;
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
    /// Start routines 2 / 3 / 7 and 9 (`entry.rs`): drop in `0x00B409E0`,
    /// jump down `0x00B40DD0`, drop from above `0x00B41380`.
    pub const DROP_IN: u32 = 0x100000;
    pub const JUMP_DOWN: u32 = 0x100002;
    pub const DROP_ABOVE: u32 = 0x100004;
    /// The ledge jump (`0x00B43870`, `ledge.rs`): requested by the walks'
    /// and runs' thinks when the floor check finds no floor ahead.
    pub const LEDGE_JUMP: u32 = 0x120001;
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
    /// The limbless modes (`Em0010_setWait` with `+0x1744` = 1 / 2; the
    /// actions are documented in `docs/enemies.md`, ported in `limbless.rs`).
    /// Legless: wait `0x00B49420`, crawl `0x00B2BCF0`, blade `0x00B2BDE0`,
    /// rifle aim `0x00B49690`, rifle wait `0x00B2BF00`, step back
    /// `0x00B2BFA0`, fire `0x00B49890`, light hit `0x00B32520`, death
    /// `0x00B32620`, turns `0x00B2C070`.
    pub const LEGLESS_WAIT: u32 = 0x60000;
    pub const LEGLESS_CRAWL: u32 = 0x60001;
    pub const LEGLESS_MELEE: u32 = 0x60002;
    pub const LEGLESS_AIM: u32 = 0x60003;
    pub const LEGLESS_RIFLE: u32 = 0x60004;
    pub const LEGLESS_BACK: u32 = 0x60005;
    pub const LEGLESS_FIRE: u32 = 0x60006;
    pub const LEGLESS_HIT: u32 = 0x60007;
    pub const LEGLESS_DEATH: u32 = 0x60008;
    pub const LEGLESS_TURN_NEG: u32 = 0x60009;
    pub const LEGLESS_TURN_POS: u32 = 0x6000A;
    /// The legless knock-backs (`knockback.rs`): knock-down `0x00B49AA0`,
    /// launch `0x00B49D70`, dead launch `0x00B49F30`, `0x00B4A050`,
    /// `0x00B4A160`, landing `0x00B4A1B0`, recovery `0x00B32700`, stun
    /// `0x00B4A2E0`.
    pub const LEGLESS_KNOCK: u32 = 0x6000B;
    pub const LEGLESS_LAUNCH: u32 = 0x6000C;
    pub const LEGLESS_DEAD_LAUNCH: u32 = 0x6000D;
    pub const LEGLESS_DEAD_AIR: u32 = 0x6000E;
    pub const LEGLESS_DEAD_FALL: u32 = 0x6000F;
    pub const LEGLESS_LANDING: u32 = 0x60010;
    pub const LEGLESS_RECOVER: u32 = 0x60011;
    pub const LEGLESS_STUN: u32 = 0x60012;
    /// The give-up fade-out (`0x00B2F940`).
    pub const GIVE_UP: u32 = 0xB000A;
    /// Armless (`+0x1744` = 2): wait `0x00B4A6A0`, crawl `0x00B388D0`, blade
    /// `0x00B2C280`, rifle aim `0x00B4A920`, rifle wait `0x00B2C370`, step
    /// back `0x00B2C460`, fire `0x00B4AC10`, unarmed strike `0x00B2C550`.
    pub const ARMLESS_WAIT: u32 = 0x50000;
    pub const ARMLESS_CRAWL: u32 = 0x50001;
    pub const ARMLESS_MELEE: u32 = 0x50002;
    pub const ARMLESS_AIM: u32 = 0x50003;
    pub const ARMLESS_RIFLE: u32 = 0x50004;
    pub const ARMLESS_BACK: u32 = 0x50005;
    pub const ARMLESS_FIRE: u32 = 0x50006;
    pub const ARMLESS_STRIKE: u32 = 0x50007;
    /// The calm-down returns the drop callbacks request (`0x00B490E0` /
    /// `0x00B491F0`; `em0010/post.rs`): draw the weapon `0x00B452E0` (`0x23`
    /// is the gun soldiers' variant), sheathe `0x00B45640`, hold after losing
    /// the target `0x00B45960`, walk toward the last point `0x00B45B20`, walk
    /// back to the post `0x00B41CB0`, give up and fade out `0x00B2F940`, the
    /// area-linked hold `0x00B4CE20` and its walk `0x00B4CF00`.
    pub const DRAW: u32 = 0x1F;
    pub const DRAW_GUN: u32 = 0x23;
    pub const SHEATHE: u32 = 0x20;
    pub const HOLD_LOST: u32 = 0x21;
    pub const HUNT: u32 = 0x22;
    pub const WALK_POST: u32 = 7;
    /// Follow a path (`0x00B2FEC0`; the director's gate refuses it): no
    /// R-00 soldier of the port enters it.
    pub const FOLLOW_PATH: u32 = 0x100005;
    pub const AREA_HOLD: u32 = 0xC0007;
    pub const AREA_WALK: u32 = 0xC0008;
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
    /// The second corps cooldown (`EnemyQueries +0x48`, armed by
    /// `0x00C272A0`, tested by `0x00C158C0`): the Gekko legs' attacks.
    pub leg_cooldown: f32,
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
    /// Raiden is busy (`0x00AC82F0`; *inferred*: in Blade Mode).
    pub blade_mode: bool,
    /// The soldier's root is on screen (`0x00B2E440`, `enemy::on_screen`).
    pub on_screen: bool,
}

/// An effect of the class's own pack started on member controller `ctl`
/// (an offset into the character; 0 = none: the object links nowhere and
/// no stop reaches it), at the chest or on the held weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CtlFx {
    pub id: u32,
    pub ctl: u32,
    /// Started on the weapon's model (`0x00B46C90`: its pack, its matrix).
    pub weapon: bool,
    /// The request's bone (`0x00DFFBC0`, request `+0xF0`) and offset
    /// (`0x00DFFBD0`, `+0xE0`); `None` = the chest stand-in.
    pub bone: Option<(i16, Vec3)>,
}

impl CtlFx {
    pub fn new(id: u32, ctl: u32) -> Self {
        CtlFx { id, ctl, weapon: false, bone: None }
    }

    /// On bone `bone` at `offset` in its space.
    pub fn on_bone(id: u32, ctl: u32, bone: i16, offset: Vec3) -> Self {
        CtlFx { id, ctl, weapon: false, bone: Some((bone, offset)) }
    }
}

/// The soldier's member effect controllers (`docs/fx.md` "Owner stops").
pub mod ctl {
    /// `+0xFD0`: the gun's EST 1 (`0x00B46C90`), stopped with fade 10 by
    /// every request (`0x00B39F00`), each shot and the fire checks.
    pub const GUN: u32 = 0xFD0;
    /// `+0x10C0`: the death spark (EST 2, `0x00B345B0`) and the legless
    /// death's `0xE4` (`0x00B32620`); the vanish stops it (fade 10).
    pub const DEATH: u32 = 0x10C0;
    /// `+0x1170`: EST `0x20` of the Zandatsu-open death (`0x00B345B0`,
    /// not started here); stopped with fade 9.
    pub const DEATH2: u32 = 0x1170;
    /// `+0x15D0`: the stun effect (`0x00B4A2E0`), stopped with fade 1.
    pub const STUN: u32 = 0x15D0;
    /// `+0xE90`: the hit reactions' effects (`0x00B35070`, `0x00B36020`,
    /// … not started here); the vanish's last stop (fade 1).
    pub const HIT: u32 = 0xE90;
}

/// What a tick produced.
#[derive(Default)]
pub struct TickOut {
    /// A soldier gave up this tick: the game work's counter `+0x84` is
    /// bumped (vtable `+0x4C` `0x00C1B780` through `0x00AC48E0`).
    pub retreat: bool,
    /// (offset into the tick 0..1, event).
    pub sounds: Vec<(f32, String)>,
    /// Seconds for the shared attack cooldown (`0x00C27260`), if armed.
    pub arm_cooldown: Option<f32>,
    /// Seconds for the second corps cooldown (`0x00C272A0`, `+0x48`).
    pub arm_leg_cooldown: Option<f32>,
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
    /// Effects the class starts on one of its member effect controllers
    /// (vtable `+0x358(id, controller)`, `0x00B46C90`).
    pub ctl_fx: Vec<CtlFx>,
    /// `0x00EAA6E0(fade, 0)` on member controller `+offset` (offset, fade
    /// frames; `Effects::stop_all` on `fx::controller::controller_of`).
    pub ctl_stops: Vec<(u32, f32)>,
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
    /// `+0xDCC`: the kind under a Zandatsu kind `0x10` (`PieceEval::sub`);
    /// read by `datsu_followup` (`0x00B3B110`).
    pub cut_sub: u32,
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
    /// Member-controller stops made outside a tick's `TickOut` (the
    /// request `0x00B39F00`, the fire check `0x00B30D00`): (offset, fade).
    ctl_stops: Vec<(u32, f32)>,
    /// The last blow's result word (`HitReply::word`).
    word: u32,
    /// `+0xDD4` bit 22, "the target point is straight ahead" (`0x00B3FF10`,
    /// every frame from `0x00B50E00`): the thinks turn, strafe for a lost
    /// target and walk off only while it is set; else they run to it.
    direct: bool,
    /// `+0x196C`: the last line-of-fire cast hit another enemy
    /// (`0x00B34080`).
    line_blocked: bool,
    /// The limbless mode (`limbless.rs`).
    pub limb: limbless::LimbState,
    /// `+0xFA4`: the weapon is sheathed (1 after the sheathe action
    /// `0x00B45640`, 0 from the start and after the draw `0x00B452E0`);
    /// `SetWait` then stays in the plain wait and the level-4 entry
    /// (`0x00B48F90`) draws.
    pub sheathed: bool,
    /// `SetType` (`+0x4A0`); 8 is `+0x19B8` (never cut into body pieces).
    pub set_type: i32,
    /// The post: `+0x1750` (the set position, `Em0010_startup`) and the
    /// heading it turns to there (*inferred* the set rotation: the
    /// writer of `+0x1774` was not found).
    pub post: Vec3,
    pub post_yaw: f32,
    /// `+0xDD4` bit 0x4000: set by the drop actions, no caution change
    /// meanwhile (`0x00B321D0`); cleared by the next request.
    pub drop_lock: bool,
    /// `+0x884` = 0 (ground contact off, `vt+0x314`): the animation's height
    /// moves the body and gravity does not (`tick`).
    pub no_ground: bool,
    /// The floor check (`0x00B33C90`, `"Em0010FloorCheck"`, `ledge.rs`):
    /// `+0x1928` = floor found within 1 m below the point ahead, `+0x1930`
    /// the point the cast hit.
    floor: bool,
    floor_point: Option<Vec3>,
    /// `+0x194C`: the wall check hit on this frame (`0x00B33DE0`).
    wall_hit: bool,
    /// `+0x1A40`: the ledge jump's point (the floor check's hit).
    ledge_point: Vec3,
    /// `+0x1ADC`: the action requested at the ledge jump's end (`None` =
    /// `SetWait`).
    queued: Option<u32>,
    /// `+0x890` / `+0x898`: the ledge jump's forward drift in the air (m a
    /// frame).
    air_move: Vec3,
    /// The body has left the ground since the landing wait began.
    pub was_airborne: bool,
    /// `+0x16C0`: the point the walks head for.
    pub walk_to: Vec3,
    /// The area link's point (`0x00A8D790` after `0x00A8D710(+0x40)` at the
    /// level-4 entry of `SetFlag` 0x8000 soldiers; *inferred*: where the
    /// soldier stood when it found the target).
    area_point: Option<Vec3>,
    /// `+0xF68` / `+0xF6C` / `+0xF70` (`0x00B46290`): frames to the blade
    /// cue and whether it draws (true) or sheathes (false) the blade.
    blade_cue: Option<(f32, bool)>,
    /// `+0x824` / `+0x828` (the enemy-state mark the HUD reads,
    /// `0x00CD4720`): -1 consumed, 0 none; the drop to level 1 clears it.
    pub mark: i16,
    pub mark_frames: f32,
    /// `+0xBD0`: the notice timer of the give-up test (`0x00B34F30`).
    notice_time: f32,
    /// The mesh alpha (`0x00AC8F80`), faded by `0xB000A`; drawn through
    /// `Brain::mesh_alpha` (`render::fade`).
    pub alpha: f32,
    /// The launches' hang time at the top (`hang.rs`).
    hang: hang::Hang,
    /// The give-up was asked this tick (`0x00AC48E0` precedes `0xB000A`).
    retreat_pending: bool,
    /// `+0x15C4` / `+0x15C8` / `+0x15CC`: the stun hit count, its 180-frame
    /// window and the stun effect (200 / 201).
    stun_hits: i32,
    stun_window: f32,
    stun_effect: u32,
    /// `+0x13A4`: the dead launch falls at -0.3 (cleared by the intake).
    dead_launch: bool,
    /// Raiden is busy (`0x00AC82F0`, *inferred*: in Blade Mode), from the tick.
    busy: bool,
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
