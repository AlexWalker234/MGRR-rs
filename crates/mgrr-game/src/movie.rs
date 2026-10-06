//! Scene events played as movies (`docs/movies.md`): `movie/ev%04x.usm`
//! decoded by `mgrr-movie` (MPEG-1 + CRI ADX, pure Rust) on a worker
//! thread, drawn full screen through the UI pass (1280x720 layout space,
//! letterboxed by its uniform scale), its audio pushed into the sound
//! engine's PCM stream, the event's subtitles (`ui/ev%04x_us.dat`) shown
//! from its `_seq.bxm` timeline, pause / skip as the event pause menu.
//!
//! The exe's flow (`docs/movies.md` "Exe map"):
//! * `0x00C1D5B0` requests a scene event (one of 55 ids in the table at
//!   `0x016A3030`) with an optional sub-phase to jump to, and starts a
//!   30-frame fade to black;
//! * the event task `0x00C30000` (called from the main loop `0x00A528A0`)
//!   loads it (`0x00E77000`: `movie/ev%04x.usm` if the file exists, else
//!   the in-engine `event/ev%04x.evn`, else `movie/_dummyEvent.usm`), posts
//!   `bgm_ev%04x_start` / `se_ev%04x_start`, plays it, opens the event
//!   pause menu (`cEventPauseMenu`, "skip") on pause, fades to black over
//!   30 frames at the end, jumps phase / sub-phase, fades back in over 30
//!   frames and posts `bgm_ev%04x_end` / `se_ev%04x_end`;
//! * the phase triggers request them: `cActSceneMovie` (`0x00C7FFF0`: phase,
//!   sub-phase and event, through `0x00A4AC40` / `0x00A4AAF0`) and
//!   `cActMoviePlay` (`0x00C7FED0`: event and an optional sub-phase).
//!
//! The game's systems do not run during a movie (`AppState::Movie`): a
//! movie ends in a stage load (`NextStage`) or the title.

use crate::audio::GameAudio;
use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::input::{GameInput, UiAction};
use crate::ui::{BevyUiSink, UiState};
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_movie::MovieStream;
use mgrr_ui::subtitle::{EventLine, Subtitles};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

/// Frames of the event fades (`0x00EC1AB0(.., 0x1e, ..)` in `0x00C30000`).
pub const FADE_FRAMES: u32 = 30;
/// The exe's scene event table (`0x016A3030`, 55 ids): only these are
/// requested (`0x00C1D5B0` refuses others).
pub const SCENE_EVENTS: [u32; 55] = [
    0x0000, 0x0010, 0x0020, 0x0030, 0x0040, 0x0042, 0x1000, 0x1010, 0x2000, 0x2010, 0x2020, 0x2030, 0x3000, 0x3010,
    0x3020, 0x3030, 0x3050, 0x4000, 0x4010, 0x4020, 0x4030, 0x4040, 0x4050, 0x5000, 0x5010, 0x5020, 0x6000, 0x6001,
    0x6020, 0x6021, 0x6030, 0x6040, 0x6050, 0x7010, 0x7020, 0x7030, 0x7040, 0x7050, 0x7060, 0x8000, 0x8010, 0x9020,
    0xC000, 0xC010, 0xC020, 0xC030, 0xC040, 0xC050, 0xC060, 0xD000, 0xD010, 0xD020, 0xD030, 0xD040, 0xD050,
];

/// R-00's scene events in story order and who starts them (`docs/movies.md`).
pub const R00_EVENTS: [(u32, &str); 6] = [
    (0x0000, "NEW GAME (chapter start, before pa10 start)"),
    (0x0010, "pa10.trg #66 SceneMovie at `end` → pa15 btl_ray01_movie"),
    (0x0020, "pa15.trg #800 SceneMovie at `end` → pa70 train_start"),
    (0x0030, "pa70.trg #85 SceneMovie at `end` → pa50 btl_sam_movie"),
    (0x0040, "pa50.trg #110 MoviePlay when flag 14 (btl_sam_2)"),
    (0x0042, "pa50 step 4 `0x00D51AB0`: the duel is over (phase 0xF07)"),
];

/// What happens after the event.
#[derive(Debug, Clone, PartialEq)]
pub enum After {
    /// Load this stage (`pa15:btl_ray01_movie`).
    Stage(String),
    /// Another scene event, then the title (R-00's ev0040 → ev0042, *inferred*).
    Movie(u32),
    Title,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneEvent {
    pub event: u32,
    pub after: After,
}

/// A scene request from the phase triggers (`crate::radio`).
#[derive(Debug, Clone, PartialEq)]
pub enum SceneCall {
    /// `cActSceneMovie` (phase + sub-phase) / `cActMoviePlay` (no phase).
    Movie { event: u32, phase: Option<u32>, subphase: String },
    /// `cActRoomEvent`: an in-engine event of the room / phase `.evn`.
    Event { id: u32, room: bool },
}

/// This tick's scene requests.
#[derive(Resource, Debug, Default)]
pub struct SceneCalls(pub Vec<SceneCall>);

/// The event to play when `AppState::Movie` is entered.
#[derive(Resource, Debug, Default)]
pub struct EventRequest(pub Option<SceneEvent>);

/// The stage the next `Loading` loads (instead of `--stage`), set by a
/// movie's phase jump.
#[derive(Resource, Debug, Default)]
pub struct NextStage(pub Option<String>);

/// `cActSceneMovie` / `cActMoviePlay` from the phase triggers: play
/// `event`, then load `phase:subphase` (`None` = R-00's end: back to the
/// title). Returns false when movies are off or the id is not a scene event.
pub fn request(world_req: &mut EventRequest, cli: &Cli, event: u32, phase: Option<u32>, subphase: &str) -> bool {
    if cli.no_movies || !SCENE_EVENTS.contains(&event) {
        return false;
    }
    let after = match phase {
        Some(p) => After::Stage(if subphase.is_empty() { format!("p{p:03x}") } else { format!("p{p:03x}:{subphase}") }),
        // `pa50.trg` #110 / #120: ev0040 plays inside the stage and the
        // triggers go on to `btl_sam_2_end` (the duel). DEVIATION: the
        // movie leaves the stage, so it is loaded again at that sub-phase.
        None if event == 0x0040 => After::Stage("pa50:btl_sam_2_end".into()),
        None => After::Title,
    };
    world_req.0 = Some(SceneEvent { event, after });
    true
}

/// `--movie` without `--title`: play it first, then the stage.
pub fn request_startup_movie(world: &mut World) {
    let cli = world.resource::<Cli>().clone();
    if let Some(event) = cli.movie_event() {
        world.resource_mut::<EventRequest>().0 = Some(SceneEvent { event, after: After::Stage(cli.stage_id().to_string()) });
    }
}

/// From the title: `--movie`, or (interactive, no `--stage`) NEW GAME's
/// opening ev0000 (*inferred*: the chapter start passes its event to
/// `0x00A4AAF0`, which requests it before the phase loads).
pub fn after_title(cli: &Cli, req: &mut EventRequest) -> AppState {
    let event = cli.movie_event().or((!cli.capture() && cli.stage.is_none()).then_some(0x0000));
    match event {
        Some(e) if !cli.no_movies => {
            req.0 = Some(SceneEvent { event: e, after: After::Stage(cli.stage_id().to_string()) });
            AppState::Movie
        }
        _ => AppState::Loading,
    }
}

// ------------------------------------------------------------ playback

/// Decoded data shared with the worker thread.
#[derive(Default)]
struct Shared {
    /// (frame index, RGBA 1280x720).
    frames: VecDeque<(u32, Vec<u8>)>,
    /// Interleaved stereo f32 at 48 kHz.
    audio: VecDeque<f32>,
    ended: bool,
    stop: bool,
    error: Option<String>,
}

/// Frames / audio the worker keeps decoded ahead of the player.
const AHEAD_FRAMES: usize = 6;
const AHEAD_AUDIO: usize = 48_000;

struct Worker {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    fn start(mut stream: MovieStream) -> Worker {
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let s2 = shared.clone();
        let thread = std::thread::Builder::new()
            .name("mgrr movie".into())
            .spawn(move || {
                let (lock, cv) = &*s2;
                let audio_ch: Vec<(u32, u32, u32)> = stream.info.audio.clone();
                loop {
                    {
                        let mut g = lock.lock().unwrap();
                        while !g.stop && g.frames.len() >= AHEAD_FRAMES && g.audio.len() / 2 >= AHEAD_AUDIO {
                            g = cv.wait(g).unwrap();
                        }
                        if g.stop {
                            return;
                        }
                    }
                    let next = stream.next_frame();
                    let mut rgba = Vec::new();
                    let frame = match next {
                        Ok(Some(f)) => {
                            f.picture.to_rgba(&mut rgba);
                            Some(f.index)
                        }
                        Ok(None) => None,
                        Err(e) => {
                            let mut g = lock.lock().unwrap();
                            g.error = Some(e.to_string());
                            g.ended = true;
                            cv.notify_all();
                            return;
                        }
                    };
                    // Audio decoded on the way: main 5.1 + voice → stereo, as
                    // far as both channels have data (all at the end).
                    let mut mixed = Vec::new();
                    take_audio(&mut stream, &audio_ch, frame.is_none(), &mut mixed);
                    let mut g = lock.lock().unwrap();
                    g.audio.extend(mixed);
                    match frame {
                        Some(i) => g.frames.push_back((i, rgba)),
                        None => {
                            g.ended = true;
                            cv.notify_all();
                            return;
                        }
                    }
                    cv.notify_all();
                }
            })
            .expect("movie thread");
        Worker { shared, thread: Some(thread) }
    }

    fn stop(&mut self) {
        {
            let (lock, cv) = &*self.shared;
            lock.lock().unwrap().stop = true;
            cv.notify_all();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Moves the decoded PCM of a movie's `@SFA` channels into `out` as stereo.
fn take_audio(stream: &mut MovieStream, info: &[(u32, u32, u32)], all: bool, out: &mut Vec<f32>) {
    if info.is_empty() {
        return;
    }
    let ch0 = info[0].0.max(1) as usize;
    let avail0 = stream.pcm[0].len() / ch0;
    let avail1 = stream.pcm.get(1).map_or(usize::MAX, |q| q.len());
    let n = if all { avail0.max(avail1.min(avail0)) } else { avail0.min(avail1) };
    if n == 0 {
        return;
    }
    let main: Vec<i16> = stream.pcm[0].drain(..n * ch0).collect();
    let voice: Vec<i16> = match stream.pcm.get_mut(1) {
        Some(q) => {
            let k = n.min(q.len());
            q.drain(..k).collect()
        }
        None => Vec::new(),
    };
    mgrr_movie::mix::mix_stereo(&main, ch0, &voice, n, out);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Playing,
    /// Paused (the event pause menu is open).
    Paused,
    /// Fading to black (end or skip), since this tick.
    FadeOut(u64),
}

/// The movie being played.
#[derive(Resource)]
pub struct MoviePlayback {
    pub event: u32,
    after: After,
    worker: Worker,
    fps: f64,
    pub frames: u32,
    /// Movie time in 60 Hz ticks (stops while paused).
    pub ticks: u64,
    phase: Phase,
    /// Frame index on screen and its pending pixels.
    pub shown: Option<u32>,
    pending: Option<Vec<u8>>,
    image: Handle<Image>,
    stream_id: Option<u32>,
    /// Stereo frames pushed into the engine so far.
    pushed: u64,
    lines: Vec<EventLine>,
    capture: bool,
    skip_at: Option<f32>,
    paused_at: Option<u64>,
}

pub struct MoviePlugin;

impl Plugin for MoviePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EventRequest>()
            .init_resource::<NextStage>()
            .init_resource::<SceneCalls>()
            .add_systems(FixedUpdate, apply_scene_calls.in_set(GameSet::Camera).run_if(in_state(AppState::InGame)))
            .add_systems(OnEnter(AppState::Movie), start_movie)
            .add_systems(FixedUpdate, movie_tick.in_set(GameSet::Objects).run_if(in_state(AppState::Movie)))
            .add_systems(PostUpdate, upload_frame.before(bevy::asset::AssetEventSystems).run_if(in_state(AppState::Movie)))
            .add_systems(OnExit(AppState::Movie), stop_movie);
    }
}

fn start_movie(world: &mut World) {
    let req = world.resource_mut::<EventRequest>().0.take();
    let Some(req) = req else {
        warn!("movie state without a request");
        world.resource_mut::<NextState<AppState>>().set(AppState::Loading);
        return;
    };
    if let Err(e) = try_start(world, &req) {
        warn!("movie ev{:04x}: {e:#}", req.event);
        finish(world, &req.after);
    }
}

fn movie_path(vfs: &GameVfs, event: u32) -> Option<std::path::PathBuf> {
    // `0x00E77000`: the movie if it exists, else the in-engine event.
    let p = vfs.root.join("GameData").join(format!("movie/ev{event:04x}.usm"));
    p.exists().then_some(p)
}

fn try_start(world: &mut World, req: &SceneEvent) -> Result<()> {
    let vfs = world.resource::<GameVfs>().clone();
    let cli = world.resource::<Cli>().clone();
    let path = movie_path(&vfs, req.event).with_context(|| format!("no movie/ev{:04x}.usm (an in-engine event: not played yet)", req.event))?;
    let stream = MovieStream::open(&path)?;
    let info = stream.info.clone();
    info!(
        "movie ev{:04x}: {}x{} {} frames at {:.2} fps ({:.1} s), audio {:?}",
        req.event,
        info.width,
        info.height,
        info.frames,
        info.fps,
        info.duration(),
        info.audio
    );
    // Sound: a fresh engine (the previous scene's banks go), core's bank
    // for the event / pause sounds, the BGM banks, the movie's PCM stream.
    let mut stream_id = None;
    if let Some(mut audio) = world.get_resource_mut::<GameAudio>() {
        audio.reset(&vfs)?;
        audio.load_banks(&vfs, &["core.dat".to_string(), "sound/bgm/BGM.bnk".to_string()]);
        let mut e = audio.lock();
        stream_id = Some(e.open_stream(mgrr_audio::bus::MASTER_BUS));
        for name in [format!("bgm_ev{:04x}_start", req.event), format!("se_ev{:04x}_start", req.event)] {
            let ok = e.post_event_name(&name, 0);
            debug!("movie: post {name}{}", if ok { "" } else { " (not in the banks)" });
        }
    }
    // UI: the frame texture, the event's subtitles.
    let (image, lines) = world.resource_scope(|world, mut ui: Mut<UiState>| -> Result<(Handle<Image>, Vec<EventLine>)> {
        let mut images = world.resource_mut::<Assets<Image>>();
        ui.close_hud();
        ui.load_packages(&vfs, &mut images, &mgrr_ui::subtitle::PACKAGES)?;
        let ui = &mut *ui;
        let mut sink = BevyUiSink { images: &mut images, table: &mut ui.images, bc: ui.bc };
        let black = vec![0u8; (info.width * info.height * 4) as usize];
        let (tex, handle) = sink.add_rgba(info.width, info.height, &black);
        let lines = match ui.lib.load_event_with(&vfs, &mut sink, req.event) {
            Ok((bank, lines)) => {
                ui.subs = Some(Subtitles::new(&ui.lib, &bank)?);
                info!("movie ev{:04x}: {} subtitle lines", req.event, lines.len());
                lines
            }
            Err(e) => {
                info!("movie ev{:04x}: no subtitles ({e})", req.event);
                Vec::new()
            }
        };
        ui.movie = Some(tex);
        ui.black = 0.0;
        ui.hud_alpha = 1.0;
        Ok((handle, lines))
    })?;
    let playback = MoviePlayback {
        event: req.event,
        after: req.after.clone(),
        worker: Worker::start(stream),
        fps: info.fps.max(1.0),
        frames: info.frames,
        ticks: 0,
        phase: Phase::Playing,
        shown: None,
        pending: None,
        image,
        stream_id,
        pushed: 0,
        lines,
        capture: cli.capture(),
        skip_at: cli.skip_at,
        paused_at: None,
    };
    world.insert_resource(playback);
    Ok(())
}

fn finish(world: &mut World, after: &After) {
    let next = match after {
        After::Stage(s) => {
            world.resource_mut::<NextStage>().0 = Some(s.clone());
            AppState::Loading
        }
        After::Movie(e) => {
            world.resource_mut::<EventRequest>().0 = Some(SceneEvent { event: *e, after: After::Title });
            AppState::Movie
        }
        After::Title => AppState::Title,
    };
    world.resource_mut::<NextState<AppState>>().set(next);
}

/// One 60 Hz tick of the movie: input (pause / skip), the frame for the
/// movie time, its audio, the subtitle line, the end fade.
#[allow(clippy::too_many_arguments)]
fn movie_tick(
    mut pb: ResMut<MoviePlayback>,
    clock: Res<GameClock>,
    input: Res<GameInput>,
    audio: Option<Res<GameAudio>>,
    mut ui: ResMut<UiState>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    mut next: ResMut<NextState<AppState>>,
    mut next_stage: ResMut<NextStage>,
    mut req: ResMut<EventRequest>,
) {
    let pb = &mut *pb;
    let now = clock.seconds();
    let movie_t = pb.ticks as f64 / GameClock::HZ as f64;
    // Pause / skip (`0x00C30000` state 4 → 5: `cEventPauseMenu`; skip fades
    // out over 30 frames). Captures script it with `--skip-at`.
    match pb.phase {
        // DEVIATION (temporary): direct skip while the pause menu's UI is
        // not drawn (`UiAction::SkipCutscene`).
        Phase::Playing if !pb.capture && input.has(UiAction::SkipCutscene) => {
            queue.post("core_se_sys_decide_l", crate::player::PLAYER_OBJECT, now);
            pb.phase = Phase::FadeOut(clock.tick);
            info!("movie ev{:04x}: skipped (temporary skip key)", pb.event);
        }
        Phase::Playing => {
            let pause =if pb.capture { pb.skip_at.is_some_and(|s| movie_t >= s as f64) } else { input.has(UiAction::Quit) || input.has(UiAction::Cancel) };
            if pause {
                pb.phase = Phase::Paused;
                pb.paused_at = Some(clock.tick);
                queue.post("core_se_sys_pause_movie_in", crate::player::PLAYER_OBJECT, now);
                queue.post("bgm_Paused_Movie_Enter", 0, now);
                info!("movie ev{:04x}: paused at {movie_t:.2} s", pb.event);
            }
        }
        Phase::Paused => {
            // The menu's skip: Confirm (captures: half a second after pausing).
            let skip = if pb.capture { pb.paused_at.is_some_and(|p| clock.tick >= p + 30) } else { input.has(UiAction::Confirm) };
            let resume = !pb.capture && (input.has(UiAction::Quit) || input.has(UiAction::Cancel));
            if skip {
                queue.post("core_se_sys_pause_movie_out", crate::player::PLAYER_OBJECT, now);
                queue.post("bgm_Paused_Movie_Exit", 0, now);
                pb.phase = Phase::FadeOut(clock.tick);
                info!("movie ev{:04x}: skipped", pb.event);
            } else if resume {
                queue.post("core_se_sys_pause_movie_out", crate::player::PLAYER_OBJECT, now);
                queue.post("bgm_Paused_Movie_Exit", 0, now);
                pb.phase = Phase::Playing;
            }
        }
        Phase::FadeOut(_) => {}
    }
    let advancing = !matches!(pb.phase, Phase::Paused);
    // Frame for the movie time (the audio clock and the tick clock agree:
    // 800 samples per tick).
    let want = ((pb.ticks as f64 / GameClock::HZ as f64) * pb.fps).floor() as u32;
    let (lock, cv) = &*pb.worker.shared;
    let mut g = lock.lock().unwrap();
    if pb.capture && advancing {
        // Deterministic: wait for the frame (or the end).
        while !g.ended && !g.frames.iter().any(|f| f.0 >= want) && g.error.is_none() {
            g = cv.wait(g).unwrap();
        }
    }
    while let Some(f) = g.frames.front() {
        if f.0 > want {
            break;
        }
        let (i, px) = g.frames.pop_front().unwrap();
        if pb.shown != Some(i) {
            pb.shown = Some(i);
            pb.pending = Some(px);
        }
    }
    let ended = g.ended && g.frames.is_empty();
    if let Some(e) = &g.error {
        warn!("movie ev{:04x}: {e}", pb.event);
    }
    // Audio up to the end of this tick (+ a little ahead when a device pulls it).
    let mut chunk = Vec::new();
    if advancing {
        let target = (pb.ticks + 1) * mgrr_audio::FRAMES_PER_TICK as u64 + if pb.capture { 0 } else { 4 * mgrr_audio::FRAMES_PER_TICK as u64 };
        if pb.capture {
            while !g.ended && (g.audio.len() as u64 / 2) < target - pb.pushed && g.error.is_none() {
                cv.notify_all();
                g = cv.wait(g).unwrap();
            }
        }
        let n = ((target.saturating_sub(pb.pushed)) as usize).min(g.audio.len() / 2);
        chunk.extend(g.audio.drain(..n * 2));
    }
    cv.notify_all();
    drop(g);
    if let (Some(audio), Some(id)) = (audio, pb.stream_id) {
        let mut e = audio.lock();
        if !chunk.is_empty() {
            e.push_stream(id, &chunk);
        }
        if let Some(s) = e.stream(id) {
            s.paused = !advancing;
        }
    }
    pb.pushed += (chunk.len() / 2) as u64;
    // Subtitles: the line at this 60 Hz frame of the event.
    let frame60 = pb.ticks as u32;
    if let Some(s) = ui.subs.as_mut() {
        s.set_line(EventLine::at(&pb.lines, frame60).map(|l| l.message));
    }
    {
        let ui = &mut *ui;
        if let Some(s) = ui.subs.as_mut() {
            s.update(&ui.lib, pb.ticks as f32 / GameClock::HZ);
        }
    }
    if advancing {
        pb.ticks += 1;
    }
    // The end: fade to black over 30 frames, then the phase jump.
    if ended && matches!(pb.phase, Phase::Playing) && pb.ticks as f64 / GameClock::HZ as f64 >= pb.frames as f64 / pb.fps {
        pb.phase = Phase::FadeOut(clock.tick);
    }
    if let Phase::FadeOut(t0) = pb.phase {
        let k = (clock.tick - t0 + 1) as f32 / FADE_FRAMES as f32;
        ui.black = k.clamp(0.0, 1.0);
        if clock.tick - t0 + 1 >= FADE_FRAMES as u64 {
            match &pb.after {
                After::Stage(s) => {
                    next_stage.0 = Some(s.clone());
                    next.set(AppState::Loading);
                }
                After::Movie(e) => {
                    // The next event: the Movie state again (OnExit / OnEnter run).
                    req.0 = Some(SceneEvent { event: *e, after: After::Title });
                    next.set(AppState::Movie);
                }
                After::Title => next.set(AppState::Title),
            }
        }
    }
}

/// Scene requests of the phase triggers: movies switch to `AppState::Movie`;
/// in-engine events go to the cutscene player.
fn apply_scene_calls(mut calls: ResMut<SceneCalls>, cli: Res<Cli>, mut req: ResMut<EventRequest>, mut next: ResMut<NextState<AppState>>, mut cutscenes: ResMut<crate::cutscene::Cutscenes>) {
    for c in std::mem::take(&mut calls.0) {
        match c {
            SceneCall::Movie { event, phase, subphase } => {
                if request(&mut req, &cli, event, phase, &subphase) {
                    info!("scene event ev{event:04x} (then {:?})", req.0.as_ref().map(|r| &r.after));
                    next.set(AppState::Movie);
                } else {
                    info!("scene event ev{event:04x}: movies off or unknown id");
                }
            }
            SceneCall::Event { id, room } => {
                info!("in-engine {} event {id:#x} requested", if room { "room" } else { "phase" });
                cutscenes.requests.push((id, room));
            }
        }
    }
}

/// The new frame's pixels into the movie texture (before the asset events,
/// so the render world gets it this frame).
fn upload_frame(pb: Option<ResMut<MoviePlayback>>, mut images: ResMut<Assets<Image>>) {
    let Some(mut pb) = pb else { return };
    let Some(px) = pb.pending.take() else { return };
    if let Some(mut img) = images.get_mut(&pb.image) {
        img.data = Some(px);
    }
}

fn stop_movie(world: &mut World) {
    if let Some(mut pb) = world.remove_resource::<MoviePlayback>() {
        pb.worker.stop();
        let event = pb.event;
        if let Some(mut audio) = world.get_resource_mut::<GameAudio>() {
            audio.movie_ended = Some(event);
        }
        if let (Some(audio), Some(id)) = (world.get_resource::<GameAudio>(), pb.stream_id) {
            let mut e = audio.lock();
            e.close_stream(id);
            for name in [format!("bgm_ev{event:04x}_end"), format!("se_ev{event:04x}_end")] {
                e.post_event_name(&name, 0);
            }
        }
    }
    if let Some(mut ui) = world.get_resource_mut::<UiState>() {
        ui.movie = None;
        ui.subs = None;
    }
    // The stage after a movie fades in from black like after the title.
    world.resource_mut::<crate::ingame::StageEntry>().from_title = true;
}
