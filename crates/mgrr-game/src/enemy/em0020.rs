//! `Em0020`: Jetstream Sam (`em0020.dat`, object `0x20020`) as R-00's last
//! fight runs him (`pa50:btl_sam`). Same engine scheme as the other
//! enemies: the action at `+0x618`, its step at `+0x61C`; `0x00420B80`
//! requests an action (R-00 rules first, then `FUN_00A8CAF0`); the think
//! dispatcher `0x00438A80` runs before the execute dispatcher `0x00439190`
//! each frame; the update `0x00438910` and the R-00 think `0x004377C0`
//! run first.
//!
//! R-00 (`DAT_018B9174 - 0xA00 < 0x100`) rules, all from the exe:
//!
//! * Hit points are set to 3000 every frame (`0x004377C0`): Sam cannot be
//!   beaten here.
//! * A fight clock `+0x14CC` counts frames (`0x00438910`). Battle parameters
//!   `0x57` / `0x58` (seconds × 60, `0x004357E0`) are when Sam stops
//!   taunting (`0x00418510`, `+0x14BC` / `+0x14C0` after the finish), and
//!   twice `0x57` (`+0x14C4`) is when the finish is due anyway.
//! * The distance band `+0x1108` (`0x0041DD40`): 0 within √10 m, 1 within
//!   √20 m, 2 farther; `+0x10AC` counts the frames spent out of reach.
//! * The finish (`0x00432480` → `0x00422F50`): once Raiden is under half
//!   health or the clock passes `+0x14C4` (`+0x1208`), and Raiden is within
//!   √3.5 m (or the clock passed `+0x14C4`), Sam takes the scripted end
//!   (`0x10006` with `+0x1200` set, `FUN_00C81E40(7)` raises the phase's
//!   event 7 — the ending cutscene, not played here).
//!
//! | Id | Handler | Does (`em0020_animationMap.bxm` unit → motion) |
//! |---|---|---|
//! | `0x10000` | `0x004174A0` / think `0x004215F0` | idle `0x04` `0000`; step 2: sheathe `0x1B` `0001` → idle |
//! | `0x10001` | `0x00421750` / `0x00436300` | taunt `0x09` `0010` → `0x0A` `0011` → `0x0B` `0012` → idle |
//! | `0x10003` | `0x00421A40` / `0x00421A00` | run in `0x19` `0040` until within 9 m → dash `0x3001A` |
//! | `0x10006` | `0x00421C60` / `0x00421B90` | sheathe `0x1B` → one of `0x05`..`0x07` `0080`..`0082` → idle |
//! | `0x10008` | `0x0042EB30` / `0x00435470` | guard stance `0x126` `a610` → counters (`0x0042E9D0`) |
//! | `0x1000A` | `0x00423110` | `0x17` `0048` → wait |
//! | `0x1000B` | `0x00421950` | draw `0x82` `0008` → the queued action (`+0x1088`) |
//! | `0x20000` | `0x00420490` / `0x00437160` | battle wait `0x23` `0200` (loop) |
//! | `0x20001` | `0x00417710` / `0x004374D0` | turn `0x2B` `0234` → `0x26` `0231` → `0x2C` `0235` |
//! | `0x30003`..`0x30006` | `0x00426E20` / `0x00426F10` / `0x00427000` / `0x00427150` | `0x5E` `2000`, `0x5F` `2020`, `0x61` `2040`, `0x62` `2060` |
//! | `0x30007` → `0x30008` → `0x30009` | `0x004272A0` / `0x0041B310` / `0x004274E0` | `0x3D` `3000`, rush `0x3E` `3002` (≤ 3 s, until within 3 m) → `0x3F` `3004` |
//! | `0x3000A` → `0x3000B` / `0x3000D` | `0x00427580` / `0x004276D0` / `0x00427B00` | `0x41` `3010` → `0x42` `3012` → `0x3000C` / `0x44` `3015` |
//! | `0x3000C` | `0x004277E0` | `0x43` `3014` → `0x37` `3016` |
//! | `0x30014` / `0x30016` | `0x00427C30` / `0x00427DC0` | `0x64` `2600`; `0x67` `2610` with a lunge on frames 89..110 |
//! | `0x3001A` | `0x004280D0` | dash at Raiden `0x0D`..`0x0F` `0030`..`0032` → `0x6A` `3300` → `0x6B` `3301` |
//! | `0x30021` | `0x00429D20` | the wall leap: `0x73`..`0x79` `3500`..`3506` (run to the walkway's side, up, leap and dive at Raiden) → `0x20000` |
//! | `0x3001E` / `0x30022` | `0x00428EE0` / `0x0042A6A0` | `0x6E` `2010`; `0x7B` `0060` → `0x10006` |
//! | `0x30027` / `0x30028` / `0x30029` | `0x0042FDD0` / `0x00430030` / `0x00430290` | counters `0x13D` `a644`, `0x13E` `a646`... / `0x144` → `0x145` → `0x149` |
//! | `0x4000D` | `0x004306B0` | flinch `0x14B`..`0x14D` → guard stance |
//! | `0x4000E` → `0x40012` | `0x004307C0` / `0x00430D10` | knocked back `0x151` → `0x152` → `0x153`, recover `0x15E` → guard stance |
//! | `0x40013` | `0x0042C180` | his attack parried: `0xCF` `4720` → wait |
//! | `0x80003` / `0x80006` | `0x0042DF40` / `0x0042E600` | `0xB2` `0041` → wait |
//! | `0x80000` | `0x0042DC20` / `0x0042DB90` | dodge `0xAE` `2520` (flag 4 → again) |
//! | `0x80001` / `0x80002` | `0x0042DCD0` / `0x0042DE10`, thinks `0x00434A80` / `0x00434BD0` | side dodges `0xAF` `2530` / `0xB0` `2540` at 1.5× → picker, or the slash `0x3000F` |
//! | `0x80005` | `0x0042E1C0` | cornered: `0x56` `0250` → `0x57` `0251` (0.2 m a frame sideways) → `0x58` `0252` → wait |
//! | `0x3000F` | `0x00427FF0` | the dodge's slash `0x4A` `3200` → wait |
//! | `0x30015` / `0x30017` | `0x00425270` / `0x004253F0` | grabs out of the thrust / lunge: `0x65` `92b0` / `0x68` `92c0` → wait (Raiden `0xF0` / `0xF1`) |
//! | `0x3002A` | `0x00430500` | grab out of the counter `0x30029`: `0x146` `a648` → `0x147` `a649` → guard stance (Raiden `0xF7`) |

mod finish_grab;
mod helpers41;
mod finish_outcome;
mod walkway;
mod thinks;
mod setup;
mod setup2;
mod events;
mod counters;
mod reactions;
mod qte;
mod battle;
mod ops;
mod fx41;
mod setup3;
mod leap;
mod attacks;
pub(crate) mod battle2;
mod finish2;
mod wallrun;

use super::em0010::{Caution, Rng, TickIn, TickOut};
use crate::player::controller::turn_toward;
use crate::player::motion::{AttackSeq, MotionLib, MotionPlayer, Track};
use crate::player::physics::{self, Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;

/// The object id.
pub const SAM: u32 = 0x20020;

/// `CharacterControl_create(this, 2.0, 0.5, 20, 20, ..)` in `0x0041FF10`.
pub const CAPSULE: CapsuleShape = CapsuleShape { height: 2.0, radius: 0.5 };
/// The wall leap's speed (`+0x12B0`, `0x00418280`).
const LEAP_SPEED: f32 = 2.0;

/// The world gravity × 5 × 0.5 (`+0xF4 *= 0.5` in `0x0041FF10`).
pub const GRAVITY: f32 = physics::WORLD_GRAVITY * 5.0 * 0.5;

/// R-00's fixed hit points (`0x004377C0`).
pub const R00_HP: i32 = 3000;

/// Action ids (`+0x618`).
pub mod action {
    pub const IDLE: u32 = 0x10000;
    pub const TAUNT: u32 = 0x10001;
    pub const RUN_IN: u32 = 0x10003;
    pub const SHEATHE: u32 = 0x10006;
    pub const GUARD: u32 = 0x10008;
    pub const STEP: u32 = 0x1000A;
    pub const DRAW: u32 = 0x1000B;
    pub const WAIT: u32 = 0x20000;
    pub const TURN: u32 = 0x20001;
    pub const SLASH_A: u32 = 0x30003;
    pub const SLASH_B: u32 = 0x30004;
    pub const SLASH_C: u32 = 0x30005;
    pub const SLASH_D: u32 = 0x30006;
    pub const RUSH: u32 = 0x30007;
    pub const RUSH_LOOP: u32 = 0x30008;
    pub const RUSH_END: u32 = 0x30009;
    pub const COMBO: u32 = 0x3000A;
    pub const COMBO_2: u32 = 0x3000B;
    pub const COMBO_3: u32 = 0x3000C;
    pub const COMBO_END: u32 = 0x3000D;
    pub const THRUST: u32 = 0x30014;
    pub const LUNGE: u32 = 0x30016;
    pub const DASH: u32 = 0x3001A;
    pub const SPIN: u32 = 0x3001E;
    pub const TAUNT_SLASH: u32 = 0x30022;
    pub const LEAP: u32 = 0x30021;
    pub const COUNTER_A: u32 = 0x30027;
    pub const COUNTER_B: u32 = 0x30028;
    pub const COUNTER_C: u32 = 0x30029;
    pub const FLINCH: u32 = 0x4000D;
    pub const KNOCKBACK: u32 = 0x4000E;
    pub const RECOVER: u32 = 0x40012;
    pub const PARRIED: u32 = 0x40013;
    pub const HOP: u32 = 0x80003;
    pub const HOP_B: u32 = 0x80006;
    pub const DODGE: u32 = 0x80000;
    pub const DODGE_R: u32 = 0x80001;
    pub const DODGE_L: u32 = 0x80002;
    pub const CORNERED: u32 = 0x80005;
    pub const DODGE_SLASH: u32 = 0x3000F;
    pub const GRAB_THRUST: u32 = 0x30015;
    pub const GRAB_LUNGE: u32 = 0x30017;
    pub const GRAB_COUNTER: u32 = 0x3002A;
    /// The counter throw (`0x004222A0`): Raiden thrown (his `0xED`, `Pl0010_92e0`
    /// from this DAT), `0x5C` `em0020_92e0`, the damage of attack `0x2A` on
    /// flag 56.
    pub const COUNTER_THROW: u32 = 0x30019;
    /// The guard break (`0x40000`); a dodge out of it is `0x80000`.
    pub const GUARD_BROKEN: u32 = 0x40000;
    /// The leap to the walkway (`0x00431D40`; no requester found).
    pub const WALKWAY_LEAP: u32 = 0x10007;
    /// The finish grab (`0x00425630`) and its struggle (`0x0041A2D0`).
    pub const FINISH_GRAB: u32 = 0x200004;
    pub const STRUGGLE: u32 = 0x200005;
    /// The struggle's outcomes (`0x00432D20` / `0x00433120`): Raiden's
    /// press ran the motion out / Sam's hold won.
    pub const RAIDEN_WINS: u32 = 0x200006;
    pub const SAM_WINS: u32 = 0x200007;
}

/// `0x0041D320`'s probe length `+0x11B4` (`0x0163B568`), height above the
/// feet (`0x0163B5E0`) and sphere radius (`0x0163B5E4`).
const PROBE_LEN: f32 = 1.2;
const PROBE_UP: f32 = 1.0;
const PROBE_RADIUS: f32 = 0.5;

const DEG: f32 = std::f32::consts::PI / 180.0;

/// `0x00438910`: `+0x1104` from the yaw to Raiden in degrees.
fn side_of(deg: f32) -> u32 {
    if (-90.0..0.0).contains(&deg) {
        1
    } else if (0.0..=90.0).contains(&deg) {
        0
    } else if deg < -90.0 {
        3
    } else {
        2
    }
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

/// Sam.
pub struct Sam {
    pub lib: MotionLib,
    pub motion: MotionPlayer,
    pub body: Body,
    pub yaw: f32,
    pub action: u32,
    pub step: u32,
    /// The action asked for while drawing (`+0x1088`).
    pub queued: u32,
    /// `+0x920` (`[0x248]`): the action timer; `+0x93C` the wait's 3 s.
    pub timer: f32,
    pub timer2: f32,
    /// `+0x1108`: 0 near, 1 mid, 2 far (`0x0041DD40`).
    pub band: u32,
    /// `+0x10AC`: frames out of reach.
    pub far_time: f32,
    /// `+0x14CC` the fight clock; `+0x14BC` / `+0x14C0` / `+0x14C4` its marks.
    pub clock: f32,
    pub taunt_until: f32,
    pub taunt_until_end: f32,
    pub finish_at: f32,
    /// `+0x1208`: the finish may come; `+0x1200`: it came.
    pub finish_ready: bool,
    pub ending: bool,
    /// `+0x1230`: his attacks that ended on Raiden (hit, guarded, parried).
    pub results: u32,
    /// `+0x10C8` / `+0x10CC` (`[0x432]` / `[0x433]`): damage and hits taken
    /// since the last reaction.
    pub damage_sum: i32,
    pub hits: i32,
    /// The rush's target point (`+0x1120`).
    pub rush_to: Vec3,
    /// The dash (`0x3001A`): from, to, progress.
    pub dash: Option<(Vec3, Vec3, f32)>,
    /// The wall leap (`0x30021`): Raiden's place when it dove, and the
    /// fall per frame (`+0x1280..` / `+0x1284`).
    pub leap: Option<(Vec3, f32)>,
    /// The leap's root-motion scale (`0x00AC80A0`'s first argument).
    pub leap_root: f32,
    /// The lunge's speed (`[0x248]` in `0x30016`).
    pub lunge: f32,
    pub caution: Caution,
    pub hp: i32,
    pub max_hp: i32,
    pub difficulty: u32,
    pub rng: Rng,
    pub params: std::sync::Arc<BattleParams>,
    pub face: Option<Vec3>,
    pub hit_done: Vec<(String, u32, u32)>,
    pub age: u32,
    pub speed: f32,
    pub stunned: f32,
    /// The finish began this tick (the phase's event 7).
    pub finished_event: bool,
    /// Phase flags raised this tick (`FUN_00C81E40`), drained by the radio.
    pub flags: Vec<u32>,
    /// `DAT_01BEA090` bit 0x10: the last duel (`btl_sam_3`, set by `pa50`'s
    /// sub-phase script `0x00D51790`), and its clock `+0x123C`.
    pub duel: bool,
    pub duel_time: f32,
    /// Latched at Sam's first active tick (his startup `0x004357E0`): the
    /// lock-on part (root, reach 100, radius 1, priority 0) and `+0x6EC` = 1
    /// are registered only when `DAT_01BEA090` bit 0x10 is clear then. The
    /// duel's Sam (corps 2, placed by `pa50.trg` #195 after `btl_sam_2_end`
    /// set the flag) therefore has no part and cannot be locked on to *(exe)*;
    /// a Sam started before the flag keeps his part.
    pub lock_part: Option<bool>,
    /// `+0x1220`: the duel's taunt has come.
    pub duel_taunt: bool,
    /// `+0x108C`: how many times in a row the same action was asked for
    /// (`0x00418000`).
    pub repeat: u32,
    /// `+0x10B0`: dodges left before the picker (counted down by the dodge
    /// thinks; R-00's code paths never set it: 0).
    pub dodges_left: i32,
    /// `+0x8D8` (vt +0x220): invincible frames; the hit stop (rate 0.01).
    pub invuln: f32,
    pub hit_stop: f32,
    /// `+0x1104` (`0x00438910`): where Raiden is, by the yaw to him — 0
    /// front-left 0..90°, 1 front-right −90..0°, 2 back-left, 3 back-right.
    pub side: u32,
    /// `0x0041D320`'s four probes (front, back, right, left): blocked.
    pub blocked: [bool; 4],
    /// `+0x10B8`: a blow of his would have been lethal (armed after the
    /// finish, `0x0041EE70`); `+0x121C`: one knocked Raiden back.
    pub lethal_armed: bool,
    pub knocked: bool,
    /// A grab under way (`crate::enemy::sam_grab` drives Raiden's side).
    pub grab: Option<Grab>,
    /// `+0x12B8`: below these hit points a cutting blow starts the finish
    /// grab (`0x0041EC40`: 0 in R-00).
    pub hp_floor: i32,
    /// `+0x68C` (vt +0x1D4 / +0x1D8): Zandatsu-able.
    pub zandatsu: bool,
    /// `+0x894`: the arc's distance per frame (the walkway leap).
    pub vel_up: f32,
    /// The Bezier path `+0x1420` and its parameter `+0x924`.
    pub path: Option<super::bezier_path::BezierPath>,
    pub path_t: f32,
    /// The struggle (`0x200005`): `+0x920` the frame, `+0x924` the
    /// frames spent, `+0x1394` the hold.
    pub struggle: finish_grab::Struggle,
    /// Raiden pressed X this frame (his `+0xCFC` bit 0x40; set by
    /// `enemy::sam_finish`, taken by the struggle's think).
    pub press: bool,
    /// The button prompt the struggle's think asked for this frame
    /// (`0x00CBC8F0`), taken by `enemy::sam_finish`.
    pub prompt: Option<u32>,
    /// `0x00425760`: a press's hit effect (EST `0x88` at Raiden's bone)
    /// was due this frame (not drawn: the bone's place is not carried).
    pub press_effect: bool,
    /// Raiden's hit from the finish (`0x00433120`, parameter `0x2F`),
    /// taken by `enemy::sam_finish`.
    pub raiden_damage: Option<u32>,
}

/// One of Sam's grabs (his hit hook `0x004213B0` on the thrust, lunge and
/// counter): his action and Raiden's (`Pl0000` vtable +0x150 with `0x1E` /
/// `0x1F` / `0x23` → actions `0xF0` / `0xF1` / `0xF7`).
#[derive(Debug, Clone)]
pub struct Grab {
    pub action: u32,
    /// Raiden's motion (`em0020.dat`'s `Pl0010_*`, the map units `0x187` /
    /// `0x188` / `0x146`..`0x147` with `other` = Raiden).
    pub raiden_motions: &'static [&'static str],
    /// Raiden's yaw is Sam's + the motion's root yaw, + π for `0xF0`.
    pub turn: bool,
    /// Raiden's get-up at the end (`0xCE` / `0xCD`).
    pub get_up: u32,
    /// Battle parameter of the damage dealt on Sam's flag 56.
    pub damage_param: u32,
    pub started: bool,
    pub step: usize,
    /// Sam's motion time already searched for the damage windows (−1 =
    /// before his grab motion started).
    pub prev_t: f32,
    /// Sam's motion the search runs on.
    pub track: String,
    /// Where Sam stood and faced when the grab began.
    pub anchor: (Vec3, f32),
}

impl Grab {
    /// `0x30019` with Raiden's `0xED` (`0x00417E00`): his unit `0x185`
    /// placed on Sam by its root (the exe only while its frame is below
    /// 26), at its end the get-up `0xCD` (death `0xDB`).
    pub fn counter_throw() -> Grab {
        Grab { action: action::COUNTER_THROW, raiden_motions: &["Pl0010_92e0"], turn: false, get_up: 0xCD, damage_param: 0x2A, started: false, step: 0, prev_t: -1.0, track: String::new(), anchor: (Vec3::ZERO, 0.0) }
    }

    /// `0x004213B0`: the grab Sam's attack `action` turns into, if any.
    pub fn of(action: u32) -> Option<Grab> {
        let (a, m, turn, up, p): (u32, &'static [&'static str], bool, u32, u32) = match action {
            action::THRUST => (action::GRAB_THRUST, &["Pl0010_92b0"], true, 0xCE, 0x18),
            action::LUNGE => (action::GRAB_LUNGE, &["Pl0010_92c0"], false, 0xCD, 0x18),
            action::COUNTER_C => (action::GRAB_COUNTER, &["Pl0010_a648", "Pl0010_a649"], false, 0xCE, 0x35),
            _ => return None,
        };
        Some(Grab { action: a, raiden_motions: m, turn, get_up: up, damage_param: p, started: false, step: 0, prev_t: -1.0, track: String::new(), anchor: (Vec3::ZERO, 0.0) })
    }
}

impl Sam {
    /// `0x004357E0` for what R-00 uses.
    pub fn new(lib: MotionLib, params: std::sync::Arc<BattleParams>, info: &super::set::SetInfo, seed: u64, difficulty: u32) -> Sam {
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next_u32();
        }
        let sec = |id| super::assets::param_float(&params, id) * 60.0;
        let (a, b) = (sec(0x57), sec(0x58));
        let mut s = Sam {
            lib,
            motion: MotionPlayer::default(),
            body: Body::new(info.trans),
            yaw: info.rotation,
            action: 0,
            step: 0,
            queued: 0,
            timer: 0.0,
            timer2: 0.0,
            band: 0,
            invuln: 0.0,
            hit_stop: 0.0,
            far_time: 0.0,
            clock: 0.0,
            taunt_until: a,
            taunt_until_end: b,
            finish_at: a * 2.0,
            finish_ready: false,
            ending: false,
            results: 0,
            damage_sum: 0,
            hits: 0,
            rush_to: info.trans,
            dash: None,
            leap: None,
            leap_root: 1.0,
            lunge: 0.0,
            caution: Caution::Normal,
            hp: R00_HP,
            max_hp: R00_HP,
            difficulty,
            rng,
            params,
            face: None,
            hit_done: Vec::new(),
            age: 0,
            speed: 1.0,
            stunned: 0.0,
            finished_event: false,
            flags: Vec::new(),
            duel: false,
            duel_time: 0.0,
            lock_part: None,
            duel_taunt: false,
            repeat: 0,
            dodges_left: 0,
            side: 0,
            blocked: [false; 4],
            lethal_armed: false,
            knocked: false,
            grab: None,
            hp_floor: 0,
            zandatsu: false,
            vel_up: 0.0,
            path: None,
            path_t: 0.0,
            struggle: finish_grab::Struggle::default(),
            press: false,
            prompt: None,
            press_effect: false,
            raiden_damage: None,
        };
        s.action = action::IDLE;
        s
    }

    pub fn alive(&self) -> bool {
        true
    }

    pub fn attacking(&self) -> bool {
        self.action & 0xFFFF_0000 == 0x30000
    }

    /// `0x00418510`: the taunting is over.
    fn time_up(&self) -> bool {
        let mark = if self.ending { self.taunt_until_end } else { self.taunt_until };
        self.clock > mark
    }

    /// `0x00420B80` (the R-00 parts) → `FUN_00A8CAF0`.
    pub fn request(&mut self, a: u32) {
        let mut a = a;
        if self.time_up() && a == action::IDLE {
            a = action::WAIT;
        }
        // Out of the idle family into anything else: draw first.
        let cur = self.action;
        if a & 0xFFFF_0000 != 0x60000
            && !self.duel
            && matches!(cur, action::IDLE | action::TAUNT | 0x10002 | action::SHEATHE)
            && a & 0xFFFF_0000 != 0x10000
            && !(cur == action::SHEATHE && self.step == 5)
        {
            self.queued = a;
            a = action::DRAW;
        }
        if a & 0xFFFF_0000 == 0x80000 || a == action::DODGE_SLASH {
            debug!("Sam: {a:#x} (side {}, probes {:?}, repeat {})", self.side, self.blocked, self.repeat);
        }
        // `0x00418000`: the same action again counts up.
        if a == self.action {
            self.repeat += 1;
        } else {
            self.repeat = 0;
        }
        if a == action::WAIT {
            // A fresh wait: 0, 15 or 30 frames before it thinks.
            self.timer = self.rng.int(0, 2) as f32 * 15.0;
        }
        self.action = a;
        self.step = 0;
        self.hit_done.clear();
    }

    /// vtable +0x34C.
    fn set_wait(&mut self) {
        self.request(action::WAIT);
    }

    fn play(&mut self, id: u32, blend: f32) -> bool {
        let Some(u) = self.lib.map.get(id).cloned() else {
            warn!("Em0020 animation map id {id:#x} missing");
            return false;
        };
        let Some(m) = self.lib.motion(&u.motion) else { return false };
        let seq = self.lib.seq(&u.motion);
        let track = Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror };
        self.motion.play(track, blend * 60.0);
        self.speed = 1.0;
        self.hit_done.clear();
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

    /// vtable +0x308 (rate, threshold, max) toward the target.
    fn turn(&mut self, rate: f32, threshold: f32, max: f32) {
        if let Some(p) = self.face {
            let d = p - self.body.pos;
            if d.x * d.x + d.z * d.z > 1e-6 {
                self.yaw = turn_toward(self.yaw, d.x.atan2(d.z), rate, max, threshold);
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
        // Original: 0x004357E0 (Em0020 startup): the lock-on registration.
        self.lock_part.get_or_insert(!self.duel);
        if self.hit_stop > 0.0 {
            self.hit_stop -= dt / 0.01;
        }
        // The invincibility timer `+0x8D8` (vt +0x220, counted down by
        // vt +0x328); the leaps and dodges set it each frame.
        if self.invuln > 0.0 {
            self.invuln -= dt;
        }
        self.finished_event = false;
        if self.stunned > 0.0 {
            self.stunned -= dt;
        }
        let t = input.target;
        if t.present {
            self.face = Some(t.pos);
            if self.caution != Caution::Battle {
                self.caution = Caution::Battle;
            }
        }
        // `0x00438910`: the clock.
        self.clock += dt;
        // `0x004377C0`: R-00 holds the hit points.
        self.hp = R00_HP;
        self.max_hp = R00_HP;
        if self.duel {
            self.duel_time += dt;
        }
        if t.present {
            self.bands(&t, dt);
            self.side = side_of(t.rel_yaw / DEG);
            self.probe(input.world);
            self.finish_check(input);
            self.think(input, &mut out);
        }
        self.execute(input);
        let mut sounds = Vec::new();
        let root = self.motion.step(self.speed * dt, &mut sounds);
        out.sounds.extend(sounds);
        self.yaw = wrap(self.yaw + root.yaw);
        let delta = Quat::from_rotation_y(self.yaw) * root.translation;
        let extra = self.motion_extra(dt);
        if self.action == action::LEAP && (1..=11).contains(&self.step) {
            // The leap moves Sam itself (`+0x50`): root motion, its rise
            // (+0.05 a frame while running up, +0.01 at the top), the dive's
            // fall, kept within the walkway and above its floor.
            let (bound, floor) = self.leap_bounds();
            let rise = match self.step {
                1 | 3 => 0.05 * dt,
                7 | 9 => 0.01,
                10 | 11 => self.leap.map_or(0.0, |(_, fall)| fall * dt),
                _ => 0.0,
            };
            let k = self.leap_root;
            let p = &mut self.body.pos;
            *p += Vec3::new(delta.x * k + extra.x, rise, delta.z * k + extra.z);
            p.x = p.x.clamp(-bound, bound);
            p.y = p.y.max(floor);
            self.body.vel_y = 0.0;
        } else if self.dash.is_none() && !self.walkway_drives() {
            physics::move_shape(input.world, &CAPSULE, &mut self.body, Vec3::new(delta.x + extra.x, 0.0, delta.z + extra.z), dt / 60.0, GRAVITY);
        }
        out
    }

    /// The wall leap's side bound (`+0x1480`: 7.6, 5 after the finish) and
    /// floor (6.8 after the finish, else 1.8): pa50's walkway.
    fn leap_bounds(&self) -> (f32, f32) {
        if self.ending {
            (5.0, 6.8)
        } else {
            (7.6, 1.8)
        }
    }

    /// The root-motion scale near the side (`0x00429D20` → `0x00AC80A0`):
    /// shrinking to stop Sam at the bound; speed `+0x12B0` = 2.
    fn leap_rate(&self) -> Option<f32> {
        let (bound, _) = self.leap_bounds();
        let x = self.body.pos.x;
        let reach = LEAP_SPEED * 0.252;
        (x + reach >= bound || x - reach <= -bound).then_some((bound - x) * 3.968_254)
    }

    /// `0x00429D20` (`0x30021`): to the walkway's +X side (`3500`, `3501`,
    /// slowing near `+0x1480`), up (`3502`, `3503`), then turned at Raiden
    /// (`3504`, yaw to him + π) it dives (`3505` at 2×, falling so it lands
    /// 2 m short of where he stood) and slashes on landing (`3506`).
    /// DEVIATION (*inferred*): the extra pushes of steps 3 / 7 / 9 (vectors
    /// `+0x1270` and `+0x12A0`, not traced) are left out.
    fn leap_step(&mut self, input: &TickIn) {
        let blend = 0.2;
        self.leap_root = 1.0;
        match self.step {
            0 => {
                self.play(0x73, blend);
                self.yaw = std::f32::consts::FRAC_PI_2;
                self.leap = None;
                self.step = 1;
            }
            1 | 3 => {
                // Step 1 scales from its 16th frame on.
                let from = self.step == 3 || self.motion.frame() > 15.0;
                if let Some(r) = self.leap_rate().filter(|_| from) {
                    self.leap_root = r.max(0.0);
                    if self.step == 3 {
                        self.step = 4;
                        return;
                    }
                }
                if self.finished() {
                    if self.step == 1 {
                        self.play(0x74, blend);
                        self.step = 3;
                    } else {
                        self.step = 4;
                    }
                }
            }
            4 => {
                self.play(0x75, blend);
                self.step = 5;
            }
            5 | 7 if self.finished() => {
                self.play(if self.step == 5 { 0x76 } else { 0x77 }, blend);
                self.step = if self.step == 5 { 7 } else { 8 };
                if self.step == 8 {
                    // Turned at Raiden; the fall per frame that lands it
                    // 2 m short of him at 0.252 m a frame × the speed.
                    let to = input.target.pos - self.body.pos;
                    let flat = Vec3::new(to.x, 0.0, to.z);
                    let n = flat.normalize_or_zero();
                    self.yaw = wrap(to.x.atan2(to.z) + std::f32::consts::PI);
                    let short = flat - n * 2.0;
                    let frames = (short.length() / (LEAP_SPEED * 0.252)).max(1.0);
                    self.leap = Some((input.target.pos, -(self.body.pos.y / frames)));
                }
            }
            8 => {}
            9 => {
                self.leap_root = LEAP_SPEED * 0.5;
                if self.finished() {
                    self.play(0x78, blend);
                    self.step = 10;
                }
            }
            10 | 11 => {
                if self.step == 10 {
                    self.leap_root = LEAP_SPEED;
                }
                let near = self.leap.is_some_and(|(to, _)| to.distance(self.body.pos) < 4.0);
                if self.step == 10 && near {
                    self.play(0x79, blend);
                    self.step = 11;
                } else if self.step == 11 && self.finished() {
                    self.leap = None;
                    self.request(action::WAIT);
                }
            }
            _ => {}
        }
        if self.step == 8 && self.finished() {
            self.step = 9;
        }
    }

    /// `0x0041DD40`: the distance band (`+0xA8C` is the distance²).
    fn bands(&mut self, t: &super::em0010::TargetInfo, dt: f32) {
        if t.dist2 <= 10.0 {
            self.band = 0;
            return;
        }
        self.band = if t.dist2 <= 20.0 { 1 } else { 2 };
        self.far_time += dt;
    }

    /// `0x00432480` / `0x0041DA40`: the scripted finish. `+0x1208` comes
    /// with Raiden under half health (`FUN_00B7C970` < max / 2) or the
    /// clock past `+0x14C4`; then the finish starts past `+0x14C4`, or with
    /// Raiden within √3.5 m (*inferred*: the exe also asks Raiden's
    /// `0x004183F0` / `+0xB78` state and his vtable +0x14C(0x1C) — whether he
    /// can take the event — which are taken as true).
    fn finish_check(&mut self, input: &TickIn) {
        if self.ending {
            return;
        }
        if !self.finish_ready && (input.target_life < 0.5 || self.clock > self.finish_at) {
            self.finish_ready = true;
        }
        if !self.finish_ready {
            return;
        }
        let due = self.clock > self.finish_at || input.target.dist2 < 3.5;
        if due {
            // `0x00422F50`.
            self.request(action::SHEATHE);
            self.ending = true;
            self.finished_event = true;
            self.flags.push(7);
            self.clock = 0.0;
            info!("Sam: the R-00 finish (phase event 7; the ending cutscene is not played)");
        }
    }

    /// The think dispatcher `0x00438A80`.
    fn think(&mut self, input: &TickIn, _out: &mut TickOut) {
        let t = input.target;
        let dt = input.time;
        match self.action {
            action::IDLE => self.think_idle(),
            action::TAUNT => {
                // `0x00436300`.
                self.timer += dt;
                if self.duel_taunt {
                    if t.dist2 < 1.5 {
                        self.pick();
                    }
                    return;
                }
                if !self.ending && self.timer > self.rng.int(5, 7) as f32 * 100.0 && self.step == 3 {
                    self.step = 4;
                }
                if self.band != 0 && !self.time_up() {
                    return;
                }
                if self.step == 3 {
                    self.step = 4;
                }
            }
            action::SHEATHE => {
                // `0x00421B90`: near again → fight.
                if self.step > 0 && self.band == 0 && !self.ending {
                    self.request(action::WAIT);
                }
            }
            action::RUN_IN => {
                // `0x00421A00`.
                if self.step > 0 && t.hdist2 <= 81.0 {
                    self.request(action::DASH);
                }
            }
            action::WAIT => self.think_wait(input),
            action::TURN => {
                // `0x004374D0`.
                if self.leave_to_idle() {
                    return;
                }
                if self.band == 0 {
                    self.pick();
                }
                if self.rng.int(0, 3) < 2 {
                    if self.finished() && self.step > 0 {
                        self.pick();
                    }
                } else if self.band == 2 && t.abs_rel_yaw <= 30.0 * DEG {
                    self.set_wait();
                }
            }
            action::GUARD => self.think_guard(input),
            action::RUSH_LOOP => {
                // `0x004273A0`.
                if self.step > 0 {
                    let near_point = (self.body.pos - self.rush_to).length_squared() <= 9.0;
                    let deg = t.rel_yaw / DEG;
                    if near_point || (deg < 15.0 && deg > -15.0 && t.dist2 <= 9.0) || self.timer <= 0.0 {
                        self.request(action::RUSH_END);
                    }
                }
            }
            action::FLINCH => {
                // `0x00430670`: the cancel window (flag 4) near → guard stance.
                if self.flag(4) && self.step != 0 && self.band == 0 {
                    self.request(action::GUARD);
                }
            }
            action::RUSH_END => {
                // `0x00427490`: flag 15 ends it.
                if self.step > 0 && self.flag(15) {
                    self.set_wait();
                }
            }
            action::DODGE_R | action::DODGE_L => self.think_dodge(input),
            action::STRUGGLE => self.think_struggle(input),
            action::DODGE => {
                // `0x0042DB90`: in the cancel window (flag 4) the second
                // dodge in a row, or one far from Raiden, ends in the wait.
                if self.flag(4) && self.step != 0 && (self.repeat == 2 || (self.band == 2 && self.finished())) {
                    self.set_wait();
                }
            }
            _ => {}
        }
    }

    /// `0x00434A80` (right) / `0x00434BD0` (left): in the dodge's cancel
    /// window (flag 4), outside the duel, the picker — or, for one dodge in
    /// five to the right / one in two to the left with Raiden within 2 m,
    /// the slash `0x3000F`.
    fn think_dodge(&mut self, input: &TickIn) {
        if !self.flag(4) || self.step == 0 || self.duel {
            return;
        }
        self.dodges_left -= 1;
        if self.dodges_left > 0 {
            self.set_wait();
            return;
        }
        let slash = if self.action == action::DODGE_R { self.rng.int(0, 4) >= 4 } else { self.rng.int(0, 1) != 0 };
        if slash && input.target.dist2.sqrt() < 2.0 {
            self.request(action::DODGE_SLASH);
            return;
        }
        self.pick();
    }

    /// `0x0041D7E0`: Raiden is attacking with Sam in front of him (within
    /// ±90° of his facing). *Inferred*: the exe asks Raiden for his current
    /// attack (vtable +4 / `0x00DD6D80`, `+0xB78`) and that his action is
    /// not `0x2D`; the port's "Raiden is attacking" stands for both.
    fn under_attack(&self, t: &super::em0010::TargetInfo) -> bool {
        if !t.present || !t.attacking {
            return false;
        }
        let d = self.body.pos - t.pos;
        let a = wrap(d.x.atan2(d.z) - t.yaw);
        (-std::f32::consts::FRAC_PI_2..=std::f32::consts::FRAC_PI_2).contains(&a)
    }

    /// `0x0041D320`: the probes Sam's dodges read (`0x0041BE30`): spheres of
    /// 0.5 m, 1 m above his feet, 1.2 m to the front, back, right and left.
    /// DEVIATION (*inferred* timing): the exe casts one every 5 frames in
    /// turn and reads the last results; the port casts all four each tick.
    fn probe(&mut self, world: &crate::collision::CollisionWorld) {
        let rot = Quat::from_rotation_y(self.yaw);
        let from = self.body.pos + Vec3::Y * PROBE_UP;
        // Local +X is Sam's left (the exe's "Sam View Left" probe is +X).
        let dirs = [Vec3::Z, -Vec3::Z, -Vec3::X, Vec3::X];
        for (b, d) in self.blocked.iter_mut().zip(dirs) {
            *b = world.sweep_sphere_except(from, PROBE_RADIUS, rot * d * PROBE_LEN, crate::collision::CollisionWorld::invisible_wall).is_some();
        }
    }

    /// `0x0041BE30` (R-00): the wall leap `0x30021`, the dodge `want`, or the
    /// one the probes leave room for. In the duel the idle instead (the
    /// exe's `0x80007` there is not ported).
    fn dodge(&mut self, want: u32, camera_yaw: f32) {
        if self.duel {
            self.request(action::IDLE);
            return;
        }
        // The wall leap: one in 7 (16 before the finish) with the camera's
        // `+0x1E4` (its yaw, *inferred*) between −160° and −20°.
        let roll = if self.ending { self.rng.int(0, 6) } else { self.rng.int(0, 15) };
        let cam = camera_yaw / DEG;
        if roll == 0 && (-160.0..=-20.0).contains(&cam) {
            self.request(action::LEAP);
            return;
        }
        let [_front, back, right, left] = self.blocked;
        if self.repeat > 1 && matches!(self.action, action::DODGE_R | action::DODGE_L) {
            self.request(action::HOP);
        }
        let mut a = want;
        if self.blocked.iter().all(|&b| b) {
            a = action::CORNERED;
        }
        a = match a {
            action::DODGE | action::HOP if back => {
                if !right {
                    action::DODGE_R
                } else if !left {
                    action::DODGE_L
                } else {
                    a
                }
            }
            action::DODGE_R if right => {
                if !left {
                    action::DODGE_L
                } else if !back {
                    action::HOP
                } else {
                    a
                }
            }
            action::DODGE_L if left => {
                if !right {
                    action::DODGE_R
                } else if !back {
                    action::HOP
                } else {
                    a
                }
            }
            _ => a,
        };
        self.request(a);
    }

    /// `0x00422950`: out of reach for 5 s and before the time is up, Sam
    /// sheathes again (the idle at step 2).
    fn leave_to_idle(&mut self) -> bool {
        if self.step != 0 && self.band != 0 && !self.ending && self.far_time > 300.0 && !self.time_up() {
            self.request(action::IDLE);
            self.step = 2;
            return true;
        }
        false
    }

    /// `0x004215F0`.
    fn think_idle(&mut self) {
        if self.duel && self.duel_time > 700.0 {
            self.duel_taunt = true;
            self.request(action::TAUNT);
            return;
        }
        if self.band != 0 && self.duel {
            self.request(action::TAUNT);
            return;
        }
        if self.band == 0 && !self.duel {
            // Flag 0x10 clear: straight to the fight.
            self.request(action::WAIT);
            return;
        }
        let r = self.rng.int(0, 3) as f32 * 100.0 + 200.0;
        if r < self.far_time && self.step == 1 && self.finished() {
            match self.rng.int(0, 2) {
                0 | 1 => {
                    self.request(action::TAUNT);
                    return;
                }
                _ => {
                    self.request(action::SHEATHE);
                    self.step = 2;
                    return;
                }
            }
        }
        if self.ending && self.far_time > self.rng.int(0, 3) as f32 * 100.0 + 100.0 {
            self.request(action::WAIT);
        }
    }

    /// The battle wait's think `0x00437160`.
    fn think_wait(&mut self, input: &TickIn) {
        if self.step == 0 {
            return;
        }
        if self.duel {
            self.request(action::IDLE);
        }
        let t = input.target;
        let dt = input.time;
        self.timer2 -= dt;
        if self.timer2 <= 0.0 && !self.time_up() && self.leave_to_idle() {
            return;
        }
        let deg = t.rel_yaw / DEG;
        if !(deg < 40.0 && deg > -40.0) {
            self.request(action::TURN);
        }
        if deg < 40.0 && deg > -40.0 && self.timer <= 0.0 {
            match self.band {
                0 => self.pick(),
                1 => {
                    if self.rng.int(0, 5) < 4 {
                        self.pick();
                    }
                }
                _ => {
                    if self.rng.int(0, 3) <= 2 {
                        self.pick();
                    }
                }
            }
        }
        // Raiden swings at him from in front: a dodge away from the side
        // Raiden is on (it replaces this frame's request, if any).
        if self.band == 0 && self.under_attack(&t) {
            match self.action {
                action::DODGE_R | action::DODGE_L => {
                    // `DAT_01B7B914 & 0xC0` clear (*inferred* in R-00):
                    // `0x0042D970(0x80003)`, the hop.
                    self.request(action::HOP);
                }
                action::GUARD_BROKEN => self.dodge(action::DODGE, input.camera_yaw),
                _ => self.dodge(if matches!(self.side, 0 | 2) { action::DODGE_R } else { action::DODGE_L }, input.camera_yaw),
            }
        }
        self.timer -= dt;
    }

    /// The guard stance's think `0x00435470` (turning, then the counters).
    fn think_guard(&mut self, input: &TickIn) {
        let t = input.target;
        let deg = t.rel_yaw / DEG;
        if !(deg < 90.0 && deg > -90.0) {
            self.request(action::TURN);
        }
        if deg < 90.0 && deg > -90.0 && self.timer <= 0.0 {
            match self.band {
                0 => self.counter(),
                1 => {
                    if self.rng.int(0, 5) < 4 {
                        self.counter();
                    }
                }
                _ => {
                    if self.rng.int(0, 3) <= 2 {
                        self.counter();
                    }
                }
            }
        }
        self.timer -= input.time;
    }

    /// `0x0042E9D0`: the counters from the guard stance.
    fn counter(&mut self) {
        let r = self.rng.int(0, 1);
        if self.band == 0 {
            if self.results < 3 {
                if r == 0 {
                    self.request(action::COUNTER_A);
                    return;
                }
            } else {
                match self.rng.int(0, 3) {
                    2 => return self.request(action::HOP_B),
                    3 => return self.request(action::STEP),
                    _ => {}
                }
            }
        } else {
            match self.rng.int(0, 1) {
                0 => return self.request(action::COUNTER_C),
                _ => return self.request(action::GUARD),
            }
        }
        self.request(action::COUNTER_B);
    }

    /// The attack picker `0x004334E0` with the R-00 rules (flag 0x10 clear).
    fn pick(&mut self) {
        // Debug aid: `MGRR_SAM_PICK=0x30014` makes every pick that attack.
        if let Some(a) = std::env::var("MGRR_SAM_PICK").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()) {
            return self.request(a);
        }
        if self.duel {
            // `0x00426760`.
            if self.duel_time <= 700.0 {
                return self.request(action::TAUNT_SLASH);
            }
            match self.rng.int(0, 5) {
                0 => self.request(action::SLASH_C),
                2 => self.request(action::SLASH_D),
                3 => self.request(action::SLASH_A),
                4 => self.request(action::SLASH_B),
                5 => self.request(action::SPIN),
                _ => {}
            }
            return;
        }
        if !self.time_up() {
            if !self.ending && self.finish_ready {
                return self.pick_finish_soon();
            }
            if !self.ending && self.band != 0 {
                if self.action != action::WAIT {
                    self.request(action::WAIT);
                }
                return;
            }
        }
        // Own hit points ≥ half (always, at a fixed 3000) → 0; the finish → 2.
        let low = self.ending;
        let u = self.rng.int(0, 10);
        match self.band {
            0 => {
                if self.results > 2 {
                    match self.rng.int(0, 2) {
                        0 => self.request(action::THRUST),
                        1 => self.request(action::LUNGE),
                        _ => self.request(action::HOP),
                    }
                    return;
                }
                let a = if !low {
                    match u {
                        0 => action::SLASH_A,
                        1 => action::SLASH_B,
                        2..=4 => action::SLASH_C,
                        5..=7 => action::SLASH_D,
                        _ => action::RUSH,
                    }
                } else {
                    match u {
                        0 | 1 => action::SLASH_A,
                        2 | 3 => action::SLASH_B,
                        4..=6 => action::SLASH_C,
                        7..=9 => action::SLASH_D,
                        _ => action::RUSH,
                    }
                };
                self.request(a);
            }
            1 => {
                let a = if !low {
                    match u {
                        0 | 1 => action::THRUST,
                        2 | 3 => action::LUNGE,
                        4..=6 => action::RUN_IN,
                        7 | 8 => action::RUSH,
                        _ => action::COMBO,
                    }
                } else {
                    match u {
                        0 => action::THRUST,
                        1 => action::LUNGE,
                        2..=4 => action::RUN_IN,
                        5 | 6 => action::RUSH,
                        7..=9 => action::DASH,
                        _ => action::COMBO,
                    }
                };
                self.request(a);
            }
            _ => {
                if !self.ending {
                    self.request(if u > 4 { action::DASH } else { action::RUSH });
                    return;
                }
                self.request(match u {
                    0..=4 => action::COMBO,
                    5..=7 => action::DASH,
                    _ => action::RUSH,
                });
            }
        }
    }

    /// `0x00426830`: the attacks while the finish waits for its moment.
    fn pick_finish_soon(&mut self) {
        let a = match self.rng.int(0, 10) {
            0 | 1 => action::SLASH_A,
            2 | 3 => action::SLASH_B,
            4..=6 => action::SLASH_C,
            _ => action::SLASH_D,
        };
        let r = self.rng.int(0, 2);
        if self.far_time > 700.0 && r != 0 {
            if self.band == 0 {
                return self.request(action::SPIN);
            }
            return self.request(action::RUSH);
        }
        self.request(a);
    }

    /// The motions' extra movement (the lunge of `0x30016`).
    fn motion_extra(&mut self, dt: f32) -> Vec3 {
        if self.action == action::LUNGE && self.step == 1 {
            let f = self.motion.cur.as_ref().map_or(0.0, |t| t.frame);
            if (89.0..111.0).contains(&f) {
                let v = self.lunge * dt;
                self.lunge *= 0.95;
                return Quat::from_rotation_y(self.yaw) * Vec3::Z * v;
            }
        }
        Vec3::ZERO
    }

    /// One play-then-wait attack: play `id` at step 0, track the target
    /// while motion flag 0 is on, `next` at the end.
    fn one(&mut self, id: u32, rate: f32, next: u32) {
        if self.step == 0 {
            self.play(id, 0.2);
            self.step = 1;
        } else if self.finished() {
            self.request(next);
            return;
        }
        if self.flag(0) {
            self.turn(rate, 1.745e-4, 5.0 * DEG);
        }
    }

    /// The execute dispatcher `0x00439190`.
    /// The handlers' invincibility (vt +0x220 `+0x8D8`, frames): the step
    /// `0x1000A` (`0x00423110`) 2 every frame and 10 on its first, the
    /// grabs (`0x00425270` / `0x004253F0`) 2 every frame, the dash
    /// `0x3001A` (`0x004280D0`) 10 when its units `0xD` and `0xE` start,
    /// the wall leap `0x30021` (`0x00429D20`) 2 every frame until its
    /// landing unit `0x79`.
    fn invincibility(&mut self) {
        let v = match (self.action, self.step) {
            (action::STEP, 0) | (action::DASH, 0) => 10.0,
            (action::STEP, _) | (action::GRAB_THRUST | action::GRAB_LUNGE, _) => 2.0,
            // The exe's steps below 0xD: until the landing unit `0x79`
            // starts (ours: step 11).
            (action::LEAP, s) if s < 11 => 2.0,
            _ => return,
        };
        self.invuln = self.invuln.max(v);
    }

    fn execute(&mut self, input: &TickIn) {
        self.invincibility();
        let dt = input.time;
        match self.action {
            action::IDLE => match self.step {
                0 => {
                    self.play(0x04, 0.2);
                    self.step = 1;
                }
                2 => {
                    self.play(0x1B, 0.2);
                    self.step = 3;
                }
                3 if self.finished() => {
                    self.play(0x04, 0.2);
                    self.step = 1;
                }
                _ => {}
            },
            action::TAUNT => {
                match self.step {
                    0 => {
                        self.play(0x09, 0.2);
                        self.timer = 0.0;
                        self.step = 1;
                    }
                    1 if self.finished() => self.step = 2,
                    2 => {
                        self.play(0x0A, 0.2);
                        self.step = 3;
                    }
                    4 if self.finished() || self.motion.cur.as_ref().is_some_and(|t| t.loops > 0) => self.step = 5,
                    5 => {
                        self.play(0x0B, 0.2);
                        self.step = 6;
                    }
                    6 if self.finished() => self.request(action::IDLE),
                    _ => {}
                }
                self.turn(0.8, 1.745e-4, 20.0 * DEG);
            }
            action::RUN_IN => {
                if self.step == 0 {
                    if input.target.hdist2 > 400.0 {
                        self.play(0x19, 0.2);
                        self.step = 1;
                    } else {
                        self.request(action::COMBO_3);
                        return;
                    }
                }
                self.turn(0.8, 1.745e-4, 20.0 * DEG);
            }
            action::SHEATHE => match self.step {
                0 => {
                    self.play(0x1B, 0.2);
                    self.step = 1;
                }
                1 if self.finished() => self.step = 2,
                2 => {
                    let id = match self.rng.int(0, 2) {
                        0 => 0x05,
                        1 => 0x06,
                        _ => 0x07,
                    };
                    self.play(id, 0.2);
                    self.step = 3;
                }
                3 if self.finished() => {
                    if self.band != 0 || self.ending {
                        self.request(action::IDLE);
                    }
                }
                _ => {}
            },
            action::GUARD => {
                if self.step == 0 {
                    self.play(0x126, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    self.play(0x126, 0.2);
                }
            }
            action::STEP => self.one(0x17, 0.1, action::WAIT),
            action::DRAW => {
                if self.step == 0 {
                    self.play(0x82, 1.0 / 30.0);
                    self.step = 1;
                } else if self.finished() || self.flag(4) {
                    let q = self.queued;
                    self.action = q;
                    self.step = 0;
                }
            }
            action::WAIT => {
                if self.step == 0 {
                    self.play(0x23, 0.2);
                    self.timer2 = 180.0;
                    self.step = 1;
                }
            }
            action::TURN => match self.step {
                0 => {
                    self.play(0x2B, 0.2);
                    self.step = 1;
                }
                1 if self.finished() => {
                    self.play(0x26, 0.0);
                    self.step = 3;
                }
                3 => {
                    self.turn(0.1, 1.745e-4, 5.0 * DEG);
                    if input.target.abs_rel_yaw < 10.0 * DEG {
                        self.play(0x2C, 0.0);
                        self.step = 5;
                    }
                }
                5 if self.finished() => self.set_wait(),
                _ => {}
            },
            action::SLASH_A => self.one(0x5E, 0.4, action::WAIT),
            action::SLASH_B => self.one(0x5F, 0.4, action::WAIT),
            action::SLASH_C => self.one(0x61, 0.4, action::WAIT),
            action::SLASH_D => self.one(0x62, 0.4, action::WAIT),
            action::RUSH => self.one(0x3D, 0.5, action::RUSH_LOOP),
            action::RUSH_LOOP => {
                if self.step == 0 {
                    self.rush_to = input.target.pos;
                    self.play(0x3E, 1.0 / 60.0);
                    self.timer = 180.0;
                    self.step = 1;
                }
                self.timer -= dt;
                self.face = Some(self.rush_to);
                self.turn(0.8, 1.745e-4, 5.0 * DEG);
            }
            action::RUSH_END => {
                if self.step == 0 {
                    self.play(0x3F, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::COMBO => {
                if self.step == 0 {
                    self.play(0x41, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    let n = match self.rng.int(0, 4) {
                        0 | 1 => action::COMBO_2,
                        _ if self.band != 2 => action::COMBO_END,
                        _ => action::COMBO_2,
                    };
                    self.request(n);
                }
            }
            action::COMBO_2 => self.one(0x42, 0.4, action::COMBO_3),
            action::COMBO_3 => match self.step {
                0 => {
                    self.play(0x43, 0.2);
                    self.step = 1;
                }
                1 if self.finished() => {
                    self.play(0x37, 0.2);
                    self.step = 4;
                }
                4 if self.finished() => self.set_wait(),
                _ => {}
            },
            action::COMBO_END => self.one(0x44, 0.4, action::WAIT),
            action::THRUST => self.one(0x64, 0.1, action::WAIT),
            action::LUNGE => {
                if self.step == 0 {
                    self.results = 0;
                    self.lunge = 0.2;
                }
                self.one(0x67, 0.8, action::WAIT);
            }
            action::DASH => self.dash(input),
            action::SPIN => self.one(0x6E, 0.4, action::WAIT),
            action::TAUNT_SLASH => self.one(0x7B, 0.4, action::SHEATHE),
            action::LEAP => self.leap_step(input),
            action::COUNTER_A => self.one(0x13D, 0.4, action::GUARD),
            action::COUNTER_B => self.one(0x13E, 0.4, action::GUARD),
            action::COUNTER_C => match self.step {
                0 => {
                    self.play(0x144, 0.2);
                    self.step = 1;
                }
                1 if self.finished() => {
                    self.play(0x145, 0.2);
                    self.step = 3;
                }
                3 if self.finished() => {
                    self.play(0x149, 0.2);
                    self.step = 5;
                }
                5 if self.finished() => self.request(action::GUARD),
                _ => {}
            },
            action::FLINCH => {
                if self.step == 0 {
                    let id = match self.rng.int(0, 2) {
                        0 => 0x14B,
                        1 => 0x14C,
                        _ => 0x14D,
                    };
                    self.play(id, 1.0 / 30.0);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::GUARD);
                }
            }
            action::KNOCKBACK => match self.step {
                0 => {
                    self.play(0x151, 1.0 / 30.0);
                    self.step = 1;
                }
                1 if self.finished() => {
                    self.play(0x152, 1.0 / 30.0);
                    self.step = 3;
                }
                3 if self.finished() || self.body.grounded => {
                    self.play(0x153, 1.0 / 30.0);
                    self.step = 5;
                }
                5 if self.finished() => self.request(action::RECOVER),
                _ => {}
            },
            action::RECOVER => {
                if self.step == 0 {
                    self.play(0x15E, 8.0 / 60.0);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::GUARD);
                }
            }
            action::PARRIED => {
                if self.step == 0 {
                    self.play(0xCF, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::HOP | action::HOP_B => {
                if self.step == 0 {
                    self.play(0xB2, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::DODGE_R | action::DODGE_L => {
                // `0x0042DCD0` / `0x0042DE10`: the dodge at 1.5×; in the
                // move window (flag 0) he keeps facing Raiden (the right one
                // only the first time in a row).
                if self.step == 0 {
                    self.play(if self.action == action::DODGE_R { 0xAF } else { 0xB0 }, 0.2);
                    self.step = 1;
                } else {
                    self.speed = 1.5;
                    if self.finished() {
                        self.set_wait();
                    }
                }
                if (self.action == action::DODGE_L || self.repeat < 1) && self.flag(0) {
                    self.turn(0.4, 1.745e-4, 20.0 * DEG);
                }
            }
            action::DODGE => {
                // `0x0042DC20`: after the action timer, `0xAE` at 1.5×; flag
                // 4 asks for another.
                if self.step == 0 {
                    if self.timer > 0.0 {
                        self.timer -= dt;
                    } else {
                        self.play(0xAE, 0.2);
                        self.step = 1;
                    }
                } else {
                    self.speed = 1.5;
                    if self.flag(4) {
                        self.request(action::DODGE);
                    }
                }
            }
            action::CORNERED => match self.step {
                // `0x0042E1C0`.
                0 => {
                    self.play(0x56, 0.2);
                    self.step = 1;
                }
                1 => {
                    if self.finished() {
                        self.step = 2;
                    }
                    self.timer = 60.0;
                }
                2 => {
                    self.play(0x57, 0.2);
                    self.step = 3;
                }
                3 => {
                    // Facing Raiden, 0.2 m a frame along his local +X.
                    if let Some(p) = self.face {
                        let d = p - self.body.pos;
                        self.yaw = d.x.atan2(d.z);
                    }
                    let side = Quat::from_rotation_y(self.yaw) * Vec3::X * 0.2 * dt;
                    physics::move_shape(input.world, &CAPSULE, &mut self.body, side, dt / 60.0, 0.0);
                    if self.finished() {
                        self.step = 4;
                    }
                }
                4 => {
                    self.play(0x58, 0.2);
                    self.step = 5;
                }
                _ => {
                    if self.finished() {
                        self.set_wait();
                    }
                }
            },
            action::GRAB_THRUST | action::GRAB_LUNGE => {
                // `0x00425270` / `0x004253F0`.
                if self.step == 0 {
                    self.play(if self.action == action::GRAB_THRUST { 0x65 } else { 0x68 }, 0.0);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
            }
            action::COUNTER_THROW => {
                // `0x004222A0`: in R-00 faced 0 or π by where he stands
                // (`+0x58` z: before the finish −62, after 0), unit `0x5C`;
                // at its end the battle wait (the guard stance with `+0x1370`,
                // which R-00 never sets).
                if self.step == 0 {
                    let z = self.body.pos.z;
                    let pi = std::f32::consts::PI;
                    if !self.ending {
                        self.yaw = if z > -62.0 { 0.0 } else { pi };
                    } else if z > 0.0 {
                        self.yaw = 0.0;
                    } else if z < 0.0 {
                        self.yaw = pi;
                    }
                    self.play(0x5C, 2.0 / 60.0);
                    self.step = 1;
                } else if self.finished() {
                    self.request(action::WAIT);
                }
            }
            action::GRAB_COUNTER => match self.step {
                // `0x00430500`.
                0 => {
                    self.play(0x146, 0.0);
                    self.step = 1;
                }
                1 if self.finished() => {
                    self.play(0x147, 0.0);
                    self.step = 2;
                }
                2 if self.finished() => self.request(action::GUARD),
                _ => {}
            },
            action::DODGE_SLASH => {
                // `0x00427FF0`.
                if self.step == 0 {
                    self.play(0x4A, 0.2);
                    self.step = 1;
                } else if self.finished() {
                    self.set_wait();
                }
                self.turn(0.1, 1.745e-4, 5.0 * DEG);
            }
            action::WALKWAY_LEAP => self.walkway_leap(input),
            action::FINISH_GRAB => self.finish_grab(),
            action::STRUGGLE => self.struggle(input),
            action::RAIDEN_WINS => self.finish_outcome(true),
            action::SAM_WINS => self.finish_outcome(false),
            _ => self.set_wait(),
        }
    }

    /// `0x004280D0`: the dash along a curve to Raiden (*inferred* as a
    /// straight line; the exe builds a spline `0x00422440` and its speed
    /// `0x00418220` from the distance), ending in the slash `0x6A`/`0x6B`.
    fn dash(&mut self, input: &TickIn) {
        let dt = input.time;
        let to = input.target.pos;
        match self.step {
            0 => {
                self.play(0x0D, 0.2);
                self.yaw = {
                    let d = to - self.body.pos;
                    d.x.atan2(d.z)
                };
                self.step = 1;
            }
            1 if self.finished() => {
                self.play(0x0E, 0.2);
                self.invuln = self.invuln.max(10.0);
                let from = self.body.pos;
                let d = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
                let stop = (d.length() - 1.5).max(0.0);
                let end = from + d.normalize_or_zero() * stop;
                self.dash = Some((from, end, 0.0));
                self.step = 3;
            }
            3 | 5 => {
                if let Some((from, end, p)) = self.dash.as_mut() {
                    let len = (*end - *from).length().max(0.1);
                    // 0.5 m a frame (*inferred* speed).
                    *p = (*p + 0.5 * dt / len).min(1.0);
                    let pos = from.lerp(*end, *p);
                    self.body.pos.x = pos.x;
                    self.body.pos.z = pos.z;
                    let p = *p;
                    if self.step == 3 && (self.finished() || p > 0.5) {
                        self.play(0x0F, 0.2);
                        self.step = 5;
                    } else if self.step == 5 && p >= 1.0 {
                        self.dash = None;
                        self.play(0x6A, 0.2);
                        self.step = 7;
                    }
                } else {
                    self.step = 7;
                }
                self.turn(0.8, 1.745e-4, 20.0 * DEG);
            }
            7 if self.finished() => {
                self.play(0x6B, 0.2);
                self.step = 9;
            }
            9 if self.finished() => self.set_wait(),
            _ => {}
        }
    }

    /// The time rate: 0.01 during a hit stop.
    pub fn time_scale(&self) -> f32 {
        if self.hit_stop > 0.0 {
            0.01
        } else {
            1.0
        }
    }

    /// One of Raiden's blows with his hit record (`0x00434F00`, R-00's
    /// damage records): kinds 0 / 1 / 2 / 0x1B0 / 0x147 skipped; nothing
    /// while invincible (`0x00A8EF10`) or under motion flag 9; the record's
    /// hit stop and 2 invincible frames; the knock-back `0x4000E` (turned
    /// to Raiden at 0.97) only for `+0x90` bit 0x2000000 — `+0x90` 0x8000
    /// and kinds 0x55 / 0x57 count as heavy and end the reaction instead;
    /// the rest as `take_hit` (`heavy` = false). Not ported: the finish's
    /// grab `0x200004` (hit points below `+0x12B8`: R-00 holds 3000) and the
    /// counter grabs `0x30019` (`0x10000F` steps 2..3, kinds 0x4A..0x4D
    /// above Easy; Raiden's message 0x1B not ported).
    ///
    /// The counter throw (`0x30019`): above Easy, outside his counter
    /// `0x30029` and his reactions (`+0x6B8`, set by the `0x4000x`
    /// handlers), Raiden's kinds 0x4A..0x4D (`+0x2C` attacks 0x56 / 0x58 /
    /// 0x59 / 0x64) make Raiden take message 0x1B (his action `0xED`) and
    /// Sam throw him; no damage, nothing relayed. The result word is 1 after
    /// any other blow.
    pub fn on_hit(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32) -> super::em0010::HitReply {
        let o = self.on_hit_inner(hit, dir);
        let word = match o {
            super::em0010::HitOutcome::Ignored => None,
            _ if self.grab.as_ref().is_some_and(|g| g.action == action::COUNTER_THROW && !g.started) => None,
            _ if self.action == action::FINISH_GRAB && self.step == 0 => None,
            _ => Some(1),
        };
        super::em0010::HitReply { outcome: o, word }
    }

    fn on_hit_inner(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32) -> super::em0010::HitOutcome {
        use super::em0010::HitOutcome;
        if matches!(hit.kind, 0 | 1 | 2 | 0x1B0 | 0x147) || self.invuln > 0.0 || self.flag(9) {
            return HitOutcome::Ignored;
        }
        if hit.stop > 0 {
            self.hit_stop = f32::from(hit.stop);
        }
        self.invuln = 2.0;
        if self.finish_grab_due(hit) {
            // Raiden is told `0x21`; `+0xDC0` = 1.
            self.request(action::FINISH_GRAB);
            return HitOutcome::Blocked;
        }
        let in_reaction = self.action & 0xFFFF_0000 == 0x40000;
        if self.difficulty > 0 && self.action != action::COUNTER_C && !in_reaction && matches!(hit.kind, 0x4A..=0x4D) && self.grab.is_none() {
            self.grab = Some(Grab::counter_throw());
            self.request(action::COUNTER_THROW);
            info!("Sam: counter throw (kind {:#x})", hit.kind);
            return HitOutcome::Blocked;
        }
        let heavy = hit.f90 & 0x8000 != 0 || matches!(hit.kind, 0x55 | 0x57);
        if hit.f90 & 0x200_0000 != 0 && !heavy {
            self.caution = Caution::Battle;
            if self.ending {
                return HitOutcome::Hit;
            }
            self.damage_sum += hit.damage;
            self.hits += 1;
            let threshold = super::assets::param_hp(&self.params, 0x60, self.difficulty);
            let gated = hit.kind != 0x4F && (self.flag(0x10) || (self.flag(0x37) && hit.kind != 0x2F));
            if self.hits > threshold && !gated {
                self.request(action::KNOCKBACK);
                // Faced toward Raiden (`vt+0x308(0.97, ..)`).
                let to = wrap(dir + std::f32::consts::PI - self.yaw);
                self.yaw = wrap(self.yaw + to * 0.97);
            }
            return HitOutcome::Hit;
        }
        if heavy {
            // Counted, no reaction.
            self.caution = Caution::Battle;
            self.damage_sum += hit.damage;
            self.hits += 1;
            return HitOutcome::Hit;
        }
        self.take_hit(hit.damage, false);
        HitOutcome::Hit
    }

    /// Raiden's hit, as the damage records `0x00434F00` take it: no damage
    /// (R-00 holds 3000), a flinch once the hits pass battle parameter
    /// `0x60` (`0x0041BB20`, the higher-health column), a knockback for a
    /// heavy blow, and at 75..150 accumulated damage a chance to strike
    /// back (the picker), at 150 a sure one when near.
    pub fn take_hit(&mut self, damage: i32, heavy: bool) {
        self.caution = Caution::Battle;
        if self.ending {
            return;
        }
        self.damage_sum += damage;
        self.hits += 1;
        let threshold = super::assets::param_hp(&self.params, 0x60, self.difficulty);
        if self.hits <= threshold {
            return;
        }
        if heavy {
            self.request(action::KNOCKBACK);
            self.hits = 0;
            self.damage_sum = 0;
            return;
        }
        if self.damage_sum >= 150 {
            if self.band == 0 {
                self.hits = 0;
                self.damage_sum = 0;
                self.pick();
                return;
            }
        } else if self.damage_sum > 74 {
            match self.rng.int(0, 2) {
                0 => {
                    if self.band == 0 {
                        self.request(action::GUARD);
                    }
                }
                1 => {
                    self.hits = 0;
                    self.damage_sum = 0;
                    self.pick();
                    return;
                }
                _ => {}
            }
        }
        // `0x0041BB80`: he flinches in the battle wait when his hits taken
        // reach 0..2 (`+0x10CC` against a fresh random), never in the duel.
        // (*Inferred*: its `+0x10E4` / `+0x10B4` overrides stay off.)
        if self.duel {
            return;
        }
        if self.action == action::WAIT && self.hits >= self.rng.int(0, 2) {
            self.request(action::FLINCH);
            self.hits = 0;
            self.damage_sum = 0;
        }
    }

    /// `0x0041DB20`, from `pa50`'s script at `btl_sam_2_start` and the duel:
    /// the finish is over (`+0x1200`), the clock restarts.
    pub fn start_after_finish(&mut self) {
        self.ending = true;
        self.finish_ready = true;
        self.clock = 0.0;
    }

    /// `0x0041DBB0`, polled by `pa50`'s step `0x00D47A60` in `btl_sam_2`
    /// (then `0x00D47AA0` raises phase flag 0xE: Sam's victory, ev0040):
    /// Raiden within √3.5 m after one of Sam's blows knocked him back
    /// (`+0x121C`) — with the blow armed (`+0x10B8`; *inferred*: Raiden's
    /// vtable +0x1FC taken as true), Raiden attacking (`+0xB78`) or Sam in
    /// an attack (`0x004183F0`) — or twice battle parameter `0x58` seconds
    /// after the finish.
    pub fn second_fight_over(&self, dist2: f32, raiden_attacking: bool) -> bool {
        let near = dist2 < 3.5 && self.knocked && (self.lethal_armed || raiden_attacking || (self.attacking() && self.motion.cur.as_ref().is_some_and(|t| t.frame > 0.0)));
        near || (self.ending && self.clock > self.taunt_until_end * 2.0)
    }

    /// `0x004213B0`: his thrust / lunge / counter landed on Raiden: the grab.
    /// Returns true when it became one (the hit does no damage of its own).
    pub fn try_grab(&mut self) -> bool {
        let Some(g) = Grab::of(self.action) else { return false };
        let a = g.action;
        self.grab = Some(g);
        self.request(a);
        info!("Sam: grab {a:#x}");
        true
    }

    /// His attack parried (`0x00422E80` with result 4): the recoil `0x40013`.
    pub fn parried(&mut self, perfect: bool) {
        if perfect {
            self.stunned = 60.0;
        }
        self.results += 1;
        self.request(action::PARRIED);
    }
}
