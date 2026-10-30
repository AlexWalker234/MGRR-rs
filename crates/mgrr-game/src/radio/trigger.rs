//! The phase trigger runner (`<phase>.trg`, `docs/radio.md` "Triggers"):
//! what starts the radio calls, and the sub-phase flow they depend on.
//!
//! * Arming (`0x00C90C40` / `0x00C90F80`): a trigger runs while the current
//!   sub-phase lies in its `[from, to]` window (sub-phases in the order of
//!   `<phase>_sub.bxm`; `@all` = always). Entering the window starts its
//!   condition (vtable 3); leaving it disarms the trigger.
//! * Each frame an armed trigger updates (vtable 4) and checks (vtable 5) its
//!   condition; when it holds, the action runs after `delay` × 60 frames.
//!   A trigger fires once per arming; `repeat` ones re-arm (*inferred* from
//!   the data: the alternating "Get to that limo!" hints).
//! * Conditions (`0x00C980D0`): composites Sequence / And / Or /
//!   DisorderedSequence with per-child negation; leaves Once, True, Time
//!   (frames), Area (`<phase>_psca.bxm` / `_sca.bxm` prims), enemy corps
//!   finished / counted / not set, phase flags, `CodecSeqEnd`, difficulty,
//!   battle. Unknown kinds never hold (logged once).
//! * Actions (`0x00C99A70`): codec start / end / end all, flags on / off,
//!   generic flags, sub-phase changes, arrays; the rest belongs to the
//!   mission flow (subsystem 15) and is only logged.

use super::area::Areas;
use bevy::prelude::*;
use mgrr_formats::mcd::label_hash;
use mgrr_formats::trg::{act, cond, Action, Cond, Trg, Trigger, ALL_SUBPHASES};
use std::collections::{HashMap, HashSet};

/// One enemy corps as the trigger conditions see it (`0x00C18CC0` set,
/// `0x00C18CF0` finished, `0x00C18DD0` all at 0 hit points, `0x00C198F0`
/// count).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CorpsState {
    pub members: usize,
    pub alive: usize,
    /// Members at 0 hit points (dead or dying).
    pub hp0: usize,
}

/// Phase flags (`0x018ABF30`: 1024 bits, MSB first in each word).
#[derive(Resource, Debug, Clone, Default)]
pub struct PhaseFlags {
    bits: HashSet<u32>,
}

impl PhaseFlags {
    pub fn set(&mut self, f: u32) {
        self.bits.insert(f);
    }
    pub fn clear(&mut self, f: u32) {
        self.bits.remove(&f);
    }
    pub fn get(&self, f: u32) -> bool {
        self.bits.contains(&f)
    }
}

/// What the conditions read this frame.
pub struct World<'a> {
    pub player: Option<Vec3>,
    pub corps: &'a HashMap<usize, CorpsState>,
    pub difficulty: u32,
    pub battle: bool,
    pub codec_ended: &'a [u32],
    pub codec_playing: bool,
    /// In-engine events that ended (`cCondRoomEventEnd`, by event id).
    pub events_ended: &'a [u32],
    pub flags: &'a PhaseFlags,
    pub generic: &'a HashSet<u32>,
    pub areas: &'a Areas,
    /// The trigger positions (`<phase>_pos.bxm`, the table `0x00C78580`
    /// reads) on the game camera's screen: in front and inside the viewport
    /// (`0x00C7A320`).
    pub on_screen: &'a dyn Fn(u32) -> Option<bool>,
    /// The battle results display is up (`DAT_01DC1308`).
    pub results_showing: bool,
    /// The phase manager's bit 8: set when the phase starts (`0x00D5E1A0`),
    /// cleared at the first sub-phase change (`0x00D5E5E0`).
    pub phase_jump: bool,
}

/// What a fired trigger asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    CodecStart(String),
    CodecEnd(String),
    CodecEndAll,
    FlagOn(u32),
    FlagOff(u32),
    GenericFlag(u32),
    /// `cActGenericFlag` with id 0xAE: the generic flag cleared.
    GenericFlagOff(u32),
    /// `cActEnemyClearByNumber` (0x12): the corps' members deleted.
    EnemyClear(usize),
    /// `cActCameraAngle` (0x24): the pitch in degrees; `CameraAngleOff`
    /// (0x25) = None.
    CameraAngle(Option<f32>),
    /// `cActObjectivePosSet` (0x75): (objective, shown, value).
    Objective(u32, bool, u32),
    /// `cActSetUIAnimStartNone` (0x80).
    UiAnimStartNone(u32),
    /// `cActGameFlagOn` (0x6C): the raw parameter (a game flag table index).
    GameFlagOn(u32),
    /// `cActResultRecStart` (Some(name)) / `ResultRecEnd` (None).
    ResultRec(Option<String>),
    /// `cActResultSetDisp` (0x4E): (delay seconds, kind).
    ResultSetDisp(f32, u32),
    /// `cActForceBattleFlag` (0x64): 1 forces the battle status, 0 lifts it.
    ForceBattle(u32),
    /// `cActEmMsgDirectByNumber` (0x8E): a message to a corps' enemies
    /// (`0x00C5E350`): (message, corps, group, flag, word). `word` is the
    /// action's `+0xC`, set by its init `0x00C80B80` from the block's
    /// `+0x34` only when the block is 0x38 bytes (else 0).
    EmMsg { message: String, corps: u32, group: u32, flag: u32, word: u32 },
    Subphase(String),
    /// `cActSceneMovie` (`0x00C7FFF0`): scene event, then phase + sub-phase.
    SceneMovie { event: u32, phase: u32, subphase: String },
    /// `cActMoviePlay` (`0x00C7FED0`): scene event (+ optional sub-phase).
    MoviePlay { event: u32, subphase: String },
    /// `cActRoomEvent` (`0x00C7F450` → `0x00C1D810`): an in-engine room
    /// (action 0x3E) / phase (0x5A) event of the `.evn`.
    RoomEvent { id: u32, room: bool },
    /// `TutorialStart` (its parameters) / `TutorialEnd` (`None`): the
    /// combat manual panel (`crate::ui::tutorial`).
    Tutorial(Option<Vec<u32>>),
    /// `EnemyByNumber` (action 0xE): its parameters (word 0 = the corps of
    /// `<phase>_EnemySet.bxm`).
    EnemyByNumber(Vec<u32>),
    /// `BattleAreaOn` / `BattleAreaOff` (0x92 / 0x93): the area's
    /// electromagnetic barrier up / down.
    BattleArea { area: u32, on: bool },
    /// `ScrCollisionOn` / `ScrCollisionOff` (0x8 / 0x9): a room's collision
    /// bodies whose name holds `name` on / off (`[room, name × 16 bytes]`;
    /// pa15 drops `ra04`'s invisible walls `musen_10` / `musen_20` for the
    /// whole RAY fight).
    ScrCollision { room: u32, name: String, on: bool },
    /// `TeleportIndex` (0x17): the player to `<phase>_pos.bxm`'s
    /// `TriggerPos` with this `eId`.
    Teleport(u32),
}

/// Runtime state of a condition (the exe's condition objects).
#[derive(Debug, Clone)]
enum CondRt {
    Leaf { kind: u32, params: Vec<u32>, counter: u32, timer: f32 },
    Composite { kind: u32, children: Vec<(CondRt, bool)>, cursor: usize, latched: Vec<bool>, done: bool },
}

fn cmp(op: u32, a: i64, b: i64) -> bool {
    match op {
        1 => a < b,
        2 => a <= b,
        3 => a == b,
        4 => a > b,
        5 => a >= b,
        _ => false,
    }
}

impl CondRt {
    fn new(c: &Cond) -> CondRt {
        if c.children.is_empty() && !matches!(c.kind, cond::SEQUENCE | cond::AND | cond::OR | cond::DISORDERED_SEQUENCE) {
            CondRt::Leaf { kind: c.kind, params: c.params.clone(), counter: 0, timer: 0.0 }
        } else {
            let n = c.children.len();
            CondRt::Composite { kind: c.kind, children: c.children.iter().map(|(x, not)| (CondRt::new(x), *not)).collect(), cursor: 0, latched: vec![false; n], done: false }
        }
    }

    /// Vtable 3: (re)start.
    fn start(&mut self) {
        match self {
            CondRt::Leaf { kind, params, counter, timer } => {
                *counter = 0;
                *timer = 0.0;
                if *kind == cond::TIME {
                    // `0x00C78D30`: the frames to wait, + 1.
                    *timer = f32::from_bits(params.first().copied().unwrap_or(0)) + 1.0;
                }
            }
            CondRt::Composite { kind, children, cursor, latched, done } => {
                *cursor = 0;
                *done = false;
                latched.fill(false);
                if *kind == cond::SEQUENCE {
                    if let Some((c, _)) = children.first_mut() {
                        c.start();
                    }
                } else {
                    for (c, _) in children {
                        c.start();
                    }
                }
            }
        }
    }

    /// Vtable 4 (update) + 5 (check) in one: whether the condition holds.
    fn eval(&mut self, w: &World, warn: &mut dyn FnMut(u32)) -> bool {
        match self {
            CondRt::Leaf { kind, params, counter, timer } => {
                let p = |i: usize| params.get(i).copied().unwrap_or(0);
                match *kind {
                    cond::ONCE => {
                        // `0x00C79800` / `0x00C79810`: true on the first frame.
                        if *counter < 2 {
                            *counter += 1;
                        }
                        *counter == 1
                    }
                    cond::TRUE => true,
                    cond::TIME => {
                        if *timer > 0.0 {
                            *timer -= 1.0;
                        }
                        *timer <= 0.0
                    }
                    cond::AREA => w.player.is_some_and(|pos| w.areas.contains(p(0) & 0xFFFF, pos)),
                    cond::ENEMY_FINISH_BY_NUMBER | cond::ENEMY_FINISH_HP0_BY_NUMBER => {
                        // `0x00C7A030`: finished, then `delay` seconds more.
                        let c = w.corps.get(&(p(0) as usize)).copied().unwrap_or_default();
                        let done = c.members > 0 && if *kind == cond::ENEMY_FINISH_BY_NUMBER { c.alive == 0 } else { c.hp0 == c.members };
                        if done {
                            *timer += 1.0;
                            *timer >= f32::from_bits(p(1)).max(0.0) * 60.0
                        } else {
                            false
                        }
                    }
                    cond::ENEMY_COUNT_BY_NUMBER => {
                        // `0x00C7A1C0`: [op, count, corps].
                        let c = w.corps.get(&(p(2) as usize)).copied().unwrap_or_default();
                        c.members > 0 && cmp(p(0), c.alive as i64, p(1) as i64)
                    }
                    cond::ENEMY_NOT_SET_BY_NUMBER => w.corps.get(&(p(0) as usize)).is_none_or(|c| c.members == 0),
                    cond::FLAG => w.flags.get(p(0)),
                    cond::NOT_FLAG => !w.flags.get(p(0)),
                    cond::GENERIC_FLAG => w.generic.contains(&p(0)),
                    // `0x00C7A320` / `0x00C7A3F0`: the position projected
                    // (`0x00D9FA80`) with w > 0 and 0 < x < width, 0 < y <
                    // height; false while the position is unknown (`+0x14`).
                    cond::IN_CAMERA => (w.on_screen)(p(0)) == Some(true),
                    cond::OUT_CAMERA => (w.on_screen)(p(0)) == Some(false),
                    // `0x00C797B0` → `0x00D4F160`.
                    cond::PHASE_JUMP => w.phase_jump,
                    cond::RESULT_END => {
                        // `0x00C7CE20`: while the stored flag is 0 it stores
                        // the results display flag (`DAT_01DC1308`) and
                        // fails; once the display was seen up, it holds when
                        // the display is off again.
                        if *counter == 0 {
                            *counter = u32::from(w.results_showing);
                            false
                        } else {
                            !w.results_showing
                        }
                    }
                    cond::CODEC_SEQ_END => w.codec_ended.contains(&label_hash(&mgrr_formats::trg::param_str(params))),
                    cond::IS_ANY_CODEC => w.codec_playing,
                    cond::ROOM_EVENT_END => w.events_ended.contains(&p(0)),
                    cond::IS_DIFFICULTY => cmp(p(0), w.difficulty as i64, p(1) as i64),
                    cond::IS_NOW_BATTLE => w.battle,
                    k => {
                        warn(k);
                        false
                    }
                }
            }
            CondRt::Composite { kind, children, cursor, latched, done } => match *kind {
                cond::AND => {
                    let mut all = true;
                    for (c, not) in children.iter_mut() {
                        all &= c.eval(w, warn) != *not;
                    }
                    all
                }
                cond::OR => {
                    let mut any = false;
                    for (c, not) in children.iter_mut() {
                        any |= c.eval(w, warn) != *not;
                    }
                    any
                }
                cond::DISORDERED_SEQUENCE => {
                    // `0x00C792C0`: each child latches once it held.
                    for (i, (c, not)) in children.iter_mut().enumerate() {
                        if !latched[i] {
                            latched[i] = c.eval(w, warn) != *not;
                        }
                    }
                    latched.iter().all(|&l| l)
                }
                _ => {
                    // Sequence (`0x00C79000`): the current child, then the
                    // next one started at once, until all held in order.
                    if *done {
                        return true;
                    }
                    while *cursor < children.len() {
                        let (c, not) = &mut children[*cursor];
                        if c.eval(w, warn) == *not {
                            return false;
                        }
                        *cursor += 1;
                        if let Some((n, _)) = children.get_mut(*cursor) {
                            n.start();
                        }
                    }
                    *done = true;
                    true
                }
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    Armed,
    Delay(f32),
    Done,
}

struct TriggerRt {
    def: Trigger,
    cond: CondRt,
    state: State,
}

/// The phase's triggers and its sub-phase.
#[derive(Resource)]
pub struct PhaseTriggers {
    pub phase: String,
    /// Sub-phase names in order.
    pub subphases: Vec<String>,
    pub current: usize,
    triggers: Vec<TriggerRt>,
    pub areas: Areas,
    pub generic: HashSet<u32>,
    /// `ObjectivePosSet` (`0x00C80390`): the phase's objective records (`objective.rs`), drawn on
    /// the radar (`ui/radar_icons.rs`).
    pub objectives: super::objective::ObjectiveTable,
    /// `SetUIAnimStartNone` (`0x00CAD360`, UI manager `+0xD60`).
    pub ui_anim_start_none: u32,
    /// The phase manager's "entered by a phase start" bit (`PhaseJump`).
    pub phase_jump: bool,
    /// `ResultRecStart`: the battle record running. DEVIATION: the results
    /// screen is not ported; the record's name is kept.
    pub result_rec: Option<String>,
    warned: HashSet<u32>,
    /// Trigger ids that fired (logs, tests).
    pub fired: Vec<u32>,
    /// Sub-phases entered since the phase scripts last looked (several can
    /// pass in one frame: `Once` triggers chain them).
    pub entered: Vec<String>,
}

impl PhaseTriggers {
    pub fn new(phase: &str, trg: Trg, subphases: Vec<String>, areas: Areas, start: &str) -> PhaseTriggers {
        let triggers = trg.triggers.into_iter().map(|t| TriggerRt { cond: CondRt::new(&t.cond), def: t, state: State::Idle }).collect();
        let current = subphases.iter().position(|s| s == start).unwrap_or(0);
        let mut p = PhaseTriggers { phase: phase.to_string(), subphases, current, triggers, areas, generic: HashSet::new(), objectives: Default::default(), ui_anim_start_none: 0, phase_jump: true, result_rec: None, warned: HashSet::new(), fired: Vec::new(), entered: Vec::new() };
        p.rearm();
        p
    }

    pub fn subphase(&self) -> &str {
        self.subphases.get(self.current).map_or("", String::as_str)
    }

    fn index_of(&self, hash: u32) -> Option<usize> {
        self.subphases.iter().position(|s| label_hash(s) == hash)
    }

    fn in_window(&self, t: &Trigger) -> bool {
        let all = |w: (u32, u32)| w.1 == ALL_SUBPHASES;
        if all(t.from) || all(t.to) {
            return true;
        }
        match (self.index_of(t.from.1), self.index_of(t.to.1)) {
            (Some(a), Some(b)) => a <= self.current && self.current <= b,
            _ => false,
        }
    }

    /// `0x00C95D40`: leave / enter the triggers' windows.
    fn rearm(&mut self) {
        for i in 0..self.triggers.len() {
            let inside = self.in_window(&self.triggers[i].def);
            let t = &mut self.triggers[i];
            match (inside, t.state) {
                (true, State::Idle) => {
                    t.cond.start();
                    t.state = State::Armed;
                }
                (false, State::Armed | State::Delay(_) | State::Done) => t.state = State::Idle,
                _ => {}
            }
        }
    }

    /// `cActSubphase`.
    pub fn set_subphase(&mut self, name: &str) -> bool {
        let Some(i) = self.subphases.iter().position(|s| s == name) else {
            warn!("trigger: unknown sub-phase {name} of {}", self.phase);
            return false;
        };
        if i != self.current {
            info!("sub-phase {} → {name}", self.subphase());
            self.current = i;
            self.phase_jump = false;
            self.entered.push(name.to_string());
            self.rearm();
        }
        true
    }

    /// One 60 Hz frame: the actions of the triggers that fired.
    pub fn tick(&mut self, w: &World) -> Vec<Out> {
        let mut out = Vec::new();
        let mut new_warn = Vec::new();
        for t in &mut self.triggers {
            let fire = match t.state {
                State::Armed => {
                    let mut warn = |k: u32| new_warn.push(k);
                    if t.cond.eval(w, &mut warn) {
                        let frames = t.def.delay * 60.0;
                        if frames > 0.0 {
                            t.state = State::Delay(frames);
                            false
                        } else {
                            true
                        }
                    } else {
                        false
                    }
                }
                State::Delay(f) => {
                    let f = f - 1.0;
                    if f <= 0.0 {
                        true
                    } else {
                        t.state = State::Delay(f);
                        false
                    }
                }
                _ => false,
            };
            if fire {
                self.fired.push(t.def.id);
                action(&t.def.action, &mut out, &mut self.warned);
                if t.def.repeat {
                    t.cond.start();
                    t.state = State::Armed;
                } else {
                    t.state = State::Done;
                }
            }
        }
        for k in new_warn {
            if self.warned.insert(0x1000 | k) {
                debug!("trigger condition {k:#x} ({}) not implemented: never holds", mgrr_formats::trg::condition_name(k));
            }
        }
        out
    }
}

fn action(a: &Action, out: &mut Vec<Out>, warned: &mut HashSet<u32>) {
    match a.kind {
        act::ARRAY => {
            for c in &a.children {
                action(c, out, warned);
            }
        }
        act::CODEC_START | act::CODEC_START_FOR_SKIP => out.push(Out::CodecStart(a.text())),
        act::CODEC_END => out.push(Out::CodecEnd(a.text())),
        act::CODEC_END_ALL => out.push(Out::CodecEndAll),
        act::FLAG_ON => out.push(Out::FlagOn(a.param(0))),
        act::FLAG_OFF => out.push(Out::FlagOff(a.param(0))),
        act::GENERIC_FLAG => out.push(Out::GenericFlag(a.param(0))),
        act::GENERIC_FLAG_OFF => out.push(Out::GenericFlagOff(a.param(0))),
        act::FORCE_BATTLE_FLAG => out.push(Out::ForceBattle(a.param(0))),
        act::EM_MSG_DIRECT_BY_NUMBER => out.push(Out::EmMsg {
            message: mgrr_formats::trg::param_str(a.params.get(0..8).unwrap_or(&[])),
            corps: a.param(8),
            group: a.param(9),
            flag: a.param(10),
            // Original: 0x00C80B80 (init): `+0xC` = block `+0x34` when the
            // block size is 0x38 (12 parameter words).
            word: if a.params.len() == 12 { a.param(11) } else { 0 },
        }),
        act::SUBPHASE => out.push(Out::Subphase(a.text())),
        // Block words: phase, char[32] sub-phase, event (`+0x08` / `+0x0C` / `+0x2C`).
        act::SCENE_MOVIE => out.push(Out::SceneMovie { event: a.param(9), phase: a.param(0), subphase: mgrr_formats::trg::param_str(a.params.get(1..9).unwrap_or(&[])) }),
        act::MOVIE_PLAY => out.push(Out::MoviePlay { event: a.param(0), subphase: mgrr_formats::trg::param_str(a.params.get(1..).unwrap_or(&[])) }),
        act::ROOM_EVENT | act::PHASE_EVENT => out.push(Out::RoomEvent { id: a.param(0), room: a.kind == act::ROOM_EVENT }),
        act::TUTORIAL_START => out.push(Out::Tutorial(Some(a.params.clone()))),
        act::TUTORIAL_END => out.push(Out::Tutorial(None)),
        act::ENEMY_BY_NUMBER => out.push(Out::EnemyByNumber(a.params.clone())),
        act::ENEMY_CLEAR_BY_NUMBER => out.push(Out::EnemyClear(a.param(0) as usize)),
        // No effect in the retail build (see the constants).
        act::COLLISION | act::COLLISION_OFF | act::PATH_WAY_END => {}
        act::CAMERA_ANGLE => out.push(Out::CameraAngle(Some(f32::from_bits(a.param(0))))),
        act::CAMERA_ANGLE_OFF => out.push(Out::CameraAngle(None)),
        act::OBJECTIVE_POS_SET => out.push(Out::Objective(a.param(0), a.param(1) == 1, a.param(2))),
        act::SET_UI_ANIM_START_NONE => out.push(Out::UiAnimStartNone(a.param(0))),
        act::GAME_FLAG_ON => out.push(Out::GameFlagOn(a.param(0))),
        act::RESULT_REC_START => out.push(Out::ResultRec(Some(a.text()))),
        act::RESULT_REC_END => out.push(Out::ResultRec(None)),
        act::RESULT_SET_DISP => out.push(Out::ResultSetDisp(f32::from_bits(a.param(1)), a.param(0))),
        act::TELEPORT_INDEX => out.push(Out::Teleport(a.param(0))),
        act::BATTLE_AREA_ON | act::BATTLE_AREA_OFF => out.push(Out::BattleArea { area: a.param(0), on: a.kind == act::BATTLE_AREA_ON }),
        act::SCR_COLLISION_ON | act::SCR_COLLISION_OFF => out.push(Out::ScrCollision {
            room: a.param(0),
            name: mgrr_formats::trg::param_str(a.params.get(1..5).unwrap_or(&[])),
            on: a.kind == act::SCR_COLLISION_ON,
        }),
        k => {
            if warned.insert(k) {
                info!("trigger action {k:#x} ({}) belongs to the mission flow (subsystem 15): skipped", a.name());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(kind: u32, params: &[u32]) -> Cond {
        Cond { kind, params: params.to_vec(), children: Vec::new() }
    }

    fn trig(id: u32, from: &str, to: &str, delay: f32, cond: Cond, action: Action, repeat: bool) -> Trigger {
        Trigger { id, repeat, from: (0, label_hash(from)), to: (0, label_hash(to)), delay, cond, action }
    }

    fn codec(name: &str) -> Action {
        let mut b = name.as_bytes().to_vec();
        b.resize(16, 0);
        Action { kind: act::CODEC_START, params: b.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect(), children: vec![] }
    }

    fn sub(name: &str) -> Action {
        let mut a = codec(name);
        a.kind = act::SUBPHASE;
        a
    }

    /// pa10's opening: start → btl_01 (Once), "Take out those hostiles!" a
    /// second in; the HINT 8 s after that call ended; a hint after a kill.
    #[test]
    fn pa10_like_flow() {
        let trg = Trg {
            version: 17,
            triggers: vec![
                trig(1, "start", "start", 0.0, leaf(cond::ONCE, &[]), sub("btl_01"), false),
                trig(5, "btl_01", "btl_01", 1.0, leaf(cond::ONCE, &[]), codec("pa10_000"), false),
                trig(7, "btl_01", "btl_01", 8.0, leaf(cond::CODEC_SEQ_END, &codec("pa10_000").params), codec("pa10_HINT_ATK"), false),
                trig(
                    9,
                    "btl_01",
                    "btl_01",
                    1.0,
                    Cond { kind: cond::AND, params: vec![], children: vec![(leaf(cond::ENEMY_COUNT_BY_NUMBER, &[1, 3, 0]), false), (leaf(cond::FLAG, &[0x36]), true)] },
                    codec("pa10_HINT_ITEM"),
                    false,
                ),
            ],
        };
        let subs = ["start", "btl_01", "road"].map(String::from).to_vec();
        let mut p = PhaseTriggers::new("pa10", trg, subs, Areas::default(), "start");
        let mut corps = HashMap::new();
        corps.insert(0, CorpsState { members: 3, alive: 3, hp0: 0 });
        let flags = PhaseFlags::default();
        let generic = HashSet::new();
        let areas = Areas::default();
        let mut ended = Vec::new();
        let mut log = Vec::new();
        for tick in 0..1200 {
            if tick == 300 {
                ended.push(label_hash("pa10_000"));
            }
            if tick == 400 {
                corps.insert(0, CorpsState { members: 3, alive: 2, hp0: 1 });
            }
            let w = World { player: None, corps: &corps, difficulty: 1, battle: false, codec_ended: &ended, codec_playing: false, events_ended: &[], flags: &flags, generic: &generic, areas: &areas, on_screen: &|_| None, results_showing: false, phase_jump: false };
            for o in p.tick(&w) {
                if let Out::Subphase(s) = &o {
                    p.set_subphase(s);
                }
                log.push((tick, o));
            }
        }
        assert_eq!(log[0], (0, Out::Subphase("btl_01".into())));
        assert_eq!(log[1], (61, Out::CodecStart("pa10_000".into())));
        assert_eq!(log[2], (400 + 60, Out::CodecStart("pa10_HINT_ITEM".into())));
        assert_eq!(log[3], (300 + 480, Out::CodecStart("pa10_HINT_ATK".into())));
        assert_eq!(log.len(), 4);
    }
}
