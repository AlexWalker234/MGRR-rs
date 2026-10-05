//! In-engine cutscenes: the game's events (`.evn`, `docs/cutscenes.md`)
//! played in the stage — cuts, a camera per command (fixed or carried by a
//! motion's camera bones `0x7000` eye / `0x7001` target / track 15 FOV),
//! object motions (Raiden, RAY, placed stage objects), effects, sounds,
//! codec calls, the end blend back to the game camera, skip.
//!
//! Requests come from the phase triggers (`cActRoomEvent`, `0x00C7F450` →
//! `0x00C1D810`: `pha/<phase>.dat` → `<phase>.evn` → `ev%04x.evn`) through
//! `movie::SceneCalls`, and from scripted fights (`crate::boss`: RAY's end).
//!
//! The exe's event classes (`Event::SeqDataHolderType<Event::CameraSeq>` …,
//! readers `0x00E6D7C0` camera, `0x00E73540` move, `0x00E6D070` objects,
//! `0x00E73020` effect, `0x00E73B80` sound, `0x00E6DE90` control,
//! `0x00E6E4A0` graphic, `0x00E6EE60` state) give the fields. The camera is
//! the exe's evaluator (`crate::event_camera`, traced from `0x00E7FE20`).

use crate::audio::{GameAudio, SoundQueue};
use crate::camera::GameCamera;
use crate::collision::CollisionWorld;
use crate::enemy::brain::Brain;
use crate::enemy::Enemy;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::player::controller::{Act, Controller};
use crate::player::Player;
use bevy::prelude::*;
use mgrr_formats::evn::{self, Event, Seq};
use crate::event_camera::{CamCurves, CamKey, CamView, DEFAULT_FOV};
use mgrr_formats::mot::{Curve, Mot};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The view a cutscene imposes: (eye, target, vertical FOV radians) and its
/// weight over the game camera (1 = hard override; < 1 while blending back).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CutsceneCamera {
    pub view: Option<(Vec3, Vec3, f32)>,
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

/// A playing event.
pub struct Playing {
    pub id: u32,
    pub ev: Arc<Event>,
    /// 60 Hz frames since the start.
    pub frame: u32,
    pub total: u32,
    /// Fired commands: (kind index, command index).
    fired: HashSet<(usize, usize)>,
    /// The event object's camera keys (`CameraSeq` of `0x7F0000`, file order).
    cam_keys: Vec<CamKey>,
    /// The key shown last and the one shown before it (`InterTarget` 2).
    cam_shown: Option<usize>,
    cam_before: Option<usize>,
    /// The game camera's view when the event started.
    start_view: Option<(Vec3, Vec3, f32)>,
    /// Last view shown (the end blend starts from it).
    last_view: Option<(Vec3, Vec3, f32)>,
    motions: HashMap<u32, ObjMotion>,
    /// Raiden is driven by the event.
    took_raiden: bool,
    /// Placed stage objects moved by the event (instance index, original transform).
    moved_objects: Vec<(usize, Mat4)>,
    pub skipped: bool,
}

/// The event player.
#[derive(Resource, Default)]
pub struct Cutscenes {
    /// Phase events to play: (id, room event).
    pub requests: Vec<(u32, bool)>,
    pub playing: Option<Playing>,
    /// Ids of the events that ended (the boss flow waits for them).
    pub finished: Vec<u32>,
    /// The end blend back to the game camera: (from view, frames left, total).
    end_blend: Option<((Vec3, Vec3, f32), u32, u32)>,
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

/// The DAT holding a command's motion (`MotResourceKind` 2: the object
/// `MotResourceNo`'s own DAT; 4: the phase DAT `MotResourceNo` (`0xA15`);
/// else the launching object's) and the motion's name (`MotObjId`'s prefix +
/// `MotionNo` / `MotionNo0` in hex).
fn motion_of(s: &Seq) -> (String, String) {
    let no = if s.has("MotionNo0") { s.i("MotionNo0") } else { s.i("MotionNo") } as u32;
    let obj = if s.has("MotObjId") && s.i("MotObjId") != 0 { s.i("MotObjId") as u32 } else { s.id };
    let name = format!("{}_{no:04x}", evn::object_name(obj));
    let dat = match s.i("MotResourceKind") {
        2 => dat_of(&evn::object_name(s.i("MotResourceNo") as u32)),
        4 => format!("pha/p{:03x}.dat", s.i("MotResourceNo")),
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


/// One tick of the event player (after the player and the boss flow, so
/// its placements win).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn cutscene_tick(
    mut cs: ResMut<Cutscenes>,
    mut cam_out: ResMut<CutsceneCamera>,
    (clock, vfs, stage, input, cli): (Res<GameClock>, Res<GameVfs>, Option<Res<crate::stage::StageInfo>>, Res<GameInput>, Res<crate::cli::Cli>),
    world: Option<ResMut<CollisionWorld>>,
    mut player: Query<(&mut Controller, &mut Transform), With<Player>>,
    mut enemies: Query<(&Enemy, &mut Brain, &mut Transform), Without<Player>>,
    mut objects: Query<&mut Transform, (Without<Player>, Without<Enemy>, Without<GameCamera>)>,
    cams: Query<(&Transform, &Projection), (With<GameCamera>, Without<Player>, Without<Enemy>)>,
    (mut queue, audio, mut fx, mut radio): (ResMut<SoundQueue>, Option<Res<GameAudio>>, Option<ResMut<crate::fx::Effects>>, Option<ResMut<crate::radio::Radio>>),
    (ui, packs): (Option<ResMut<crate::ui::UiState>>, Option<Res<crate::enemy::EnemyPacks>>),
) {
    let cs = &mut *cs;
    let now = clock.seconds();
    // `--cutscene id@seconds`.
    for spec in &cli.cutscene {
        let (id, at) = spec.split_once('@').unwrap_or((spec.as_str(), "0"));
        let tick = (at.trim().parse::<f32>().unwrap_or(0.0) * GameClock::HZ).round() as u64;
        if let (Ok(id), true) = (u32::from_str_radix(id.trim().trim_start_matches("ev"), 16), clock.tick == tick) {
            cs.requests.push((id, false));
        }
    }
    let mut world = world;
    // --- The end blend back to the game camera ---
    if let Some((view, left, total)) = cs.end_blend {
        let w = left as f32 / total.max(1) as f32;
        *cam_out = CutsceneCamera { view: Some(view), weight: ease(w, 1) };
        cs.end_blend = if left > 1 { Some((view, left - 1, total)) } else { None };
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
                        cs.playing = Some(Playing {
                            id,
                            ev,
                            frame: 0,
                            total,
                            fired: HashSet::new(),
                            cam_keys: Vec::new(),
                            cam_shown: None,
                            cam_before: None,
                            start_view,
                            last_view: start_view,
                            motions: HashMap::new(),
                            took_raiden: false,
                            moved_objects: Vec::new(),
                            skipped: false,
                        });
                        cs.end_blend = None;
                        // The camera keys (`0x7F0000`'s `CameraSeq`) and their motions.
                        let ev = cs.playing.as_ref().unwrap().ev.clone();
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
    // The gauges hide during an event (the subtitles stay: codec lines run
    // over them).
    if let Some(mut ui) = ui {
        if let Some(h) = ui.hud.as_mut() {
            h.layout.tint[3] = 0.0;
        }
        ui.hide_boss = true;
    }

    // --- Skip (the event pause menu's skip; Esc / B) ---
    if !cli.capture() && input.has(UiAction::Cancel) && p.frame > 10 {
        info!("cutscene ev{:04x}: skipped at frame {}", p.id, p.frame);
        p.skipped = true;
        p.frame = p.total;
    }

    // --- Fire the commands of this frame (moves first: a camera on an
    // object placed in the same frame sees it placed) ---
    let mut order: Vec<usize> = (0..ev.seqs.len()).collect();
    order.sort_by_key(|&k| ev.seqs[k].0 != "Move");
    for k in order {
        let (kind, list) = &ev.seqs[k];
        for (i, s) in list.iter().enumerate() {
            let at = ev.at(s);
            if at > p.frame || p.fired.contains(&(k, i)) {
                continue;
            }
            p.fired.insert((k, i));
            if p.skipped && kind != "Move" {
                continue;
            }
            match kind.as_str() {
                "Camera" => {}
                "Move" => {
                    fire_move(p, s, at, &vfs, &mut cs.mot_cache, &mut player, &mut enemies, stage.as_deref(), &mut queue, now);
                }
                "Effect" => {
                    if s.i("SstAct") != 0 {
                        // A room effect area on (`SstRoomNo` 0xA00 = ra00, `SstAreaNo`).
                        let area = s.i("SstAreaNo") as u32;
                        if let Some(room) = fx.as_mut().and_then(|f| f.room.as_mut()) {
                            room.effects.forced.retain(|(a, _)| *a != area);
                            room.effects.forced.push((area, true));
                            info!("cutscene: room effect area {area} on");
                        }
                    }
                    if s.i("EffAct") != 0 {
                        // An object's effect (`EffResourceNo` = its effect data id,
                        // `EffEstId`) at the launching object.
                        let data = s.i("EffResourceNo") as u32;
                        let est = s.i("EffEstId") as u32;
                        let at = object_frame(s.id, p, &player, &enemies);
                        match (fx.as_mut(), packs.as_ref().and_then(|k| k.by_object.get(&data).copied())) {
                            (Some(f), Some(pack)) => {
                                f.spawn(pack, est, at);
                                info!("cutscene: effect {data:#x}:{est}");
                            }
                            _ => debug!("cutscene: effect {data:#x}:{est} (no pack loaded)"),
                        }
                    }
                }
                "Se" => {
                    let id = s.i("SeEventId0") as u32;
                    if id != 0 {
                        if let Some(a) = audio.as_ref() {
                            a.lock().post_event(id, 0);
                        }
                    }
                }
                "Bgm" => {
                    let id = s.i("BgmEventId0") as u32;
                    if id != 0 {
                        if let Some(a) = audio.as_ref() {
                            let ok = a.lock().post_event(id, 0);
                            debug!("cutscene: bgm event {id} {}", if ok { "posted" } else { "not in banks" });
                        }
                    }
                }
                // `UnionType` 4 = a custom call: R-00's start a codec sequence
                // (`CustomParamStrArg0` "pa15_008", *inferred* from the name).
                "Control" if s.i("UnionType") == 4 => {
                    if let (Some(name), Some(r)) = (s.get("CustomParamStrArg0").filter(|n| !n.is_empty()), radio.as_mut()) {
                        r.calls.push(name.to_string());
                        info!("cutscene: codec {name}");
                    }
                }
                _ => {}
            }
        }
    }

    // --- Objects: motions carry them (root motion from where they started) ---
    if let Ok((mut ctl, mut ptf)) = player.single_mut() {
        if let Some((pid, bone)) = p.motions.get(&0x10010).and_then(|m| m.partner) {
            for (en, br, _) in enemies.iter() {
                if let (true, Some(r)) = (en.info.id == pid, br.ray()) {
                    if let Some(m) = r.bone_world(bone) {
                        let pos = m.w_axis.truncate();
                        let z = m.z_axis.truncate();
                        let yaw = if z.x * z.x + z.z * z.z > 1e-6 { z.x.atan2(z.z) } else { r.yaw };
                        ctl.body.pos = pos;
                        ctl.body.vel_y = 0.0;
                        ctl.yaw = yaw;
                        *ptf = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
                    }
                }
            }
        } else if let Some(m) = p.motions.get(&0x10010) {
            if let Some(t) = ctl.player.cur.as_ref().filter(|t| t.name.eq_ignore_ascii_case(&m.name)) {
                let (tr, rot) = t.motion.sample_root(t.frame);
                let mut world_pos = m.base.transform_point3(tr);
                if m.fall {
                    let t_s = p.frame.saturating_sub(m.start) as f32 / GameClock::HZ;
                    let y0 = m.base.w_axis.y;
                    let y = y0 - 0.5 * crate::player::physics::GRAVITY * t_s * t_s;
                    let probe = Vec3::new(world_pos.x, y0, world_pos.z);
                    let ground = world.as_deref().and_then(|w| crate::player::physics::ground_distance(w, probe, 80.0)).map(|d| y0 - d);
                    world_pos.y = ground.map_or(y, |g| y.max(g));
                }
                let (_, base_rot, _) = m.base.to_scale_rotation_translation();
                let (by, _, _) = base_rot.to_euler(EulerRot::YXZ);
                ctl.body.pos = world_pos;
                ctl.body.vel_y = 0.0;
                ctl.yaw = by + rot.y;
                *ptf = Transform::from_translation(world_pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
            }
        }
    }
    for (id, m) in &p.motions {
        if let Some(curves) = &m.rigid {
            let f = m.first_frame + (p.frame.saturating_sub(m.start)) as f32 * m.speed;
            let tr = Vec3::new(curves[0].sample(f), curves[1].sample(f), curves[2].sample(f));
            let rot = Quat::from_euler(EulerRot::ZYX, curves[5].sample(f), curves[4].sample(f), curves[3].sample(f));
            if let Some(s) = stage.as_deref() {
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

    // --- The camera ---
    let start = p.start_view.map_or(CamView::new(Vec3::ZERO, Vec3::Z, DEFAULT_FOV), |(e, t, f)| CamView::new(e, t, f));
    let now = p.frame as f32;
    let mut eval = |k: &CamKey| -> CamView { eval_key(k, now, start, &player, &enemies) };
    let view = crate::event_camera::view_at(&p.cam_keys, now, start, p.cam_before, &mut eval).map(|(i, v)| {
        if p.cam_shown != Some(i) {
            p.cam_before = p.cam_shown;
            p.cam_shown = Some(i);
        }
        (v.eye, v.target, v.fov)
    });    if let Some(v) = view {
        if std::env::var_os("MGRR_CUT_LOG").is_some() && p.frame.is_multiple_of(20) {
            let raiden = player.single().map(|(c, _)| c.body.pos).unwrap_or_default();
            info!("cutscene ev{:04x} f{}: eye {:.2?} target {:.2?} fov {:.1} raiden {:.2?}", p.id, p.frame, v.0, v.1, v.2.to_degrees(), raiden);
        }
        p.last_view = Some(v);
        *cam_out = CutsceneCamera { view: Some(v), weight: 1.0 };
    }

    // --- The end ---
    p.frame += 1;
    if p.frame > p.total {
        let p = cs.playing.take().unwrap();
        info!("cutscene ev{:04x}: end at tick {}{}", p.id, clock.tick, if p.skipped { " (skipped)" } else { "" });
        if p.took_raiden {
            if let (Ok((mut ctl, _)), Some(w)) = (player.single_mut(), world.as_deref_mut()) {
                ctl.end_scripted(Vec3::ZERO, w);
            }
        }
        for (id, _) in p.motions.iter().filter(|(id, _)| (**id >> 16) == 2) {
            for (en, mut br, _) in &mut enemies {
                if en.info.id == *id {
                    if let Some(r) = br.ray_mut() {
                        r.end_event();
                    }
                }
            }
        }
        // A moved gate keeps its last place; its collision goes (*inferred*).
        if let Some(w) = world.as_deref_mut() {
            for (i, _) in &p.moved_objects {
                w.disable_instance(*i as u32);
            }
        }
        let frames = p.ev.end_camera_frames.max(1);
        if let Some(v) = p.last_view {
            cs.end_blend = Some((v, frames, frames));
            *cam_out = CutsceneCamera { view: Some(v), weight: 1.0 };
        } else {
            *cam_out = CutsceneCamera::default();
        }
        cs.finished.push(p.id);
        let _ = p.start_view;
    }
}

/// An event's object frame now (motion cameras' parents).
fn object_frame(id: u32, p: &Playing, player: &Query<(&mut Controller, &mut Transform), With<Player>>, enemies: &Query<(&Enemy, &mut Brain, &mut Transform), Without<Player>>) -> Mat4 {
    if let Some(m) = p.motions.get(&id) {
        return m.base;
    }
    if id == 0x10010 {
        if let Ok((ctl, _)) = player.single() {
            return yaw_frame(ctl.body.pos, ctl.yaw);
        }
    }
    for (en, br, t) in enemies.iter() {
        if en.info.id == id {
            if let Some(r) = br.ray() {
                return yaw_frame(r.body.pos, r.yaw);
            }
            return t.to_matrix();
        }
    }
    Mat4::IDENTITY
}

#[allow(clippy::too_many_arguments)]
fn fire_move(
    p: &mut Playing,
    s: &Seq,
    at: u32,
    vfs: &GameVfs,
    mot_cache: &mut HashMap<(String, String), Option<Arc<Mot>>>,
    player: &mut Query<(&mut Controller, &mut Transform), With<Player>>,
    enemies: &mut Query<(&Enemy, &mut Brain, &mut Transform), Without<Player>>,
    stage: Option<&crate::stage::StageInfo>,
    queue: &mut SoundQueue,
    now: f32,
) {
    let pos = (s.i("PosAct") != 0).then(|| s.v3("Pos").map(Vec3::from)).flatten();
    let rot = s.v3("Rot").map(|r| r[1]).unwrap_or(0.0);
    let motion = s.i("MotionAct") != 0;
    let (dat, name) = motion_of(s);
    let speed = if s.has("MotionSpeed") { s.f("MotionSpeed") } else { 1.0 };
    let first = s.f("StartFrame");
    let blend = s.f("InterFrame");
    match s.id {
        // Raiden.
        0x10010 => {
            let Ok((mut ctl, mut ptf)) = player.single_mut() else { return };
            if !p.took_raiden {
                for (_, se) in ctl.start_scripted(Act::Event) {
                    queue.post(se, crate::player::PLAYER_OBJECT, now);
                }
                p.took_raiden = true;
            }
            if let Some(pp) = pos {
                ctl.body.pos = pp;
                ctl.yaw = rot;
                *ptf = Transform::from_translation(pp).with_rotation(Quat::from_rotation_y(rot));
            }
            if motion {
                if ctl.lib.member(&format!("{name}.mot")).is_none() {
                    if let Ok(bytes) = vfs.read(&dat) {
                        let _ = ctl.lib.add_dat(bytes);
                    }
                }
                if ctl.script_motion(&name, blend, false) {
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
        }
        // Enemies (RAY: `em020a`).
        id if id >> 16 == 2 => {
            for (en, mut br, mut tf) in enemies.iter_mut() {
                if en.info.id != id {
                    continue;
                }
                let Some(r) = br.ray_mut() else { continue };
                if let Some(pp) = pos {
                    r.body.pos = pp;
                    r.yaw = rot;
                    *tf = Transform::from_translation(pp).with_rotation(Quat::from_rotation_y(rot));
                }
                if motion {
                    // RAY's motions are named after its first body (`Em0200_4f20`).
                    let short = name.split_once('_').map_or(name.clone(), |(_, n)| format!("Em0200_{n}"));
                    if r.script_motion(&short, blend / 60.0, speed) || r.script_motion(&name, blend / 60.0, speed) {
                        p.motions.insert(id, ObjMotion { start: at, first_frame: first, speed, base: yaw_frame(r.body.pos, r.yaw), rigid: None, name: short.clone(), partner: None, fall: false });
                        info!("cutscene: {} plays {short}", evn::object_name(id));
                    } else {
                        warn!("cutscene: {} has no motion {name}", evn::object_name(id));
                    }
                }
            }
        }
        // Placed stage objects (`ba0053`, the road's gate): moved rigidly by
        // the motion's bone 0 (DEVIATION: stage objects are not skinned here;
        // the gate's flaps on bones 1 / 2 do not fold).
        id if id >> 16 == 0xF || id >> 16 == 0x9 => {
            if motion {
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
        }
        // `pl0106` (Raiden's face): its event motions are in the phase DAT.
        id => {
            debug!("cutscene: {} {name} (not played)", evn::object_name(id));
        }
    }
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
/// An object's frame now (position + yaw): Raiden's body, RAY's body, an
/// enemy's transform.
fn live_frame(id: u32, player: &Query<(&mut Controller, &mut Transform), With<Player>>, enemies: &Query<(&Enemy, &mut Brain, &mut Transform), Without<Player>>) -> Mat4 {
    if id == 0x10010 {
        if let Ok((ctl, _)) = player.single() {
            return yaw_frame(ctl.body.pos, ctl.yaw);
        }
    }
    for (en, br, t) in enemies.iter() {
        if en.info.id == id {
            if let Some(r) = br.ray() {
                return yaw_frame(r.body.pos, r.yaw);
            }
            return t.to_matrix();
        }
    }
    Mat4::IDENTITY
}
/// `0x00E7E590`: a camera key's own view at event frame `now` (by `Type`).
fn eval_key(k: &CamKey, now: f32, start: CamView, player: &Query<(&mut Controller, &mut Transform), With<Player>>, enemies: &Query<(&Enemy, &mut Brain, &mut Transform), Without<Player>>) -> CamView {
    let s = &k.seq;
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
            CamView { eye, target, roll: s.f("Roll"), fov, jiggle_speed: s.f("JiggleSpeed"), hand_jiggle: s.f("HandJiggleRate"), roll_jiggle: s.f("RollJiggleRate") }
        }
        // `0x00E7BF90`: a motion's camera bones at the key's time âˆ’ `StartFrame`,
        // in the parent object's frame with `Flag` bit 0.
        1 => {
            let Some(m) = &k.motion else { return start };
            let (e, t, fov) = m.at(now - k.at + s.f("StartFrame"));
            let (e, t) = if k.flag & 1 != 0 {
                let pf = live_frame(s.i("ParentId") as u32, player, enemies);
                (pf.transform_point3(e), pf.transform_point3(t))
            } else {
                (e, t)
            };
            CamView::new(e, t, fov.unwrap_or(DEFAULT_FOV))
        }
        // 2: the view at the event's start; 3 / 4: the game camera (DEVIATION:
        // its view at the event's start).
        _ => start,
    }
}