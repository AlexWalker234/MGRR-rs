//! In-engine cutscenes: the game's events (`.evn`, `docs/cutscenes.md`)
//! played in the stage, as the exe's event work runs them each frame
//! (`0x00E80A30`): the clock, then the executors in the exe's order —
//! Control (`0x00E80720`), Move (`0x00E803A0` → `0x00E80030`, positions
//! interpolated by `0x00E7CDD0` first), the camera (`0x00E7FE20`, see
//! `crate::event_camera`), Effect (`0x00E7E900` → `0x00E7C490`), Graphic
//! (`0x00E7C560` rate ease, `0x00E7E9C0` screen fade), ModelControl
//! (`0x00E7CD10`), Se (`0x00E7D3C0` → `0x00E79F70`), Bgm (`0x00E78640`),
//! Vib (`0x00E7A150` → `0x00E710F0`).
//!
//! A command fires in the update whose time range (previous time, now]
//! holds its (cut, frame) (`0x00E76BA0`); `LaunchSkipAct` 2 = not while
//! skipping, 3 = only while skipping. Skipping (`cEventPauseMenu`'s second
//! item) jumps the clock to the end and fires everything in between in that
//! one update.
//!
//! Requests come from the phase triggers (`cActRoomEvent`, `0x00C7F450` →
//! `0x00C1D810`: `pha/<phase>.dat` → `<phase>.evn` → `ev%04x.evn`) through
//! `movie::SceneCalls`, and from scripted fights (`crate::boss`: RAY's end).

use crate::audio::{GameAudio, SoundQueue};
use crate::camera::GameCamera;
use crate::collision::CollisionWorld;
use crate::enemy::brain::Brain;
use crate::enemy::Enemy;
use crate::event_camera::{CamCurves, CamKey, CamView, Jiggle, DEFAULT_FOV};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::player::controller::{Act, Controller};
use crate::player::Player;
use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use mgrr_formats::evn::{self, Event, Seq};
use mgrr_formats::mot::{Curve, Mot};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The view a cutscene imposes: (eye, target, vertical FOV radians), its
/// roll (radians about the view direction) and its weight over the game
/// camera (1 = hard override; < 1 while blending back).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CutsceneCamera {
    pub view: Option<(Vec3, Vec3, f32)>,
    pub roll: f32,
    pub weight: f32,
}

impl CutsceneCamera {
    /// `view` (the game camera's) with the cutscene's on top.
    pub fn apply(&self, view: (Vec3, Vec3, f32)) -> (Vec3, Vec3, f32) {
        match self.view {
            Some((e, t, f)) if self.weight > 0.0 => {
                let w = self.weight.clamp(0.0, 1.0);
                (view.0.lerp(e, w), view.1.lerp(t, w), view.2 + (f - view.2) * w)
            }
            _ => view,
        }
    }

    /// The up vector of the event view: (0, 1, 0) turned by the roll about
    /// the view direction (*inferred*: the engine's view-matrix builder from
    /// the camera request `0x00DA4F60` is not traced), blended like the view.
    pub fn up(&self, eye: Vec3, target: Vec3) -> Vec3 {
        let roll = if self.view.is_some() { self.roll * self.weight.clamp(0.0, 1.0) } else { 0.0 };
        match (target - eye).try_normalize() {
            Some(dir) if roll != 0.0 => Quat::from_axis_angle(dir, roll) * Vec3::Y,
            _ => Vec3::Y,
        }
    }
}

/// A motion an object plays in the event.
#[derive(Debug, Clone)]
struct ObjMotion {
    /// Event frame the motion started and the motion's frame there.
    start: u32,
    first_frame: f32,
    speed: f32,
    /// World frame of the object when it started (root motion is relative to it).
    base: Mat4,
    /// Rigid motion of a placed stage object: bone 0's curves.
    rigid: Option<Arc<[Curve; 6]>>,
    /// Motion name.
    name: String,
    /// A partner motion: placed on that enemy's bone each frame (RAY's
    /// locator `0xF00`, `0x00AEDDA0`), its own root motion unused.
    partner: Option<(u32, i16)>,
    /// `Fall` (ours): the object drops from where it started under the
    /// player's gravity to the ground while the motion's root moves it
    /// sideways (RAY's end: Raiden lands at ~1.3 s, `pl0010_se_move_land_l`).
    fall: bool,
}

/// A face (layer) motion on Raiden's face part `pl0106` (the event object
/// `pl0106` attached to `pl0010`, `CreateType` 4): the part's unlinked bones
/// are posed by it each frame.
struct FaceMotion {
    motion: mgrr_anim::Motion,
    start: u32,
    first_frame: f32,
    speed: f32,
}

/// The event's pad vibration (`0x00E7A150` copies the record, `0x00E710F0`
/// plays it): attack → hold → release envelopes of the left / right motors,
/// `LoopTimes` times.
#[derive(Debug, Clone, Copy)]
struct Vib {
    attack: f32,
    hold: f32,
    release: f32,
    attack_lr: (f32, f32),
    hold_lr: (f32, f32),
    release_lr: (f32, f32),
    loops: u32,
    t: f32,
    done: u32,
}

impl Vib {
    fn from_seq(s: &Seq) -> Vib {
        let f = |k: &str| s.f(k);
        Vib {
            attack: f("AttackTime"),
            hold: f("HoldTime"),
            release: f("ReleaseTime"),
            attack_lr: (f("AttackForceL"), f("AttackForceR")),
            hold_lr: (f("HoldForceL"), f("HoldForceR")),
            release_lr: (f("ReleaseForceL"), f("ReleaseForceR")),
            loops: s.i("LoopTimes").max(0) as u32,
            t: 0.0,
            done: 0,
        }
    }

    /// `0x00E710F0`: the motors now, then the clock advances by `rate`;
    /// `None` once the loops are done.
    fn step(&mut self, rate: f32) -> Option<(f32, f32)> {
        if self.done >= self.loops.max(1) {
            return None;
        }
        let (a, h, r) = (self.attack, self.hold, self.release);
        let t = self.t;
        let lr = if a <= t {
            if t < a + h {
                self.hold_lr
            } else {
                let f = if r > 0.0 { (t - (a + h)) / r } else { 1.0 };
                (self.hold_lr.0 * (1.0 - f) + self.release_lr.0 * f, (1.0 - f) * self.hold_lr.1 + self.release_lr.1 * f)
            }
        } else {
            let f = t / a;
            (self.attack_lr.0 * (1.0 - f) + self.hold_lr.0 * f, self.hold_lr.1 * f + (1.0 - f) * self.attack_lr.1)
        };
        self.t += rate;
        if a + h + r <= self.t {
            self.done += 1;
            self.t = 0.0;
        }
        Some(lr)
    }
}

/// `cEventPauseMenu` (`0x00994520`, update `0x009A5930`): two items, the
/// cursor starts on the first; Up / Down move it (`core_se_sys_cursor`),
/// Confirm decides (`core_se_sys_decide_s` on the first = back to the event,
/// `core_se_sys_decide_l` on the second = skip), Cancel puts the cursor back
/// on the first or, there, closes the menu (`core_se_sys_cancel`).
/// DEVIATION: the menu's UI layout (parts 0xB / 0xC / 1 / 0x15 / 0x16 /
/// 0x32 / 0x34, `CORE_MANUAL_11` / `_12`) is not drawn.
#[derive(Debug, Clone, Copy, Default)]
pub struct PauseMenu {
    pub cursor: u8,
}

/// What the menu decided this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuResult {
    Open,
    Resume,
    Skip,
}

impl PauseMenu {
    /// One update with this frame's input; sounds go to `se`.
    pub fn update(&mut self, input: &GameInput, se: &mut dyn FnMut(&'static str)) -> MenuResult {
        if input.has(UiAction::Up) && self.cursor > 0 {
            se("core_se_sys_cursor");
            self.cursor = 0;
        } else if input.has(UiAction::Down) && self.cursor < 1 {
            se("core_se_sys_cursor");
            self.cursor = 1;
        } else if input.has(UiAction::Confirm) {
            if self.cursor == 0 {
                se("core_se_sys_decide_s");
                return MenuResult::Resume;
            }
            se("core_se_sys_decide_l");
            return MenuResult::Skip;
        } else if input.has(UiAction::Cancel) {
            se("core_se_sys_cancel");
            if self.cursor != 0 {
                self.cursor = 0;
            } else {
                return MenuResult::Resume;
            }
        }
        MenuResult::Open
    }
}

/// A playing event.
pub struct Playing {
    pub id: u32,
    pub ev: Arc<Event>,
    /// 60 Hz frames since the start (the clock of this update).
    pub frame: u32,
    pub total: u32,
    /// The clock of the previous update (−1 before the first).
    prev: i64,
    /// The event object's camera keys (`CameraSeq` of `0x7F0000`, file order).
    cam_keys: Vec<CamKey>,
    /// The key shown last and the one shown before it (`InterTarget` 2).
    cam_shown: Option<usize>,
    cam_before: Option<usize>,
    /// The game camera's view when the event started.
    start_view: Option<(Vec3, Vec3, f32)>,
    /// Last view shown (the end blend starts from it).
    last_view: Option<(Vec3, Vec3, f32)>,
    jiggle: Jiggle,
    motions: HashMap<u32, ObjMotion>,
    face: Option<FaceMotion>,
    /// Raiden is driven by the event.
    took_raiden: bool,
    /// Objects the event controls (`0x009321A0(obj, 1)`: their own logic waits).
    controlled: HashSet<u32>,
    /// Places of the objects at the event's start (`PosAct` 5).
    start_places: HashMap<u32, (Vec3, f32)>,
    /// Placed stage objects moved by the event (instance index, original transform).
    moved_objects: Vec<(usize, Mat4)>,
    /// Objects hidden by `HideAct` (shown again at the end).
    hidden: HashSet<u32>,
    /// `hidden` as last applied.
    was_hidden: HashSet<u32>,
    /// `PlayableAct`: the player keeps control (`0x009319B0`).
    playable: bool,
    /// `SkipSettingAct` (0 / 1 / 2) and `ProgressAct`: recorded (*partial*).
    skip_setting: u8,
    /// Effects started by `EffAct` 1 in slots `EffCode` (fx owners).
    effect_slots: HashSet<u8>,
    /// The Graphic rate ease (`0x00E7C560` → the lighting manager's blend
    /// toward the event's `ev%04x_00.gad`, `0x01BE1F30 + 0x363C`).
    pub graphic_rate: f32,
    /// The screen fade colour (`0x00E7CAF0`, RGBA 0..1) while one runs.
    fade: Option<[f32; 4]>,
    /// The stage's screen filter and the event's (`ev%04x_00.gad`
    /// `<Filter>`), blended by `graphic_rate` (`0x00A28C40`: stage +
    /// (event − stage) × rate).
    filters: Option<(Option<crate::render::filter::FilterGpu>, crate::render::filter::FilterGpu)>,
    /// The event GAD's `<Dof>` block (`0x00A45590` event branch).
    dof: Option<mgrr_stage::gad::DofBlock>,
    vib: Option<Vib>,
    menu: Option<PauseMenu>,
    /// The menu chose skip; the next update jumps to the end.
    skip_requested: bool,
    pub skipped: bool,
}

/// The end blend back to the game camera: (from view, roll, frames left, total).
type EndBlend = ((Vec3, Vec3, f32), f32, u32, u32);

/// The event player.
#[derive(Resource, Default)]
pub struct Cutscenes {
    /// Phase events to play: (id, room event).
    pub requests: Vec<(u32, bool)>,
    pub playing: Option<Playing>,
    /// Ids of the events that ended (the boss flow waits for them).
    pub finished: Vec<u32>,
    /// The end blend back to the game camera: (from view, roll, frames left, total).
    end_blend: Option<EndBlend>,
    /// Loaded phase events by id.
    cache: HashMap<u32, Arc<Event>>,
    /// Camera motions by (DAT path, motion name).
    cam_cache: HashMap<(String, String), Option<Arc<CamCurves>>>,
    /// Raw motions by (DAT path, motion name) for rigid object motions.
    mot_cache: HashMap<(String, String), Option<Arc<Mot>>>,
    /// Ids of the events loaded for this stage (`phase_events`), lazily.
    phase_loaded: bool,
    phase_dat: Vec<(u32, Vec<u8>)>,
}

impl Cutscenes {
    /// A cutscene is playing (or blending out).
    pub fn busy(&self) -> bool {
        self.playing.is_some()
    }

    /// The player is locked by the playing event (not `PlayableAct` 1).
    pub fn locks_player(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| !p.playable)
    }

    pub fn has_finished(&self, id: u32) -> bool {
        self.finished.contains(&id)
    }

    /// Plays phase event `id` (`cActRoomEvent`).
    pub fn request(&mut self, id: u32) {
        self.requests.push((id, false));
    }

    /// Plays an event built in code (scripted fights: RAY's end) under `id`.
    pub fn play_built(&mut self, id: u32, ev: Event) {
        self.cache.insert(id, Arc::new(ev));
        self.requests.push((id, false));
    }
}

pub struct CutscenePlugin;

impl Plugin for CutscenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cutscenes>()
            .init_resource::<CutsceneCamera>()
            .add_systems(
                FixedUpdate,
                cutscene_tick
                    .in_set(GameSet::Objects)
                    .after(crate::boss::boss_tick)
                    .after(crate::player::player_tick)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, event_pause_menu.before(GameSet::Objects).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, hot_cuts.in_set(GameSet::Effects).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut c: ResMut<Cutscenes>, mut cam: ResMut<CutsceneCamera>| {
                *c = Cutscenes::default();
                *cam = CutsceneCamera::default();
            });
    }
}

/// Object name → its DAT (`pl0010` → `pl/pl0010.dat`; `pa15` → `pha/pa15.dat`).
fn dat_of(name: &str) -> String {
    let dir = match &name[..2] {
        "pa" => "pha".to_string(),
        p => p.to_string(),
    };
    format!("{dir}/{name}.dat")
}

/// `0x00E7EBE0`: the DAT holding a Move command's motion and the motion's
/// name. `Flag` bit 1: named after `MotObjId`; bit 0: after the launching
/// object, read from the resource `MotResourceKind` / `MotResourceNo`
/// (2: that object's DAT, 4: the phase DAT `p%03x`, `0x00E6B580`); neither:
/// the object's own motion `%04x` (its own DAT). Camera keys (`0x00E6F8E0`)
/// always name it `MotObjId` + `MotionNo`.
fn motion_of(s: &Seq) -> (String, String) {
    let no = if s.has("MotionNo0") { s.i("MotionNo0") } else { s.i("MotionNo") } as u32 & 0xFFFF;
    let flag = s.i("Flag") as u32;
    let camera = s.has("Type");
    let obj = if (camera || flag & 2 != 0) && s.has("MotObjId") && s.i("MotObjId") != 0 { s.i("MotObjId") as u32 } else { s.id };
    let name = format!("{}_{no:04x}", evn::object_name(obj));
    let from_resource = camera || flag & 1 != 0;
    let dat = match (from_resource, s.i("MotResourceKind")) {
        (true, 2) => dat_of(&evn::object_name(s.i("MotResourceNo") as u32)),
        (true, 4) => format!("pha/p{:03x}.dat", s.i("MotResourceNo")),
        _ => dat_of(&evn::object_name(s.id)),
    };
    (dat, name)
}

fn load_mot(cache: &mut HashMap<(String, String), Option<Arc<Mot>>>, vfs: &GameVfs, dat: &str, name: &str) -> Option<Arc<Mot>> {
    cache
        .entry((dat.to_string(), name.to_string()))
        .or_insert_with(|| {
            let bytes = vfs.read(dat).ok()?;
            let d = mgrr_formats::dat::Dat::parse(&bytes).ok()?;
            let b = d.get(&format!("{name}.mot"))?;
            Mot::parse(b).ok().map(Arc::new)
        })
        .clone()
}

/// The end blend back to the game camera over `EndCameraInterFrame`
/// (*inferred*: smoothstep; the game camera's own blend-in is not traced).
fn ease(t: f32, acc: i64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if acc == 0 {
        t
    } else {
        t * t * (3.0 - 2.0 * t)
    }
}

fn yaw_frame(pos: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), pos)
}

/// `0x00E76BA0`: a command at absolute frame `at` fires in the update from
/// `prev` (exclusive) to `now` (inclusive).
fn reached(at: u32, prev: i64, now: u32) -> bool {
    (at as i64) > prev && at <= now
}

/// `LaunchSkipAct` (the executors' switch after `0x00E76BA0`): 2 = not
/// while skipping, 3 = only while skipping.
fn runs(s: &Seq, skipping: bool) -> bool {
    match s.skip_act {
        2 => !skipping,
        3 => skipping,
        _ => true,
    }
}

/// The fx owner of an event effect slot (`EffCode`).
const EFFECT_OWNER: u64 = 0xEE00_0000_0000;

type PlayerQ<'w, 's> = Query<'w, 's, (&'static mut Controller, &'static mut Transform, &'static crate::anim::Animator, &'static mut crate::player::PlayerParts), With<Player>>;
type ObjectQ<'w, 's> = Query<'w, 's, &'static mut Transform, (Without<Player>, Without<Enemy>, Without<GameCamera>)>;
type EnemyQ<'w, 's> = Query<'w, 's, (Entity, &'static Enemy, &'static mut Brain, &'static mut Transform), Without<Player>>;

/// One tick of the event player (after the player and the boss flow, so
/// its placements win).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn cutscene_tick(
    mut cs: ResMut<Cutscenes>,
    mut cam_out: ResMut<CutsceneCamera>,
    (clock, vfs, stage, cli): (Res<GameClock>, Res<GameVfs>, Option<Res<crate::stage::StageInfo>>, Res<crate::cli::Cli>),
    world: Option<ResMut<CollisionWorld>>,
    mut player: PlayerQ,
    mut enemies: EnemyQ,
    mut objects: ObjectQ,
    cams: Query<(&Transform, &Projection), (With<GameCamera>, Without<Player>, Without<Enemy>)>,
    (mut queue, audio, mut fx, mut radio): (ResMut<SoundQueue>, Option<Res<GameAudio>>, Option<ResMut<crate::fx::Effects>>, Option<ResMut<crate::radio::Radio>>),
    (ui, packs): (Option<ResMut<crate::ui::UiState>>, Option<Res<crate::enemy::EnemyPacks>>),
    (mut vis, mut rumble, pads, player_entity): (Query<&mut Visibility>, MessageWriter<GamepadRumbleRequest>, Query<Entity, With<Gamepad>>, Query<Entity, With<Player>>),
    mut filter: Option<ResMut<crate::render::filter::FilterFrame>>,
    mut dof: Option<ResMut<crate::render::dof::DofState>>,
) {
    let cs = &mut *cs;
    let now_s = clock.seconds();
    // `--cutscene id@seconds`.
    for spec in &cli.cutscene {
        let (id, at) = spec.split_once('@').unwrap_or((spec.as_str(), "0"));
        let tick = (at.trim().parse::<f32>().unwrap_or(0.0) * GameClock::HZ).round() as u64;
        if let (Ok(id), true) = (u32::from_str_radix(id.trim().trim_start_matches("ev"), 16), clock.tick == tick) {
            cs.requests.push((id, false));
        }
    }
    let mut world = world;
    let mut ui = ui;
    // --- The end blend back to the game camera ---
    if let Some((view, roll, left, total)) = cs.end_blend {
        let w = left as f32 / total.max(1) as f32;
        *cam_out = CutsceneCamera { view: Some(view), roll, weight: ease(w, 1) };
        cs.end_blend = if left > 1 { Some((view, roll, left - 1, total)) } else { None };
        if cs.end_blend.is_none() {
            *cam_out = CutsceneCamera::default();
        }
    }
    // --- Start a requested event ---
    if cs.playing.is_none() {
        if let Some((id, room)) = (!cs.requests.is_empty()).then(|| cs.requests.remove(0)) {
            if cli.no_movies {
                info!("cutscene {id:#x}: skipped (--no-movies)");
                cs.finished.push(id);
            } else {
                match load_event(cs, &vfs, stage.as_deref(), id, room) {
                    Some(ev) => {
                        let total = ev.frames();
                        let start_view = cams.single().ok().map(|(t, p)| {
                            let fov = if let Projection::Perspective(p) = p { p.fov } else { DEFAULT_FOV };
                            (t.translation, t.translation + t.forward().as_vec3() * 10.0, fov)
                        });
                        info!("cutscene ev{id:04x}: {} cuts, {total} frames ({:.1} s), {} objects, seqs {:?}", ev.cuts.len(), total as f32 / 60.0, ev.objects.len(), ev.seqs.iter().map(|(k, v)| (k.as_str(), v.len())).collect::<Vec<_>>());
                        // The objects' places now (`PosAct` 5).
                        let mut start_places = HashMap::new();
                        if let Ok((ctl, ..)) = player.single() {
                            start_places.insert(0x10010, (ctl.body.pos, ctl.yaw));
                        }
                        for (_, en, br, t) in enemies.iter() {
                            let place = br.ray().map_or((t.translation, t.rotation.to_euler(EulerRot::YXZ).0), |r| (r.body.pos, r.yaw));
                            start_places.insert(en.info.id, place);
                        }
                        cs.playing = Some(Playing {
                            id,
                            ev: ev.clone(),
                            frame: 0,
                            total,
                            prev: -1,
                            cam_keys: Vec::new(),
                            cam_shown: None,
                            cam_before: None,
                            start_view,
                            last_view: start_view,
                            jiggle: Jiggle::default(),
                            motions: HashMap::new(),
                            face: None,
                            took_raiden: false,
                            controlled: HashSet::new(),
                            start_places,
                            moved_objects: Vec::new(),
                            hidden: HashSet::new(),
                            was_hidden: HashSet::new(),
                            playable: false,
                            skip_setting: 0,
                            effect_slots: HashSet::new(),
                            graphic_rate: 1.0,
                            fade: None,
                            filters: event_filter(&ev).map(|f| (filter.as_ref().and_then(|s| s.params.clone()), f)),
                            dof: event_dof(&ev),
                            vib: None,
                            menu: None,
                            skip_requested: false,
                            skipped: false,
                        });
                        cs.end_blend = None;
                        // The camera keys (`0x7F0000`'s `CameraSeq`) and their motions.
                        let mut keys = Vec::new();
                        for s in ev.seq("Camera").iter().filter(|s| s.id == evn::SYSTEM_ID) {
                            let motion = if s.i("Type") == 1 {
                                let (dat, name) = motion_of(s);
                                let mot_cache = &mut cs.mot_cache;
                                cs.cam_cache
                                    .entry((dat.clone(), name.clone()))
                                    .or_insert_with(|| {
                                        let c = load_mot(mot_cache, &vfs, &dat, &name).as_deref().and_then(CamCurves::from_mot).map(Arc::new);
                                        if c.is_none() {
                                            warn!("cutscene: no camera bones in {dat} {name}");
                                        }
                                        c
                                    })
                                    .clone()
                            } else {
                                None
                            };
                            keys.push(CamKey::new(s.clone(), ev.at(s) as f32, motion));
                        }
                        cs.playing.as_mut().unwrap().cam_keys = keys;
                    }
                    None => {
                        warn!("cutscene {id:#x}: no event data");
                        cs.finished.push(id);
                    }
                }
            }
        }
    }
    let Some(p) = cs.playing.as_mut() else { return };
    let ev = p.ev.clone();

    // --- A skip decided in the event pause menu (`event_pause_menu`) ---
    let skipping = std::mem::take(&mut p.skip_requested);
    if skipping {
        p.skipped = true;
        p.frame = p.total;
    }
    let (prev, now) = (p.prev, p.frame);
    let fired = |s: &Seq| reached(ev.at(s), prev, now) && runs(s, skipping);

    // --- Control (`0x00E808B0` → `0x00E80720`) ---
    for s in ev.seq("Control").iter().filter(|s| fired(s)) {
        exec_control(p, s, radio.as_deref_mut());
    }
    // Locked events hold Raiden (`0x009319B0(0)`: player input off).
    if !p.playable && !p.took_raiden {
        if let Ok((mut ctl, ..)) = player.single_mut() {
            for (_, se) in ctl.start_scripted(Act::Event) {
                queue.post(se, crate::player::PLAYER_OBJECT, now_s);
            }
            p.took_raiden = true;
        }
    }
    // The gauges hide while the player is locked (*inferred*; the subtitles
    // stay: codec lines run over them).
    if let Some(ui) = ui.as_mut() {
        if !p.playable {
            if let Some(h) = ui.hud.as_mut() {
                h.layout.tint[3] = 0.0;
            }
            ui.hide_boss = true;
        }
    }

    // --- Move: positions interpolated (`0x00E7CDD0`), then the commands
    // (`0x00E803A0`: `PosAct` 6 after the others) ---
    let inter = pos_interpolation(&ev, now as f32);
    for (id, (pos, yaw)) in &inter {
        place(*id, *pos, *yaw, &mut player, &mut enemies, stage.as_deref(), &mut objects);
    }
    let moves = ev.seq("Move");
    for second in [false, true] {
        for s in moves.iter().filter(|s| (s.i("PosAct") == 6) == second && fired(s)) {
            fire_move(p, s, &ev, inter.contains_key(&s.id), &vfs, &mut cs.mot_cache, &mut player, &mut enemies, stage.as_deref(), &mut objects, &mut queue, now_s);
        }
    }

    // --- Objects: motions carry them (root motion from where they started) ---
    carry_objects(p, world.as_deref(), &mut player, &enemies, stage.as_deref(), &mut objects);

    // --- The camera (`0x00E80590` → `0x00E7FE20`) ---
    let start = p.start_view.map_or(CamView::new(Vec3::ZERO, Vec3::Z, DEFAULT_FOV), |(e, t, f)| CamView::new(e, t, f));
    let t_now = now as f32;
    let active = crate::event_camera::active(&p.cam_keys, t_now);
    match active {
        // `CommonFlag` bit 0: the game camera stays (`0x00E69960`).
        Some(i) if p.cam_keys[i].seq.i("CommonFlag") & 1 != 0 => {
            if p.cam_shown != Some(i) {
                p.cam_before = p.cam_shown;
                p.cam_shown = Some(i);
            }
            p.last_view = None;
            *cam_out = CutsceneCamera::default();
        }
        Some(_) => {
            p.jiggle.advance(1.0);
            let view = {
                let mut eval = |k: &CamKey| -> CamView { eval_key(k, t_now, start, &player, &enemies) };
                let mut axis = |k: &CamKey| -> Vec3 { arc_axis(k, &player, &enemies) };
                crate::event_camera::view_at(&p.cam_keys, t_now, start, p.cam_before, &mut eval, &mut axis)
            };
            if let Some((i, v)) = view {
                if p.cam_shown != Some(i) {
                    p.cam_before = p.cam_shown;
                    p.cam_shown = Some(i);
                }
                let v = p.jiggle.apply(&v);
                if std::env::var_os("MGRR_CUT_LOG").is_some() && p.frame.is_multiple_of(20) {
                    let raiden = player.single().map(|(c, ..)| c.body.pos).unwrap_or_default();
                    info!("cutscene ev{:04x} f{}: eye {:.2?} target {:.2?} fov {:.1} roll {:.3} raiden {:.2?}", p.id, p.frame, v.eye, v.target, v.fov.to_degrees(), v.roll, raiden);
                }
                p.last_view = Some((v.eye, v.target, v.fov));
                *cam_out = CutsceneCamera { view: Some((v.eye, v.target, v.fov)), roll: v.roll, weight: 1.0 };
            }
        }
        None => {}
    }

    // --- Effect (`0x00E7E900` → `0x00E7C490`) ---
    for s in ev.seq("Effect").iter().filter(|s| fired(s)) {
        exec_effect(p, s, skipping, fx.as_deref_mut(), packs.as_deref(), &player, &enemies);
    }

    // --- Graphic: the rate ease (`0x00E7C560`) and the screen fade (`0x00E7E9C0`) ---
    graphic(p, &ev, now as f32);
    if let (Some((stage_f, event_f)), Some(f)) = (p.filters.as_ref(), filter.as_mut()) {
        // A rate of 0 is stored as 0.001 (`0x00A28A20`, `0x0163DAFC`).
        let rate = if p.graphic_rate == 0.0 { 0.001 } else { p.graphic_rate };
        f.params = Some(blend_filter(stage_f.as_ref(), event_f, rate));
    }
    // Event DOF (`0x00A45590` event branch → `0x00EB0300` with the
    // graphic rate, then `0x00EB0210` in the event graphic mode).
    // DEVIATION (inferred): the event graphic mode is taken as "an event
    // plays", and the keyframe value `0x00E773A0(&DAT_01BE5540)` as the
    // event frame.
    if let (Some(b), Some(d)) = (p.dof.as_ref(), dof.as_mut()) {
        d.start(Some(&b.sets), Some(b), p.graphic_rate);
        d.frame(true, p.frame as f32);
    }
    if let Some(ui) = ui.as_mut() {
        ui.event_fade = p.fade.unwrap_or([0.0; 4]);
    }

    // --- ModelControl (`0x00E7CD10`) ---
    for s in ev.seq("ModelControl").iter().filter(|s| fired(s)) {
        debug!("cutscene: ModelControl Type {} on {} (not applied: per-mesh flags `0x00E704C0`)", s.i("Type"), evn::object_name(s.id));
    }

    // --- Se (`0x00E7D3C0` → `0x00E79F70`) ---
    for s in ev.seq("Se").iter().filter(|s| fired(s)) {
        let id = s.i("SeEventId0") as u32;
        if id != 0 {
            // `0x00E76AC0`: on the event (0x7F0000) globally, else on the
            // object's sound (Raiden's emitter; DEVIATION: other objects'
            // emitters and `PartsNo` bones are not used).
            let obj = if s.id == 0x10010 { crate::player::PLAYER_OBJECT } else { 0 };
            if let Some(a) = audio.as_ref() {
                a.lock().post_event(id, obj);
            }
        }
        if s.i("Flag") & 1 != 0 {
            // `0x00E4AD10`: the listener preset (DEVIATION: mgrr-audio has no
            // listener presets).
            debug!("cutscene: listener preset {} over {} frames (not applied)", s.i("ListenerPresetNo"), s.i("ListenerPresetFadeFrame"));
        }
    }

    // --- Bgm (`0x00E78640` → `0x00E5E1E0`: posted on object 0) ---
    for s in ev.seq("Bgm").iter().filter(|s| fired(s)) {
        let id = s.i("BgmEventId0") as u32;
        if id != 0 {
            if let Some(a) = audio.as_ref() {
                let ok = a.lock().post_event(id, 0);
                debug!("cutscene: bgm event {id} {}", if ok { "posted" } else { "not in banks" });
            }
        }
    }

    // --- Vib (`0x00E7A150` → `0x00E710F0`) ---
    for s in ev.seq("Vib").iter().filter(|s| fired(s)) {
        p.vib = Some(Vib::from_seq(s));
    }
    if let Some(v) = p.vib.as_mut() {
        match v.step(1.0) {
            Some((l, r)) => {
                for g in &pads {
                    rumble.write(GamepadRumbleRequest::Add {
                        gamepad: g,
                        intensity: GamepadRumbleIntensity { strong_motor: l.clamp(0.0, 1.0), weak_motor: r.clamp(0.0, 1.0) },
                        duration: std::time::Duration::from_secs_f32(1.0 / GameClock::HZ),
                    });
                }
            }
            None => p.vib = None,
        }
    }

    // --- Face motions (Raiden's face part, the event object `pl0106`) ---
    if let (Some(f), Ok((_, _, _, mut parts))) = (p.face.as_ref(), player.single_mut()) {
        let frame = f.first_frame + now.saturating_sub(f.start) as f32 * f.speed;
        if let Some(face) = parts.0.iter_mut().find(|q| q.name == "pl0106") {
            face.part.apply_motion(&f.motion, frame.min(f.motion.loop_frames()));
        }
    }

    // --- Hide / show (`HideAct`, `0x00E70980` → `0x009322D0`) ---
    // Only objects whose state changed are touched.
    let objs = player_entity.single().ok().map(|e| (e, 0x10010)).into_iter().chain(enemies.iter().map(|(e, en, ..)| (e, en.info.id)));
    for (e, id) in objs {
        let (now_h, was_h) = (p.hidden.contains(&id), p.was_hidden.contains(&id));
        if now_h != was_h {
            if let Ok(mut v) = vis.get_mut(e) {
                *v = if now_h { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
    }
    p.was_hidden = p.hidden.clone();

    // --- The clock ---
    p.prev = p.frame as i64;
    p.frame += 1;
    if p.frame > p.total {
        let p = cs.playing.take().unwrap();
        info!("cutscene ev{:04x}: end at tick {}{}", p.id, clock.tick, if p.skipped { " (skipped)" } else { "" });
        if p.took_raiden {
            if let (Ok((mut ctl, ..)), Some(w)) = (player.single_mut(), world.as_deref_mut()) {
                ctl.end_scripted(Vec3::ZERO, w);
            }
        }
        // Raiden's face back to its default pose.
        if p.face.is_some() {
            if let Ok((.., mut parts)) = player.single_mut() {
                restore_face(&vfs, &mut parts);
            }
        }
        for (_, en, mut br, _) in &mut enemies {
            if p.controlled.contains(&en.info.id) || p.motions.contains_key(&en.info.id) {
                if let Some(r) = br.ray_mut() {
                    r.end_event();
                }
            }
        }
        // Hidden objects show again.
        let objs = player_entity.single().ok().map(|e| (e, 0x10010)).into_iter().chain(enemies.iter().map(|(e, en, ..)| (e, en.info.id)));
        for (e, id) in objs {
            if p.was_hidden.contains(&id) {
                if let Ok(mut v) = vis.get_mut(e) {
                    *v = Visibility::Inherited;
                }
            }
        }
        // A moved gate keeps its last place; its collision goes (*inferred*).
        if let Some(w) = world.as_deref_mut() {
            for (i, _) in &p.moved_objects {
                w.disable_instance(*i as u32);
            }
        }
        if p.vib.is_some() {
            for g in &pads {
                rumble.write(GamepadRumbleRequest::Stop { gamepad: g });
            }
        }
        // The stage's filter again (the event's GAD is gone with the event).
        if let (Some((stage_f, _)), Some(f)) = (p.filters.as_ref(), filter.as_mut()) {
            f.params = stage_f.clone();
        }
        if let Some(ui) = ui.as_mut() {
            ui.event_fade = [0.0; 4];
        }
        let frames = p.ev.end_camera_frames.max(1);
        let roll = cam_out.roll;
        if let Some(v) = p.last_view {
            cs.end_blend = Some((v, roll, frames, frames));
            *cam_out = CutsceneCamera { view: Some(v), roll, weight: 1.0 };
        } else {
            *cam_out = CutsceneCamera::default();
        }
        cs.finished.push(p.id);
    }
}

/// The event pause menu (`cEventPauseMenu`): the pause key (Esc / Start)
/// or Cancel during an event opens it and stops the world
/// (`ui::menus::Paused`); it runs outside the paused sets. Skip is handed to
/// `cutscene_tick` (`Playing::skip_requested`).
pub fn event_pause_menu(mut cs: ResMut<Cutscenes>, input: Res<GameInput>, cli: Res<crate::cli::Cli>, clock: Res<GameClock>, mut queue: ResMut<SoundQueue>, paused: Option<ResMut<crate::ui::menus::Paused>>) {
    let Some(p) = cs.playing.as_mut() else { return };
    let now_s = clock.seconds();
    let mut paused = paused;
    if let Some(menu) = p.menu.as_mut() {
        let mut se = |n: &'static str| queue.post(n, crate::player::PLAYER_OBJECT, now_s);
        let r = menu.update(&input, &mut se);
        if r != MenuResult::Open {
            queue.post("core_se_sys_pause_movie_out", crate::player::PLAYER_OBJECT, now_s);
            queue.post("bgm_Paused_Movie_Exit", 0, now_s);
            p.menu = None;
            if let Some(pz) = paused.as_mut() {
                pz.0 = false;
            }
            if r == MenuResult::Skip {
                info!("cutscene ev{:04x}: skipped at frame {}", p.id, p.frame);
                p.skip_requested = true;
            }
        }
    } else if !cli.capture() && p.frame > 0 && input.has(UiAction::SkipCutscene) && !paused.as_ref().is_some_and(|pz| pz.0) {
        // DEVIATION (temporary): direct skip while the menu's UI is not drawn.
        queue.post("core_se_sys_decide_l", crate::player::PLAYER_OBJECT, now_s);
        info!("cutscene ev{:04x}: skipped (temporary skip key) at frame {}", p.id, p.frame);
        p.skip_requested = true;
    } else if !cli.capture() && p.frame > 0 && (input.has(UiAction::Pause) || input.has(UiAction::Cancel)) && !paused.as_ref().is_some_and(|pz| pz.0) {
        p.menu = Some(PauseMenu::default());
        if let Some(pz) = paused.as_mut() {
            pz.0 = true;
        }
        queue.post("bgm_Paused_Movie_Enter", 0, now_s);
        queue.post("core_se_sys_pause_movie_in", crate::player::PLAYER_OBJECT, now_s);
        info!("cutscene ev{:04x}: pause menu at frame {}", p.id, p.frame);
    }
}

/// Control commands (`0x00E80720` by `UnionType`).
fn exec_control(p: &mut Playing, s: &Seq, radio: Option<&mut crate::radio::Radio>) {
    match s.i("UnionType") {
        // `0x00E7E6D0`: the event's state.
        0 => {
            if s.i("ProgressAct") == 1 {
                debug!("cutscene: ProgressAct (`0x00E7D350`, not applied)");
            }
            match s.i("SkipSettingAct") {
                1 => p.skip_setting = 0,
                2 => p.skip_setting = 1,
                3 => p.skip_setting = 2,
                _ => {}
            }
            match s.i("PlayableAct") {
                1 => p.playable = true,
                2 => p.playable = false,
                _ => {}
            }
            // `CustomFlagAct` 1 calls `0x00931A10`, empty in the retail exe.
        }
        // `0x009325B0` via `0x00E78D00`: a custom call. Type 0 with a string
        // starts that radio sequence (`0x0093B4A0` → `0x00938DB0`).
        4 => match s.i("CustomParamType") {
            0 => {
                if let (Some(name), Some(r)) = (s.get("CustomParamStrArg0").filter(|n| !n.is_empty()), radio) {
                    r.calls.push(name.to_string());
                    info!("cutscene: codec {name}");
                }
            }
            t => debug!("cutscene: custom call type {t} arg {} (`0x00DC1300`, not applied)", s.i("CustomParamIntArg0")),
        },
        t => debug!("cutscene: Control UnionType {t} (not applied)"),
    }
}

/// `0x00E7CDD0`: objects between two `PosAct` keys whose earlier key has
/// `PosInterAct` 1 (linear, `0x00E795B0`) or 2 (cardinal spline through
/// the keys around, `0x00E797A0`), weight through the key's acceleration
/// (`PosInterAccType`, `PosInterAccRate`, `PosInterDisplaceRate`):
/// (position, yaw) per object id.
fn pos_interpolation(ev: &Event, now: f32) -> HashMap<u32, (Option<Vec3>, Option<f32>)> {
    let mut out = HashMap::new();
    let mut ids: Vec<u32> = ev.seq("Move").iter().filter(|s| s.i("PosAct") != 0).map(|s| s.id).collect();
    ids.dedup();
    for id in ids {
        let keys: Vec<&Seq> = ev.seq("Move").iter().filter(|s| s.id == id && s.i("PosAct") != 0).collect();
        let (mut prev, mut cur, mut next, mut after) = (None, None, None, None);
        for k in &keys {
            if (ev.at(k) as f32) <= now {
                prev = cur;
                cur = Some(*k);
            } else if next.is_none() {
                next = Some(*k);
            } else if after.is_none() {
                after = Some(*k);
            }
        }
        let (Some(c), Some(n)) = (cur, next) else { continue };
        let kind = c.i("PosInterAct");
        if kind == 0 {
            continue;
        }
        let tc = now - ev.at(c) as f32;
        let tn = now - ev.at(n) as f32;
        let t = if tc - tn != 0.0 { tc / (tc - tn) } else { 1.0 };
        let rate = if c.has("PosInterAccRate") { c.f("PosInterAccRate") } else { 1.0 };
        let w = crate::event_camera::accelerate(c.i("PosInterAccType") as u8, t, rate, c.f("PosInterDisplaceRate"));
        let pos_of = |s: &Seq| -> (Option<Vec3>, Option<f32>) {
            let pos = s.v3("Pos").map(Vec3::from);
            let yaw = s.v3("Rot").map(|r| r[1]);
            match s.i("PosAct") {
                1 => (pos, yaw),
                2 => (pos, None),
                3 => (None, yaw),
                _ => (None, None),
            }
        };
        let (pc, yc) = pos_of(c);
        let (pn, yn) = pos_of(n);
        let v = match kind {
            1 => (
                pc.zip(pn).map(|(a, b)| a.lerp(b, w)),
                yc.zip(yn).map(|(a, b)| crate::event_camera::wrap_angle(crate::event_camera::wrap_angle(b - a) * w + a)),
            ),
            _ => {
                let (pp, yp) = prev.map_or((pc, yc), pos_of);
                let (pa, ya) = after.map_or((pn, yn), pos_of);
                let sp = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
                    let k = crate::event_camera::SPLINE_TENSION;
                    Vec3::new(crate::event_camera::spline(a.x, b.x, c.x, d.x, k, w), crate::event_camera::spline(a.y, b.y, c.y, d.y, k, w), crate::event_camera::spline(a.z, b.z, c.z, d.z, k, w))
                };
                let pos = match (pp.or(pc), pc, pn, pa.or(pn)) {
                    (Some(a), Some(b), Some(c), Some(d)) => Some(sp(a, b, c, d)),
                    _ => None,
                };
                let yaw = match (yp.or(yc), yc, yn, ya.or(yn)) {
                    (Some(a), Some(b), Some(c), Some(d)) => Some(crate::event_camera::spline(a, b, c, d, crate::event_camera::SPLINE_TENSION, w)),
                    _ => None,
                };
                (pos, yaw)
            }
        };
        out.insert(id, v);
    }
    out
}

/// `0x009321D0`: places an object (position and / or yaw; the rotation's
/// x / z stay the object's).
fn place(id: u32, pos: Option<Vec3>, yaw: Option<f32>, player: &mut PlayerQ, enemies: &mut EnemyQ, stage: Option<&crate::stage::StageInfo>, objects: &mut ObjectQ) {
    if pos.is_none() && yaw.is_none() {
        return;
    }
    match id {
        0x10010 => {
            if let Ok((mut ctl, mut ptf, ..)) = player.single_mut() {
                if let Some(pp) = pos {
                    ctl.body.pos = pp;
                }
                if let Some(y) = yaw {
                    ctl.yaw = y;
                }
                *ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw)).with_scale(ptf.scale);
            }
        }
        id if id >> 16 == 2 => {
            for (_, en, mut br, mut tf) in enemies.iter_mut() {
                if en.info.id != id {
                    continue;
                }
                if let Some(r) = br.ray_mut() {
                    if let Some(pp) = pos {
                        r.body.pos = pp;
                    }
                    if let Some(y) = yaw {
                        r.yaw = y;
                    }
                    *tf = Transform::from_translation(r.body.pos).with_rotation(Quat::from_rotation_y(r.yaw)).with_scale(tf.scale);
                } else {
                    if let Some(pp) = pos {
                        tf.translation = pp;
                    }
                    if let Some(y) = yaw {
                        tf.rotation = Quat::from_rotation_y(y);
                    }
                }
            }
        }
        id => {
            let Some(s) = stage else { return };
            let name = evn::object_name(id);
            for inst in s.object_instances.iter().filter(|i| i.id.eq_ignore_ascii_case(&name)) {
                if let Ok(mut t) = objects.get_mut(inst.entity) {
                    if let Some(pp) = pos {
                        t.translation = pp;
                    }
                    if let Some(y) = yaw {
                        t.rotation = Quat::from_rotation_y(y);
                    }
                }
            }
        }
    }
}

/// An object's (position, yaw) now.
fn object_place(id: u32, player: &PlayerQ, enemies: &EnemyQ) -> Option<(Vec3, f32)> {
    if id == 0x10010 {
        return player.single().ok().map(|(c, ..)| (c.body.pos, c.yaw));
    }
    enemies.iter().find(|(_, en, ..)| en.info.id == id).map(|(_, _, br, t)| br.ray().map_or((t.translation, t.rotation.to_euler(EulerRot::YXZ).0), |r| (r.body.pos, r.yaw)))
}

/// `0x00E80030`: one Move command. `interpolated`: `0x00E7CDD0` placed the
/// object this frame (its own `PosAct` is skipped, `0x00E79540`).
#[allow(clippy::too_many_arguments)]
fn fire_move(
    p: &mut Playing,
    s: &Seq,
    ev: &Event,
    interpolated: bool,
    vfs: &GameVfs,
    mot_cache: &mut HashMap<(String, String), Option<Arc<Mot>>>,
    player: &mut PlayerQ,
    enemies: &mut EnemyQ,
    stage: Option<&crate::stage::StageInfo>,
    objects: &mut ObjectQ,
    queue: &mut SoundQueue,
    now: f32,
) {
    let at = ev.at(s);
    let flag = s.i("Flag") as u32;
    // 1. The place (`0x00E76120` by `PosAct`).
    if !interpolated {
        let pos = s.v3("Pos").map(Vec3::from);
        let yaw = s.v3("Rot").map(|r| r[1]);
        let (pp, py) = match s.i("PosAct") {
            1 => (pos, yaw),
            2 => (pos, None),
            3 => (None, yaw),
            // 4: the yaw from the object's own matrix (no change here, *partial*).
            4 => (None, None),
            // 5: back to where the object was at the event's start.
            5 => p.start_places.get(&s.id).map_or((None, None), |(q, y)| (Some(*q), Some(*y))),
            // 6: onto another event object (`PosObjId` / `PosSubNo`).
            6 => object_place(s.i("PosObjId") as u32, player, enemies).map_or((None, None), |(q, y)| (Some(q), Some(y))),
            _ => (None, None),
        };
        place(s.id, pp, py, player, enemies, stage, objects);
    }
    // 2. `ScaleAct` 1: uniform scale `Scale.x` (`0x00A7CF90`).
    if s.i("ScaleAct") == 1 {
        if let Some(k) = s.v3("Scale").map(|v| v[0]) {
            if s.id == 0x10010 {
                if let Ok((_, mut t, ..)) = player.single_mut() {
                    t.scale = Vec3::splat(k);
                }
            } else {
                for (_, en, _, mut t) in enemies.iter_mut() {
                    if en.info.id == s.id {
                        t.scale = Vec3::splat(k);
                    }
                }
            }
        }
    }
    // 3. The motion (`0x00E7FBC0`).
    let act = s.i("MotionAct");
    if act != 0 {
        motion(p, s, at, act, flag, vfs, mot_cache, player, enemies, stage, queue, now);
    }
    // 4. `Flag` bit 4: the object's event routine `EventRno` (vtable +0x108).
    if flag & 0x10 != 0 {
        debug!("cutscene: {} EventRno {} (object routine, not applied)", evn::object_name(s.id), s.i("EventRno"));
    }
    // 5. `HideAct` 1 hide / 2 show (`0x00E70980`).
    match s.i("HideAct") {
        1 => {
            p.hidden.insert(s.id);
        }
        2 => {
            p.hidden.remove(&s.id);
        }
        _ => {}
    }
    if s.i("NullAct") != 0 {
        debug!("cutscene: {} NullAct {} (`0x00E6A1D0` mode, not applied)", evn::object_name(s.id), s.i("NullAct"));
    }
    // 6. `CollisionAct` 1 on / 2 off (`0x009333B0`; Raiden: all three kinds).
    if s.i("CollisionAct") != 0 {
        debug!("cutscene: {} collision {} type {} no {} (not applied)", evn::object_name(s.id), if s.i("CollisionAct") == 1 { "on" } else { "off" }, s.i("CollisionType"), s.i("CollisionNo"));
    }
}

/// The motion part of a Move command (`0x00E7FBC0`): `MotionAct` 1 / 4 /
/// 6 / 7 / 8 play (`0x00E7EBE0`; 4 = a layer motion: Raiden's face), 2 sets
/// the speed (`0x00E6A280`), 3 hands the object back (`0x00E70870`).
/// `Flag` bit 2 clears the motion flag `0x8000000` (meaning not traced: the
/// motions play once, as R-00's data needs — `pl0010_0022` of the waterway
/// event is a 37-frame step that must not repeat).
#[allow(clippy::too_many_arguments)]
fn motion(
    p: &mut Playing,
    s: &Seq,
    at: u32,
    act: i64,
    _flag: u32,
    vfs: &GameVfs,
    mot_cache: &mut HashMap<(String, String), Option<Arc<Mot>>>,
    player: &mut PlayerQ,
    enemies: &mut EnemyQ,
    stage: Option<&crate::stage::StageInfo>,
    queue: &mut SoundQueue,
    now: f32,
) {
    let (dat, name) = motion_of(s);
    let speed = if s.has("MotionSpeed") { s.f("MotionSpeed") } else { 1.0 };
    let first = s.f("StartFrame");
    let blend = s.f("InterFrame");
    let looping = false;
    match (s.id, act) {
        // Raiden's face (the event object pl0106, `MotResourceKind` 4: the
        // phase DAT).
        (0x10106, 1 | 4) => match load_mot(mot_cache, vfs, &dat, &name) {
            Some(m) => {
                if let Ok((.., parts)) = player.single() {
                    if let Some(face) = parts.0.iter().find(|q| q.name == "pl0106") {
                        p.face = Some(FaceMotion { motion: mgrr_anim::Motion::bind(&m, &face.part.skeleton), start: at, first_frame: first, speed });
                        info!("cutscene: Raiden's face plays {name}");
                    }
                }
            }
            None => warn!("cutscene: no face motion {name} in {dat}"),
        },
        (0x10106, 3 | 5) => p.face = None,
        // Raiden.
        (0x10010, 3) => {
            p.controlled.remove(&0x10010);
            p.motions.remove(&0x10010);
        }
        (0x10010, 2) => {
            if let Ok((mut ctl, ..)) = player.single_mut() {
                ctl.event_rate = speed;
            }
        }
        (0x10010, _) => {
            let Ok((mut ctl, ..)) = player.single_mut() else { return };
            if !p.took_raiden {
                for (_, se) in ctl.start_scripted(Act::Event) {
                    queue.post(se, crate::player::PLAYER_OBJECT, now);
                }
                p.took_raiden = true;
            }
            p.controlled.insert(0x10010);
            if ctl.lib.member(&format!("{name}.mot")).is_none() {
                if let Ok(bytes) = vfs.read(&dat) {
                    let _ = ctl.lib.add_dat(bytes);
                }
            }
            if ctl.script_motion(&name, blend, looping) {
                if let Some(t) = ctl.player.cur.as_mut() {
                    t.frame = first;
                }
                let base = yaw_frame(ctl.body.pos, ctl.yaw);
                // Root motion is absolute from the motion's frame 0: keep
                // the frame where the root sits at the start.
                let (r0, ry0) = ctl.player.cur.as_ref().map(|t| t.motion.sample_root(first)).unwrap_or_default();
                // `Origin` (ours, built events): the place is the motion's
                // origin (a partner motion in its partner's frame).
                let base = if s.i("Origin") != 0 { base } else { base * Mat4::from_rotation_y(-ry0.y) * Mat4::from_translation(-r0) };
                p.motions.insert(0x10010, ObjMotion { start: at, first_frame: first, speed, base, rigid: None, name: name.clone(), partner: (s.i("Partner") != 0).then(|| (s.i("Partner") as u32, s.i("PartnerBone") as i16)), fall: s.i("Fall") != 0 });
                info!("cutscene: Raiden plays {name}");
            } else {
                warn!("cutscene: Raiden has no motion {name} ({dat})");
            }
        }
        // Enemies (RAY: `em020a`).
        (id, _) if id >> 16 == 2 => {
            for (_, en, mut br, _) in enemies.iter_mut() {
                if en.info.id != id {
                    continue;
                }
                let Some(r) = br.ray_mut() else { continue };
                match act {
                    3 => {
                        r.end_event();
                        p.controlled.remove(&id);
                        p.motions.remove(&id);
                    }
                    2 => r.speed = speed,
                    _ => {
                        // RAY's motions are named after its first body (`Em0200_4f20`).
                        let short = name.split_once('_').map_or(name.clone(), |(_, n)| format!("Em0200_{n}"));
                        if r.script_motion(&short, blend / 60.0, speed) || r.script_motion(&name, blend / 60.0, speed) {
                            p.controlled.insert(id);
                            p.motions.insert(id, ObjMotion { start: at, first_frame: first, speed, base: yaw_frame(r.body.pos, r.yaw), rigid: None, name: short.clone(), partner: None, fall: false });
                            info!("cutscene: {} plays {short}", evn::object_name(id));
                        } else {
                            warn!("cutscene: {} has no motion {name}", evn::object_name(id));
                        }
                    }
                }
            }
        }
        // Placed stage objects (`ba0053`, the road's gate): moved rigidly by
        // the motion's bone 0 (DEVIATION: stage objects are not skinned here;
        // the gate's flaps on bones 1 / 2 do not fold).
        (id, _) if id >> 16 == 0xF || id >> 16 == 0x9 => {
            if act == 3 {
                p.motions.remove(&id);
                return;
            }
            let Some(m) = load_mot(mot_cache, vfs, &dat, &name) else {
                warn!("cutscene: no motion {name} in {dat}");
                return;
            };
            let get = |track: u8| m.records.iter().find(|r| r.bone == 0 && r.track == track).map(|r| r.curve.clone()).unwrap_or(Curve::Constant(0.0));
            let curves = Arc::new([get(0), get(1), get(2), get(3), get(4), get(5)]);
            let present = stage.is_some_and(|s| s.object_instances.iter().any(|i| i.id.eq_ignore_ascii_case(&evn::object_name(id))));
            info!("cutscene: {} plays {name}{}", evn::object_name(id), if present { "" } else { " (not placed in this stage)" });
            p.motions.insert(id, ObjMotion { start: at, first_frame: first, speed, base: Mat4::IDENTITY, rigid: Some(curves), name, partner: None, fall: false });
        }
        (id, _) => debug!("cutscene: {} {name} (not played)", evn::object_name(id)),
    }
}

/// The objects the event's motions carry, after the commands.
fn carry_objects(p: &mut Playing, world: Option<&CollisionWorld>, player: &mut PlayerQ, enemies: &EnemyQ, stage: Option<&crate::stage::StageInfo>, objects: &mut ObjectQ) {
    if let Ok((mut ctl, mut ptf, ..)) = player.single_mut() {
        if let Some((pid, bone)) = p.motions.get(&0x10010).and_then(|m| m.partner) {
            for (_, en, br, _) in enemies.iter() {
                if let (true, Some(r)) = (en.info.id == pid, br.ray()) {
                    if let Some(m) = r.bone_world(bone) {
                        let pos = m.w_axis.truncate();
                        let z = m.z_axis.truncate();
                        let yaw = if z.x * z.x + z.z * z.z > 1e-6 { z.x.atan2(z.z) } else { r.yaw };
                        ctl.body.pos = pos;
                        ctl.body.vel_y = 0.0;
                        ctl.yaw = yaw;
                        *ptf = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)).with_scale(ptf.scale);
                    }
                }
            }
        } else if let Some(m) = p.motions.get(&0x10010) {
            if let Some(t) = ctl.player.cur.as_ref().filter(|t| t.name.eq_ignore_ascii_case(&m.name)) {
                // A looping motion carries on from where each lap ended.
                let (end_t, end_r) = t.motion.sample_root(t.last_frame());
                let lap = Mat4::from_translation(end_t) * Mat4::from_rotation_y(end_r.y);
                let mut base = m.base;
                for _ in 0..t.loops.min(10_000) {
                    base *= lap;
                }
                let (tr, rot) = t.motion.sample_root(t.frame);
                let mut world_pos = base.transform_point3(tr);
                if m.fall {
                    let t_s = p.frame.saturating_sub(m.start) as f32 / GameClock::HZ;
                    let y0 = m.base.w_axis.y;
                    let y = y0 - 0.5 * crate::player::physics::GRAVITY * t_s * t_s;
                    let probe = Vec3::new(world_pos.x, y0, world_pos.z);
                    let ground = world.and_then(|w| crate::player::physics::ground_distance(w, probe, 80.0)).map(|d| y0 - d);
                    world_pos.y = ground.map_or(y, |g| y.max(g));
                }
                let (_, base_rot, _) = base.to_scale_rotation_translation();
                let (by, _, _) = base_rot.to_euler(EulerRot::YXZ);
                ctl.body.pos = world_pos;
                ctl.body.vel_y = 0.0;
                ctl.yaw = by + rot.y;
                *ptf = Transform::from_translation(world_pos).with_rotation(Quat::from_rotation_y(ctl.yaw)).with_scale(ptf.scale);
            }
        }
    }
    for (id, m) in &p.motions {
        if let Some(curves) = &m.rigid {
            let f = m.first_frame + (p.frame.saturating_sub(m.start)) as f32 * m.speed;
            let tr = Vec3::new(curves[0].sample(f), curves[1].sample(f), curves[2].sample(f));
            let rot = Quat::from_euler(EulerRot::ZYX, curves[5].sample(f), curves[4].sample(f), curves[3].sample(f));
            if let Some(s) = stage {
                let name = evn::object_name(*id);
                for (i, inst) in s.object_instances.iter().enumerate() {
                    if inst.id.eq_ignore_ascii_case(&name) {
                        if let Ok(mut t) = objects.get_mut(inst.entity) {
                            *t = Transform::from_matrix(inst.transform * Mat4::from_rotation_translation(rot, tr));
                        }
                        if !p.moved_objects.iter().any(|(j, _)| *j == i) {
                            p.moved_objects.push((i, inst.transform));
                        }
                    }
                }
            }
        }
    }
}

/// `0x00E7C490`: one Effect command. `EffAct` 1 starts `EffEstId` of the
/// resource `EffResourceKind` / `EffResourceNo` (`0x00E69D70`) at the
/// launching object (`PartsAct`: on its bone `EffPartsNo`) in slot
/// `EffCode`, 2 ends that slot (`VanishTime` 0: at once, else fading,
/// `0x00E70450`); not while skipping. `SstAct` 1 / 2 turns a room effect
/// area on / off (`0x009318C0` / `0x009318E0`), 3 resets it (`0x00D81F30`).
fn exec_effect(p: &mut Playing, s: &Seq, skipping: bool, fx: Option<&mut crate::fx::Effects>, packs: Option<&crate::enemy::EnemyPacks>, player: &PlayerQ, enemies: &EnemyQ) {
    let slot = s.i("EffCode") as u8;
    let owner = EFFECT_OWNER | slot as u64;
    let mut fx = fx;
    if !skipping {
        match s.i("EffAct") {
            1 => {
                let data = s.i("EffResourceNo") as u32;
                let est = s.i("EffEstId") as u32;
                let bone = (s.i("PartsAct") != 0).then(|| s.i("EffPartsNo") as i16);
                let at = object_frame(s.id, p, bone, player, enemies);
                match (fx.as_deref_mut(), packs.and_then(|k| k.by_object.get(&data).copied())) {
                    (Some(f), Some(pack)) => {
                        if f.spawn_owned(pack, est, at, Some(owner)) {
                            p.effect_slots.insert(slot);
                        }
                        info!("cutscene: effect {data:#x}:{est} slot {slot}");
                    }
                    _ => debug!("cutscene: effect {data:#x}:{est} kind {} (no pack loaded)", s.i("EffResourceKind")),
                }
            }
            2 => {
                if let Some(f) = fx.as_deref_mut() {
                    if s.i("VanishTime") == 0 {
                        f.kill_owner(owner);
                    } else {
                        f.stop_owner(owner);
                    }
                }
                p.effect_slots.remove(&slot);
            }
            _ => {}
        }
    }
    let area = s.i("SstAreaNo") as u32;
    let on = match s.i("SstAct") {
        1 => Some(true),
        2 | 3 => Some(false),
        _ => None,
    };
    if let (Some(on), Some(room)) = (on, fx.and_then(|f| f.room.as_mut())) {
        room.effects.forced.retain(|(a, _)| *a != area);
        room.effects.forced.push((area, on));
        info!("cutscene: room effect area {area} {}", if on { "on" } else { "off" });
    }
    if s.i("MotSeqAct") != 0 {
        debug!("cutscene: motion EffectTrack {} on {} (`0x00E36B50`, not applied)", if s.i("MotSeqAct") == 1 { "on" } else { "off" }, evn::object_name(s.id));
    }
}

/// `0x00E7C560` / `0x00E7E9C0`: the Graphic records reached so far (in file
/// order, up to the first not reached). `UnionType` 0: the last with
/// `RateEaseAct` sets the rate: time since it / `RateEaseFrame` (clamped;
/// 1 at once with 0 frames), turned around with `RateEaseAct` 2.
/// `UnionType` 2: the last without `FadeFlag` bit 0 fades the screen from
/// `BeginColor` to `EndColor` over `FadeTime`, unless its `SetAct` is 1.
fn graphic(p: &mut Playing, ev: &Event, now: f32) {
    let mut ease = None;
    let mut fade = None;
    for s in ev.seq("Graphic") {
        if ev.at(s) as f32 > now {
            break;
        }
        match s.i("UnionType") {
            0 if s.i("RateEaseAct") != 0 => ease = Some(s),
            2 if s.i("FadeFlag") & 1 == 0 => fade = Some(s),
            _ => {}
        }
    }
    let mut rate = 1.0;
    if let Some(s) = ease {
        let frames = s.f("RateEaseFrame");
        if frames > 0.0 {
            rate = ((now - ev.at(s) as f32) / frames).clamp(0.0, 1.0);
        }
        if s.i("RateEaseAct") == 2 {
            rate = 1.0 - rate;
        }
    }
    p.graphic_rate = rate;
    p.fade = fade.filter(|s| s.i("SetAct") != 1).and_then(|s| {
        let frames = s.f("FadeTime");
        let f = if frames > 0.0 { ((now - ev.at(s) as f32) / frames).clamp(0.0, 1.0) } else { 1.0 };
        // Colours as stored: (A, R, G, B) bytes (`0x00EC1AB0`'s ARGB).
        let b = s.floats("BeginColor");
        let e = s.floats("EndColor");
        if b.len() < 4 || e.len() < 4 {
            return None;
        }
        let c = |k: usize| (b[k] * (1.0 - f) + e[k] * f) / 255.0;
        let a = c(0);
        (a > 0.0).then(|| [c(1), c(2), c(3), a])
    });
}

/// The `<Filter>` of the event's own graphic setting (`ev%04x_00.gad`).
fn event_dof(ev: &Event) -> Option<mgrr_stage::gad::DofBlock> {
    let (_, bytes) = ev.extra.iter().find(|(n, _)| n.to_ascii_lowercase().ends_with("_00.gad"))?;
    let works = mgrr_stage::gad::GadWork::parse_all(bytes).ok()?;
    works.iter().find_map(|w| w.dof)
}

fn event_filter(ev: &Event) -> Option<crate::render::filter::FilterGpu> {
    let (_, bytes) = ev.extra.iter().find(|(n, _)| n.to_ascii_lowercase().ends_with("_00.gad"))?;
    let works = mgrr_stage::gad::GadWork::parse_all(bytes).ok()?;
    works.iter().find_map(|w| w.filter.as_ref()).map(crate::render::filter::FilterGpu::from_gad)
}

/// `0x00A28C40`'s rule on the filter: stage + (event − stage) × rate
/// (constants and tone curve; no stage filter = the event's alone).
fn blend_filter(stage: Option<&crate::render::filter::FilterGpu>, event: &crate::render::filter::FilterGpu, rate: f32) -> crate::render::filter::FilterGpu {
    let Some(s) = stage else { return event.clone() };
    let mut out = s.clone();
    // A blend of two curves: kept as blended, not rebuilt or adapted
    // (`render::exposure::drive_exposure`).
    out.work = None;
    for (o, e) in out.constants.iter_mut().zip(&event.constants) {
        *o += (*e - *o) * rate;
    }
    out.glare = out.glare.lerp(&event.glare, rate);
    for (o, e) in out.lut.iter_mut().zip(&event.lut) {
        *o = (*o as f32 + (*e as f32 - *o as f32) * rate).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Raiden's face part back to frame 0 of its own default motion.
fn restore_face(vfs: &GameVfs, parts: &mut crate::player::PlayerParts) {
    let Some(face) = parts.0.iter_mut().find(|q| q.name == "pl0106") else { return };
    let Ok(bytes) = vfs.read("pl/pl0106.dat") else { return };
    let Some(m) = mgrr_formats::dat::Dat::parse(&bytes).ok().and_then(|d| d.get("pl0106_0000.mot").and_then(|b| Mot::parse(b).ok())) else { return };
    let m = mgrr_anim::Motion::bind(&m, &face.part.skeleton);
    face.part.apply_motion(&m, 0.0);
}

/// `pha/<phase>.dat` → `<phase>.evn` → `ev%04x.evn` (cached).
fn load_event(cs: &mut Cutscenes, vfs: &GameVfs, stage: Option<&crate::stage::StageInfo>, id: u32, room: bool) -> Option<Arc<Event>> {
    if let Some(e) = cs.cache.get(&id) {
        return Some(e.clone());
    }
    if room {
        warn!("cutscene {id:#x}: room events are not loaded yet");
    }
    let phase = stage?.desc.phase.clone()?;
    if !cs.phase_loaded {
        cs.phase_loaded = true;
        let path = format!("pha/{phase}.dat");
        if let Ok(bytes) = vfs.read(&path) {
            if let Some(evn_bytes) = mgrr_formats::dat::Dat::parse(&bytes).ok().and_then(|d| d.get(&format!("{phase}.evn")).map(<[u8]>::to_vec)) {
                cs.phase_dat = evn::phase_events(&evn_bytes).unwrap_or_default();
            }
        }
        info!("cutscene: {} phase events in {phase}.evn", cs.phase_dat.len());
    }
    let bytes = cs.phase_dat.iter().find(|(i, _)| *i == id)?.1.clone();
    match Event::parse(&bytes) {
        Ok(e) => {
            let e = Arc::new(e);
            cs.cache.insert(id, e.clone());
            Some(e)
        }
        Err(err) => {
            warn!("cutscene {id:#x}: {err}");
            None
        }
    }
}

/// RAY's scripted end after the free cut (`Em020a` units `0x8B` / `0x94`:
/// `Em0200_90a4` with Raiden's partner motion `Pl0010_90a4`, both in
/// `em020a.dat`): Raiden's motion from RAY's frame and the camera of its
/// bones `0x7000` / `0x7001` (an event built like an `.evn`: one cut, a
/// motion camera, Raiden's move, RAY's effect `em0200` 149 — the embers of
/// `Em0200_90a4_0_seq`'s `EffectTrack`).
pub fn ray_end_event(ray_pos: Vec3, ray_yaw: f32) -> Event {
    const RAY2: u32 = 0x2020A;
    let a = |kv: &[(&str, String)]| kv.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<Vec<_>>();
    let seq = |id: u32, attrs: Vec<(String, String)>| Seq { id, sub_no: 0, cut: 0, frame: 0, flag: 0, skip_act: 0, pass_act: 0, length: 0, attrs };
    let pos = format!("{} {} {}", ray_pos.x, ray_pos.y, ray_pos.z);
    let rot = format!("0 {ray_yaw} 0");
    let camera = seq(
        evn::SYSTEM_ID,
        a(&[
            ("Type", "1".into()),
            // Bit 0: in the parent's (Raiden's) frame, like cf01's keys.
            ("Flag", "1".into()),
            ("MotResourceKind", "2".into()),
            ("MotResourceNo", RAY2.to_string()),
            ("MotObjId", "65552".into()),
            ("MotionNo", (0x90A4).to_string()),
            ("ParentId", "65552".into()),
        ]),
    );
    let raiden = seq(
        0x10010,
        a(&[
            ("Flag", "3".into()),
            ("PosAct", "1".into()),
            ("Pos", pos),
            ("Rot", rot),
            ("MotionAct", "1".into()),
            ("MotResourceKind", "2".into()),
            ("MotResourceNo", RAY2.to_string()),
            ("MotObjId", "65552".into()),
            ("MotionNo", (0x90A4).to_string()),
            ("InterFrame", "0".into()),
            ("Origin", "1".into()),
            ("Fall", "1".into()),
        ]),
    );
    let embers = seq(RAY2, a(&[("EffAct", "1".into()), ("EffResourceNo", (0x20200).to_string()), ("EffEstId", "149".into())]));
    Event {
        cuts: vec![651],
        play_rate: 60,
        objects: Vec::new(),
        end_camera_frames: 30,
        seqs: vec![("Move".into(), vec![raiden]), ("Camera".into(), vec![camera]), ("Effect".into(), vec![embers])],
        extra: Vec::new(),
    }
}

/// A cut face that glows hot (RAY's halves after the free cut, ref.: the
/// split's orange-hot inside). DEVIATION / inferred: the exe's cut-face
/// heat (`ModelCutCtrl_callCutFaceEffect`) is not traced; the cap surfaces
/// of the piece are drawn with an emissive orange material that cools down.
#[derive(Component, Debug, Default)]
pub struct HotCut {
    pub age: f32,
    pub material: Option<Handle<StandardMaterial>>,
}

/// Seconds a hot cut face keeps its full glow, then cools over as long again.
pub const HOT_SECONDS: f32 = 14.0;

/// Swaps the cap draws of `HotCut` pieces to the glowing material and cools it.
pub fn hot_cuts(
    mut pieces: Query<(&crate::blade::pieces::Piece, &Children, &mut HotCut)>,
    mut draws: Query<(Entity, &MeshMaterial3d<crate::render::material::D3dMaterial>)>,
    d3d: Res<Assets<crate::render::material::D3dMaterial>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    for (piece, children, mut hot) in &mut pieces {
        hot.age += 1.0 / GameClock::HZ;
        let heat = if hot.age < HOT_SECONDS { 1.0 } else { (2.0 - hot.age / HOT_SECONDS).max(0.0) };
        if hot.material.is_none() {
            let Some(cap) = piece.cap.material.and_then(|m| piece.model.materials.get(m as usize)) else { continue };
            // The cut-surface material's texture, tinted hot.
            let tex = d3d.get(cap).and_then(|m| m.s0.clone());
            let h = mats.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.45, 0.12),
                base_color_texture: tex.clone(),
                emissive: LinearRgba::rgb(9.0, 2.6, 0.45),
                emissive_texture: tex,
                unlit: true,
                ..default()
            });
            for c in children.iter() {
                if let Ok((e, m)) = draws.get_mut(c) {
                    if &m.0 == cap {
                        commands.entity(e).remove::<MeshMaterial3d<crate::render::material::D3dMaterial>>().insert(MeshMaterial3d(h.clone()));
                    }
                }
            }
            hot.material = Some(h);
        }
        if let Some(mut m) = hot.material.as_ref().and_then(|h| mats.get_mut(h)) {
            let k = 0.25 + 0.75 * heat;
            m.base_color = Color::srgb(1.0 * k + 0.2 * (1.0 - k), 0.45 * k + 0.18 * (1.0 - k), 0.12 * k + 0.16 * (1.0 - k));
            m.emissive = LinearRgba::rgb(9.0 * heat, 2.6 * heat, 0.45 * heat);
        }
    }
}

/// An event object's frame now: its motion's base (objects carried by the
/// event) or its live frame, on bone `bone` when given (`PartsAct`).
fn object_frame(id: u32, p: &Playing, bone: Option<i16>, player: &PlayerQ, enemies: &EnemyQ) -> Mat4 {
    if let Some(b) = bone {
        if id == 0x10010 {
            if let Ok((_, t, anim, _)) = player.single() {
                if let Some(m) = anim.bone_world(b) {
                    return t.to_matrix() * m;
                }
            }
        }
        for (_, en, br, _) in enemies.iter() {
            if let (true, Some(m)) = (en.info.id == id, br.ray().and_then(|r| r.bone_world(b))) {
                return m;
            }
        }
    }
    if let Some(m) = p.motions.get(&id).filter(|m| m.rigid.is_none()) {
        return m.base;
    }
    live_frame(id, player, enemies)
}

/// An object's frame now (position + yaw): Raiden's body, RAY's body, an
/// enemy's transform.
fn live_frame(id: u32, player: &PlayerQ, enemies: &EnemyQ) -> Mat4 {
    if id == 0x10010 {
        if let Ok((ctl, ..)) = player.single() {
            return yaw_frame(ctl.body.pos, ctl.yaw);
        }
    }
    for (_, en, br, t) in enemies.iter() {
        if en.info.id == id {
            if let Some(r) = br.ray() {
                return yaw_frame(r.body.pos, r.yaw);
            }
            return t.to_matrix();
        }
    }
    Mat4::IDENTITY
}

/// The swing axis of an arc key (`0x00E7F6C0` / `0x00E7F890`): (0, 1, 0),
/// turned by the matrix of the key's position parent (`InterType` 3, when
/// `PosParentType` ≠ 0) or target parent (`InterType` 4, `0x00E749D0`:
/// `TargetParentType` 3 = the position's parent). Motion keys have no
/// parent fields there: world up.
fn arc_axis(k: &CamKey, player: &PlayerQ, enemies: &EnemyQ) -> Vec3 {
    let s = &k.seq;
    if k.kind != 0 {
        return Vec3::Y;
    }
    let (kind, id) = if k.inter_type == 3 || s.i("TargetParentType") == 3 {
        (s.i("PosParentType"), s.i("PosParentId"))
    } else {
        (s.i("TargetParentType"), s.i("TargetParentId"))
    };
    if kind == 0 {
        return Vec3::Y;
    }
    live_frame(id as u32, player, enemies).transform_vector3(Vec3::Y).try_normalize().unwrap_or(Vec3::Y)
}

/// `0x00E7E590`: a camera key's own view at event frame `now` (by `Type`).
fn eval_key(k: &CamKey, now: f32, start: CamView, player: &PlayerQ, enemies: &EnemyQ) -> CamView {
    let s = &k.seq;
    let jig = |mut v: CamView| {
        v.jiggle_speed = s.f("JiggleSpeed");
        v.hand_jiggle = s.f("HandJiggleRate");
        v.roll_jiggle = s.f("RollJiggleRate");
        v
    };
    match k.kind {
        // `0x00E7BD30`: fixed; `Fovy` only with `Flag` bit 0.
        0 => {
            let mut eye = s.v3("Pos").map(Vec3::from).unwrap_or(Vec3::ZERO);
            let mut target = s.v3("Target").map(Vec3::from).unwrap_or(eye + Vec3::Z);
            let fov = if k.flag & 1 != 0 && s.has("Fovy") { s.f("Fovy") } else { DEFAULT_FOV };
            // Parents (`0x00E787E0` position, `0x00E78740` target; 3 = the position's).
            let pos_type = s.i("PosParentType");
            let apply = |v: Vec3, kind: i64, id: u32| -> Vec3 {
                match kind {
                    1 => v + live_frame(id, player, enemies).w_axis.truncate(),
                    2 => live_frame(id, player, enemies).transform_point3(v),
                    _ => v,
                }
            };
            eye = apply(eye, pos_type, s.i("PosParentId") as u32);
            let (tt, tid) = match s.i("TargetParentType") {
                3 => (pos_type, s.i("PosParentId") as u32),
                t => (t, s.i("TargetParentId") as u32),
            };
            target = apply(target, tt, tid);
            jig(CamView { eye, target, roll: s.f("Roll"), fov, jiggle_speed: 0.0, hand_jiggle: 0.0, roll_jiggle: 0.0 })
        }
        // `0x00E7BF90`: a motion's camera bones at (time since the key −
        // `StartFrame`) × the event time rate, clamped at 0, in the parent
        // object's frame with `Flag` bit 0 (the parent's tilt added to the
        // roll is not applied: *partial*).
        1 => {
            let Some(m) = &k.motion else { return start };
            let f = (now - k.at - s.f("StartFrame")).max(0.0);
            let (e, t, fov) = m.at(f);
            let (e, t) = if k.flag & 1 != 0 {
                let pf = live_frame(s.i("ParentId") as u32, player, enemies);
                (pf.transform_point3(e), pf.transform_point3(t))
            } else {
                (e, t)
            };
            jig(CamView::new(e, t, fov.unwrap_or(DEFAULT_FOV)))
        }
        // 2: the view at the event's start; 3 / 4: the game camera (DEVIATION:
        // its view at the event's start).
        _ => jig(start),
    }
}
