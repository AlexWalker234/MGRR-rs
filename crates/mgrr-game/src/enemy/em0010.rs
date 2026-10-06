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
//! | `0x10..0x12` | `0x00B42FD0`.. | strafe walk (`0x25A` / `0x25D` / `0x260`) 2–3 s, then a 1-in-3 jump attack |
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
    pub const SLASH: u32 = 0x10000;
    pub const SLASH_2: u32 = 0x10001;
    pub const JUMP_SLASH: u32 = 0x10002;
    pub const COMBO: u32 = 0x10004;
    pub const TURN_SLASH: u32 = 0x10005;
    pub const HIT_LIGHT: u32 = 0xA0000;
    pub const HIT_HEAVY: u32 = 0xA0001;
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
    /// Ours: cut apart in Blade Mode (the exe hands the body to its cut
    /// objects; the soldier is gone).
    pub const CUT: u32 = 0xFFFF_0001;
}

/// Gun motions (`Em0010_animationMap.bxm`). The waits and the side walks
/// are 1-D blend nodes over three units at −1 / 0 / +1 (`FUN_00A9F4C0` +
/// `FUN_00A9F600`, the 4th argument the child's position) driven by the aim
/// `+0x1590` (`FUN_00A947E0`): "ASS WAIT" `0x00B2AB60` (`2405` / `2402` /
/// `2404`), "ASS WALK" `0x00B2AC70` (`2435` / the walk / `2434`), "RPG
/// WAIT" `0x00B2AFC0` (`6005` / `6002` / `6004`). DEVIATION: the additive
/// recoil layer (`0x325` `2440`, RPG `0x327` `6030`) is not played.
pub mod gun {
    /// (−1, 0, +1) of the rifle wait.
    pub const RIFLE_WAIT: [u32; 3] = [0x36, 0x32, 0x35];
    pub const RIFLE_WALK: [u32; 2] = [0x5A, 0x5B]; // `2433` / `2432`
    /// (−1, +1) around the walk.
    pub const RIFLE_WALK_AIM: [u32; 2] = [0x39, 0x38];
    pub const RIFLE_RUN: u32 = 0x4D; // `2419`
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
    pub difficulty: u32,
    /// The datsu target's bone (`0x00B34E20`: entry type 2 "gut" on bone
    /// `0x002` or `0x003` at random, no offset, size 10 → the cut must pass
    /// within 0.1 m of it).
    pub datsu_bone: i16,
    /// The gun's vertical aim −1..1 (`+0x1590`, `0x00B295A0`).
    pub aim: f32,
}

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
            difficulty,
            // The exe draws from the game's generator; a stream of its own
            // here so the soldier's other draws stay as they were.
            datsu_bone: if Rng(seed.rotate_left(21) | 1).next_u32() & 1 == 0 { 0x002 } else { 0x003 },
            aim: 0.0,
        };
        s.ammo = s.magazine();
        s.variation = s.rng.int(0, 2);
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
        self.prev_action = self.action;
        self.action = a;
        self.step = 0;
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
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0010 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        true
    }

    fn finished(&self) -> bool {
        self.motion.finished()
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

    /// `SetWait` (vtable +0x34C, `0x00B45C60`): back to the weapon's wait.
    fn set_wait(&mut self) {
        self.timer2 = 30.0;
        // A soldier without legs stays down (ours: the severed-leg state).
        if self.legless() {
            self.request(action::LIMB_CUT);
            self.step = 3;
            return;
        }
        match self.weapons[0] {
            2 => self.request(action::RIFLE_WAIT),
            3 => self.request(action::RPG_WAIT),
            1 | 5 | 6 | 7 if self.drawn => self.request(action::COMBAT_WAIT),
            _ => self.request(action::WAIT_NO_WEAPON),
        }
    }

    /// Both legs or one leg cut off.
    pub fn legless(&self) -> bool {
        self.severed.iter().any(|s| s.contains("_leg_"))
    }

    /// Re-arms the soldier's own attack cooldown after an action
    /// (`+0x1088 = +0x18E4 · 60`).
    fn arm_attack_cooldown(&mut self) {
        self.attack_cooldown = self.attack_interval * 60.0;
    }

    /// `Em0010_canAttack` (`0x00B52800`, simplified: own cooldown over, in
    /// battle, no other soldier holding the attack; right next to the target
    /// it may always).
    fn can_attack(&self, t: &TickIn) -> bool {
        if t.target.dist2 < 2.25 {
            return true;
        }
        self.attack_cooldown <= 0.0 && self.caution == Caution::Battle && !t.other_attacking
    }

    /// One 60 Hz tick: sight, the action, motion + root motion, the capsule.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        if self.alive() {
            self.perceive(input, &mut out);
        }
        self.execute(input, &mut out);
        if self.alive() && self.gun().is_some() {
            self.update_aim(input);
        }
        // Motion step (root motion moves and turns the body).
        let mut sounds = Vec::new();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        out.sounds.extend(sounds);
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        if self.action != action::CUT {
            physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x, 0.0, delta.z), dt / 60.0, GRAVITY);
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
        if !t.present || self.caution == Caution::Battle || self.age < 2 {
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
            action::WAIT_NO_WEAPON => {
                if self.step == 0 {
                    self.play(4, 1.0 / 6.0, 1.0);
                    self.step = 1;
                    self.timer = 10.0;
                }
            }
            action::NOTICE => self.notice(&t, out),
            action::COMBAT_WAIT => {
                if self.step == 0 {
                    self.play(table::STANCE, 0.3, 1.0);
                    self.step = 1;
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 0.0;
                } else {
                    self.timer -= dt;
                    self.timer2 += dt;
                    if t.present {
                        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                        self.think_blade(input, out);
                    }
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
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 8.0 / 60.0, sp);
                    self.timer = self.rng.int(3, 6) as f32 * 60.0;
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 || t.dist2 < 9.0 {
                        self.set_wait();
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RUN_TO => {
                if self.step == 0 {
                    let id = table::RUN[(self.variation % 3) as usize];
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(id, 10.0 / 60.0, sp);
                    self.step = 1;
                } else if t.dist2 < 2.25 * 4.0 {
                    self.set_wait();
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::STRAFE.contains(&a) => {
                let i = (a - action::STRAFE[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::STRAFE[i], 0.3, sp);
                    self.timer = self.rng.int(2, 3) as f32 * 60.0;
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                        // `0x00B42FD0`: 1 in 4 a jump slash (soldier bodies only).
                        if self.rng.int(0, 3) == 0 && input.global_cooldown <= 0.0 && self.can_attack(input) {
                            self.request(action::JUMP_SLASH);
                        }
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            a if action::TURN.contains(&a) => {
                let i = (a - action::TURN[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::TURN[i], 8.0 / 60.0, sp);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
                if self.flag(0) {
                    self.turn(0.2, 0.1f32.to_radians(), 4f32.to_radians());
                }
            }
            a if action::STEP.contains(&a) => {
                let i = (a - action::STEP[0]) as usize;
                if self.step == 0 {
                    let sp = self.rng.float(0.8, 1.2);
                    self.play(table::STEP[i], 2.0 / 60.0, sp);
                    self.step = 1;
                } else if self.finished() || self.flag(0xF) {
                    self.set_wait();
                    self.after_move_attack(input);
                }
                self.turn(0.2, 0.1f32.to_radians(), 10f32.to_radians());
            }
            action::RIFLE_WAIT | action::RPG_WAIT => self.gun_wait(input, out),
            a if action::RIFLE_WALK.contains(&a) => {
                // "ASS WALK" (`0x00B2AC70`): side walk for 1–3 s while the
                // burst logic keeps firing.
                if self.step == 0 {
                    let i = (a - action::RIFLE_WALK[0]) as usize;
                    self.play_aim(gun::RIFLE_WALK[i], gun::RIFLE_WALK_AIM[0], gun::RIFLE_WALK_AIM[1], 0.3, 1.0);
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.set_wait();
                    }
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                self.burst(input, out);
            }
            action::RIFLE_RUN | action::RPG_RUN => {
                // `0x00B2AE30` / `0x00B2B270`: run until within 15 m.
                if self.step == 0 {
                    let id = if self.action == action::RIFLE_RUN { gun::RIFLE_RUN } else { gun::RPG_RUN };
                    self.play(id, 1.0 / 6.0, 1.0);
                    self.step = 1;
                } else if t.dist2 < 225.0 {
                    self.set_wait();
                }
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            }
            action::RIFLE_RELOAD | action::RPG_RELOAD => {
                // DEVIATION: the reload motions are not identified; the
                // soldier holds its wait pose for 1–3 s (`0x00B47610`:
                // `(random 0..2 + 1) · 60` frames) and refills.
                if self.step == 0 {
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.step = 1;
                } else {
                    self.timer -= dt;
                    if self.timer < 0.0 {
                        self.ammo = if self.gun() == Some(ShotKind::Rocket) { 1 } else { self.magazine() };
                        self.set_wait();
                    }
                }
            }
            action::RPG_FIRE => self.rpg_fire(input, out),
            action::LIMB_CUT => self.limb_cut(),
            action::SLASH | action::SLASH_2 | action::TURN_SLASH | action::JUMP_SLASH | action::COMBO => self.attack(input, out),
            action::HIT_LIGHT | action::HIT_HEAVY | action::PARRIED => self.hit_reaction(input),
            action::STUN | action::STUN_HIT | action::STUN_AGAIN => self.stun(),
            action::KNOCKDOWN => self.knockdown(),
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

    /// The blade soldier's brain (`Em0010_thinkBlade` `0x00B54DB0`), run in
    /// the combat wait.
    fn think_blade(&mut self, input: &TickIn, _out: &mut TickOut) {
        let t = &input.target;
        // Attack: within 5 m (25 = 5²) with the attack token.
        if self.can_attack(input) && self.weapons[0] == 1 && t.dist2 < 25.0 && input.global_cooldown <= 0.0 {
            self.request(action::JUMP_SLASH);
            if t.dist2 < 12.25 {
                self.request(action::COMBO);
            }
            if t.dist2 < 4.0 {
                self.request(action::SLASH);
            }
            if t.dist2 < 6.25 {
                if t.abs_rel_yaw > 60f32.to_radians() {
                    self.request(action::SLASH_2);
                }
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
            return;
        }
        let in_battle = self.caution == Caution::Battle;
        // Strafe around the target within 6 m.
        if t.dist2 <= 36.0 && in_battle && self.timer < 0.0 {
            let i = if self.rng.int(0, 1) == 0 { 1 } else { 0 };
            self.request(action::STRAFE[i]);
            return;
        }
        // Too close: step back.
        if t.dist2 <= 4.0 {
            let i = self.rng.int(0, 2) as usize;
            self.request(action::STEP[i]);
            return;
        }
        // Far: run at it.
        if (t.dist2 > 36.0 && t.abs_rel_yaw < 30f32.to_radians() && in_battle) || (t.dist2 > 100.0 && t.abs_rel_yaw < 45f32.to_radians() && in_battle) {
            self.request(action::RUN);
            return;
        }
        // Being attacked: step away (`+0x13C4`).
        if t.attacking_me && in_battle && self.rng.int(0, 2) == 0 {
            let i = self.rng.int(0, 2) as usize;
            self.request(action::STEP[i]);
            return;
        }
        // Facing away: turn (the turn actions by the side).
        if t.abs_rel_yaw > 45f32.to_radians() && self.timer2 > 30.0 {
            let a = if t.rel_yaw > 125f32.to_radians() || t.rel_yaw < -125f32.to_radians() {
                action::TURN[0]
            } else if t.rel_yaw > 0.0 {
                action::TURN[2]
            } else {
                action::TURN[1]
            };
            self.request(a);
        }
    }

    /// After a move (`0x00B56940` / `0x00B56DB0`): within 5 m and 30°, 1 in 4
    /// an attack.
    fn after_move_attack(&mut self, input: &TickIn) {
        let t = &input.target;
        if self.weapons[0] == 1 && t.dist2 < 25.0 && t.abs_rel_yaw < 30f32.to_radians() && self.can_attack(input) && input.global_cooldown <= 0.0 && self.rng.int(0, 3) == 0 {
            self.request(action::JUMP_SLASH);
            if t.dist2 < 9.0 {
                self.request(action::COMBO);
            }
        }
    }

    /// May fire (`0x00B30D00`: in battle with the attack token, the own
    /// cooldown over; *inferred*: and a clear line to the target).
    fn can_shoot(&self, input: &TickIn) -> bool {
        let t = &input.target;
        if !t.present || self.caution != Caution::Battle || self.attack_cooldown > 0.0 || t.dist2 > 1600.0 {
            return false;
        }
        let from = self.body.pos + Vec3::Y * 1.4;
        let to = t.pos + Vec3::Y * 1.2;
        let d = to - from;
        input.world.raycast(from, d.normalize_or_zero(), d.length()).is_none()
    }

    /// The gun waits (`0x00B2AB60` rifle, `0x00B2AFC0` RPG): the stance for
    /// 2–4 s; the thinks `0x00B57760` / `0x00B57F20` (simplified: run up
    /// beyond 30 m, side walks within 8 m, the burst / the rocket).
    fn gun_wait(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        let rifle = self.action == action::RIFLE_WAIT;
        if self.step == 0 {
            let [m, c, p] = if rifle { gun::RIFLE_WAIT } else { gun::RPG_WAIT };
            self.play_aim(c, m, p, 8.0 / 60.0, 1.0);
            self.timer = (self.rng.int(1, 3) as f32 + 1.0) * 60.0;
            self.step = 1;
            return;
        }
        self.timer -= input.time;
        if !t.present || self.caution != Caution::Battle {
            return;
        }
        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        if t.dist2 > 900.0 {
            self.request(if rifle { action::RIFLE_RUN } else { action::RPG_RUN });
            return;
        }
        if rifle {
            if t.dist2 <= 64.0 && t.abs_rel_yaw < 60f32.to_radians() && self.timer < 0.0 && self.rng.int(0, 2) == 0 {
                let i = self.rng.int(0, 1) as usize;
                self.request(action::RIFLE_WALK[i]);
                return;
            }
            self.burst(input, out);
        } else if self.can_shoot(input) && t.abs_rel_yaw < 30f32.to_radians() && self.ammo > 0 {
            self.request(action::RPG_FIRE);
        }
    }

    /// The rifle's burst (`0x00B46D20`): the first round after param `0x8E`
    /// plus random up to `0x8F` frames, then one every 6 frames
    /// (`0x0163D2F8`) until the magazine is empty, then the reload `0x2000E`.
    fn burst(&mut self, input: &TickIn, out: &mut TickOut) {
        if !self.can_shoot(input) || input.target.abs_rel_yaw > 45f32.to_radians() {
            return;
        }
        if self.fire_timer <= -1000.0 || self.fire_timer == 0.0 && self.ammo == self.magazine() {
            self.fire_timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
        }
        self.fire_timer -= input.time;
        if self.fire_timer <= 0.0 && self.ammo > 0 {
            out.shots.push(ShotKind::Rifle);
            self.ammo -= 1;
            self.fire_timer = 6.0;
        }
        if self.ammo <= 0 && self.fire_timer <= 0.0 {
            self.fire_timer = -1000.0;
            self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0;
            self.request(action::RIFLE_RELOAD);
        }
    }

    /// "RPG FIRE" (`0x00B477B0`): the warning line, aim for param `0x8E` +
    /// random up to `0x8F` frames, fire (`0x00B38500`: the rocket from the
    /// launcher's muzzle at the target, damage param `0x7D`), reload.
    fn rpg_fire(&mut self, input: &TickIn, out: &mut TickOut) {
        match self.step {
            0 => {
                out.sounds.push((0.0, "em0010_vo_line_caution_rpg".into()));
                self.timer = param_float(&self.params, 0x8E) + self.rng.float(0.0, param_float(&self.params, 0x8F));
                self.step = 1;
            }
            1 => {
                self.timer -= input.time;
                self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
                if self.timer <= 0.0 && input.target.present {
                    out.shots.push(ShotKind::Rocket);
                    self.ammo -= 1;
                    self.timer = 30.0;
                    self.step = 2;
                }
            }
            _ => {
                self.timer -= input.time;
                if self.timer <= 0.0 {
                    self.attack_cooldown = (self.rng.int(0, 2) + 1) as f32 * 60.0;
                    self.request(action::RPG_RELOAD);
                }
            }
        }
    }

    /// A limb cut off (ours): an arm → a heavy hit, then on without it (the
    /// weapon arm drops the weapon); a leg → thrown down to stay down.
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

    /// The slash actions (`0x00B44640`, `0x00B574D0`, `0x00B44850`,
    /// `0x00B44B20`).
    fn attack(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = &input.target;
        if self.step == 0 {
            let (id, blend) = match self.action {
                action::SLASH => (0x1E8, 0.1),
                action::TURN_SLASH => (0x1F3, 0.1),
                action::SLASH_2 => (0x1E9, 0.1),
                action::COMBO => (0x1F0, 0.1),
                _ => (table::JUMP_SLASH, 0.1),
            };
            // The jump slash's speed follows the distance (√d² · k, clamped).
            let speed = if self.action == action::JUMP_SLASH && t.present { (t.dist2.sqrt() * 0.25).clamp(0.2, 1.2) } else { 1.0 };
            self.play(id, blend, speed);
            self.step = 1;
            out.arm_cooldown = Some(self.attack_interval);
            // Face the target before the swing.
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
            return;
        }
        // Turn into the target while the turn flag (bit 0) is up.
        if self.flag(0) {
            self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
        }
        if self.finished() {
            self.arm_attack_cooldown();
            self.set_wait();
            // Follow-ups: behind within 2.5 m → turn slashes.
            if t.present && t.dist2 < 6.25 && self.can_attack(input) {
                if t.abs_rel_yaw > 60f32.to_radians() {
                    self.request(action::SLASH_2);
                }
                if t.abs_rel_yaw > 120f32.to_radians() {
                    self.request(action::TURN_SLASH);
                }
            }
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
            self.hits += 1;
            self.request(action::HIT_LIGHT);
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
        if limb == "R_arm_" {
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
    /// `0xA0014`. A Blade Mode cut through the body of such a soldier is the
    /// cut kind `0x10` of `Em0010_cutEvaluate` (`0x00B392C0`): the spine.
    pub fn datsu_able(&self) -> bool {
        self.alive() && matches!(self.action, action::STUN | action::STUN_HIT | action::STUN_AGAIN)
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
            self.set_wait();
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
            self.arm_attack_cooldown();
            self.set_wait();
            // Close and in front: step away (`sVar2 + 0x19`).
            let t = &input.target;
            if t.present && t.dist2 < 30.25 && t.abs_rel_yaw < 60f32.to_radians() {
                let i = self.rng.int(0, 2) as usize;
                self.request(action::STEP[i]);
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
                if self.finished() {
                    self.arm_attack_cooldown();
                    self.set_wait();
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
