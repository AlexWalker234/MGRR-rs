//! Radio dialogue (`docs/radio.md`): the phase's trigger list starts radio
//! sequences, the codec manager plays them (voice + subtitle + face window),
//! the radio bus ducks the music.
//!
//! ```text
//! <phase>.trg ──► PhaseTriggers ──CodecStart──► CodecManager ──► voice event (plffff.bnk, RADIO_MAIN bus → ducks BGM / SE)
//!   conditions: sub-phase, areas,    (Codec_<phase>.rad)  ├─► subtitle (cCkMsgDisp core0006, ckmsg_<phase>)
//!   corps, flags (RAY), codec ends                        └─► face window (hud0016) + face model (face.rs)
//! ```
//!
//! Frame order: `collect_flags` (after the enemies / combat), `run_triggers`,
//! `run_codec` in `GameSet::Objects`; the window animates in `GameSet::Ui`
//! (`radio_window`). The radio runs in play mode (`--no-radio` turns it off;
//! `--codec-at seconds:name` starts sequences by hand).

pub mod area;
pub mod codec;
pub mod face;
pub mod objective;
pub mod trigger;

use crate::audio::{GameAudio, SoundQueue};
use crate::cli::Cli;
use crate::enemy::brain::Brain;
use crate::enemy::Enemy;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::ui::UiState;
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use codec::{CodecHost, CodecManager};
use mgrr_formats::dat::Dat;
use mgrr_formats::rad::Rad;
use mgrr_formats::trg::Trg;
use mgrr_ui::radio::WindowState;
use std::collections::HashMap;
use std::sync::Arc;
use trigger::{CorpsState, Out, PhaseFlags, PhaseTriggers};

/// The radio voices' bank (`Debug/sound/pl/plffff.txt`: `core_vo`, every
/// radio line of the game).
pub const VOICE_BANK: &str = "pl/plffff_us.dat";
/// Wwise game object the radio voices are posted on (2D: no position).
pub const RADIO_OBJECT: mgrr_audio::GameObject = 2;

/// Record kinds whose display posts `bgm_Codec_enter` / `_exit`
/// (`0x00985920`: the forced codec windows).
fn ducks_bgm(kind: u32) -> bool {
    matches!(kind, 0x14..=0x16 | 0x3C..=0x3E | 0x1E..=0x20 | 0x46..=0x48)
}

/// The radio of the running phase.
#[derive(Resource)]
pub struct Radio {
    pub codec: CodecManager,
    pub triggers: Option<PhaseTriggers>,
    /// `--codec-at` (seconds, sequence).
    pub scripted: Vec<(f32, String)>,
    next_scripted: usize,
    /// Sub-phases asked for by other systems (the boss flow).
    pub requests: Vec<String>,
    /// The face model's character and motion (`face.rs`).
    pub face_character: Option<u32>,
    pub face_motion: u32,
    /// Lines posted (tick, line) for logs and capture notes.
    pub log: Vec<(u64, String)>,
    /// Last boss stage seen (sub-phase hooks).
    boss_stage: crate::boss::Stage,
    arm_run: bool,
    /// Corps members seen running (a member removed later — cut to pieces,
    /// vanished — counts as finished).
    members: HashMap<Entity, usize>,
    /// Codec sequences started by other systems this tick (cutscenes'
    /// control commands, `crate::cutscene`).
    pub calls: Vec<String>,
    /// `<phase>_pos.bxm` `TriggerPos` (eId → position, yaw `eW`), the
    /// targets of `TeleportIndex`.
    pub positions: Vec<(u32, Vec3, f32)>,
    /// A teleport the triggers asked for this tick (`apply_teleport`).
    pub teleport: Option<(Vec3, f32)>,
    /// `BattleRegionManagerImplement`'s units (`+4`: area, seconds left):
    /// switched-off areas whose barrier bodies still stand (game seconds
    /// when they drop).
    pub battle_off: Vec<(u32, f32)>,
}

impl Radio {
    /// Asks the trigger runner to move to a sub-phase (the boss flow's
    /// stubbed cutscenes and beats; `cActSubphase` does the same).
    pub fn request_subphase(&mut self, name: &str) {
        self.requests.push(name.to_string());
    }
}

pub struct RadioPlugin;

impl Plugin for RadioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PhaseFlags>().init_resource::<CameraBlock>()
            .add_systems(
                FixedUpdate,
                (collect_flags, run_triggers, apply_teleport, pa50_script, run_codec)
                    .chain()
                    .after(crate::combat::resolve)
                    .after(crate::boss::boss_tick)
                    .in_set(GameSet::Objects)
                    .run_if(in_state(AppState::InGame))
                    .run_if(resource_exists::<Radio>),
            )
            .add_systems(FixedUpdate, radio_window.in_set(GameSet::Ui).after(crate::ui::update_hud).run_if(in_state(AppState::InGame)))
            .add_plugins(face::FacePlugin)
            .add_systems(OnExit(AppState::InGame), |mut commands: Commands, mut flags: ResMut<PhaseFlags>| {
                commands.remove_resource::<Radio>();
                *flags = PhaseFlags::default();
            });
    }
}

/// Loads the phase's radio data (`pha/<phase>.dat`: `.trg`, areas;
/// `ckmsg/ckmsg_<phase>_us.dat`: `Codec_<phase>.rad`) and the voice bank.
pub fn load(world: &mut World, vfs: &GameVfs, desc: &mgrr_stage::StageDesc, cli: &Cli) -> Result<()> {
    let Some(phase) = desc.phase.clone() else { return Ok(()) };
    if cli.no_radio || !cli.play_mode() {
        return Ok(());
    }
    let ck = vfs.read(&format!("ckmsg/ckmsg_{phase}_us.dat")).with_context(|| format!("ckmsg of {phase}"))?;
    let ck = Dat::parse(&ck)?;
    let rad = match ck.get(&format!("Codec_{phase}.rad")) {
        Some(b) => Some(Arc::new(Rad::parse(b)?)),
        None => None,
    };
    let path = format!("ph{}/{phase}.dat", &phase[1..2]);
    let bytes = vfs.read(&path)?;
    let dat = Dat::parse(&bytes)?;
    let triggers = match dat.get(&format!("{phase}.trg")) {
        Some(b) => {
            let mut trg = Trg::parse(b)?;
            // `<phase>.tgs`: a second, small list in the same format (pa10:
            // clear flag 0 at the start).
            if let Some(t) = dat.get(&format!("{phase}.tgs")).and_then(|b| Trg::parse(b).ok()) {
                trg.triggers.extend(t.triggers);
            }
            let mut areas = area::Areas::default();
            for f in [format!("{phase}_psca.bxm"), format!("{phase}_sca.bxm")] {
                if let Some(b) = dat.get(&f) {
                    match areas.add_bxm(b) {
                        Ok(n) => debug!("{f}: {n} area prims"),
                        Err(e) => warn!("{f}: {e:#}"),
                    }
                }
            }
            let start = desc.subphase.clone().unwrap_or_else(|| "start".into());
            info!("radio: {} triggers, {} areas, {} sequences in {phase} (sub-phase {start})", trg.triggers.len(), areas.prims.len(), rad.as_ref().map_or(0, |r| r.records.len()));
            let mut t = PhaseTriggers::new(&phase, trg, desc.subphases.clone(), areas, &start);
            // `<phase>_ObjectivePos.bxm` (`0x00C2D9B0` at the stage start): the radar's objectives.
            if let Some(b) = dat.get(&format!("{phase}_ObjectivePos.bxm")) {
                match objective::ObjectiveTable::parse(b) {
                    Ok(o) => t.objectives = o,
                    Err(e) => warn!("{phase}_ObjectivePos.bxm: {e:#}"),
                }
            }
            Some(t)
        }
        None => None,
    };
    // `<phase>_pos.bxm`: the trigger positions (`TeleportIndex`).
    let mut positions = Vec::new();
    if let Some(b) = dat.get(&format!("{phase}_pos.bxm")) {
        if let Ok(bxm) = mgrr_formats::bxm::Bxm::parse(b) {
            if let Some(list) = bxm.root.find("TriggerPos") {
                for n in list.children_named("TriggerPos") {
                    let f = |k: &str| n.child_text(k).and_then(|t| t.trim().parse::<f32>().ok()).unwrap_or(0.0);
                    let id = n.child_text("eId").and_then(|t| t.trim().parse::<u32>().ok()).unwrap_or(0);
                    positions.push((id, Vec3::new(f("eX"), f("eY"), f("eZ")), f("eW")));
                }
            }
        }
    }
    let scripted = cli
        .codec_at
        .iter()
        .filter_map(|s| {
            let (t, n) = s.split_once(':')?;
            Some((t.trim().parse().ok()?, n.trim().to_string()))
        })
        .collect();
    if let Some(audio) = world.get_resource::<GameAudio>() {
        audio.load_banks(vfs, &[VOICE_BANK.to_string()]);
    }
    world.insert_resource(Radio {
        codec: CodecManager::new(rad),
        triggers,
        scripted,
        next_scripted: 0,
        requests: Vec::new(),
        face_character: None,
        face_motion: 0x100,
        log: Vec::new(),
        boss_stage: crate::boss::Stage::Off,
        arm_run: false,
        members: HashMap::new(),
        calls: Vec::new(),
        positions,
        teleport: None,
        battle_off: Vec::new(),
    });
    Ok(())
}

/// Phase flags from the game objects (RAY's hints), and the boss flow's
/// sub-phases (its stubbed cutscenes stand for `btl_ray_ev` / the roof).
fn collect_flags(mut radio: ResMut<Radio>, mut flags: ResMut<PhaseFlags>, mut brains: Query<&mut Brain>, battle: Option<Res<crate::boss::BossBattle>>) {
    use crate::boss::Stage;
    for mut b in &mut brains {
        if let Brain::Sam(s) = &mut *b {
            for f in s.flags.drain(..) {
                info!("phase flag {f:#x} (Sam)");
                flags.set(f);
            }
        }
        if let Some(r) = b.ray_mut() {
            for f in r.flags.drain(..) {
                if !flags.get(f) {
                    debug!("phase flag {f:#x} (RAY)");
                }
                flags.set(f);
            }
            // `Em0200_placePartner` step 0xE (`RUNSLASH`): Raiden runs up the arm.
            if r.action == crate::enemy::ray::action::QTE && r.motion.name().to_ascii_lowercase().ends_with("9067") && !radio.arm_run {
                radio.arm_run = true;
                flags.set(crate::enemy::ray::flag::ARM_RUN);
            }
        }
    }
    let Some(battle) = battle else { return };
    if battle.stage != radio.boss_stage {
        let sub = match battle.stage {
            // The cutscene after the arm cut (`btl_ray_ev`: "Horosho!").
            Stage::ToRoof => Some("btl_ray_ev"),
            // Reached through the trigger list when the city ran
            // (`btl_ray02_1_start` → `btl_ray02_0` → `btl_ray02_1`); only a
            // jump (`--boss-start`, `--no-movies`) asks for it.
            Stage::Roof if !radio.triggers.as_ref().is_some_and(|t| t.subphase().starts_with("btl_ray02")) => Some("btl_ray02_1"),
            _ => None,
        };
        radio.boss_stage = battle.stage;
        if let Some(s) = sub {
            radio.request_subphase(s);
        }
    }
}

/// The trigger manager's camera block (`+0x650`): flag 1 the pitch `+0x04`
/// (frames left `+0x08`), flag 2 the distance `+0x2C` (frames `+0x34`),
/// flag 4 the focus: pitch `+0x20`, point `+0x10`, angle gate `+0x24`
/// (frames `+0x28`). A request with 0 frames left stays until replaced.
/// R-00's phases only use `CameraAngle` / `CameraAngleOff` (flag 1); the
/// distance and focus are set by the acts `CameraDistance` (0x1F) and
/// `CameraFocus` (0x23, `0x00C887A0` → `0x00C783E0`), which no R-00 trigger
/// file uses, so they stay `None` here.
#[derive(Resource, Default, Debug)]
pub struct CameraBlock {
    pub pitch: Option<f32>,
    pub counter: u32,
    pub dist: Option<f32>,
    pub dist_counter: u32,
    pub focus: Option<CameraFocus>,
    pub focus_counter: u32,
}

/// The focus request of the camera block (flag 4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraFocus {
    pub pitch: f32,
    pub point: bevy::math::Vec3,
    pub gate: f32,
}

/// One frame's slot-2 requests of the camera block, in the exe's call order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraBlockFrame {
    /// `0x00DA9760(2, +0x04)`.
    pub pitch: Option<f32>,
    /// `0x00DA9790(2, +0x2C)`.
    pub dist: Option<f32>,
    /// `0x00DA9760(2, +0x20)` then `0x00DA9660(2, +0x10, +0x24)`.
    pub focus: Option<CameraFocus>,
}

/// One request's frame: issued, then its frames left count down; at 0
/// after the count the flag clears.
fn block_request<T: Copy>(slot: &mut Option<T>, counter: &mut u32) -> Option<T> {
    let v = (*slot)?;
    if *counter > 0 {
        *counter -= 1;
        if *counter < 1 {
            *slot = None;
        }
    }
    Some(v)
}

impl CameraBlock {
    /// Original: 0x00C775F0: this frame's requests (flag 1, flag 2, flag 4),
    /// each counting down after its Off act.
    pub fn frame(&mut self) -> CameraBlockFrame {
        CameraBlockFrame {
            pitch: block_request(&mut self.pitch, &mut self.counter),
            dist: block_request(&mut self.dist, &mut self.dist_counter),
            focus: block_request(&mut self.focus, &mut self.focus_counter),
        }
    }
}

/// The trigger runner's frame.
#[allow(clippy::too_many_arguments)]
fn run_triggers(
    mut radio: ResMut<Radio>,
    mut flags: ResMut<PhaseFlags>,
    (clock, cli, status, presence): (Res<GameClock>, Res<Cli>, Res<crate::player::PlayerStatus>, Res<crate::enemy::EnemyPresence>),
    enemies: Query<(Entity, &Enemy, &Brain)>,
    mut audio: Option<ResMut<GameAudio>>,
    mut ui: ResMut<UiState>,
    mut scene: ResMut<crate::movie::SceneCalls>,
    (mut corps_req, mut em_msgs): (ResMut<crate::enemy::CorpsRequests>, ResMut<crate::enemy::EnemyMessages>),
    mut world: Option<ResMut<crate::collision::CollisionWorld>>,
    cutscenes: Option<Res<crate::cutscene::Cutscenes>>,
    cam: Query<(&Camera, &GlobalTransform), With<crate::camera::GameCamera>>,
    mut results: ResMut<crate::results::BattleResults>,
    mut cam_block: ResMut<CameraBlock>,
) {
    let radio = &mut *radio;
    // Corps as the conditions see them: members of requested (running)
    // waves; one that was removed since (cut into pieces) is finished.
    for (e, en, _) in &enemies {
        if en.info.corps != usize::MAX && en.active {
            radio.members.insert(e, en.info.corps);
        }
    }
    let mut corps: HashMap<usize, CorpsState> = HashMap::new();
    for (&e, &c) in &radio.members {
        let s = corps.entry(c).or_default();
        s.members += 1;
        let (alive, hp) = enemies.get(e).map_or((false, 0), |(_, _, br)| (br.alive(), br.hp()));
        if alive {
            s.alive += 1;
        }
        if !alive || hp <= 0 {
            s.hp0 += 1;
        }
    }
    let mut outs = Vec::new();
    if let Some(t) = radio.triggers.as_mut() {
        for r in std::mem::take(&mut radio.requests) {
            t.set_subphase(&r);
        }
        let generic = t.generic.clone();
        let areas = std::mem::take(&mut t.areas);
        let w = trigger::World {
            player: status.active.then_some(status.position),
            corps: &corps,
            difficulty: cli.difficulty_index(),
            battle: presence.0.is_some_and(|e| e.combat.is_some()),
            codec_ended: &radio.codec.ended,
            events_ended: cutscenes.as_ref().map_or(&[][..], |c| &c.finished[..]),
            codec_playing: radio.codec.is_playing(),
            flags: &flags,
            generic: &generic,
            areas: &areas,
            results_showing: results.showing,
            phase_jump: t.phase_jump,
            on_screen: &|id| {
                let p = radio.positions.iter().find(|p| p.0 == id)?.1;
                let (c, t) = cam.iter().next()?;
                let size = c.logical_viewport_size()?;
                Some(c.world_to_viewport(t, p).is_ok_and(|v| v.x > 0.0 && v.x < size.x && v.y > 0.0 && v.y < size.y))
            },
        };
        outs = t.tick(&w);
        t.areas = areas;
    }
    // `--codec-at`, and the cutscenes' calls.
    let now = clock.seconds();
    for name in std::mem::take(&mut radio.calls) {
        outs.push(Out::CodecStart(name));
    }
    while let Some((at, name)) = radio.scripted.get(radio.next_scripted).filter(|s| s.0 <= now + 1e-4).cloned() {
        let _ = at;
        outs.push(Out::CodecStart(name));
        radio.next_scripted += 1;
    }
    let mut tutorial = Vec::new();
    let mut forced = Vec::new();
    let mut host = Host { audio: audio.as_deref(), ui: &mut ui, face: (&mut radio.face_character, &mut radio.face_motion), tick: clock.tick, log: &mut radio.log };
    for o in outs {
        match o {
            Out::Tutorial(t) => tutorial.push(t),
            Out::EnemyByNumber(p) => corps_req.0.push(p.first().copied().unwrap_or(0) as usize),
            Out::Objective(id, on, value) => {
                info!("radio {:.2}s: objective {id} {} ({value})", now, if on { "shown" } else { "hidden" });
                if let Some(t) = radio.triggers.as_mut() {
                    if !t.objectives.apply(id, on, value) {
                        warn!("objective {id}: not in the table (0x00C80390)");
                    }
                }
            }
            Out::UiAnimStartNone(v) => {
                if let Some(t) = radio.triggers.as_mut() {
                    t.ui_anim_start_none = v;
                }
            }
            Out::GameFlagOn(v) => {
                // DEVIATION: the game flag table (`0x018AB9AC`) is not read;
                // only pa50's last fight sets one.
                info!("radio {:.2}s: game flag on {v:#x}", now);
            }
            Out::ResultRec(name) => {
                info!("radio {:.2}s: result record {name:?}", now);
                results.requests.push(match &name {
                    Some(n) => crate::results::ResultRequest::Start(n.clone()),
                    None => crate::results::ResultRequest::End,
                });
                if let Some(t) = radio.triggers.as_mut() {
                    t.result_rec = name;
                }
            }
            Out::CameraAngle(a) => match a {
                // `0x00C7F050` / `0x00C7F090`.
                Some(deg) => {
                    cam_block.pitch = Some(deg.to_radians());
                    cam_block.counter = 0;
                }
                None => cam_block.counter = 120,
            },
            Out::ResultSetDisp(delay, kind) => {
                info!("radio {:.2}s: result display", now);
                results.requests.push(crate::results::ResultRequest::Display(delay, kind));
            }
            Out::EnemyClear(c) => {
                // `0x00CA0B50` resets the corps record: its members are no
                // longer counted (`EnemyNotSetByNumber` holds again).
                info!("radio {:.2}s: enemy clear corps {c}", now);
                radio.members.retain(|_, k| *k != c);
                corps_req.1.push(c);
            }
            Out::Teleport(i) => match radio.positions.iter().find(|p| p.0 == i) {
                Some(&(_, pos, yaw)) => {
                    info!("teleport {i}: player to {pos:?}");
                    radio.teleport = Some((pos, yaw));
                }
                None => warn!("teleport {i}: no TriggerPos"),
            },
            Out::ScrCollision { room, name, on } => {
                // The room's bodies by name (`RigidBodyCollision` vtable
                // `+0xE0` = `0x008ED540`: a substring of the body name; on =
                // the body's own layer, off = layer 0x1F).
                let room_tag = format!("r{room:03x}");
                let n = world.as_mut().map_or(0, |w| w.set_bodies(|b| b.name.contains(name.as_str()) && b.source.contains(&format!("/{room_tag}_")), on));
                info!("collision {room_tag} {name} {}: {n} bodies", if on { "on" } else { "off" });
            }
            // `cActBattleAreaOn` / `Off` (`0x00C80C40` / `0x00C80C80`) →
            // the battle region manager (`DAT_01B34B00`, vt +4 / +8): on
            // (`0x00401DE0`) switches the room bodies named `_BA%03d` /
            // `_ba%03d` on at once; off (`0x00401EB0`) queues the area for
            // 1.2 s (`DAT_0163B568`), then its update (`0x00401980`) drops
            // them. Not ported: the effect requests `0x5F` + 5 × area (on)
            // and `0x60` + 5 × area (off; their pack was not traced).
            Out::BattleArea { area, on } => {
                if on {
                    radio.battle_off.retain(|u| u.0 != area);
                    let n = world.as_mut().map_or(0, |w| w.set_bodies(|b| crate::collision::CollisionWorld::battle_area(b, area), true));
                    info!("battle area {area} on: {n} barrier bodies");
                } else {
                    radio.battle_off.push((area, now + 1.2));
                    info!("battle area {area} off in 1.2 s");
                }
            }
            Out::CodecStart(name) => {
                if radio.codec.start(&name, &mut host) {
                    info!("radio {:.2}s: start {name}", now);
                } else {
                    warn!("radio: no sequence {name}");
                }
            }
            Out::CodecEnd(name) => radio.codec.end(&name, &mut host),
            Out::CodecEndAll => radio.codec.end_all(&mut host),
            Out::FlagOn(f) => flags.set(f),
            Out::FlagOff(f) => flags.clear(f),
            Out::GenericFlag(f) => {
                if let Some(t) = radio.triggers.as_mut() {
                    t.generic.insert(f);
                }
            }
            Out::GenericFlagOff(f) => {
                if let Some(t) = radio.triggers.as_mut() {
                    t.generic.remove(&f);
                }
            }
            Out::ForceBattle(p) => forced.push(p),
            Out::EmMsg { message, corps, group, flag } => {
                // `0x00C88350` → the enemy manager's queue `0x00C5E350`;
                // `flag` is the target's third word (the member, `SetNo`).
                match crate::enemy::message_id(&message) {
                    Some(id) => {
                        info!("enemy message {message} ({id:#x}) to corps {corps} group {group} member {flag}");
                        // The record's last word (the trigger's `+0xC`) is not
                        // carried by the port's action: 0.
                        em_msgs.0.send(None, crate::enemy::msg_queue::Target::direct(corps as i32, group as i32, flag as i32), crate::enemy::msg_queue::Message::at(id as u32, Vec3::ZERO, 0));
                    }
                    None => warn!("enemy message {message}: unknown name"),
                }
            }
            Out::Subphase(s) => {
                if let Some(t) = radio.triggers.as_mut() {
                    let before = t.subphase().to_string();
                    if t.set_subphase(&s) && before != s {
                        // The sub-phase switch (`0x00D5E5E0`) posts
                        // `bgm_psub_p<phase>_<sub>`; a sub-phase started
                        // as a phase start (`0x00D5E1A0`) posts
                        // `bgm_pstart_p<phase>_<sub>`. DEVIATION
                        // (*inferred*): which of the two the exe takes is
                        // not traced; the banks hold only one per
                        // sub-phase, so the one they hold is posted (after
                        // RAY's intro `btl_ray01_movie` → `btl_ray01`:
                        // `bgm_pstart_pa15_btl_ray01`, the fight's Verse).
                        if let (Some(a), Some(n)) = (audio.as_ref(), mgrr_audio::bgm::phase_number(&t.phase)) {
                            let mut e = a.lock();
                            let psub = format!("bgm_psub_p{n:03x}_{s}");
                            let name = if e.post_event_name(&psub, 0) {
                                psub
                            } else {
                                let pstart = format!("bgm_pstart_p{n:03x}_{s}");
                                let id = e.names.resolve(&pstart);
                                e.preload_music(id);
                                if e.post_event_name(&pstart, 0) {
                                    pstart
                                } else {
                                    format!("{psub} / {pstart} (not in banks)")
                                }
                            };
                            info!("radio {:.2}s: {name}", now);
                        }
                    }
                }
            }
            // Scene events (`crate::movie`): movies and in-engine cutscenes.
            Out::SceneMovie { event, phase, subphase } => scene.0.push(crate::movie::SceneCall::Movie { event, phase: Some(phase), subphase }),
            Out::MoviePlay { event, subphase } => scene.0.push(crate::movie::SceneCall::Movie { event, phase: None, subphase }),
            Out::RoomEvent { id, room } => scene.0.push(crate::movie::SceneCall::Event { id, room }),
        }
    }
    // `0x00401980`: the switched-off areas' bodies drop when their time is up.
    let due: Vec<u32> = radio.battle_off.iter().filter(|u| u.1 <= now).map(|u| u.0).collect();
    if !due.is_empty() {
        radio.battle_off.retain(|u| u.1 > now);
        for area in due {
            let n = world.as_mut().map_or(0, |w| w.set_bodies(|b| crate::collision::CollisionWorld::battle_area(b, area), false));
            info!("battle area {area} off: {n} barrier bodies");
        }
    }
    for t in tutorial {
        info!("radio {:.2}s: tutorial {t:?}", now);
        ui.tutorial_trigger = Some(t);
    }
    // `cActForceBattleFlag` (`0x00C434A0`): the battle manager's forced flag
    // (bit 3) and battle state (`0x00C20490`), which in the BGM director's
    // scripted mode 7 posts the battle status (`0x009C94E0`); 0 lifts it and
    // posts the stage status (`0x009C9440`). DEVIATION: the battle manager
    // (`DAT_01BEA190`) itself is not ported, only its BGM side.
    for p in forced {
        info!("radio {:.2}s: force battle flag {p}", now);
        if let Some(a) = audio.as_mut() {
            let engine = a.engine.clone();
            if let Some(m) = a.music.as_mut() {
                let mut e = engine.lock().unwrap();
                if p == 1 {
                    m.director.script_battle(&mut e);
                } else {
                    m.director.script_stage(&mut e);
                }
            }
        }
    }
}

/// `pa50.cpp`'s sub-phase script (`0x00D51790`, decided by
/// [`crate::enemy::em0020::battle2::pa50_script`]) and its steps
/// (`0x00D47A60` / `0x00D47AA0`): Sam's three fights.
///
/// * `btl_sam_2_start`: Raiden's life halved (`FUN_00A8EE20(max / 2)`),
///   Sam past his finish (`0x0041DB20`).
/// * `btl_sam_2`: once Sam's `0x0041DBB0` holds, phase flag 0xE (ev0040,
///   Sam's victory, from `pa50.trg` #110).
/// * `btl_sam_2_end` / `btl_sam_3`: the duel flag (`DAT_01BEA090` |= 0x10)
///   and Raiden at 1 hit point.
#[allow(clippy::too_many_arguments)]
fn pa50_script(
    mut radio: ResMut<Radio>,
    mut flags: ResMut<PhaseFlags>,
    mut brains: Query<(&mut Enemy, &mut Visibility, &mut Brain)>,
    mut player: Query<&mut crate::player::controller::Controller>,
    mut scene: ResMut<crate::movie::SceneCalls>,
    mut duel_hit: Local<bool>,
    mut last: Local<String>,
) {
    let Some(t) = radio.triggers.as_mut() else { return };
    if t.phase != "pa50" {
        t.entered.clear();
        return;
    }
    let mut entered = std::mem::take(&mut t.entered);
    let sub = t.subphase().to_string();
    if last.is_empty() {
        entered.insert(0, sub.clone());
    }
    *last = sub.clone();
    use crate::enemy::em0020::battle2::{pa50_script as script, Pa50};
    for sub in entered {
        // `DAT_01BEA090` bit 0x10: the duel already started.
        let bea090 = if flags_duel(&brains) { 0x10 } else { 0 };
        for step in script(&sub, bea090) {
            match step {
                Pa50::FindSam => {
                    for (mut en, mut vis, mut b) in &mut brains {
                        if let Brain::Sam(s) = &mut *b {
                            s.start_after_finish();
                        }
                        // *Inferred*: the first fight's Sam (corps 0) leaves with
                        // the finish event cf00 (`pa50.trg` #105 tests corps 0
                        // gone before it places corps 1).
                        if sub == "btl_sam_2_start" && en.info.corps == 0 && en.active {
                            en.active = false;
                            *vis = Visibility::Hidden;
                        }
                    }
                }
                Pa50::PlayerHalfHp => {
                    for mut c in &mut player {
                        c.hp = crate::player::controller::MAX_HP / 2;
                    }
                    info!("pa50: {sub}: Raiden at half life, Sam past his finish");
                }
                Pa50::SecondPart => {
                    for (_, _, mut b) in &mut brains {
                        if let Brain::Sam(s) = &mut *b {
                            s.duel = true;
                        }
                    }
                }
                Pa50::PlayerDown => {
                    for mut c in &mut player {
                        c.hp = 1;
                    }
                    info!("pa50: {sub}: the duel (flag 0x10), Raiden at 1 hit point");
                }
                // `0x00A4D790` (the end camera / warp) is not ported.
                Pa50::Warp { .. } => {}
            }
        }
    }
    // *Inferred*: fight 2 cannot be lost — `0x0041DBB0`'s other branch ends
    // it with Raiden near Sam in a downed state (his `+0xB78` / vtable
    // `+0x1FC`, not traced); here a lethal hit leaves 1 hit point and ends it.
    let duel = flags_duel(&brains);
    let lethal = player.iter_mut().any(|mut c| {
        // *Inferred*: the duel cannot be lost either (the exe calls Raiden's
        // vtable +0x388(0) when it starts, not traced): a lethal hit leaves
        // 1 hit point.
        c.undying = sub == "btl_sam_2" || duel;
        // `DAT_01BEA090` bit 0x10 for Raiden's attack chooser (`0x7B`) and run.
        c.duel = duel;
        std::mem::take(&mut c.lethal_hit)
    });
    // The duel's end (`0x004377C0` → Sam's `+0x120C`, then `pa50` step 4
    // `0x00D51AB0`): once Sam has knocked Raiden back or down (his reactions
    // `0xC9`..`0xCB`) and Raiden is back on his feet (action 0 / 2: idle,
    // run), the phase jumps to `0xF07` "START" with scene event `0x42`
    // and raises phase flag 0x10. DEVIATION: phase `0xF07` is not ported;
    // after ev0042 the port goes to the title.
    if duel {
        use crate::player::controller::Act;
        for c in player.iter() {
            if c.act == Act::Damage && (0xC9..=0xCB).contains(&c.damage_action) {
                *duel_hit = true;
            }
        }
        let up = player.iter().any(|c| matches!(c.act, Act::Idle | Act::Run));
        if *duel_hit && up && !flags.get(0x10) {
            info!("pa50: the duel is over: phase 0xF07 with ev0042 (phase flag 0x10)");
            flags.set(0x10);
            scene.0.push(crate::movie::SceneCall::Movie { event: 0x42, phase: None, subphase: String::new() });
        }
    } else {
        *duel_hit = false;
    }
    let (raiden_pos, raiden_attacking) = player.iter().next().map_or((Vec3::ZERO, false), |c| (c.body.pos, matches!(c.act, crate::player::controller::Act::Attack { .. })));
    let over = brains.iter().any(|(en, _, b)| en.active && matches!(&*b, Brain::Sam(s) if s.second_fight_over((s.body.pos - raiden_pos).length_squared(), raiden_attacking)));
    if sub == "btl_sam_2" && !flags.get(0xE) && (lethal || over) {
        info!("pa50: Sam's victory (phase flag 0xe{})", if lethal { ", Raiden downed" } else { "" });
        flags.set(0xE);
    }
}

/// `TeleportIndex`: Raiden to the trigger position, facing its yaw.
/// DEVIATION (*inferred*): `eW` read as the yaw in the port's convention
/// (the exe's `cActTeleportIndex` was not traced).
fn apply_teleport(mut radio: ResMut<Radio>, mut player: Query<&mut crate::player::controller::Controller>) {
    let Some((pos, yaw)) = radio.teleport.take() else { return };
    for mut c in &mut player {
        c.body.pos = pos;
        c.yaw = yaw;
    }
}

/// Sam's duel flag (`DAT_01BEA090` bit 0x10).
fn flags_duel(brains: &Query<(&mut Enemy, &mut Visibility, &mut Brain)>) -> bool {
    brains.iter().any(|(en, _, b)| en.active && matches!(&*b, Brain::Sam(s) if s.duel))
}

/// The codec manager's frame.
fn run_codec(mut radio: ResMut<Radio>, clock: Res<GameClock>, audio: Option<Res<GameAudio>>, mut ui: ResMut<UiState>) {
    let radio = &mut *radio;
    let mut host = Host { audio: audio.as_deref(), ui: &mut ui, face: (&mut radio.face_character, &mut radio.face_motion), tick: clock.tick, log: &mut radio.log };
    radio.codec.tick(1000.0 / GameClock::HZ, &mut host);
}

/// The face window's animation (the UI list) and its sounds.
fn radio_window(clock: Res<GameClock>, mut ui: ResMut<UiState>, mut queue: ResMut<SoundQueue>, radio: Option<Res<Radio>>) {
    let ui = &mut *ui;
    let Some(w) = ui.radio.as_mut() else { return };
    if let Some(s) = w.update(&ui.lib) {
        queue.post(s, 0, clock.seconds());
    }
    w.layout.tint[3] = ui.hud_alpha;
    if radio.is_none() && w.state != WindowState::Idle {
        w.close();
    }
}

/// The game side of the codec manager.
struct Host<'a> {
    audio: Option<&'a GameAudio>,
    ui: &'a mut UiState,
    face: (&'a mut Option<u32>, &'a mut u32),
    tick: u64,
    log: &'a mut Vec<(u64, String)>,
}

impl CodecHost for Host<'_> {
    fn post_voice(&mut self, line: &str) -> Option<u32> {
        self.log.push((self.tick, line.to_string()));
        let audio = self.audio?;
        let mut e = audio.lock();
        let id = e.names.resolve(line);
        let r = e.post_event_playing(id, RADIO_OBJECT, 0);
        if r.is_none() {
            debug!("radio voice {line} not in the banks");
        }
        r
    }

    fn voice_playing(&self, id: u32) -> bool {
        self.audio.is_some_and(|a| a.lock().is_playing(id))
    }

    fn stop_voice(&mut self, id: u32) {
        if let Some(a) = self.audio {
            a.lock().stop_playing(id, 0.0);
        }
    }

    fn subtitle(&mut self, event: Option<u32>) {
        if let Some(s) = self.ui.subs.as_mut() {
            s.set_line(event.filter(|&e| s.has_line(&self.ui.lib, e)));
        }
    }

    fn window(&mut self, character: u32, open: bool) {
        if let Some(w) = self.ui.radio.as_mut() {
            if open {
                w.open(character);
            } else {
                w.close();
            }
        }
        *self.face.0 = open.then_some(character);
    }

    fn window_done(&self, _character: u32, open: bool) -> bool {
        // No window (HUD off): nothing to wait for.
        let Some(w) = self.ui.radio.as_ref() else { return true };
        if open {
            matches!(w.state, WindowState::Hold | WindowState::BlinkAll | WindowState::Steady)
        } else {
            w.state == WindowState::Idle
        }
    }

    fn close_windows(&mut self) {
        if let Some(w) = self.ui.radio.as_mut() {
            w.close();
        }
        *self.face.0 = None;
    }

    fn face(&mut self, _character: u32, motion: u32) {
        *self.face.1 = motion;
    }

    fn started(&mut self, name: &str, kind: u32) {
        debug!("codec {name} (kind {kind}) starts");
        if ducks_bgm(kind) {
            if let Some(a) = self.audio {
                a.lock().post_event_name("bgm_Codec_enter", 0);
            }
        }
    }

    fn ended(&mut self, name: &str, kind: u32) {
        info!("radio: {name} ended");
        if ducks_bgm(kind) {
            if let Some(a) = self.audio {
                a.lock().post_event_name("bgm_Codec_exit", 0);
            }
        }
    }
}

#[cfg(test)]
mod camera_block_tests {
    use super::*;

    #[test]
    fn block_requests_count_down() {
        let mut b = CameraBlock { pitch: Some(0.5), counter: 2, dist: Some(4.0), ..Default::default() };
        let f = b.frame();
        assert_eq!((f.pitch, f.dist, f.focus), (Some(0.5), Some(4.0), None));
        assert_eq!(b.frame().pitch, Some(0.5));
        // cleared after the count reached 0; the distance with 0 frames stays
        assert_eq!(b.frame().pitch, None);
        assert_eq!(b.frame().dist, Some(4.0));
    }
}
