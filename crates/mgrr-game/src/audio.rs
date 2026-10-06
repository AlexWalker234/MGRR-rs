//! Sound and music: `mgrr-audio`'s Wwise-compatible engine (banks, events,
//! containers, 3D attenuation, interactive music, the game's BGM director)
//! as a resource, ticked in the fixed step's `Sound` set (the original's
//! sound manager `0x00E5DA00` runs after the game objects).
//!
//! * Interactive: cpal pulls the mixer from its own thread (`device`).
//! * Captures: each tick renders exactly 800 frames (48 kHz / 60 Hz) offline
//!   into `GameAudio::track`, in lockstep with the captured frames; the
//!   capture harness muxes it into the MP4.
//!
//! Game code posts events through `SoundQueue` with the absolute game time
//! they belong to; the tick places them at their exact sample inside the
//! 1/60 s block (as the viewer's offline renderer does). The listener is the
//! game camera. DEVIATION: no bevy_audio; Wwise behaviour is ours
//! (`docs/audio.md`).

use crate::camera::GameCamera;
use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::player::PLAYER_OBJECT;
use crate::stage::StageInfo;
use anyhow::{bail, Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_audio::bgm::{self, BgmDirector, EnemyInfo};
use mgrr_audio::{GameObject, Listener, SoundEngine, FRAMES_PER_TICK, OUTPUT_RATE};
use std::sync::{Arc, Mutex};

/// A sound event to post at an absolute time of the current state's clock.
#[derive(Debug, Clone)]
pub struct SoundRequest {
    pub event: String,
    pub object: GameObject,
    pub time: f32,
}

/// Events posted by game systems this tick.
#[derive(Resource, Default)]
pub struct SoundQueue(pub Vec<SoundRequest>);

impl SoundQueue {
    pub fn post(&mut self, event: impl Into<String>, object: GameObject, time: f32) {
        self.0.push(SoundRequest { event: event.into(), object, time });
    }
}

/// Sound-object positions set by game systems this tick (the effects' own
/// sound objects, `fx::step_effects`), applied before the queued events.
#[derive(Resource, Default)]
pub struct SoundPositions(pub Vec<(GameObject, Vec3)>);

/// A timed music action (`--music-state-at`, `--enemy-at`).
#[derive(Debug, Clone)]
pub enum MusicCue {
    /// State (and global switch) group = value.
    Set(u32, u32, String),
    Event(String),
    Enemy(Option<EnemyInfo>),
}

/// The BGM side: the game's director (phase-start events, stealth/battle
/// status) ticked at 60 Hz, plus scripted actions.
pub struct Music {
    pub director: BgmDirector,
    cues: Vec<(f32, MusicCue)>,
    next: usize,
    enemy: Option<EnemyInfo>,
    printed: (usize, usize),
    /// `--enemy-at` scripts the enemies; otherwise the stage's enemies do.
    scripted_enemies: bool,
}

impl Music {
    fn new(director: BgmDirector, cues: Vec<(f32, MusicCue)>) -> Self {
        let scripted_enemies = cues.iter().any(|c| matches!(c.1, MusicCue::Enemy(_)));
        Music { director, cues, next: 0, enemy: None, printed: (0, 0), scripted_enemies }
    }

    /// One director tick at time `t` (viewer `MusicRuntime::advance`);
    /// `live` = the stage's enemies (`enemy::EnemyPresence`).
    fn tick(&mut self, e: &mut SoundEngine, t: f32, live: Option<EnemyInfo>) {
        if !self.scripted_enemies {
            self.enemy = live;
        }
        while let Some((ct, cue)) = self.cues.get(self.next).filter(|c| c.0 <= t + 1e-4) {
            match cue {
                MusicCue::Set(g, v, label) => {
                    e.set_state(*g, *v);
                    e.set_switch(0, *g, *v);
                    info!("music {ct:.2}s: set {label}");
                }
                MusicCue::Event(name) => {
                    let ok = e.post_event_name(name, 0);
                    info!("music {ct:.2}s: post {name}{}", if ok { "" } else { " (not in banks)" });
                }
                MusicCue::Enemy(en) => {
                    self.enemy = *en;
                    info!("music {ct:.2}s: enemy {en:?}");
                }
            }
            self.next += 1;
        }
        self.director.tick(e, self.enemy);
        for l in &self.director.log[self.printed.0..] {
            info!("bgm director {t:.2}s: {l}");
        }
        self.printed.0 = self.director.log.len();
        for m in &e.music_log()[self.printed.1..] {
            debug!("music {:.3}s: {}", m.at as f64 / OUTPUT_RATE as f64, m.what);
        }
        self.printed.1 = e.music_log().len();
    }
}

pub fn parse_music_cues(cli: &Cli, names: &mgrr_audio::Names) -> Result<Vec<(f32, MusicCue)>> {
    let mut out = Vec::new();
    for s in &cli.music_state_at {
        let (t, what) = s.split_once(':').context("--music-state-at seconds:group=value | seconds:event")?;
        let t: f32 = t.trim().parse().with_context(|| format!("time in {s:?}"))?;
        let cue = match what.split_once('=') {
            Some((g, v)) => MusicCue::Set(names.resolve(g.trim()), names.resolve(v.trim()), what.to_string()),
            None => MusicCue::Event(what.trim().to_string()),
        };
        out.push((t, cue));
    }
    for s in &cli.enemy_at {
        let f: Vec<&str> = s.split(':').collect();
        let t: f32 = f[0].trim().parse().with_context(|| format!("--enemy-at {s:?}"))?;
        let enemy = match f.get(1).map(|x| x.trim()) {
            None | Some("none") => None,
            Some(d) => {
                let nearest: f32 = d.parse().with_context(|| format!("--enemy-at distance in {s:?}"))?;
                let combat = f.get(2).is_some_and(|c| c.trim() == "combat");
                Some(EnemyInfo { nearest, combat: combat.then_some(nearest) })
            }
        };
        out.push((t, MusicCue::Enemy(enemy)));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

/// The sound engine and its clock.
#[derive(Resource)]
pub struct GameAudio {
    pub engine: Arc<Mutex<SoundEngine>>,
    pub music: Option<Music>,
    /// Captures: the soundtrack rendered so far (interleaved stereo, 48 kHz).
    pub track: Option<Vec<f32>>,
    /// Timed sounds that are not tied to a game object's logic (the title's
    /// logo thunder, `--fx` explosions): (time, event, object).
    pub cues: Vec<(f32, String, GameObject)>,
    next_cue: usize,
    /// The scene event whose movie just ended: its `bgm_ev%04x_end` /
    /// `se_ev%04x_end` are posted again in the next stage's fresh engine.
    pub movie_ended: Option<u32>,
}

/// The cpal stream (not `Send` on every platform): kept on the main thread.
pub struct AudioDevice(#[allow(dead_code)] pub Option<mgrr_audio::device::AudioOutput>);

impl GameAudio {
    pub fn lock(&self) -> std::sync::MutexGuard<'_, SoundEngine> {
        self.engine.lock().unwrap()
    }

    /// State change: a fresh engine (codebooks, names, streams, `Init.bnk`;
    /// the state loads its own banks next) swapped in under the device's
    /// mutex, and an empty schedule. The previous state's banks go away as in
    /// the game, and every state starts from the same sound state (RNG,
    /// switches, container cursors, mixer clock), so the title → stage
    /// recording sounds exactly like the viewer's separate engines.
    pub fn reset(&mut self, vfs: &GameVfs) -> Result<()> {
        let fresh = new_engine(vfs)?;
        *self.lock() = fresh;
        self.music = None;
        self.cues.clear();
        self.next_cue = 0;
        Ok(())
    }

    pub fn add_cue(&mut self, time: f32, event: &str, object: GameObject) {
        self.cues.push((time, event.to_string(), object));
        self.cues.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    /// Loads the `.bnk` members of DATs (or loose `sound/*.bnk` files).
    pub fn load_banks(&self, vfs: &GameVfs, banks: &[String]) {
        let mut e = self.lock();
        for b in banks {
            let r = if b.ends_with(".bnk") {
                vfs.read_any(b).map_err(anyhow::Error::from).and_then(|bytes| Ok(e.load_bank(b, bytes).map(|_| vec![b.clone()])?))
            } else {
                e.load_dat_banks(vfs, b).map_err(anyhow::Error::from)
            };
            match r {
                Ok(n) => info!("sound banks from {b}: {n:?}"),
                Err(err) => warn!("sound banks from {b}: {err}"),
            }
        }
    }

    /// Title BGM (`bgm_pstart_pf09` from `phf/pf09.dat`) after `bgm_init`.
    pub fn start_title_music(&mut self, vfs: &GameVfs) -> Result<()> {
        self.load_banks(vfs, &music_banks(&["phf/pf09.dat".to_string()]));
        let mut e = self.lock();
        let mut director = BgmDirector::new(0);
        director.boot(&mut e);
        let id = e.names.resolve(mgrr_ui::title::BGM_EVENT);
        let n = e.preload_music(id);
        info!("music: preloaded {n} media for {}", mgrr_ui::title::BGM_EVENT);
        if !e.post_event_name(mgrr_ui::title::BGM_EVENT, 0) {
            bail!("music event {} is not in the loaded banks", mgrr_ui::title::BGM_EVENT);
        }
        drop(e);
        self.music = Some(Music::new(director, Vec::new()));
        Ok(())
    }

    /// Stage sound: Raiden's / the weapon's / core banks with the viewer's
    /// switch defaults, and the phase's BGM (`bgm_pstart_p<phase>_<sub>`
    /// from the common room's and phase's banks) through the BGM director.
    pub fn start_stage(&mut self, vfs: &GameVfs, cli: &Cli, desc: &mgrr_stage::StageDesc) -> Result<()> {
        let t0 = std::time::Instant::now();
        self.load_banks(vfs, &cli.sound_banks);
        {
            let mut e = self.lock();
            // Raiden's defaults: concrete footsteps; blade = the pl0102 sword.
            let (rigid, conc) = (e.names.resolve("RigidAttrTypes"), e.names.resolve("conc"));
            let (wep, blade) = (e.names.resolve("pl_wep1_type"), e.names.resolve("pl0102"));
            e.set_switch(PLAYER_OBJECT, rigid, conc);
            e.set_state(wep, blade);
        }
        if cli.no_music || desc.phase.is_none() {
            return Ok(());
        }
        let mut dats: Vec<String> = desc.common_room.iter().map(|r| format!("{}/{r}.dat", desc.stage_dir)).collect();
        if let Some(p) = &desc.phase {
            dats.push(format!("ph{}/{p}.dat", &p[1..2]));
        }
        self.load_banks(vfs, &music_banks(&dats));
        let phase = desc.phase.as_deref().unwrap_or("");
        let sub = desc.subphase.as_deref().unwrap_or("start");
        let number = bgm::phase_number(phase).unwrap_or(0);
        let movie_ended = self.movie_ended.take();
        let mut e = self.lock();
        let mut director = BgmDirector::new(number);
        director.boot(&mut e);
        // The exe keeps one sound engine: the movie's end events (posted when
        // it stops, `0x00C30000`) still hold when the phase starts. Ours is
        // fresh for each state, so they are posted again first.
        if let Some(ev) = movie_ended {
            for name in [format!("bgm_ev{ev:04x}_end"), format!("se_ev{ev:04x}_end")] {
                let ok = e.post_event_name(&name, 0);
                info!("music: {name} after the movie{}", if ok { "" } else { " (not in banks)" });
            }
        }
        let start_event = format!("bgm_pstart_p{number:03x}_{sub}");
        let id = e.names.resolve(&start_event);
        let n = e.preload_music(id);
        info!("music: preloaded {n} media for {start_event} ({:.1} s)", t0.elapsed().as_secs_f32());
        director.phase_start(&mut e, sub);
        let cues = parse_music_cues(cli, &e.names)?;
        drop(e);
        self.music = Some(Music::new(director, cues));
        Ok(())
    }
}

/// `sound/bgm/BGM*.bnk` plus `extra`.
fn music_banks(extra: &[String]) -> Vec<String> {
    ["sound/bgm/BGM.bnk", "sound/bgm/BGM_DLC2.bnk", "sound/bgm/BGM_DLC3.bnk"].iter().map(|s| s.to_string()).chain(extra.iter().cloned()).collect()
}

/// An engine over the install: codebooks from the exe, cue-list names,
/// stream archives and `Init.bnk` (no other banks).
fn new_engine(vfs: &GameVfs) -> Result<SoundEngine> {
    let mut engine = SoundEngine::from_install(vfs)?;
    engine.verbose = std::env::var_os("MGRR_SOUND_VERBOSE").is_some();
    Ok(engine)
}

/// Creates the engine and, unless capturing, the device (which pulls the
/// mixer through the shared mutex; `GameAudio::reset` swaps engines inside it).
pub fn init_audio(world: &mut World) -> Result<()> {
    let cli = world.resource::<Cli>().clone();
    if cli.no_sound {
        return Ok(());
    }
    let vfs = world.resource::<GameVfs>().clone();
    let t0 = std::time::Instant::now();
    let engine = Arc::new(Mutex::new(new_engine(&vfs)?));
    let audio = GameAudio { engine: engine.clone(), music: None, track: cli.capture().then(Vec::new), cues: Vec::new(), next_cue: 0, movie_ended: None };
    info!("sound engine ready ({:.1} s)", t0.elapsed().as_secs_f32());
    // `MGRR_MUTE=1` (test runs): the sound engine runs, nothing reaches the
    // speakers.
    let device = if cli.capture() || std::env::var_os("MGRR_MUTE").is_some() {
        None
    } else {
        match mgrr_audio::device::AudioOutput::start(engine) {
            Ok(o) => {
                info!("audio output {} Hz, {} channels", o.sample_rate, o.channels);
                Some(o)
            }
            Err(e) => {
                warn!("no audio output: {e}");
                None
            }
        }
    };
    world.insert_resource(audio);
    world.insert_non_send(AudioDevice(device));
    Ok(())
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoundQueue>().init_resource::<SoundPositions>().add_systems(FixedUpdate, tick_audio.in_set(GameSet::Sound));
    }
}

/// One 60 Hz sound frame: listener, player position, timed cues, queued
/// events (at their sample inside the tick), BGM director, offline mixing.
#[allow(clippy::too_many_arguments)]
fn tick_audio(
    clock: Res<GameClock>,
    state: Res<State<AppState>>,
    audio: Option<ResMut<GameAudio>>,
    mut queue: ResMut<SoundQueue>,
    mut positions: ResMut<SoundPositions>,
    cams: Query<&Transform, With<GameCamera>>,
    stage: Option<Res<StageInfo>>,
    control: Option<Res<crate::camera::CameraControl>>,
    player: Res<crate::player::PlayerStatus>,
    enemies: Res<crate::enemy::EnemyPresence>,
) {
    let Some(mut audio) = audio else {
        queue.0.clear();
        positions.0.clear();
        return;
    };
    let audio = &mut *audio;
    let t = clock.seconds();
    let tick_end = t + 1.0 / GameClock::HZ;
    let mut e = audio.engine.lock().unwrap();
    // The listener is the camera (this tick's transform: the scripted camera
    // was placed in the Camera set; interactive moves land in Transform).
    // Scripted cameras use their eye / target directly, as the viewer does
    // (the quaternion round trip of `Transform` changes the panning slightly).
    let scripted = match (control.as_deref(), stage.as_deref()) {
        (Some(c), Some(s)) => crate::camera::eye_target(c, s, t),
        _ => None,
    };
    let cam = match scripted {
        Some((eye, target)) => Ok((eye, (target - eye).normalize_or_zero())),
        None => cams.single().map(|t| (t.translation, t.forward().as_vec3())),
    };
    if let Ok((eye, fwd)) = cam {
        e.listener = Listener { position: eye, forward: fwd, up: Vec3::Y };
    }
    if *state.get() == AppState::InGame {
        if player.active {
            e.set_position(PLAYER_OBJECT, player.position + Vec3::Y);
        } else if let Some(s) = &stage {
            e.set_position(PLAYER_OBJECT, s.to_world(Vec3::new(0.0, 1.0, 0.0)));
        }
    } else {
        let at = e.listener.position;
        e.set_position(PLAYER_OBJECT, at);
    }
    for (obj, p) in positions.0.drain(..) {
        e.set_position(obj, p);
    }
    // Director first, then the tick's events (the viewer's order).
    if let Some(m) = audio.music.as_mut() {
        m.tick(&mut e, t, enemies.0);
    }
    // This tick's events in time order: the viewer posts one time-sorted cue
    // list (motion events before scheduled ones at equal times), and the
    // order matters for random / sequence containers.
    let mut due: Vec<(f32, String, GameObject)> = queue.0.drain(..).map(|r| (r.time, r.event, r.object)).collect();
    while let Some((ct, name, obj)) = audio.cues.get(audio.next_cue).filter(|c| c.0 < tick_end) {
        due.push((*ct, name.clone(), *obj));
        audio.next_cue += 1;
    }
    due.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (at, name, obj) in due {
        let id = e.names.resolve(&name);
        // BGM events go to the music's game object (the sound manager posts
        // `bgm_*` names on its BGM object; *inferred*), so their switches
        // reach the playing music.
        let obj = if name.starts_with("bgm_") { 0 } else { obj };
        let delay = ((at - t).max(0.0) * OUTPUT_RATE as f32) as u64;
        if !e.post_event_delayed(id, obj, delay) {
            debug!("sound event {name} not playable");
        }
    }
    if let Some(track) = audio.track.as_mut() {
        let n = track.len();
        track.resize(n + FRAMES_PER_TICK * 2, 0.0);
        e.render(&mut track[n..]);
    }
}
