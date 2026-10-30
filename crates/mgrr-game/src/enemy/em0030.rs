//! `Em0030`: the Gekko (R-00 places it on Very Hard and Revengeance:
//! `pa10_EnemySet` corps 10 / 21, `SetType` 1), its action machine as the exe
//! runs it (`docs/enemies.md`).
//!
//! Same engine scheme as `Em0010`: the action at `+0x618`, its step at
//! `+0x61C`, `FUN_00B66B20` requests an action (the last request of a frame
//! wins; an attack request also arms the enemy manager's shared attack
//! cooldown), the dispatcher `0x00B73E60` runs the handler, `SetWait`
//! (vtable +0x34C, `0x00B66D00`) goes back to the combat wait `0x40000`
//! (`0x10000` before battle). Each frame the per-action brain `0x00B73B40`
//! runs first (the combat wait's think is `0x00B73040`).
//!
//! | Id | Handler | Does (animation-map ids of `em0030_animationMap.bxm`) |
//! |---|---|---|
//! | `0x10000` | `0x00B60BC0` | idle `0x05` `0000` (before battle) |
//! | `0x10003` / `0x10004` | `0x00B6A370` / `0x00B6A460` | landing `0x8F` `2303` until grounded, recovery `0x8E` `2302` |
//! | `0x20000` | `0x00B6ADF0` | notice `0x2B` 90 frames, then `0x40000` (raised by `0x00B698E0`) |
//! | `0x40008` / `0x50001` | `0x00B63A60` | second kick `0x63` → `0x64`; the chain think `0x00B6BB80` of `0x50000` |
//! | `0x40000` | `0x00B736C0` | combat wait `0x2E` `1000`, 1–2 s; think `0x00B73040` |
//! | `0x40002` | `0x00B6B170` | walk `0x36` `1200` → loop `0x37` `1205` → stop `0x38` / `0x39`; think `0x00B73910` |
//! | `0x40003` | `0x00B6B4B0` | turn `0x3C` `1400` (behind) / `0x3F` `1410` / `0x42` `1420` (sides) |
//! | `0x50000` | `0x00B63890` | front kick `0x5A` `2000` → `0x5B` `2001` |
//! | `0x50002` | `0x00B63C30` | forward kick `0x76` `2050` → `0x77` `2051` |
//! | `0x50003` | `0x00B63E00` | stomp `0x67` `2020` → `0x68` `2021` |
//! | `0x50004` | `0x00B64060` | stomp `2020` → `0x6A` `2027` → foot stuck `0x6B` `2028` → pull out `0x6C` `2029` |
//! | `0x50005` | `0x00B643B0` | back kick `0x6F` `2030` → `0x70` `2031` |
//! | `0x50008` | (inline) | jump slam `0x8C` `2300` → `0x8D` `2301` on an arc to the target → `0x10003` |
//! | `0x50009` | `0x00B64580` | combo `0x7A` `2120` → `0x7B` `2122` → `0x7D` `2124` / `0x7E` `2126` (or `0x7C` `2123`) |
//! | `0x30002` | `0x00B613E0` | knocked back by a parry `0xC1`..`0xC4` `3400`..`3430` |
//! | `0x60001` | `0x00B64B30` | heavy hit by side `0xA6` `3050` / `0xA7` `3052` / `0xA9` `3056` / `0xA8` `3054` |
//! | `0x60004` | `0x00B62010` | stagger `0x1A6` `3060` → `0x1A7` `3061` (accumulated damage ≥ param `0x25`) |
//! | `0x80000` | `0x00B6CFB0` | death `0x102` `4000`, spark death SE, then the explosion (`0x00B67710`) and fade |
//! | `0x90000` | `0x00B6CE60` | a leg cut: falls by the cut state (`0xDE` `3530` / `0xCF` `3510` / `0xF8` `3550` / `0xEB` `3540` / `0xF1` `3560`) |
//! | `0xB0000`..`0xB0002` | `0x00B621D0` / `0x00B62330` / `0x00B6D6D0` | legless: lying loop, crawling turn, legless attack |
//! | `0x60005` | `0x00B6D800` | legless hit |
//! | `0x80004` | `0x00B6DA70` | legless death |
//!
//! The constants of the brain are the exe's (`0x0163E224` 12.25 = 3.5 m²,
//! `0x0163DB4C` 36, `0x0163B764` 100, `0x0163DE08` 25, `0x0163DC74` 900,
//! `0x0163DBC0` 64, `0x0163D38C` 225, angles 45° / 100° / 120° / 135°).

use super::assets::{param_float, param_int};
use super::em0010::{Caution, CtlFx, Rng, TargetInfo, TickIn, TickOut};

/// The Gekko's member effect controllers stopped by its explosion
/// (`0x00B67710`): `+0x11C0`, `+0x1270` (the death spark EST 1), `+0x1320`,
/// `+0x1740` (the armour breaks' `0x193..0x195`).
const GEKKO_CTL: [u32; 4] = [0x11C0, 0x1270, 0x1320, 0x1740];
/// The armour breaks' controllers (`0x00B67A90`): `+0x1690` (400 /
/// `0x191`), `+0x15E0` (`0x192`), `+0x1740` (`0x193..0x195`; the body's
/// break stops it first, fade 1).
const ARMOUR_CTL: [u32; 3] = [0x1690, 0x15E0, 0x1740];
use crate::player::motion::{AttackSeq, MotionLib, MotionPlayer, Track};
use crate::player::physics::{self, Body, CapsuleShape};
use crate::player::controller::turn_toward;
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;

pub mod decisions;
pub mod exec_states;
pub mod exec_bodies;
pub mod gekko_helpers;
pub mod grab;
pub mod legs;
pub mod parry;
pub mod probes;
pub mod requests;
pub mod rules;
pub mod vt_slots;
pub mod wire;

/// `CharacterControl_create(this, 4.0, 1.0, 20, ..)` in `0x00B722B0`.
pub const CAPSULE: CapsuleShape = CapsuleShape { height: 4.0, radius: 1.0 };
/// The world gravity × 5 of the character proxy (`0x008EBCD0`; no extra
/// factor in the Gekko's startup).
pub const GRAVITY: f32 = physics::WORLD_GRAVITY * 5.0;

/// Action ids (`+0x618`).
pub mod action {
    pub const IDLE: u32 = 0x10000;
    pub const LAND: u32 = 0x10003;
    pub const LAND_RECOVER: u32 = 0x10004;
    pub const PARRIED: u32 = 0x30002;
    /// `0x00B63370`: the held motion (frozen, then released).
    pub const HELD: u32 = 0x30000;
    /// `0x00B61230`: the zone reaction (`0x00B68090`).
    pub const ZONE: u32 = 0x40007;
    /// `0x00B6BC60`: the wire throw.
    pub const WIRE_THROW: u32 = 0x5000A;
    /// The notice (`0x00B6ADF0`): `0x2B`, 90 frames, then the combat wait.
    pub const NOTICE: u32 = 0x20000;
    pub const WAIT: u32 = 0x40000;
    /// `0x00B6E640`: the wire tug of war (Raiden caught by the wire).
    pub const WIRE_TUG: u32 = 0xA0002;
    /// `0x00B61CF0`: the recovery after Raiden broke free (unit `0xB3`).
    pub const RECOVER: u32 = 0x70005;
    /// `0x00B63A60` as the stuck-ready wait's kick (`SetWait` variant
    /// `0x00B66D30`); same handler as `KICK_NEXT`.
    pub const KICK_WAIT: u32 = 0x40008;
    /// The second front kick of the chain (`0x00B63A60`: `0x63` → `0x64`).
    pub const KICK_NEXT: u32 = 0x50001;
    pub const WALK: u32 = 0x40002;
    pub const TURN: u32 = 0x40003;
    pub const KICK: u32 = 0x50000;
    pub const KICK_FORWARD: u32 = 0x50002;
    pub const STOMP: u32 = 0x50003;
    pub const STOMP_STUCK: u32 = 0x50004;
    pub const KICK_BACK: u32 = 0x50005;
    pub const JUMP_SLAM: u32 = 0x50008;
    pub const COMBO: u32 = 0x50009;
    /// Leg flinch (`0x00B64A00`): `0x9E` / `0x9F` alternately (parameter
    /// 3: `0xA0` / `0xA1`, 4: `0xA2` / `0xA3`), then `SetWait` and the
    /// attack timer.
    pub const LEG_FLINCH: u32 = 0x60000;
    /// Stunned (`0x00B61DA0`, `+0x8C` bit 0x20000): `0x112`, `0x113` ten
    /// times, `0x114`, then `SetWait`.
    pub const STUNNED: u32 = 0x60002;
    /// The legless stun (`0x00B6D930`): the leg state's unit, then lying.
    pub const LEGLESS_STUN: u32 = 0x60006;
    /// `0x00B6CDB0` (`+0x90` bit 0x4000): `0x1AF`, then `0x80003`.
    pub const BREAK_DOWN: u32 = 0x70007;
    /// `0x00B6D4C0`: the core explosion at once, then removed.
    pub const EXPLODE: u32 = 0x80003;
    pub const HIT_HEAVY: u32 = 0x60001;
    /// Hit by kinds 0x4B / 0x4C while flinching (`0x00B61F50`): `0x170`,
    /// then `SetWait`.
    pub const LIFTED: u32 = 0x60003;
    pub const STAGGER: u32 = 0x60004;
    pub const LEGLESS_HIT: u32 = 0x60005;
    pub const DEATH: u32 = 0x80000;
    pub const DEATH_CUT: u32 = 0x80001;
    pub const LEGLESS_DEATH: u32 = 0x80004;
    pub const LEG_CUT: u32 = 0x90000;
    pub const LEGLESS: u32 = 0xB0000;
    pub const LEGLESS_CRAWL: u32 = 0xB0001;
    pub const LEGLESS_ATTACK: u32 = 0xB0002;
    /// Ours: cut apart (the pieces are debris now).
    pub const CUT: u32 = 0xFFFF_0001;
}

/// Leg-cut states (`+0xDC0` / `+0x370`, the cut evaluation `0x00B688A0`): 7 / 8
/// one lower leg, 9 / 10 one upper leg, 0xB / 0xC both lower, 0xD / 0xE both
/// upper, 0xF everything (the even one of each pair is the mirrored motion,
/// map flag 0x40).
/// Original: 0x00B6CFB0 (exec 0x80000, the unit): `0x102`, `0x103` with
/// `+0xE68` bit 0x8000000, `0x104` with 0x2000000, `0x105` with 0x1000000
/// (the later test wins).
pub fn death_unit(e68: u32) -> u32 {
    if e68 & 0x0100_0000 != 0 {
        0x105
    } else if e68 & 0x0200_0000 != 0 {
        0x104
    } else if e68 & 0x0800_0000 != 0 {
        0x103
    } else {
        0x102
    }
}

pub fn fall_motion(state: u32) -> (u32, bool) {
    match state {
        7 | 8 => (0xDE, state == 8),
        9 | 10 => (0xCF, state == 10),
        0xB | 0xC => (0xF8, state == 0xC),
        0xD | 0xE => (0xEB, state == 0xE),
        _ => (0xF1, false),
    }
}

/// The record's hit part `+0x128` from the touched hit body's bone
/// (*inferred*: the right leg's chain `0x050..` → 1, the left's `0x030..`
/// → 2, else 0 — matching `0x00B67A90`'s parts `_EFD03` right / `_EFD02`
/// left; the exe's writer of `+0x128` was not traced).
pub fn hit_part(bone: i16) -> usize {
    match bone {
        0x050..=0x06F => 1,
        0x030..=0x04F => 2,
        _ => 0,
    }
}

/// The legless lying loop (`0x00B621D0`).
pub fn legless_motion(state: u32) -> (u32, bool) {
    match state {
        7 | 8 => (0xE0, state == 8),
        9 | 10 => (0xD1, state == 10),
        0xB | 0xC => (0xF9, state == 0xC),
        0xD | 0xE => (0xEC, state == 0xE),
        _ => (0xF2, false),
    }
}

/// The Gekko.
pub struct Gekko {
    pub lib: MotionLib,
    pub motion: MotionPlayer,
    pub body: Body,
    pub yaw: f32,
    pub action: u32,
    pub step: u32,
    /// The action's parameter (`+0xDC8` / `[0x372]` low half: the turn side 2
    /// behind / 3 right / 4 left).
    pub param: u32,
    /// Action timers: `+0x920` (the wait) and `+0x920`-like `[0x248]`.
    pub timer: f32,
    pub timer2: f32,
    /// Own attack cooldown `+0x18F0` (frames) and the interval `+0x19FC`
    /// (battle parameter `0x32`, seconds).
    pub attack_cooldown: f32,
    pub attack_interval: f32,
    pub caution: Caution,
    pub hp: i32,
    pub max_hp: i32,
    /// Under this many hit points the legs show damage (`[0x375]`, param `0x16`).
    pub leg_damage_hp: i32,
    pub legs_damaged: bool,
    /// Damage taken since the last stagger (`[0x682]`) against param `0x25`
    /// (`[0x683]`), forgotten after param `0x26` frames without a hit.
    pub stagger: i32,
    pub stagger_max: i32,
    pub stagger_timer: f32,
    pub stagger_window: f32,
    /// Leg-cut state (0 = legs intact, `fall_motion`) and which legs are off
    /// (right, left).
    pub cut_state: u32,
    pub cut_sides: (bool, bool),
    pub set_type: i32,
    pub rng: Rng,
    pub params: std::sync::Arc<BattleParams>,
    pub face: Option<Vec3>,
    pub hit_done: Vec<(String, u32, u32)>,
    pub age: u32,
    pub speed: f32,
    /// Hit direction relative to the facing.
    pub hit_dir: f32,
    /// Perfect-parry stun (open to Blade Mode).
    pub stunned: f32,
    /// The jump slam: start, target, progress (`[0x249]`, +0.04 a frame).
    pub jump: Option<(Vec3, Vec3, f32)>,
    /// `[0x1828]`: room to leap at the target (the exe's `Em0030Space`
    /// probes; here a clear line of sight over the ground).
    pub rush_ok: bool,
    /// Dead and exploded: fading out (frames).
    pub fade: f32,
    pub exploded: bool,
    /// `+0xDCC` / `+0xDD0`: the leg flinch counter (battle parameter
    /// `0x15`), down by each blow's damage; below 0 → `0x60000`.
    leg_counter: i32,
    leg_counter_max: i32,
    /// `+0xE6C` bits 0x200000 / 0x80000 / 0x100000: the armour of the
    /// body / right leg / left leg broken (its `_EFD01` / `_EFD03` /
    /// `_EFD02` overlay meshes shown, `0x00B67A90`).
    pub armour: [bool; 3],
    /// Own-pack effects to start on the next tick (vt +0x358) and
    /// member-controller stops (offset, fade).
    pending_fx: Vec<CtlFx>,
    pending_stops: Vec<(u32, f32)>,
    /// The last blow's result word.
    word: u32,
    /// The kill registration asked for (vt+0x344 = `0x00AC8710(3, kind,
    /// notify)` behind `+0xA50`): the first call stands, since the
    /// registration runs once (`+0x4E8`). Taken by the enemy system.
    pub kill_reg: Option<(u32, bool)>,
    /// `+0x940`: the stun's `0x113` count.
    loops_done: u32,
    /// `+0xE6C` bits 0x1000 / 0x100 / 0x80 / 0x40: the alternating flinch
    /// units.
    alt: u32,
    /// `+0x8D8`: invincible frames; the hit stop (rate 0.01) in frames.
    invuln: f32,
    pub hit_stop: f32,
    /// The motion frame before the last step (the crossing test
    /// `0x00A952E0`), -1 after a `play`.
    prev_frame: f32,
    /// `+0xE6C` 0x2000: the kick chain alternates (`0x00B6BB80`).
    kick_chain: bool,
    /// `SetFlag` 0x80: this Gekko may not jump (`0x00B68060`).
    no_jump: bool,
    /// `+0xE68` bit 0x100: the Gekko has been inside a zone sphere.
    pub zone_seen: bool,
    /// What the wire throw asks of the world (the wire is not an entity yet).
    pub wire_events: Vec<WireEvent>,
    /// The tug of war's state (`0x00B6E640`, steps `+0x61C`, counts
    /// `[0x250..0x257]`) while Raiden is caught.
    pub tug: Option<grab::Tug>,
    /// What the world tells the tug (Raiden's side), set before each tick.
    pub tug_world: TugWorld,
    /// What the tug asks of the world (`gekko_wire`), drained by it.
    pub grab_events: Vec<GrabEvent>,
    /// `+0xDF4`: the previous request's parameter (`0x00B66B20` copies
    /// `+0xDC8` into it).
    prev_param: u32,
    pub difficulty: u32,
    /// `+0xE50` == 0x40: the request was mirrored (`0x00B62770`), the
    /// motions of the mirrored bodies play mirrored.
    pub mirror: bool,
    /// `+0xA9C`: the target's yaw relative to the facing, kept from the
    /// last frame with a target (read by the side test `0x00B62770`).
    rel_yaw: f32,
    /// `+0xDE8`: the stuck timer (frames) of the `0x7xxxx` holds, counted
    /// down by the per-frame update `0x00B6FC90`.
    stuck_timer: f32,
    /// `+0xE68`: only the bits the ported bodies set (0x20000000,
    /// 0x80000000, 0x2000000, 0x1000000); nothing in the rewrite reads them yet.
    pub e68: u32,
    /// `+0xDB4` bits 2 / 8 set by the stuck / crawl bodies (not read yet).
    pub db4: u8,
    /// `+0x18D4` (set to 1 by the waits `0x10001` / `0x10002` / `0x10008` /
    /// `0x40001`) and `+0x18D0` (the walk point reached, set by
    /// `0x00B67D50`, which is not live: `0x10008` keeps walking).
    pub f18d4: bool,
    pub point_reached: bool,
    /// `+0xDEC`: the previous request's action (`0x00B66B20`).
    prev_action: u32,
    /// `+0xDF8` / `+0xE00`: the queued action and its parameter (`-1` =
    /// none), requested at the end of the turn `0x40001`.
    pub queued: Option<(u32, u32)>,
    /// The two leg objects' permits (`+0xE54` / `+0xE58`, `legs.rs`).
    pub legs: legs::Legs,
    /// Own effects to stop (`0x0043F5B0(id, fade)` on the custom effect
    /// controller `+0x798`), drained into `TickOut::effects_stop`.
    est_stops: Vec<(u32, f32)>,
    /// The pairs `+0x824` / `+0x828` (the stun bodies: 4 / 0x78) and
    /// `+0x81C` / `+0x820` (the stuck hold: 0 / 7), as the bodies write
    /// them; their reader in the base hit code was not traced.
    pub pair_824: (u16, u32),
    pub pair_81c: (u16, u32),
    /// `+0x1890`: the walk goal (the target's position while there is one).
    pub goal: Option<Vec3>,
    /// `+0x18B0`: the home point placement sets from the route's first
    /// point (`vt_slots::placement`; `None` until a route sets it).
    pub home: Option<Vec3>,
    /// The space probes (`+0x1804..+0x1828`, `probes::SpaceProbes`).
    pub space: probes::SpaceProbes,
    /// The wall check (`+0x1838` / `+0x183C`).
    pub wall: probes::WallCheck,
    /// The update group `+0x604` / `+0x608` (`0x00A93090`).
    pub group: probes::UpdateGroup,
    /// `+0x910`: this frame's time from the Gekko's time group
    /// (`0x00B741F0`: `0x00E049B0` on `0x00A92FB0`).
    pub frame_910: f32,
}

/// What the world gives the tug of war each frame (Raiden's half).
#[derive(Debug, Clone, Copy, Default)]
pub struct TugWorld {
    pub raiden_present: bool,
    pub wire_present: bool,
    /// `0x00B7A7C0`: the presses this frame.
    pub presses: u32,
    pub raiden_dead: bool,
}

/// The tug of war's calls on Raiden and the wire (`grab::Cmd`s that are the
/// world's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GrabEvent {
    /// `0x00A8CB60(n)` on Raiden and on the wire.
    SetSteps(u32),
    /// `0x00CBC8F0(0x4000, 1)`: the mash prompt.
    PromptY,
    /// Raiden's `vtable +0x30C` with this damage.
    HurtRaiden(i32),
    /// The end of the tug: Raiden is released (`vtable +0x15C(0x32)`, camera,
    /// `+0x388(0)` or his get-up / death action).
    Finish(grab::Finish),
}

/// The wire throw's calls on the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireEvent {
    /// `0x00B68250` at the Gekko's link, then its action 1 (hold).
    Create,
    /// `0x00B66A90(2)`.
    Drop,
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

const DEG: f32 = std::f32::consts::PI / 180.0;

impl Gekko {
    /// `0x00B722B0` for what R-00 uses: hit points battle parameter `0x14`
    /// (`0x3E` with `SetFlag` 0x400), leg damage `0x16`, stagger `0x25` /
    /// `0x26`, attack interval `0x32`.
    pub fn new(lib: MotionLib, params: std::sync::Arc<BattleParams>, info: &super::set::SetInfo, seed: u64, difficulty: u32) -> Gekko {
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let (hp_id, leg_id) = if info.set_flag & 0x400 != 0 { (0x3E, 0x40) } else { (0x14, 0x16) };
        let hp = if info.hp > 0 { info.hp } else { super::assets::param_hp(&params, hp_id, difficulty) };
        let mut g = Gekko {
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: 0,
            step: 0,
            param: 0,
            timer: 0.0,
            timer2: 0.0,
            attack_cooldown: 0.0,
            attack_interval: param_float(&params, 0x32),
            caution: Caution::Normal,
            hp,
            max_hp: hp,
            leg_damage_hp: param_int(&params, leg_id, 4),
            legs_damaged: false,
            stagger: 0,
            stagger_max: param_int(&params, 0x25, 4).max(1),
            stagger_timer: 0.0,
            stagger_window: param_float(&params, 0x26),
            cut_state: 0,
            cut_sides: (false, false),
            set_type: info.set_type,
            rng,
            params,
            face: None,
            hit_done: Vec::new(),
            age: 0,
            speed: 1.0,
            hit_dir: 0.0,
            stunned: 0.0,
            jump: None,
            rush_ok: true,
            fade: 0.0,
            exploded: false,
            leg_counter: 0,
            leg_counter_max: 0,
            armour: [false; 3],
            pending_fx: Vec::new(),
            pending_stops: Vec::new(),
            word: 0,
            kill_reg: None,
            loops_done: 0,
            alt: 0,
            invuln: 0.0,
            hit_stop: 0.0,
            prev_frame: -1.0,
            kick_chain: false,
            no_jump: info.set_flag & 0x80 != 0,
            zone_seen: false,
            wire_events: Vec::new(),
            tug: None,
            tug_world: TugWorld::default(),
            grab_events: Vec::new(),
            prev_param: 0,
            difficulty,
            mirror: false,
            rel_yaw: 0.0,
            stuck_timer: 0.0,
            e68: 0,
            db4: 0,
            f18d4: false,
            point_reached: false,
            prev_action: 0,
            queued: None,
            legs: legs::Legs::default(),
            est_stops: Vec::new(),
            pair_824: (0, 0),
            pair_81c: (0, 0),
            goal: None,
            home: None,
            space: probes::SpaceProbes::default(),
            wall: probes::WallCheck::default(),
            group: probes::UpdateGroup::default(),
            frame_910: 1.0,
        };
        g.leg_counter_max = super::assets::param_hp(&g.params, 0x15, difficulty);
        g.leg_counter = g.leg_counter_max;
        g.request(action::IDLE, 0);
        g.place(vt_slots::PlaceIn::from_set_info(info));
        g
    }

    /// Original: 0x00B69F50 (Em0030 vt+0x264, placement) applied: the home
    /// point, the requests in order (a body the port lacks falls back to
    /// the wait, as any unknown action) and the queued startle. The queued
    /// parameter `+0xE00` is not written here; 0 is passed (the startle
    /// body `0x00B61190` does not read it). The group call `0x008E59C0(2)`
    /// is not ported.
    pub fn place(&mut self, i: vt_slots::PlaceIn) {
        let o = vt_slots::placement(i);
        if o.home.is_some() {
            self.home = o.home;
        }
        for a in o.requests {
            self.request(a, 0);
        }
        if let Some(q) = o.queued {
            self.queued = Some((q, 0));
        }
    }

    /// vt+0x344 behind `+0xA50` (`0x00B62B20` and the inline tests of
    /// `0x00B634D0`, `0x00B69220`, `0x00B693B0`, `0x00B64C10`,
    /// `0x00B6CDB0`): `+0xA50` is 1 once `0x00B722B0` has made the body
    /// child `Em0030Body`, which every placed Gekko has (taken as set).
    /// Original: 0x00B62B20
    fn register_kill(&mut self, kind: u32, notify: bool) {
        self.kill_reg.get_or_insert((kind, notify));
    }

    pub fn alive(&self) -> bool {
        !matches!(self.action, action::DEATH | action::DEATH_CUT | action::LEGLESS_DEATH | action::EXPLODE | action::CUT)
    }

    pub fn attacking(&self) -> bool {
        self.action & 0xFFFF_0000 == 0x50000 || self.action == action::LEGLESS_ATTACK
    }

    pub fn legless(&self) -> bool {
        self.cut_state != 0
    }

    /// Original: 0x00B66B20 (Em0030_requestAction)
    /// `FUN_00B66B20`: the new action at step 0; attack requests arm the
    /// shared attack cooldown with the interval.
    pub fn request(&mut self, a: u32, param: u32) -> Option<f32> {
        if !self.alive() && a != action::CUT {
            return None;
        }
        // `0x00B62770`: the side test reads the current action and leg
        // state before they are replaced; true sets bit 31 and the motion
        // mirror `+0xE50` = 0x40.
        // Outside the `0x80000` family it also keeps the previous action /
        // leg state (`+0xDEC` / `+0xDF4`) and resets the `+0xE68` attack
        // bits per family.
        let fam = a & 0xFFFF_0000;
        let mut param = param;
        // The member controller `+0x1468` stopped (fade 1).
        self.pending_stops.push((0x1468, 1.0));
        if fam != 0x80000 {
            self.prev_action = self.action;
            self.prev_param = self.param;
            if rules::side_test(a, self.action, self.param, self.rel_yaw) {
                param |= 0x8000_0000;
            }
            self.e68 &= 0xEBFF_17FF;
            self.legs.on_request();
            match fam {
                0x50000 => self.e68 |= 0x2800_0000,
                0x10000 => self.e68 &= !0x0800_0000,
                0x40000 => self.e68 |= 0x0800_0000,
                0x70000 => self.e68 |= 0x0400_0000,
                0x90000 => self.e68 |= 0x2000_0000,
                _ => {}
            }
        }
        self.action = a;
        self.step = 0;
        self.param = param;
        self.mirror = param & 0x8000_0000 != 0;
        (a & 0xFFFF_0000 == 0x50000).then_some(self.attack_interval)
    }

    /// Original: 0x00B66D00 (vtable +0x34C)
    /// `SetWait` (`0x00B66D00`): the combat wait once in battle, else idle;
    /// legless it goes back to lying.
    fn set_wait(&mut self) {
        if self.legless() {
            self.request(action::LEGLESS, 0);
        } else if self.caution == Caution::Battle {
            self.request(action::WAIT, 0);
        } else {
            self.request(action::IDLE, 0);
        }
    }

    /// Original: 0x00B68090 (Em0030: turn request)
    /// The zone reaction: `inside` is the sphere test with
    /// `requests::zone_margin(self.zone_seen)`; `blocked` is `+0x4E4`.
    /// Returns whether an action was requested.
    pub fn zone_request(&mut self, inside: bool, blocked: bool, bit16: bool) -> bool {
        let (seen, req) = requests::zone_request(blocked, self.zone_seen, inside, self.action, bit16);
        self.zone_seen = seen;
        match req {
            Some(r) => {
                self.request(r.action, r.param);
                true
            }
            None => false,
        }
    }

    /// Original: 0x00B66A90 / 0x00B68250 (the wire's drain): the wire calls
    /// the throw queued since the last call.
    pub fn take_wire_events(&mut self) -> Vec<WireEvent> {
        std::mem::take(&mut self.wire_events)
    }

    /// The time rate: 0.01 during a hit stop.
    pub fn time_scale(&self) -> f32 {
        if self.hit_stop > 0.0 {
            0.01
        } else {
            1.0
        }
    }

    /// `play` with the mirror flag (`0x40`) set.
    fn play_mirrored(&mut self, id: u32, blend: f32, mirrored: bool) {
        if self.play(id, blend, 1.0) && mirrored {
            if let Some(c) = self.motion.cur.as_mut() {
                c.mirror = !c.mirror;
            }
        }
    }

    /// Original: 0x00B67A90 (leg armour broken)
    /// `0x00B67A90(part, 1, fx)`: break part 0 (body), 1 (right leg) or 2
    /// (left leg): its overlay meshes and, with `fx`, its effect (400 /
    /// 0x191 / 0x192); a leg also starts 0x194 / 0x195 while the other
    /// leg and the body are whole, the body 0x193.
    fn break_armour(&mut self, part: usize, fx: bool) {
        if part > 2 || self.armour[part] {
            return;
        }
        self.armour[part] = true;
        match part {
            0 => {
                if fx {
                    self.pending_fx.push(CtlFx::new(400, ARMOUR_CTL[0]));
                }
                self.pending_stops.push((ARMOUR_CTL[2], 1.0));
                self.pending_fx.push(CtlFx::new(0x193, ARMOUR_CTL[2]));
            }
            1 => {
                if fx {
                    self.pending_fx.push(CtlFx::new(0x191, ARMOUR_CTL[0]));
                }
                if !self.armour[0] && !self.armour[2] {
                    self.pending_fx.push(CtlFx::new(0x194, ARMOUR_CTL[2]));
                }
            }
            _ => {
                if fx {
                    self.pending_fx.push(CtlFx::new(0x192, ARMOUR_CTL[1]));
                }
                if !self.armour[0] && !self.armour[1] {
                    self.pending_fx.push(CtlFx::new(0x195, ARMOUR_CTL[2]));
                }
            }
        }
    }

    /// Original: 0x00B64990 (damage a leg)
    /// `0x00B64990`'s flinch: `unit` on motion layer 1 (blend 2 frames).
    fn flinch_layer(&mut self, id: u32) {
        let Some(u) = self.lib.map.get(id).cloned() else { return };
        let Some(m) = self.lib.motion(&u.motion) else { return };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: false, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.fade_aux(1, 0.0);
        self.motion.play_aux(1, track, 2.0);
    }

    fn play(&mut self, id: u32, blend: f32, speed: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0030 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.play(track, blend * 60.0);
        self.speed = speed;
        self.hit_done.clear();
        self.prev_frame = -1.0;
        true
    }

    /// `0x00A94CE0`: the motion ended, or a looping one wrapped.
    fn finished(&self) -> bool {
        self.motion.finished() || self.motion.cur.as_ref().is_some_and(|t| t.loops > 0)
    }

    pub fn flag(&self, bit: u32) -> bool {
        let (f0, f1) = self.motion.flags();
        if bit < 32 {
            f0 & (1 << bit) != 0
        } else {
            f1 & (1 << (bit - 32)) != 0
        }
    }

    /// vtable +0x308 (`0x00A984B0`) toward the target.
    fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        self.turn_off(rate, threshold, max, 0.0);
    }

    /// `turn` with the look-at yaw moved by `offset` (the nudges of
    /// `+0x8F0..+0x8FC`).
    fn turn_off(&mut self, rate: f32, threshold: f32, max: f32, offset: f32) {
        if let Some(p) = self.face {
            let d = p - self.body.pos;
            if d.x * d.x + d.z * d.z > 1e-6 {
                self.yaw = turn_toward(self.yaw, wrap(d.x.atan2(d.z) + offset), rate, max, threshold);
            }
        }
    }

    /// Attack windows of the current motion.
    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        let Some(t) = &self.motion.cur else { return Vec::new() };
        let s = t.seconds();
        t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end).map(|a| (*a, t.name.clone())).collect()
    }

    /// One 60 Hz tick.
    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        let mut out = TickOut::default();
        let dt = input.time;
        self.age += 1;
        if self.hit_stop > 0.0 {
            self.hit_stop -= dt / 0.01;
        }
        out.ctl_stops.append(&mut self.pending_stops);
        out.ctl_fx.append(&mut self.pending_fx);
        if self.invuln > 0.0 {
            self.invuln -= dt;
        }
        // `0x00B6FC90`: cooldowns and the stagger window.
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown -= dt;
        }
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        // `+0xDE8`, counted while not negative (`0x00B6FC90`).
        if self.stuck_timer >= 0.0 {
            self.stuck_timer -= dt;
        }
        if self.stagger_timer > 0.0 {
            self.stagger_timer -= dt;
            if self.stagger_timer <= 0.0 {
                self.stagger = 0;
            }
        }
        // `0x00B741F0`: `+0x910` = the time group's frame time.
        self.frame_910 = dt;
        // `0x00B6FC90` → `0x00B6F9B0`: the space probe sweep.
        self.space.step(self.frame_910, self.body.pos, self.yaw);
        if input.target.present {
            self.face = Some(input.target.pos);
            self.rel_yaw = input.target.rel_yaw;
            // A clear line to the target (inferred stand-in for the space probes).
            let from = self.body.pos + Vec3::Y * 1.0;
            let to = input.target.pos + Vec3::Y * 1.0;
            let d = to - from;
            self.rush_ok = d.length() < 0.5 || input.world.raycast(from, d.normalize(), d.length()).is_none();
        }
        // Original: 0x00B67D50 (per frame from `0x00B6FC90`): the goal
        // `+0x1890` follows the target; `+0x18D0` is the arrival.
        if input.target.present {
            self.goal = Some(input.target.pos);
        }
        self.point_reached = self.goal.is_some_and(|g| legs::goal_reached(self.body.pos, g, self.action == action::WALK));
        // `0x00B6FC90` → `0x00B6F890` (last): the wall check.
        self.wall.step(self.body.pos, self.yaw);
        if self.alive() {
            self.perceive(input, &mut out);
        }
        self.think(input, &mut out);
        self.execute(input, &mut out);
        self.prev_frame = self.motion.cur.as_ref().map_or(-1.0, |t| t.frame);
        let mut sounds = Vec::new();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        out.sounds.extend(sounds);
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        match self.action {
            action::CUT => {}
            action::JUMP_SLAM if self.jump.is_some() => {}
            _ => {
                physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x, 0.0, delta.z), dt / 60.0, GRAVITY);
            }
        }
        if self.action == action::CUT || (self.exploded && self.fade <= 0.0) {
            out.remove = true;
        }
        out.effects_stop.append(&mut self.est_stops);
        // The ray-cast manager's pass after the objects (`0x00907360`): the
        // casts queued this frame are answered for the next one.
        // DEVIATION: the casts test the port's stage collision only; the
        // filter `(group << 16) | 7` and mask `0x3FF001B` are not modelled.
        let cast = |r: &probes::CastReq| input.world.sweep_sphere(r.from, r.radius, r.delta).is_some();
        self.space.slot.run(cast);
        self.wall.slot.run(cast);
        out
    }

    /// Sight → battle (the caution manager's simplified update, as the
    /// soldier's; a Gekko is found inside its scout cone or when hit).
    fn perceive(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = &input.target;
        if !t.present || self.caution == Caution::Battle || self.age < 2 {
            return;
        }
        if t.dist2.sqrt() <= 40.0 {
            self.found(out);
        }
    }

    /// Original: 0x00B698E0 (vtable +0x2A0)
    pub fn found(&mut self, out: &mut TickOut) {
        if self.caution == Caution::Battle || !self.alive() {
            return;
        }
        self.caution = Caution::Battle;
        // The Gekko's cry (its voice events `em0030_vo_*`; the motions' SE
        // tracks carry the others: `vo_shout` on `2020` / `2300`, ...).
        out.sounds.push((0.0, "em0030_vo_found".into()));
        // `0x00B698E0` (vtable +0x2A0): the notice, `0x20000`, then the
        // combat wait (*inferred*: only raised out of the quiet state).
        if self.action == action::IDLE {
            self.request(action::NOTICE, 0);
        }
    }

    /// The per-action brain (`0x00B73B40`).
    fn think(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        // `0x00B619D0`, the think of `0x50008`: no target → `SetWait`
        // (its hit body switch past step 1 has no counterpart here).
        if self.action == action::JUMP_SLAM && !t.present {
            self.set_wait();
            return;
        }
        if !t.present || self.caution != Caution::Battle {
            return;
        }
        match self.action {
            action::WAIT => self.think_wait(input, out),
            action::WALK => self.think_walk(input, out),
            action::KICK => self.think_kick(input, out),
            exec_states::id::TURN_QUEUED => self.think_turn_queued(input),
            // `0x00B60F60`: the corps cooldown, 5 s.
            action::KICK_WAIT => out.arm_cooldown = Some(5.0),
            action::LEGLESS => {
                // `0x00B6D590`: crawl round when the target is far.
                if !matches!(self.cut_state, 0xD..=0xF) && t.dist2 > 25.0 {
                    self.request(action::LEGLESS_CRAWL, 0);
                }
            }
            // `0x00B6D610`: close enough → attack (one leg left) or lie.
            action::LEGLESS_CRAWL if t.dist2 < 12.25 => {
                let next = if (7..=10).contains(&self.cut_state) { action::LEGLESS_ATTACK } else { action::LEGLESS };
                self.request(next, 0);
            }
            _ => {}
        }
    }

    fn arm(&mut self, a: u32, param: u32, out: &mut TickOut) {
        if let Some(sec) = self.request(a, param) {
            out.arm_cooldown = Some(sec);
        }
    }

    /// The side the target is on for a turn (from `TargetInfo`; the exe's
    /// angle helper `0x00B62AD0` is `vt_slots::facing_angle`): 4 left (positive
    /// yaw), 3 right, 2 behind (beyond 120°, `0x0163DAC4`).
    fn turn_side(t: &TargetInfo) -> u32 {
        if t.abs_rel_yaw > 120.0 * DEG {
            2
        } else if t.rel_yaw >= 0.0 {
            4
        } else {
            3
        }
    }

    /// Original: 0x00B68060. The space probe `+0x17FC` is the rewrite's
    /// line-of-sight stand-in `rush_ok` (*inferred*); Raiden's state 1 is
    /// not modelled.
    fn can_jump(&self) -> bool {
        rules::can_jump(if self.no_jump { 0x80 } else { 0 }, false, !self.rush_ok)
    }

    /// Open to the Zandatsu (vtable +0x1D8 = `+0x68C`): legless, stunned or
    /// stuck after the jump slam (*inferred*, as `Brain::cut_ready`).
    pub fn cut_ready(&self) -> bool {
        self.alive() && (self.legless() || self.stunned > 0.0 || self.action == action::LAND || exec_states::stuck_target(self.action, self.step))
    }

    /// Original: 0x00B64D60 (vtable +0x14C).
    pub fn can_take_hit_kind(&self, kind: u32, raiden_state1: bool) -> bool {
        rules::can_take_hit_kind(kind, self.hp, self.action == action::CUT, raiden_state1, self.cut_ready())
    }

    /// The legless bodies' tail (`0x00B621D0` / `0x00B62330` /
    /// `0x00B6D6D0`): through the gate `0x00C158C0` both legs may attack and
    /// the second cooldown is armed for 5 s. inferred: the game state bits
    /// of `DAT_01BEA060` clear.
    fn legs_permit_both(&mut self, input: &TickIn, out: &mut TickOut) {
        let open = out.arm_leg_cooldown.is_none() && legs::gate(0, input.leg_cooldown);
        if self.legs.permit_both(open) {
            out.arm_leg_cooldown = Some(legs::LEG_COOLDOWN_S);
        }
    }

    /// Original: 0x00B60AB0 (vt+0xFC, pause; the base part `0x00A8C110`
    /// is the caller's): `+0xE68` bits 0xA0000000, the legs' flags cleared.
    pub fn pause(&mut self) {
        self.e68 |= 0xA000_0000;
        self.legs.pause();
    }

    /// Original: 0x00B60B10 (vt+0x100, resume; the base part `0x00A8C180`
    /// and the weapon link's `+0x108(7)` are the caller's): `+0xE68` bits
    /// 0xA0000000 cleared, the legs' `+0xBAC` set.
    pub fn resume(&mut self) {
        self.e68 &= 0x5FFF_FFFF;
        self.legs.resume();
    }

    /// The think of `0x40001` (`0x00B737E0`, `gekko_helpers::think`): the
    /// close target queues the attack and moves the turn to step 4.
    /// inferred: the nearby scan `0x00B72120` is "no other enemy attacking";
    /// the hit reaction `0x00B6F6A0` and `0x00A82E60` are taken as false.
    /// The space probes `+0x1810` / `+0x1820` / `+0x1824` are the sweep's.
    fn think_turn_queued(&mut self, input: &TickIn) {
        let t = &input.target;
        let (f604, f608, f609) = (i32::from(self.space.f1810()), i32::from(self.space.f1820()), i32::from(self.space.f1824()));
        let o = gekko_helpers::think(gekko_helpers::ThinkIn {
            f187: self.step as i32,
            f2a1: i32::from(t.present),
            scan_ok: !input.other_attacking,
            f2a3: t.dist2,
            f2a8: t.abs_rel_yaw,
            f604,
            f608,
            f609,
            f248: self.timer,
            react: false,
            engine_flag: false,
        });
        if let Some((param, step, a)) = o.attack {
            self.queued = Some((a, param as u32));
            self.step = step as u32;
            return;
        }
        if let Some((a, _, param)) = o.request {
            self.request(a, param);
            return;
        }
        if o.calls_34c > 0 {
            self.set_wait();
        }
    }

    /// Original: 0x00B66D30 (vtable +0x350): the `SetWait` variant, the
    /// kick wait `0x40008` once in battle, else the idle wait `0x1000A`
    /// (same handler as `0x10000`, so the idle action here).
    pub fn set_wait_alt(&mut self) {
        if self.caution == Caution::Battle {
            self.request(action::KICK_WAIT, 0);
        } else {
            self.request(action::IDLE, 0);
        }
    }

    /// Original: 0x00B6BB80, the think of `0x50000` (see `rules::kick_chain`).
    /// The exe's step > 2 is this port's step 2 (the second motion);
    /// `+0xE68` 0x2000 (set by the parry kind `0xBE`) is not modelled.
    fn think_kick(&mut self, input: &TickIn, out: &mut TickOut) {
        let Some(frame) = self.motion.cur.as_ref().map(|t| t.frame) else { return };
        if self.step < 3 || input.target.dist2 >= 64.0 || !rules::crossed(self.prev_frame, frame, 45.0) {
            return;
        }
        let roll = self.rng.int(0, 50) as u32;
        let (next, bit) = rules::kick_chain(self.kick_chain, roll, rules::may_stomp(false, !self.rush_ok));
        self.kick_chain = bit;
        self.arm(next, 0, out);
    }

    fn may_attack(&self, input: &TickIn) -> bool {
        self.attack_cooldown <= 0.0 && input.global_cooldown <= 0.0
    }

    /// The combat wait's think (`0x00B73040`).
    fn think_wait(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        if !self.may_attack(input) {
            // Waiting out the cooldowns: walk up when far, turn to face.
            if t.dist2 > 64.0 {
                self.request(action::WALK, 0);
            } else if self.timer < 0.0 && t.abs_rel_yaw > 45.0 * DEG {
                self.request(action::TURN, Self::turn_side(&t));
            }
            return;
        }
        if t.dist2 < 12.25 {
            // Near: a turn now and then, a random attack, and in the end the
            // front kick or, behind, the back kick (the last request wins).
            if self.rng.int(0, 10) == 1 {
                self.request(action::TURN, Self::turn_side(&t));
            }
            let r = self.rng.int(0, 100) as u32;
            if r & 3 == 0 {
                if self.can_jump() {
                    self.arm(action::JUMP_SLAM, 0, out);
                }
            } else if self.rng.int(0, 100) as u32 & 3 == 0 {
                self.arm(action::COMBO, 0, out);
            } else {
                self.arm(action::STOMP_STUCK, 0, out);
            }
            if t.abs_rel_yaw <= 135.0 * DEG {
                self.arm(action::KICK, 0, out);
            } else {
                self.arm(action::KICK_BACK, 0, out);
            }
            return;
        }
        if t.dist2 < 36.0 {
            let r = self.rng.int(0, 100) as u32;
            if r & 3 == 0 {
                if self.can_jump() {
                    self.arm(action::JUMP_SLAM, 0, out);
                }
            } else if self.rng.int(0, 100) as u32 & 3 == 0 {
                self.arm(action::COMBO, 0, out);
            } else {
                self.arm(action::STOMP, 0, out);
            }
        }
        // Original: 0x00B73040: the wire throw, 6..10 m away at about the
        // same height (`+0xA98`, *inferred* to be |dy| as `+0xAA0` is of
        // `+0xA9C`), one chance in five.
        if self.can_jump() && t.dist2 > 36.0 && t.dist2 < 100.0 && t.dy.abs() < 1.0 && self.rng.int(0, 0x32) % 5 == 0 {
            self.arm(action::WIRE_THROW, 0, out);
            return;
        }
        if t.dist2 < 100.0 && self.rng.int(0, 2) == 1 && t.abs_rel_yaw < 100.0 * DEG {
            if self.rng.int(0, 100) & 1 == 0 {
                self.arm(action::COMBO, 0, out);
                return;
            }
            if t.dist2 > 25.0 {
                self.arm(action::KICK_FORWARD, 0, out);
            }
            return;
        }
        if t.dist2 >= 225.0 && self.rng.int(0, 100) % 6 < 2 && self.can_jump() {
            self.arm(action::JUMP_SLAM, 0, out);
        }
        // Far: walk up (`[0x17F4]` free space assumed) unless the wall
        // check `+0x183C` (`0x00B6F890`) hit.
        if !self.wall.hit_183c && t.dist2 > 64.0 {
            self.request(action::WALK, 0);
        }
        if self.timer < 0.0 && t.abs_rel_yaw > 45.0 * DEG && t.dist2 <= 64.0 {
            self.request(action::TURN, Self::turn_side(&t));
        }
    }

    /// Original: 0x00B73910 (the walk's think). Inside 3.5 m when it may
    /// attack: the kick (`0x50000`, target within 135° of the facing) or
    /// the back kick (`0x50005`). After step 0 inside 3 m: a turn `0x40003`
    /// queued and requested, its side from the target's facing to the
    /// Gekko (`0x00B62AD0`: ≤ 0 → 3, else 4) while `+0x17F0` is 0 (the
    /// rewrite never sets it), else 2 with the two LCG rolls. Not ported:
    /// the navigation test `0x00A8D3D0(6)` (taken as reachable), the jump
    /// requests on `0x00A8D3D0(7 / 8 / 10)`; then the side reaction
    /// `0x00B6F6A0` ([`Self::side_react`]) may take over. Past 3 m it keeps walking only while
    /// the wall check `+0x183C` (`0x00B6F890`) is clear, else `SetWait`.
    fn think_walk(&mut self, input: &TickIn, out: &mut TickOut) {
        if self.step > 3 {
            return;
        }
        let t = input.target;
        if t.present {
            if t.dist2 < 12.25 && self.may_attack(input) {
                let a = if t.abs_rel_yaw <= 135.0 * DEG { action::KICK } else { action::KICK_BACK };
                self.queued = Some((a, 0));
                self.arm(a, 0, out);
                return;
            }
            if self.step != 0 && t.dist2 < 9.0 {
                if let Some(angle) = vt_slots::facing_angle(Some((t.pos, t.yaw)), self.body.pos) {
                    let side = if angle <= 0.0 { 3 } else { 4 };
                    self.queued = Some((action::TURN, side));
                    self.request(action::TURN, side);
                    return;
                }
                self.set_wait();
            }
            if self.side_react(&t) {
                return;
            }
        }
        if t.dist2 > 9.0 && !self.wall.hit_183c {
            return;
        }
        self.set_wait();
    }

    /// Original: 0x00B6F6A0 (`gekko_helpers::hit_react`): with the target
    /// 70°..135° to a side the step `0x40004`, behind it `0x40005` (param
    /// 3 left / 4 right by the sign of `+0xA9C`), past step 0; nothing
    /// while the wall check `+0x183C` is clear and `+0xE68` has 0x20000.
    fn side_react(&mut self, t: &TargetInfo) -> bool {
        let (done, req) = gekko_helpers::hit_react(gekko_helpers::HitReactIn {
            f183c: i32::from(self.wall.hit_183c),
            e68: self.e68,
            engine_flag: self.step != 0,
            aa0: t.abs_rel_yaw,
            a9c: t.rel_yaw,
        });
        if let Some((a, param, _)) = req {
            self.request(a, param);
        }
        done
    }

    fn execute(&mut self, input: &TickIn, out: &mut TickOut) {
        let dt = input.time;
        let a = self.action;
        match a {
            action::IDLE => {
                // `0x00B60BC0`: unit 5, 120 frames; the legs' permits one
                // by one (`+0xE6C` bit 0x4000 skips them: no ported code
                // sets it). Not ported: `+0xE68` 0x20000000 when
                // `0x00AC46D0` (`+0x4A8` bit 31, not modelled).
                // inferred: the game state bits of `DAT_01BEA060` clear.
                if self.legs.permit_each(0, input.leg_cooldown) {
                    out.arm_leg_cooldown = Some(legs::LEG_COOLDOWN_S);
                }
                if self.step == 0 {
                    self.play(0x05, 0.2, 1.0);
                    self.timer = 120.0;
                    self.step = 1;
                }
                if self.timer > 0.0 {
                    self.timer -= dt;
                }
            }
            // Original: 0x00B736C0 (exec 0x40000): beyond 10 m each leg
            // that may attack (`0x00B72120`, here `may_attack`) gets its
            // permit `+0xBB0` and arms the second corps cooldown 5 s
            // (`0x00C272A0`); `+0xE6C` 0x4000 (never set here) blocks it.
            // Unit 0x2E mirrored by `+0xE50`, 1..2 s.
            action::WAIT => {
                if input.target.dist2 > 100.0 {
                    for i in 0..2 {
                        if self.legs.present[i] && self.may_attack(input) {
                            self.legs.attack[i] = true;
                            out.arm_leg_cooldown = Some(legs::LEG_COOLDOWN_S);
                        }
                    }
                }
                if self.step == 0 {
                    self.play_mirrored(0x2E, 1.0 / 6.0, self.mirror);
                    self.timer = (self.rng.float(0.0, 1.0) + 1.0) * 60.0;
                    self.step = 1;
                }
                self.timer -= dt;
            }
            action::WALK => self.walk(dt, input.target.present),
            action::TURN => {
                if self.step == 0 {
                    let id = match self.param & 0xFFFF {
                        3 => 0x3F,
                        4 => 0x42,
                        _ => 0x3C,
                    };
                    self.play(id, 1.0 / 6.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.turn_end(input, out);
                }
                if self.flag(0) {
                    self.turn(0.03, 0.1 * DEG, 5.0 * DEG);
                }
            }
            action::ZONE => {
                // `0x00B61230`.
                let s = requests::zone_step(self.step, self.finished(), self.zone_seen);
                if let Some((id, blend)) = s.play {
                    self.play(id, blend, 1.0);
                }
                if s.hit_stop.is_some() {
                    // `+0x828` = 0x78; *inferred*: it is the same counter the
                    // blow stop uses (`hit_stop`).
                    self.hit_stop = 120.0;
                }
                self.step = s.next_step;
                if s.set_wait {
                    self.set_wait();
                }
            }
            action::HELD => {
                // `0x00B63370`.
                let s = requests::hold_step(self.step, self.finished());
                if let Some(r) = s.rate {
                    self.speed = r;
                }
                if s.tick_timer {
                    self.timer2 -= dt;
                }
                self.step = s.next_step;
                if s.set_wait {
                    self.set_wait();
                    self.attack_cooldown = self.attack_interval * 60.0;
                }
            }
            action::WIRE_THROW => {
                // `0x00B6BC60`.
                let s = requests::throw_step(self.step, self.finished());
                if s.create_wire && self.face.is_some() {
                    self.wire_events.push(WireEvent::Create);
                }
                if let Some(id) = s.play {
                    self.play(id, 1.0 / 12.0, 1.0);
                }
                self.step = s.next_step;
                if s.drop_and_wait {
                    self.wire_events.push(WireEvent::Drop);
                    self.set_wait();
                }
                if self.flag(0) && self.face.is_some() {
                    self.turn(0.03, 0.1 * DEG, 5.0 * DEG);
                }
            }
            action::KICK => self.kick_body(dt, 0x5A, 0x5B, 1.0 / 12.0, 0.03, 0.0),
            action::KICK_NEXT | action::KICK_WAIT => self.two_part(0x63, 0x64, 0.07),
            action::NOTICE => {
                // `0x00B6ADF0`.
                if self.step == 0 {
                    self.play(0x2B, 1.0 / 6.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::WAIT, 0);
                }
            }
            action::KICK_FORWARD => self.kick_body(dt, 0x76, 0x77, 1.0 / 60.0, 0.1, 0.0),
            action::STOMP => {
                // `0x00B63E00`.
                self.e68 |= 0x2000_0000;
                self.db4 |= 2;
                self.two_part(0x67, 0x68, 0.1);
            }
            action::KICK_BACK => self.kick_body(dt, 0x6F, 0x70, 1.0 / 12.0, 0.03, std::f32::consts::PI),
            action::STOMP_STUCK => self.stomp_stuck(),
            action::COMBO => self.combo(input),
            action::JUMP_SLAM => self.jump_slam(input, out),
            action::LAND => {
                if self.step == 0 {
                    self.play(0x8F, 1.0 / 12.0, 1.0);
                    self.step = 1;
                } else if self.body.grounded {
                    self.request(action::LAND_RECOVER, 0);
                }
            }
            // Original: 0x00B6A460 (exec 0x10004): unit 0x8E, then the
            // combat wait `0x40000` (not `SetWait`); the own cooldown is
            // held at interval × 60 every frame. `0x00AC8AB0` at the end
            // is not modelled.
            action::LAND_RECOVER => {
                self.e68 |= 0x2000_0000;
                if self.step == 0 {
                    self.play(0x8E, 1.0 / 12.0, 1.0);
                    self.step = 1;
                } else if self.step == 1 && self.finished() {
                    self.request(action::WAIT, 0);
                }
                self.attack_cooldown = self.attack_interval * 60.0;
            }
            action::PARRIED => {
                if self.step == 0 {
                    let id = match self.param & 0xFFFF {
                        3 => 0xC1,
                        4 => 0xC2,
                        6 => 0xC4,
                        _ => 0xC3,
                    };
                    // `0x00B613E0`: mirrored by `+0xE50`; own effect 9 stopped.
                    self.play_mirrored(id, 1.0 / 6.0, self.mirror);
                    self.est_stops.push((9, 10.0));
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::LEG_FLINCH => {
                // `0x00B64A00`.
                if self.step == 0 {
                    let (bit, a, b) = match self.param & 0xFFFF {
                        3 => (0x80, 0xA0, 0xA1),
                        4 => (0x40, 0xA2, 0xA3),
                        _ => (0x100, 0x9E, 0x9F),
                    };
                    let id = if self.alt & bit != 0 { b } else { a };
                    self.alt ^= bit;
                    self.play(id, 2.0 / 60.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    self.attack_cooldown = self.attack_interval * 60.0;
                }
            }
            action::LIFTED => {
                // `0x00B61F50`.
                if self.step == 0 {
                    self.play(0x170, 2.0 / 60.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::HIT_HEAVY => {
                // `0x00B64B30`.
                self.db4 |= 8;
                if self.step == 0 {
                    let id = match self.param & 0xFFFF {
                        2 => 0xA7,
                        3 => 0xA9,
                        4 => 0xA8,
                        _ => 0xA6,
                    };
                    self.play(id, 1.0 / 30.0, 1.0);
                    self.est_stops.push((9, 10.0));
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    self.attack_cooldown = self.attack_interval * 60.0;
                }
            }
            action::STAGGER => {
                // `0x00B62010`.
                self.e68 |= 0x40000;
                self.db4 |= 8;
                match self.step {
                    0 => {
                        self.play(0x1A6, 1.0 / 12.0, 1.0);
                        self.step = 1;
                    }
                    1 if self.finished() => {
                        self.play(0x1A7, 1.0 / 12.0, 1.0);
                        self.step = 2;
                    }
                    2 if self.finished() => self.set_wait(),
                    _ => {}
                }
            }
            action::LEG_CUT => {
                // `0x00B6CE60`: mirrored for the even leg states.
                self.e68 |= 0x2600_0000;
                self.db4 |= 8;
                if self.step == 0 {
                    let (id, m) = fall_motion(self.cut_state);
                    self.mirror = m;
                    self.play_mirrored(id, 1.0 / 30.0, m);
                    self.e68 |= 0x1_0000;
                    out.sounds.push((0.0, "em0030_vo_fall".into()));
                    self.step = 1;
                } else if self.finished() {
                    self.e68 |= 0x1_0000;
                    self.request(action::LEGLESS, 0);
                }
            }
            action::LEGLESS => {
                // `0x00B621D0`: mirrored for the even leg states (`+0xE50`).
                self.e68 |= 0x2080_0000;
                if self.step == 0 {
                    let (id, m) = legless_motion(self.cut_state);
                    self.mirror = m;
                    self.play_mirrored(id, 1.0 / 6.0, m);
                    self.loops_done = 0;
                    self.step = 1;
                }
                self.legs_permit_both(input, out);
            }
            action::LEGLESS_CRAWL => {
                // `0x00B62330`: crawl turning toward the target.
                self.e68 |= 0x2080_0000;
                if self.step == 0 {
                    let id = match self.cut_state {
                        7 | 8 => 0xDF,
                        9 | 10 => 0xD0,
                        _ => 0xFB,
                    };
                    let m = matches!(self.cut_state, 8 | 10 | 0xC);
                    self.mirror = m;
                    self.play_mirrored(id, 1.0 / 6.0, m);
                    self.step = 1;
                }
                self.turn(0.1, 0.01 * DEG, 0.5 * DEG);
                self.legs_permit_both(input, out);
            }
            action::LEGLESS_ATTACK => {
                // `0x00B6D6D0`: mirrored for 8 / 10 (or-ed into `+0xE50`).
                self.e68 |= 0x2080_0000;
                if self.step == 0 {
                    let id = if matches!(self.cut_state, 7 | 8) { 0xE1 } else { 0xD2 };
                    self.mirror |= matches!(self.cut_state, 8 | 10);
                    self.play_mirrored(id, 1.0 / 6.0, self.mirror);
                    self.step = 1;
                } else if self.step == 1 && self.finished() {
                    self.request(action::LEGLESS, 0);
                }
                self.legs_permit_both(input, out);
            }
            action::LEGLESS_HIT => {
                // `0x00B6D800`: mirrored for the even leg states.
                self.e68 |= 0x2000_0000;
                if self.step == 0 {
                    let id = match self.cut_state {
                        7 | 8 => 0xE2,
                        9 | 10 => 0xD3,
                        0xB | 0xC => 0xFC,
                        0xD | 0xE => 0xEE,
                        _ => 0xF4,
                    };
                    self.mirror = matches!(self.cut_state, 8 | 10 | 0xC | 0xE);
                    self.play_mirrored(id, 0.0, self.mirror);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::LEGLESS, 0);
                }
            }
            action::DEATH | action::LEGLESS_DEATH | action::EXPLODE => self.death(out),
            action::BREAK_DOWN => {
                // `0x00B6CDB0`: vt+0x344(3, 0, 0) behind `+0xA50` (registered,
                // not counted).
                self.db4 |= 8;
                if self.step == 0 {
                    self.register_kill(0, false);
                    self.play(0x1AF, 5.0 / 60.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::EXPLODE, 0);
                }
            }
            action::STUNNED => {
                // `0x00B61DA0`: the pair `+0x824` = 4 / `+0x828` = 0x78
                // each frame.
                self.db4 |= 8;
                self.pair_824 = (4, 0x78);
                self.stunned_body();
            }
            action::LEGLESS_STUN => {
                // `0x00B6D930`: the pair `+0x824` = 4 / `+0x828` = 0x78.
                self.pair_824 = (4, 0x78);
                if self.step == 0 {
                    let (id, m) = match self.cut_state {
                        7 | 8 => (0xE4, self.cut_state == 8),
                        9 | 10 => (0xD5, self.cut_state == 10),
                        0xB | 0xC => (0xFD, self.cut_state == 0xC),
                        0xD | 0xE => (0xEF, self.cut_state == 0xE),
                        _ => (0xF5, false),
                    };
                    self.play_mirrored(id, 0.0, m);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::LEGLESS, 0);
                }
            }
            action::WIRE_TUG => self.wire_tug(out),
            action::RECOVER => {
                // `0x00B61CF0`: unit `0xB3`, then the wait; the kill flag
                // (`+0xE68` 0x1000000) goes.
                if self.step == 0 {
                    self.play(0xB3, 1.0 / 6.0, 1.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                    self.e68 &= !0x0100_0000;
                }
            }
            action::CUT => {}
            _ => {
                if !self.exec_states(input) {
                    self.set_wait();
                }
            }
        }
    }

    /// Original: 0x00B61DA0 (exec 0x60002): `0x112` → `0x113` (×10) → `0x114`.
    fn stunned_body(&mut self) {
        match self.step {
            0 => {
                self.play(0x112, 10.0 / 60.0, 1.0);
                self.step = 1;
            }
            1 if self.finished() => {
                self.loops_done = 0;
                self.step = 2;
            }
            2 => {
                self.play(0x113, 2.0 / 60.0, 1.0);
                self.step = 3;
            }
            3 if self.finished() => {
                self.loops_done += 1;
                self.step = if self.loops_done > 9 { 4 } else { 2 };
            }
            4 => {
                self.play(0x114, 2.0 / 60.0, 1.0);
                self.step = 5;
            }
            5 if self.finished() => self.set_wait(),
            _ => {}
}
    }

    /// Original: 0x00B6B4B0 (the end of the turn `0x40003`). A turn behind
    /// (parameter 2, not the queued one `0x40000`) after another such turn
    /// or at another height turns again (inside 6 m, 1 in 6); right after
    /// one at the same height it picks by a roll: 1 / 3 the wire throw
    /// (inside 10 m, when it may jump), 0 / 2 the rush `0x50007` (not
    /// ported: no rush action here, so it only waits); then the wait. The
    /// queued branch (parameter bit `0x40000`) is below.
    fn turn_end(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = input.target;
        // The queued branch (parameter 2 with bit 0x40000): a roll of 0..7
        // picks the follow-up queued behind the combat wait `0x40000`
        // (requested with parameter 0x40000): 1 the jump slam while there
        // is room (`+0x1828`), 2 the combo, 5 the wire throw when it may
        // jump; anything else waits. `[0x24F]` (`+0x93C`) = 12 is not
        // modelled.
        if self.param & 0xFFFF == 2 && self.param & 0x40000 != 0 {
            let next = match self.rng.int(0, 7) {
                1 => self.rush_ok.then_some(action::JUMP_SLAM),
                2 => Some(action::COMBO),
                5 if self.can_jump() => Some(action::WIRE_THROW),
                _ => None,
            };
            match next {
                Some(a) => {
                    self.queued = Some((a, 0x40000));
                    self.request(action::WAIT, 0x40000);
                }
                None => self.set_wait(),
            }
            return;
        }
        if self.param & 0xFFFF == 2 && self.param & 0x40000 == 0 {
            if self.prev_param != 2 || t.dy.abs() >= 1.0 {
                if t.dist2 < 36.0 && self.rng.int(0, 5) == 2 {
                    self.request(action::TURN, 2);
                    return;
                }
            } else if matches!(self.rng.int(0, 5), 1 | 3) && self.can_jump() && t.dist2 < 100.0 {
                self.arm(action::WIRE_THROW, 0, out);
                return;
            }
        }
        self.set_wait();
    }

    /// Original: 0x00B6DE50 (Em0030 vt+0x150, hit kind `0x32` from the
    /// wire). Starts the tug of war: the Gekko is invincible 10 frames and
    /// takes `0xA0002`. Returns false when it cannot take the kind.
    pub fn start_wire_grab(&mut self) -> bool {
        let Some(g) = grab::start_grab(0x32, true) else { return false };
        if !self.can_take_hit_kind(0x32, false) {
            return false;
        }
        self.invuln = g.invuln;
        // Kind `0x32`: update group 2 first (`0x00A93090`).
        if let Some(t) = g.time_group {
            self.group.change(t as i32);
        }
        self.tug = None;
        self.request(g.action, 0);
        true
    }

    /// The parameters of the tug of war (`0x00AC8660` / `0x00AC84D0` by
    /// difficulty): the count `0x1E` (a hit-point style parameter), the
    /// hits `0x1F` / `0x20` / `0x21` and the Gekko's `0x22`.
    fn tug_params(&self) -> grab::TugParams {
        use super::assets::{param_damage, param_hp};
        let d = |k| param_damage(&self.params, k, self.difficulty).unwrap_or(0);
        grab::TugParams { count: param_hp(&self.params, 0x1E, self.difficulty), hits: [d(0x1F), d(0x20), d(0x21)], win_damage: d(0x22) }
    }

    /// Original: 0x00B6E640 (exec `0xA0002`): `grab::Tug` run against the
    /// world's half (`tug_world`); the calls that are the world's go to
    /// `grab_events`.
    fn wire_tug(&mut self, out: &mut TickOut) {
        let p = self.tug_params();
        let i = grab::TugIn {
            raiden_present: self.tug_world.raiden_present,
            wire_present: self.tug_world.wire_present,
            motion_finished: self.finished(),
            flag11: self.flag(11),
            presses: self.tug_world.presses,
            raiden_dead: self.tug_world.raiden_dead,
            gekko_dead: self.hp < 1,
        };
        let mut tug = self.tug.take().unwrap_or_else(|| grab::Tug::new(&p));
        let cmds = tug.step(&p, &i);
        self.tug = Some(tug);
        for c in cmds {
            match c {
                grab::Cmd::ArmAttackCooldown => out.arm_cooldown = Some(self.attack_interval),
                grab::Cmd::Play(u) => {
                    self.play(u, 0.0, 1.0);
                }
                grab::Cmd::RootMotion | grab::Cmd::HitEffect | grab::Cmd::RaidenBrokeFree => {}
                grab::Cmd::PromptY => self.grab_events.push(GrabEvent::PromptY),
                grab::Cmd::SetSteps(n) => self.grab_events.push(GrabEvent::SetSteps(n)),
                grab::Cmd::Invuln(f) => self.invuln = f,
                grab::Cmd::HurtGekko(d) => self.hp = (self.hp - d).max(0),
                grab::Cmd::HurtRaiden(d) => self.grab_events.push(GrabEvent::HurtRaiden(d)),
                grab::Cmd::Finish(f) => {
                    // `0x00B66A90(2)`: the wire is dropped, then the outcome.
                    self.wire_events.push(WireEvent::Drop);
                    self.grab_events.push(GrabEvent::Finish(f));
                    self.tug = None;
                    match f {
                        grab::Finish::RaidenWon { gekko_action, .. } => {
                            self.request(gekko_action, 0);
                        }
                        _ => self.set_wait(),
                    }
                    break;
                }
            }
        }
    }

    /// `0x00B6B170`: walk start, loop, stop; turn (0.2, 0.01°, 4°).
    /// Original: 0x00B6B170 (exec 0x40002). Steps as the exe's: 0 start
    /// `0x36` (`+0x18D4` = 1), 1 until it ends, 2 loop `0x37` (blend 1/30,
    /// `[0x248]` = 90), 3 walks on (the move to step 4 is made outside the
    /// body; *its writer was not traced*), 4 stop `0x38`, or `0x39` past
    /// frame 23 of the loop, 5 at its end the queued action `+0xDF8` with
    /// `+0xE00`. With a target it turns (0.2, 0.01°, 4°).
    fn walk(&mut self, _dt: f32, has_target: bool) {
        if self.step == 0 {
            self.play(0x36, 1.0 / 6.0, 1.0);
            self.step = 1;
            self.f18d4 = true;
        }
        match self.step {
            1 if self.finished() => self.step = 2,
            2 => {
                self.play(0x37, 1.0 / 30.0, 1.0);
                self.timer2 = 90.0;
                self.step = 3;
            }
            4 => {
                let id = if self.motion.frame() > 23.0 { 0x39 } else { 0x38 };
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 5;
            }
            5 if self.finished() => {
                // `-1` (none) falls back to the wait (*inferred*: the
                // request of -1 is refused by `0x00B66B20`).
                match self.queued.take() {
                    Some((a, p)) => {
                        self.request(a, p);
                    }
                    None => self.set_wait(),
                }
            }
            _ => {}
        }
        if has_target {
            self.turn(0.2, 0.01 * DEG, 4.0 * DEG);
        }
    }

    /// Original: 0x00B63890 / 0x00B63A60 / 0x00B63C30 / 0x00B63E00 / 0x00B643B0
    /// The two-motion attacks (`0x00B63890`, `0x00B63C30`, `0x00B63E00`,
    /// `0x00B643B0`): turn into the target while flag 0 is up, then the
    /// wait with the own cooldown (`+0x18F0` = interval × 60).
    fn two_part(&mut self, first: u32, second: u32, rate: f32) {
        match self.step {
            0 => {
                self.play_mirrored(first, 1.0 / 12.0, self.mirror);
                self.step = 1;
            }
            1 if self.finished() => {
                self.play_mirrored(second, 1.0 / 12.0, self.mirror);
                self.step = 2;
            }
            2 if self.finished() => {
                self.set_wait();
                self.attack_cooldown = self.attack_interval * 60.0;
            }
            _ => {}
        }
        if self.flag(0) {
            self.turn(rate, 0.1 * DEG, 5.0 * DEG);
        }
    }

    /// Original: 0x00B63890 / 0x00B63C30 / 0x00B643B0 (exec 0x50000 /
    /// 0x50002 / 0x50005): `+0xE68` 0x20000000 and `+0xDB4` 2 each frame,
    /// each unit with the 90-frame timer, the second unit's blend
    /// `blend2`, and the turn on motion flag 0 aimed `offset` off the
    /// target (π: the back kick turns its back to it). `0x00A8D280()` at
    /// the first unit is not ported.
    fn kick_body(&mut self, dt: f32, first: u32, second: u32, blend2: f32, rate: f32, offset: f32) {
        self.e68 |= 0x2000_0000;
        self.db4 |= 2;
        match self.step {
            0 => {
                self.play_mirrored(first, 1.0 / 12.0, self.mirror);
                self.timer = 90.0;
                self.step = 1;
            }
            1 if self.finished() => self.step = 2,
            2 => {
                self.play_mirrored(second, blend2, self.mirror);
                self.timer = 90.0;
                self.step = 3;
            }
            3 if self.finished() => {
                self.set_wait();
                self.attack_cooldown = self.attack_interval * 60.0;
            }
            _ => {}
        }
        if self.timer > 0.0 {
            self.timer -= dt;
        }
        if self.flag(0) {
            if let Some(p) = self.face {
                let d = p - self.body.pos;
                if d.x * d.x + d.z * d.z > 1e-6 {
                    self.yaw = turn_toward(self.yaw, wrap(d.x.atan2(d.z) + offset), rate, 5.0 * DEG, 0.1 * DEG);
                }
            }
        }
    }

    /// Original: 0x00B64060 (exec 0x50004)
    /// `0x00B64060`: the stomp that sticks: `2020`, `2027`, the stuck loop
    /// `2028` (three loops), pulling out `2029`.
    fn stomp_stuck(&mut self) {
        // `+0xE68` 0x20000000, `+0xDB4` 2; units mirrored by `+0xE50`.
        self.e68 |= 0x2000_0000;
        self.db4 |= 2;
        match self.step {
            0 => {
                self.play_mirrored(0x67, 1.0 / 12.0, self.mirror);
                self.step = 1;
            }
            1 if self.finished() => {
                self.play_mirrored(0x6A, 1.0 / 12.0, self.mirror);
                self.step = 2;
            }
            2 if self.finished() => {
                self.play_mirrored(0x6B, 1.0 / 12.0, self.mirror);
                self.step = 3;
            }
            3 => {
                if self.motion.cur.as_ref().is_some_and(|t| t.loops >= 3) {
                    self.play_mirrored(0x6C, 1.0 / 12.0, self.mirror);
                    self.step = 4;
                }
            }
            4 if self.finished() => {
                self.set_wait();
                self.attack_cooldown = self.attack_interval * 60.0;
            }
            _ => {}
        }
        if self.step <= 1 && self.flag(0) {
            self.turn(0.1, 0.1 * DEG, 5.0 * DEG);
        }
    }

    /// Original: 0x00B64580 (exec 0x50009)
    /// `0x00B64580`: `2120`, `2122`, then (1 in 5, or the target beyond 5 m)
    /// `2123`, else `2124` and `2126`.
    fn combo(&mut self, input: &TickIn) {
        // `+0xE68` 0x20000000, `+0xDB4` 2; units mirrored by `+0xE50`.
        self.e68 |= 0x2000_0000;
        self.db4 |= 2;
        match self.step {
            0 => {
                self.play_mirrored(0x7A, 1.0 / 12.0, self.mirror);
                self.step = 1;
            }
            1 if self.finished() => {
                self.play_mirrored(0x7B, 1.0 / 12.0, self.mirror);
                self.step = 2;
            }
            2 if self.finished() => {
                if self.rng.int(0, 50) % 5 == 0 || input.target.dist2 > 25.0 {
                    self.play_mirrored(0x7C, 1.0 / 12.0, self.mirror);
                    self.step = 5;
                } else {
                    self.play_mirrored(0x7D, 1.0 / 12.0, self.mirror);
                    self.step = 3;
                }
            }
            3 if self.finished() => {
                self.play_mirrored(0x7E, 1.0 / 12.0, self.mirror);
                self.step = 5;
            }
            5 if self.finished() => {
                self.set_wait();
                self.attack_cooldown = self.attack_interval * 60.0;
            }
            _ => {}
        }
        if self.flag(0) {
            self.turn(0.03, 0.1 * DEG, 5.0 * DEG);
        }
    }

    /// The jump slam (`0x50008`, inline in `0x00B73E60`): crouch `2300`, then
    /// `2301` along an arc to where the target stood (progress +0.04 per
    /// frame, `0x0163DB54`; peak 6 m, `0x0163D2F8` — the arc builder
    /// `0x00B70880` is approximated by a parabola), then the landing.
    fn jump_slam(&mut self, input: &TickIn, out: &mut TickOut) {
        let dt = input.time;
        match self.step {
            0 => {
                self.play(0x8C, 1.0 / 12.0, 1.0);
                self.step = 1;
            }
            1 => {
                self.turn(0.3, 0.000174533, 0.279253);
                if self.finished() {
                    self.play(0x8D, 1.0 / 12.0, 1.0);
                    let to = input.target.pos;
                    self.jump = Some((self.body.pos, to, 0.0));
                    out.sounds.push((0.0, "em0030_se_foot_jumstart".into()));
                    self.step = 2;
                }
            }
            _ => {
                let Some((from, to, p)) = self.jump else {
                    self.request(action::LAND, 0);
                    return;
                };
                let p = (p + 0.04 * dt).min(1.0);
                let mut pos = from.lerp(to, p);
                pos.y += 4.0 * 6.0 * p * (1.0 - p);
                let d = pos - self.body.pos;
                if d.x * d.x + d.z * d.z > 1e-6 {
                    self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), 0.1, 3.0 * DEG, 0.01 * DEG);
                }
                // Blocked by a wall: drop where it is.
                let blocked = input.world.raycast(self.body.pos + Vec3::Y * 2.0, d.normalize_or_zero(), d.length() + 0.5).is_some();
                if !blocked {
                    self.body.pos = pos;
                }
                self.jump = Some((from, to, p));
                if p >= 1.0 || blocked {
                    self.jump = None;
                    self.body.vel_y = 0.0;
                    self.body.grounded = false;
                    self.request(action::LAND, 0);
                }
            }
        }
    }

    /// `0x80000` (`0x00B6CFB0`) / `0x80004`: the death motion and the spark
    /// SE, then the explosion (`0x00B67710`: effect 2 of the pack,
    /// `em0030_se_dmg_exp_death`) and a fade-out (alpha −0.0111 per frame).
    fn death(&mut self, out: &mut TickOut) {
        if self.step == 0 && matches!(self.action, action::DEATH | action::EXPLODE) {
            // `0x00B6CFB0` / `0x00B6D4C0` step 0: vt+0x15C (`0x00B62680`,
            // update group 6) on itself; the partner `+0xA84`'s vt+0x15C
            // is not modelled (no partner objects).
            probes::vt15c(&mut self.group);
        }
        if self.action == action::EXPLODE && self.step == 0 {
            // `0x00B6D4C0`: no death motion.
            self.step = 1;
        }
        match self.step {
            0 => {
                let id = if self.action == action::LEGLESS_DEATH {
                    match self.cut_state {
                        7 | 8 => 0xE3,
                        9 | 10 => 0xD4,
                        0xB | 0xC => 0xFA,
                        0xD | 0xE => 0xED,
                        _ => 0xF3,
                    }
                } else {
                    0x102
                };
                if self.action == action::LEGLESS_DEATH {
                    // `0x00B6DA70`: mirrored for the even leg states.
                    self.mirror = matches!(self.cut_state, 8 | 10 | 0xC | 0xE);
                    self.play_mirrored(id, 1.0 / 6.0, self.mirror);
                } else {
                    // `0x00B6CFB0`: the unit by the `+0xE68` family bits,
                    // the armour of the body (no effect) and both legs.
                    self.play(death_unit(self.e68), 1.0 / 6.0, 1.0);
                    self.break_armour(0, false);
                    self.break_armour(1, false);
                    self.break_armour(2, false);
                }
                // Both deaths stop own effect 9 (`0x0043F5B0(9, 10)`).
                self.est_stops.push((9, 10.0));
                out.sounds.push((0.0, "em0030_se_dmg_spark_death".into()));
                out.sounds.push((0.0, "em0030_vo_death".into()));
                // `0x00B6CFB0` stops `+0x11C0` (fade 1) first; both deaths
                // (`0x00B6DA70` too) start EST 1 on `+0x1270`.
                if self.action != action::LEGLESS_DEATH {
                    out.ctl_stops.push((GEKKO_CTL[0], 1.0));
                }
                out.ctl_fx.push(CtlFx::new(1, GEKKO_CTL[1]));
                self.legs_damaged = true;
                self.step = 1;
            }
            1 if self.finished() || self.action == action::EXPLODE => {
                out.sounds.push((0.0, "em0030_se_dmg_exp_death".into()));
                // `0x00B67710`: its four member controllers stopped (fade
                // 1), then EST 2 on no controller.
                for c in GEKKO_CTL {
                    out.ctl_stops.push((c, 1.0));
                }
                out.ctl_fx.push(CtlFx::new(2, 0));
                out.explode = true;
                // `0x00B67710` → vtable `+0x364(0x20030)`.
                out.drop_item = true;
                self.exploded = true;
                self.fade = 90.0;
                self.step = 2;
            }
            2 => {
                self.fade -= 1.0;
            }
            _ => {}
        }
    }

    /// Original: 0x00B6BE30 (hit handler)
    /// A hit (`0x00B6BE30`, the parts R-00 needs): hit points, the leg
    /// damage look under param `0x16`, the stagger counter (param `0x25`
    /// within param `0x26` frames → `0x60004`), heavy hits by side
    /// (`0x60001`), death at 0 (`0x80000`, legless `0x80004`). Light hits
    /// only flinch (an additive `3006` / `3007` layer — DEVIATION: not
    /// played).
    pub fn take_hit(&mut self, damage: i32, power: i32, dir: f32, heavy: bool) {
        if !self.alive() {
            return;
        }
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir + std::f32::consts::PI - self.yaw);
        self.hp -= damage;
        if self.hp < self.leg_damage_hp {
            self.legs_damaged = true;
        }
        if self.hp <= 0 {
            self.hp = 0;
            // `0x00B6BE30`: out of hit points → vt+0x15C (`0x00B62680`:
            // update group 6) before the death request.
            probes::vt15c(&mut self.group);
            // DEVIATION: a hit without a hit record (blasts, the cut
            // fallbacks) has no `+0x90` bits; it registers as a counted
            // kind-0 kill (the earlier stand-in), not `0x00B62B20`'s gate.
            self.register_kill(0, true);
            let a = if self.legless() { action::LEGLESS_DEATH } else { action::DEATH };
            self.request(a, 0);
            return;
        }
        if self.legless() {
            self.request(action::LEGLESS_HIT, 0);
            return;
        }
        if matches!(self.action, action::JUMP_SLAM | action::LAND | action::LEG_CUT) {
            return;
        }
        self.stagger += power.max(damage);
        self.stagger_timer = self.stagger_window;
        if self.stagger >= self.stagger_max {
            self.stagger = 0;
            self.request(action::STAGGER, 0);
            return;
        }
        if heavy {
            // The side the attacker is on (`0x0163D8F0` 135°, `0x0163DB48` 45°).
            let a = self.hit_dir.abs();
            let side = if a > 135.0 * DEG {
                1
            } else if a >= 45.0 * DEG {
                if self.hit_dir >= 0.0 {
                    4
                } else {
                    3
                }
            } else {
                2
            };
            self.request(action::HIT_HEAVY, side);
        }
    }

    /// One of Raiden's blows (`0x00B6BE30` with his hit record; `dir` = the
    /// yaw the blow travels along). Ignored in `0xC0000` actions, for kinds
    /// 0 / 1 / 2 / 0x1B0 / 0x147 and `+0x8C` bit 0x10; the record's hit stop
    /// and 2 invincible frames; while flinching kinds 0x4B / 0x4C lift it
    /// (`0x60003`). Else the flinch layer `0x9A` / `0x9B` and the leg
    /// counter (below 0 → `0x60000`), the stun meter (the damage within
    /// parameter `0x26` frames reaching `0x25` → `0x60004`; `+0x8C` 0x800
    /// too), the heavy hit by side `0x60001` only for kind 0x56 at level 10
    /// (`0x00B64930`); legless → `0x60005`; then the damage and death.
    /// Armour (`0x00B67A90`): `+0x8C` bit 2 breaks both legs', kind 0x92
    /// all, and under parameter `0x16` hit points each blow breaks its
    /// part's (the body's all three). `+0x8C` 0x20000 → `0x60002` (legless
    /// `0x60006`), `+0x90` 0x4000 → `0x70007` with no damage.
    /// Not ported: the relay, Sam's lock, the `SetFlag` 2 no-damage rule,
    /// the stuns' hit-stop words (4 / 0x78).
    /// `part` = the record's hit part `+0x128` (0 body, 1 right leg, 2 left
    /// leg; `hit_part`).
    ///
    /// The result word: 1; the cut flag (`+0x8C` 0x10000) makes it 0x41
    /// once any armour is broken (`+0xE6C` 0x380000) and Raiden's energy is
    /// usable; `+0x8C` 0x8000 (with armour broken) or kind 0x92 turn 0x40
    /// into 0x20; the lift `0x60003` adds 0x20000; death adds 0x80.
    pub fn on_hit(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, part: usize, energy: bool) -> super::em0010::HitReply {
        let o = self.on_hit_inner(hit, dir, part, energy);
        super::em0010::HitReply { outcome: o, word: if o == super::em0010::HitOutcome::Ignored { None } else { Some(self.word) } }
    }

    fn on_hit_inner(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, part: usize, energy: bool) -> super::em0010::HitOutcome {
        use super::em0010::HitOutcome;
        // `0x00B6FDE0`: once `+0x4E4` is up (set by `0x00B6BE30` at 0 hp
        // and by the bodies of `0x80000` / `0x80003`) the hit goes to `0x00B64880`
        // instead of `0x00B6BE30`: hit stop, 10 frames invincible and the
        // relay to the attacker with word 1, no damage. The picker itself
        // already needs the Gekko's `+0x4C0` bit 0; the attacker is Raiden
        // (`+0x4C0` bit 0x10).
        if (self.hp <= 0 || matches!(self.action, action::DEATH | action::EXPLODE)) && self.action != action::CUT && self.invuln <= 0.0 {
            if !decisions::wire_hit_relay(true, hit.kind, true) {
                return HitOutcome::Ignored;
            }
            if hit.stop > 0 {
                self.hit_stop = f32::from(hit.stop);
            }
            self.invuln = 10.0;
            self.word = 1;
            return HitOutcome::Hit;
        }
        if !self.alive() || self.invuln > 0.0 || self.action & 0xFFFF_0000 == 0xC0000 || matches!(hit.kind, 0 | 1 | 2 | 0x1B0 | 0x147) || hit.f8c & 0x10 != 0 {
            return HitOutcome::Ignored;
        }
        if hit.stop > 0 {
            self.hit_stop = f32::from(hit.stop);
        }
        self.invuln = 2.0;
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir + std::f32::consts::PI - self.yaw);
        let broken = self.armour.iter().any(|&b| b);
        self.word = 1;
        if hit.f8c & 0x1_0000 != 0 && energy && broken {
            self.word = 0x41;
        }
        if hit.f8c & 0x8000 != 0 && broken {
            self.word = (self.word & !0x40) | 0x20;
        }
        let mut damage = hit.damage;
        let staggered = self.action == action::STAGGER;
        if hit.f8c & 2 != 0 {
            // `0x00B6BE30`: `+0x358(0x18F, 0)`, on no controller.
            self.pending_fx.push(CtlFx::new(399, 0));
            self.break_armour(0, false);
            self.break_armour(1, false);
            self.break_armour(2, false);
        }
        if matches!(self.action, action::LEG_FLINCH | action::HIT_HEAVY) {
            if matches!(hit.kind, 0x4B | 0x4C) {
                self.request(action::LIFTED, 0);
                self.word |= 0x2_0000;
            }
        } else {
            if !self.legless() {
                let id = if self.alt & 0x1000 != 0 { 0x9B } else { 0x9A };
                self.alt ^= 0x1000;
                if hit.kind != 0x54 {
                    self.flinch_layer(id);
                }
                self.leg_counter -= damage;
            }
            if self.hp < self.leg_damage_hp {
                self.legs_damaged = true;
                self.break_armour(part, true);
                if part == 0 {
                    self.break_armour(1, false);
                    self.break_armour(2, false);
                }
            }
            if self.leg_counter < 0 && !self.legless() && self.stunned <= 0.0 {
                let p = match part {
                    1 => 3,
                    2 => 4,
                    _ => 5,
                };
                self.request(action::LEG_FLINCH, p);
                self.leg_counter = self.leg_counter_max;
            }
            // `0x00B6BE30`: the stagger meter `+0x1A08` (window `+0x1A04`
            // = `+0x1A00`, limit `+0x1A0C`) runs while `0x00B62B50` says
            // the body is not hidden (`+0xE68` bits 0x10000 / 0x4000000
            // clear). Already staggered it only empties; else at the limit
            // it empties and staggers. Without a new stagger, blow bits
            // 0x800 / 1 (the latter with control effect 0x18E) stagger when
            // not hidden, and 0x20000 stuns.
            let mut checks = !staggered;
            if vt_slots::not_hidden(self.e68) {
                self.stagger_timer = self.stagger_window;
                self.stagger += damage;
                if staggered {
                    self.stagger = 0;
                } else if self.stagger >= self.stagger_max {
                    self.stagger = 0;
                    self.request(action::STAGGER, 0);
                    checks = false;
                }
            } else {
                self.stagger = 0;
            }
            if checks {
                if hit.f8c & 0x800 != 0 && vt_slots::not_hidden(self.e68) {
                    self.request(action::STAGGER, 0);
                }
                if hit.f8c & 1 != 0 && vt_slots::not_hidden(self.e68) {
                    self.pending_fx.push(CtlFx::new(0x18E, 0));
                    self.request(action::STAGGER, 0);
                }
                if hit.f8c & 0x20000 != 0 {
                    self.request(action::STUNNED, 0);
                }
            }
            if hit.kind == 0x56 && hit.level == 10 {
                let a = self.hit_dir.abs();
                let side = if a > 135.0 * DEG {
                    1
                } else if a >= 45.0 * DEG {
                    if self.hit_dir >= 0.0 {
                        4
                    } else {
                        3
                    }
                } else {
                    2
                };
                self.request(action::HIT_HEAVY, side);
            }
        }
        if hit.kind == 0x92 {
            self.word = (self.word & !0x40) | 0x20;
            self.break_armour(0, true);
            self.break_armour(1, true);
            self.break_armour(2, true);
        }
        if hit.f90 & 0x4000 != 0 {
            self.request(action::BREAK_DOWN, 0);
            damage = 0;
        }
        if self.legless() {
            if self.action != action::LEGLESS_STUN {
                self.request(action::LEGLESS_HIT, 0);
            }
            if !staggered && hit.f8c & 0x20000 != 0 {
                self.request(action::LEGLESS_STUN, 0);
            }
        }
        self.hp -= damage;
        if self.hp <= 0 {
            self.hp = 0;
            // `0x00B6BE30`: out of hit points → vt+0x15C (`0x00B62680`:
            // update group 6) before the death request.
            probes::vt15c(&mut self.group);
            // `0x00B62B20(kind, notify)`: kind 4 with the record's `+0x90`
            // bit 0x200, else 0; counted only with `+0x90` bit 0x800.
            self.register_kill(if hit.f90 & 0x200 != 0 { 4 } else { 0 }, hit.f90 & 0x800 != 0);
            let a = if self.legless() { action::LEGLESS_DEATH } else { action::DEATH };
            self.request(a, 0);
            self.word |= 0x80;
            return HitOutcome::Killed;
        }
        HitOutcome::Hit
    }

    /// Parried: the rewrite's parry carries no hit kind, so the reaction is
    /// `parry::parry_reaction` for kind `0xBE` with mode 2 (*inferred*):
    /// over half its hit points the turn `0x40003` with parameter 0x40002
    /// (the queued branch of the turn end), else the knock-back `0x30002`
    /// by side. A perfect parry also stuns it (open to Blade Mode).
    /// Original: 0x00B6B850 (parried)
    pub fn parried(&mut self, perfect: bool) {
        if !self.alive() || self.legless() {
            return;
        }
        if perfect {
            self.stunned = 120.0;
        }
        let o = parry::parry_reaction(0xBE, 2, false, 0, self.hp, self.max_hp, self.action, self.param & 0x8000_0000 != 0);
        self.e68 |= o.e68_or;
        if o.turn_around {
            self.yaw += std::f32::consts::PI;
        }
        if let Some((a, p)) = o.request {
            if o.queue {
                self.queued = Some((a, p));
            }
            self.request(a, p);
        }
    }

    /// Legs were cut off (`right` / `left`, through the upper leg or only
    /// the lower): the new cut state (*inferred* pairing of the exe's states
    /// 7..0xF: one lower 7 / 8, one upper 9 / 10, both lower 0xB, both upper
    /// 0xD, mixed 0xF) and the fall (`0x00B693B0`: `0x90000` the first time,
    /// a legless hit after).
    /// Original: 0x00B693B0 (become a cut piece)
    pub fn cut_leg(&mut self, right: bool, left: bool, upper: bool) {
        if !self.alive() || !(right || left) {
            return;
        }
        self.caution = Caution::Battle;
        let first = self.cut_state == 0;
        let was_upper = matches!(self.cut_state, 9 | 10 | 0xD | 0xE | 0xF);
        self.cut_sides = (self.cut_sides.0 || right, self.cut_sides.1 || left);
        let upper = upper || was_upper;
        self.cut_state = match (self.cut_sides, upper) {
            ((true, false), false) => 7,
            ((false, true), false) => 8,
            ((true, false), true) => 9,
            ((false, true), true) => 10,
            ((true, true), false) => 0xB,
            ((true, true), true) if !first && !was_upper => 0xF,
            _ => 0xD,
        };
        self.jump = None;
        if first {
            self.request(action::LEG_CUT, 0);
        } else {
            self.request(action::LEGLESS_HIT, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn death_unit_by_family_bits() {
        use super::death_unit;
        assert_eq!(death_unit(0), 0x102);
        assert_eq!(death_unit(0x0800_0000), 0x103);
        assert_eq!(death_unit(0x0A00_0000), 0x104);
        assert_eq!(death_unit(0x0B00_0000), 0x105);
    }

    use super::*;

    #[test]
    fn motion_tables() {
        assert_eq!(fall_motion(7), (0xDE, false));
        assert_eq!(fall_motion(8), (0xDE, true));
        assert_eq!(legless_motion(0xF), (0xF2, false));
    }
}
