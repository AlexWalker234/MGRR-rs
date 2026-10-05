//! The sound engine: loaded banks, event → action → node resolution,
//! container behaviour, voices and the stereo mixer.
//!
//! Time model: the game logic runs at 60 Hz; the mixer runs at 48 kHz, i.e.
//! exactly 800 output frames per game tick. Events posted during a tick take
//! effect at the mixer's current frame (plus the action delay); offline
//! rendering (`render`) is therefore deterministic when the caller alternates
//! "post this tick's events" and "render 800 frames".
//!
//! What follows the original Wwise 2012 behaviour (as far as the bank data
//! describes it): action delays, Play/Stop/SetSwitch/SetState, random
//! containers (weighted, avoid-repeat count, shuffle), sequence containers
//! (step and continuous), switch containers (per game object, default
//! switch), layer containers (all children), randomised volume/pitch/LPF
//! ranges summed along the parent chain, loop counts, max-instance limits,
//! 3D game-defined positioning with attenuation curves (dry volume, LPF,
//! spread) and the per-event audible radius from `WwiseInfo.wai`.
//!
//! Buses (`bus.rs`): every voice / music clip plays into its output bus;
//! bus volumes and auto-ducking from `Init.bnk` apply.
//!
//! DEVIATIONs (see `docs/audio.md`): no bus effects, no RTPCs, no HDR,
//! stereo output only, linear-interpolation resampling, one-pole low-pass
//! for the LPF parameter.

use crate::codebook::CodebookLibrary;
use crate::decode::{decode_wem, Pcm};
use crate::names::Names;
use crate::Result;
use glam::Vec3;
use mgrr_formats::bnk::{action, prop, Attenuation, Bank, Curve, HircKind, HircObject, MediaEntry, NodeBase, StateGroupInfo};
use mgrr_formats::wai::Wai;
use mgrr_vfs::{LooseCpk, Vfs};
use std::collections::HashMap;
use std::sync::Arc;

pub const OUTPUT_RATE: u32 = 48_000;
pub const TICK_HZ: u32 = 60;
/// Output frames per 60 Hz game tick.
pub const FRAMES_PER_TICK: usize = (OUTPUT_RATE / TICK_HZ) as usize;

/// Game object id (Wwise `AkGameObjectID`). 0 = the global / listener object.
pub type GameObject = u64;

/// Small deterministic PRNG (xorshift32) so offline renders repeat exactly.
#[derive(Debug, Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed.max(1))
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// Uniform in [0, 1).
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

/// Evaluates a Wwise curve at `x` (`AkCurveInterpolation` shapes).
pub fn eval_curve(c: &Curve, x: f32) -> f32 {
    let p = &c.points;
    let Some(first) = p.first() else { return 0.0 };
    if x <= first.from {
        return first.to;
    }
    let last = p.last().unwrap();
    if x >= last.from {
        return last.to;
    }
    let i = p.windows(2).position(|w| x >= w[0].from && x < w[1].from).unwrap_or(0);
    let (a, b) = (p[i], p[i + 1]);
    let t = ((x - a.from) / (b.from - a.from).max(1e-9)).clamp(0.0, 1.0);
    a.to + (b.to - a.to) * curve_shape(a.interp, t)
}

/// `AkCurveInterpolation` shape: maps t in [0, 1] to [0, 1].
pub fn curve_shape(interp: u32, t: f32) -> f32 {
    use std::f32::consts::FRAC_PI_2;
    let t = t.clamp(0.0, 1.0);
    match interp {
        0 => 1.0 - (1.0 - t).powi(3), // Log3
        1 => (t * FRAC_PI_2).sin(),   // Sine
        2 => 1.0 - (1.0 - t).powi(2), // Log1
        3 => {
            // InvSCurve
            if t < 0.5 {
                0.5 * (1.0 - (1.0 - 2.0 * t).powi(2)).max(0.0).sqrt()
            } else {
                1.0 - 0.5 * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt()
            }
        }
        5 => 0.5 - 0.5 * (t * std::f32::consts::PI).cos(), // SCurve
        6 => t * t,                                        // Exp1
        7 => 1.0 - (t * FRAC_PI_2).cos(),                  // SineRecip
        8 => t * t * t,                                    // Exp3
        9 => 0.0,                                          // Constant
        _ => t,                                            // Linear
    }
}

/// A volume curve value as linear gain. With dB scaling (`AkCurveScaling`
/// 2 / 4, "dB_96_3") the stored points are `linear gain − 1` (−0.99998 =
/// −96.3 dB); with no scaling they are dB.
pub fn curve_gain(c: &Curve, x: f32) -> f32 {
    let v = eval_curve(c, x);
    match c.scaling {
        2 | 4 => (v + 1.0).clamp(0.0, 4.0),
        1 => db_to_gain(v),
        _ => db_to_gain(v),
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Where the listener is (the camera): position and orientation.
#[derive(Debug, Clone, Copy)]
pub struct Listener {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Listener { position: Vec3::ZERO, forward: Vec3::Z, up: Vec3::Y }
    }
}

/// Media embedded in a loaded bank (streamed media go through stream_index).
#[derive(Debug, Clone, Copy)]
enum MediaLoc {
    Bank { bank: usize, entry: MediaEntry },
}

struct LoadedBank {
    name: String,
    id: u32,
    bytes: Vec<u8>,
    data_offset: usize,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct ContainerState {
    /// Recently played children (most recent last) for avoid-repeat.
    history: Vec<u32>,
    /// Shuffle: children not yet played in this round.
    remaining: Vec<u32>,
    /// Sequence step position.
    pub(crate) index: usize,
}

/// Parameters accumulated from a sound up its parent chain.
#[derive(Debug, Clone, Default)]
pub(crate) struct VoiceParams {
    pub(crate) volume_db: f32,
    pitch_cents: f32,
    lpf: f32,
    /// 0 = infinite, else number of plays.
    loops: u32,
    attenuation: Option<u32>,
    spatialized: bool,
    max_instances: Option<(u32, u16)>,
    /// Output bus: the first `OverrideBusId` up the chain (0 = master).
    pub(crate) bus: u32,
}

#[derive(Debug, Clone)]
pub struct Voice {
    pub sound: u32,
    /// The node the Play action targeted (Stop actions match it).
    pub root: u32,
    pub event: u32,
    pub object: GameObject,
    /// Output bus (`bus.rs`).
    pub bus: u32,
    /// Playing id of the posted event (`post_event_playing`).
    pub playing: u32,
    pcm: Arc<Pcm>,
    /// Read position in source frames.
    pos: f64,
    /// Absolute output frame at which the voice starts.
    start: u64,
    gain: f32,
    step: f64,
    lpf: f32,
    loops_left: u32,
    attenuation: Option<u32>,
    spatialized: bool,
    lp_state: [f32; 2],
    stopping: Option<f32>,
    done: bool,
}

/// Something that happens when the mixer clock reaches `at`.
#[derive(Debug, Clone)]
struct Pending {
    at: u64,
    node: u32,
    event: u32,
    object: GameObject,
    volume_db: f32,
    pitch_cents: f32,
    playing: u32,
}

/// Counters for diagnostics and tests.
#[derive(Debug, Default, Clone)]
pub struct EngineStats {
    pub events_posted: usize,
    pub events_missing: usize,
    pub voices_started: usize,
    pub voices_culled: usize,
    pub media_missing: usize,
    pub decode_errors: usize,
    pub music_started: usize,
}

pub struct SoundEngine {
    pub names: Names,
    pub wai: Option<Wai>,
    codebooks: Option<CodebookLibrary>,
    banks: Vec<LoadedBank>,
    pub(crate) objects: HashMap<u32, HircObject>,
    /// source id → location
    media: HashMap<u32, MediaLoc>,
    streams: Vec<LooseCpk>,
    stream_index: HashMap<u32, (usize, usize)>,
    cache: HashMap<u32, Option<Arc<Pcm>>>,
    pub rng: Rng,
    switches: HashMap<(GameObject, u32), u32>,
    pub(crate) states: HashMap<u32, u32>,
    pub(crate) containers: HashMap<(u32, GameObject), ContainerState>,
    positions: HashMap<GameObject, Vec3>,
    pub listener: Listener,
    voices: Vec<Voice>,
    pending: Vec<Pending>,
    /// Interactive music instances (`music.rs`).
    pub(crate) music: Vec<crate::music::MusicInstance>,
    /// State groups from `Init.bnk`'s `STMG` (transition times).
    pub(crate) state_groups: HashMap<u32, StateGroupInfo>,
    /// Music transitions so far (music_log()).
    pub(crate) music_log: Vec<crate::music::MusicEvent>,
    /// Game parameters set by actions (global; the game reads the BGM
    /// director's distances this way) and their `STMG` defaults.
    game_params: HashMap<u32, f32>,
    game_param_defaults: HashMap<u32, f32>,
    /// Mixer clock in output frames.
    pub(crate) frame: u64,
    pub master_gain: f32,
    pub stats: EngineStats,
    /// `Init.bnk`'s buses: volumes and auto-ducking (`bus.rs`).
    pub buses: crate::bus::Buses,
    /// Last playing id handed out (`post_event_playing`).
    next_playing: u32,
    /// Log every posted event / started voice (`--sound` auditioning).
    pub verbose: bool,
    /// PCM streams pushed by the game (movie audio, `stream.rs`).
    pub(crate) pcm_streams: Vec<crate::stream::PcmStream>,
}

impl SoundEngine {
    /// An engine with no banks. `codebooks` is required for Vorbis media.
    pub fn new(codebooks: Option<CodebookLibrary>, names: Names) -> Self {
        SoundEngine {
            names,
            wai: None,
            codebooks,
            banks: Vec::new(),
            objects: HashMap::new(),
            media: HashMap::new(),
            streams: Vec::new(),
            stream_index: HashMap::new(),
            cache: HashMap::new(),
            rng: Rng::new(0x5EED_1234),
            switches: HashMap::new(),
            states: HashMap::new(),
            containers: HashMap::new(),
            positions: HashMap::new(),
            listener: Listener::default(),
            voices: Vec::new(),
            pending: Vec::new(),
            music: Vec::new(),
            state_groups: HashMap::new(),
            music_log: Vec::new(),
            game_params: HashMap::new(),
            game_param_defaults: HashMap::new(),
            frame: 0,
            master_gain: 1.0,
            stats: EngineStats::default(),
            buses: crate::bus::Buses::default(),
            next_playing: 0,
            verbose: false,
            pcm_streams: Vec::new(),
        }
    }

    /// Engine over the install: codebooks from the exe, cue-list names,
    /// `WwiseInfo.wai`, the stream archives and `Init.bnk`.
    pub fn from_install(vfs: &Vfs) -> Result<Self> {
        let codebooks = CodebookLibrary::from_install(&vfs.root)?;
        let mut e = SoundEngine::new(Some(codebooks), Names::load(vfs));
        e.wai = vfs.read_any("sound/WwiseInfo.wai").ok().and_then(|b| Wai::parse(&b).ok());
        for c in [
            "stream.cpk",
            "streamEnglish(US).cpk",
            "stream_dlc1.cpk",
            "stream_dlc1English(US).cpk",
            "stream_dlc2.cpk",
            "stream_dlc2English(US).cpk",
            "stream_dlc3.cpk",
            "stream_dlc3English(US).cpk",
        ] {
            match vfs.open_loose_cpk(&format!("sound/{c}")) {
                Ok(cpk) => e.add_stream_archive(cpk),
                Err(err) => log::warn!("sound/{c}: {err}"),
            }
        }
        if let Ok(b) = vfs.read_any("sound/Init.bnk") {
            e.load_bank("Init", b)?;
        }
        Ok(e)
    }

    pub fn add_stream_archive(&mut self, cpk: LooseCpk) {
        let ci = self.streams.len();
        for (i, e) in cpk.cpk.entries.iter().enumerate() {
            let stem = e.path.rsplit('/').next().unwrap_or("").trim_end_matches(".wem");
            if let Ok(id) = stem.parse::<u32>() {
                self.stream_index.entry(id).or_insert((ci, i));
            }
        }
        self.streams.push(cpk);
    }

    /// Loads a bank from its bytes. Later banks override objects with the
    /// same id.
    pub fn load_bank(&mut self, name: &str, bytes: Vec<u8>) -> Result<u32> {
        let (id, hirc, media, data_offset, settings) = {
            let bank = Bank::parse(&bytes)?;
            let data_offset = if bank.data.is_empty() { 0 } else { bank.data.as_ptr() as usize - bytes.as_ptr() as usize };
            (bank.header.id, bank.hirc, bank.media, data_offset, bank.settings)
        };
        if self.banks.iter().any(|b| b.id == id) {
            return Ok(id);
        }
        if let Some(s) = settings {
            for g in s.state_groups {
                self.state_groups.insert(g.id, g);
            }
            self.game_param_defaults.extend(s.game_parameters);
        }
        let bi = self.banks.len();
        for m in media {
            self.media.entry(m.id).or_insert(MediaLoc::Bank { bank: bi, entry: m });
        }
        let n = hirc.len();
        for o in hirc {
            if let Some(b) = o.bus() {
                self.buses.insert(b);
            }
            self.objects.insert(o.id, o);
        }
        log::info!("bank {name} ({id:#x}): {n} objects");
        self.banks.push(LoadedBank { name: name.to_string(), id, bytes, data_offset });
        Ok(id)
    }

    /// Loads the `.bnk` members of an object DAT (e.g. `pl/pl0010.dat`,
    /// `core.dat`); returns the bank names.
    pub fn load_dat_banks(&mut self, vfs: &Vfs, path: &str) -> Result<Vec<String>> {
        let bytes = vfs.read(path)?;
        let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
        let mut out = Vec::new();
        for e in &dat.entries {
            if e.name.ends_with(".bnk") {
                if let Some(b) = dat.bytes(e) {
                    self.load_bank(&e.name, b.to_vec())?;
                    out.push(e.name.clone());
                }
            }
        }
        Ok(out)
    }

    pub fn bank_names(&self) -> Vec<&str> {
        self.banks.iter().map(|b| b.name.as_str()).collect()
    }

    pub fn object(&self, id: u32) -> Option<&HircObject> {
        self.objects.get(&id)
    }

    pub fn objects(&self) -> impl Iterator<Item = &HircObject> {
        self.objects.values()
    }

    pub fn has_event(&self, id: u32) -> bool {
        matches!(self.objects.get(&id).map(|o| &o.kind), Some(HircKind::Event(_)))
    }

    // ------------------------------------------------------------- game API

    pub fn set_position(&mut self, obj: GameObject, pos: Vec3) {
        self.positions.insert(obj, pos);
    }

    pub fn set_switch(&mut self, obj: GameObject, group: u32, value: u32) {
        self.switches.insert((obj, group), value);
    }

    pub fn set_state(&mut self, group: u32, value: u32) {
        self.states.insert(group, value);
    }

    /// Current value of a state group.
    pub fn state(&self, group: u32) -> Option<u32> {
        self.states.get(&group).copied()
    }

    /// Game parameter (RTPC) value: set by SetGameParameter actions /
    /// `set_game_parameter`, else the `Init.bnk` default.
    pub fn game_parameter(&self, id: u32) -> Option<f32> {
        self.game_params.get(&id).copied().or_else(|| self.game_param_defaults.get(&id).copied())
    }

    pub fn game_parameter_name(&self, name: &str) -> Option<f32> {
        self.game_parameter(self.names.resolve(name))
    }

    pub fn set_game_parameter(&mut self, id: u32, value: f32) {
        self.game_params.insert(id, value);
    }

    /// Current mixer time in output frames.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn voices(&self) -> &[Voice] {
        &self.voices
    }

    /// Voices playing or scheduled.
    pub fn active(&self) -> usize {
        self.voices.len() + self.pending.len() + self.music.len()
    }

    /// Posts an event now. Returns false if the event is unknown or culled.
    pub fn post_event(&mut self, event: u32, obj: GameObject) -> bool {
        self.post_event_delayed(event, obj, 0)
    }

    /// Posts an event that starts `delay` output frames from now (used to
    /// place animation events inside a tick).
    pub fn post_event_delayed(&mut self, event: u32, obj: GameObject, delay: u64) -> bool {
        self.post_event_playing(event, obj, delay).is_some()
    }

    /// Posts an event; returns its playing id (`AkPlayingID`): the voices it
    /// starts carry it (`is_playing`, `stop_playing`).
    pub fn post_event_playing(&mut self, event: u32, obj: GameObject, delay: u64) -> Option<u32> {
        let Some(HircKind::Event(actions)) = self.objects.get(&event).map(|o| o.kind.clone()) else {
            self.stats.events_missing += 1;
            log::debug!("event {} not loaded", self.names.label(event));
            return None;
        };
        // WwiseInfo.wai: events farther than their max radius are not posted.
        if let (Some(r), Some(p)) = (self.wai.as_ref().and_then(|w| w.radius(event)), self.positions.get(&obj)) {
            if r > 0.0 && p.distance(self.listener.position) > r {
                self.stats.voices_culled += 1;
                return None;
            }
        }
        self.next_playing = self.next_playing.wrapping_add(1).max(1);
        let playing = self.next_playing;
        self.stats.events_posted += 1;
        if self.verbose {
            println!("event {} on object {obj}", self.names.label(event));
        }
        for a in actions {
            let Some(HircKind::Action(act)) = self.objects.get(&a).map(|o| o.kind.clone()) else { continue };
            let mut delay_ms = act.prop(prop::DELAY_TIME).unwrap_or(0.0);
            if let Some(r) = act.ranged.iter().find(|r| r.id == prop::DELAY_TIME) {
                delay_ms += self.rng.range(r.min, r.max);
            }
            let at = self.frame + delay + (delay_ms.max(0.0) * OUTPUT_RATE as f32 / 1000.0) as u64;
            match act.kind {
                action::PLAY | action::PLAY_AND_CONTINUE if self.objects.get(&act.target).is_some_and(|o| o.music().is_some()) => {
                    // Music starts resolving now so that the event's following
                    // SetSwitch/SetState actions become transitions.
                    self.music_play(act.target, event, obj, at);
                }
                action::PLAY | action::PLAY_AND_CONTINUE => {
                    let volume_db = act.prop(prop::VOLUME).unwrap_or(0.0);
                    let pitch_cents = act.prop(prop::PITCH).unwrap_or(0.0);
                    self.pending.push(Pending { at, node: act.target, event, object: obj, volume_db, pitch_cents, playing });
                }
                action::STOP_E | action::STOP_E_O | action::STOP_ALL | action::STOP_ALL_O => {
                    let all = matches!(act.kind, action::STOP_ALL | action::STOP_ALL_O);
                    let only_obj = matches!(act.kind, action::STOP_E_O | action::STOP_ALL_O);
                    let fade_ms = act.prop(prop::TRANSITION_TIME).unwrap_or(0.0);
                    // A bus target (e.g. `bgm_pend` → bus `bgm`) stops all music.
                    self.music_stop(if act.target_is_bus || all { None } else { Some(act.target) }, only_obj.then_some(obj), at, fade_ms);
                    let fade = fade_ms.max(10.0) / 1000.0;
                    for v in &mut self.voices {
                        if (all || v.root == act.target) && (!only_obj || v.object == obj) {
                            v.stopping.get_or_insert(fade);
                        }
                    }
                    self.pending.retain(|p| !((all || p.node == act.target) && (!only_obj || p.object == obj)));
                }
                action::SET_SWITCH => {
                    if let Some((g, v)) = act.group_value() {
                        self.set_switch(obj, g, v);
                    }
                }
                action::SET_STATE => {
                    if let Some((g, v)) = act.group_value() {
                        self.set_state(g, v);
                    }
                }
                k if k >> 8 == 0x13 && act.params.len() >= 6 => {
                    // SetGameParameter: u8 fade curve, u8 value meaning
                    // (2 = offset), f32 value (+ random range).
                    let v = f32::from_le_bytes([act.params[2], act.params[3], act.params[4], act.params[5]]);
                    let cur = self.game_parameter(act.target).unwrap_or(0.0);
                    self.game_params.insert(act.target, if act.params[1] == 2 { cur + v } else { v });
                }
                k if k >> 8 == 0x14 => {
                    // ResetGameParameter.
                    self.game_params.remove(&act.target);
                }
                k => log::debug!("action type {k:#06x} not implemented"),
            }
        }
        Some(playing)
    }

    /// Something of playing id `id` is scheduled or audible.
    pub fn is_playing(&self, id: u32) -> bool {
        id != 0 && (self.voices.iter().any(|v| v.playing == id && !v.done) || self.pending.iter().any(|p| p.playing == id))
    }

    /// Stops the voices of a playing id (`AK::SoundEngine::StopPlayingID`)
    /// with a fade.
    pub fn stop_playing(&mut self, id: u32, fade_ms: f32) {
        if id == 0 {
            return;
        }
        let fade = fade_ms.max(10.0) / 1000.0;
        for v in &mut self.voices {
            if v.playing == id {
                v.stopping.get_or_insert(fade);
            }
        }
        self.pending.retain(|p| p.playing != id);
    }

    /// Posts an event by name (FNV-1 hashed) or decimal id.
    pub fn post_event_name(&mut self, name: &str, obj: GameObject) -> bool {
        let id = self.names.resolve(name);
        self.post_event(id, obj)
    }

    /// Stops every voice and pending action.
    pub fn stop_all(&mut self) {
        self.voices.clear();
        self.pending.clear();
        self.music.clear();
    }

    // ---------------------------------------------------------- PCM streams

    /// Opens a game-fed PCM stream (stereo 48 kHz) mixed into `bus`
    /// (`bus::MASTER_BUS` for movie audio). Returns its id.
    pub fn open_stream(&mut self, bus: u32) -> u32 {
        let id = self.pcm_streams.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.pcm_streams.push(crate::stream::PcmStream::new(id, bus));
        id
    }

    pub fn stream(&mut self, id: u32) -> Option<&mut crate::stream::PcmStream> {
        self.pcm_streams.iter_mut().find(|s| s.id == id)
    }

    /// Queues interleaved stereo frames on stream `id`.
    pub fn push_stream(&mut self, id: u32, interleaved: &[f32]) {
        if let Some(s) = self.stream(id) {
            s.push(interleaved);
        }
    }

    pub fn close_stream(&mut self, id: u32) {
        self.pcm_streams.retain(|s| s.id != id);
    }

    // ----------------------------------------------------------- resolution

    fn node(&self, id: u32) -> Option<&NodeBase> {
        self.objects.get(&id).and_then(|o| o.node())
    }

    pub(crate) fn switch_value(&self, obj: GameObject, group_type: u32, group: u32) -> Option<u32> {
        if group_type == 1 {
            self.states.get(&group).copied()
        } else {
            self.switches.get(&(obj, group)).or_else(|| self.switches.get(&(0, group))).copied()
        }
    }

    /// Picks the children a container plays for one trigger. Returns (child,
    /// extra delay in seconds) pairs.
    fn pick(&mut self, id: u32, obj: GameObject, out: &mut Vec<(u32, f32)>, depth: u32) {
        if depth > 16 {
            return;
        }
        let Some(o) = self.objects.get(&id) else { return };
        match o.kind.clone() {
            HircKind::Sound(_) => out.push((id, 0.0)),
            HircKind::RanSeq(c) => {
                if c.playlist.is_empty() {
                    return;
                }
                let key = (id, if c.global { 0 } else { obj });
                if c.continuous {
                    // Continuous: the whole playlist, one after another.
                    // DEVIATION: transitions are approximated as back-to-back
                    // starts spaced by each child's duration; infinite loops
                    // are capped at 8 rounds.
                    let rounds = if c.loop_count == 0 { 8 } else { c.loop_count as usize };
                    let mut t = 0.0;
                    for _ in 0..rounds {
                        let order: Vec<u32> = if c.mode == 0 {
                            let mut v: Vec<u32> = c.playlist.iter().map(|p| p.0).collect();
                            for i in (1..v.len()).rev() {
                                let j = self.rng.next_u32() as usize % (i + 1);
                                v.swap(i, j);
                            }
                            v
                        } else {
                            c.playlist.iter().map(|p| p.0).collect()
                        };
                        for child in order {
                            let mut sub = Vec::new();
                            self.pick(child, obj, &mut sub, depth + 1);
                            let dur = sub.iter().filter_map(|&(s, _)| self.sound_duration(s)).fold(0.0f32, f32::max);
                            for (s, d) in sub {
                                out.push((s, t + d));
                            }
                            let gap = if c.transition_mode == 3 { c.transition_time / 1000.0 } else { 0.0 };
                            t += dur + gap;
                        }
                    }
                    return;
                }
                let chosen = if c.mode == 1 {
                    // Sequence, step: next item each trigger.
                    let st = self.containers.entry(key).or_default();
                    if c.reset_playlist_at_each_play && st.index >= c.playlist.len() {
                        st.index = 0;
                    }
                    let i = st.index % c.playlist.len();
                    st.index = i + 1;
                    c.playlist[i].0
                } else if c.random_mode == 1 {
                    // Shuffle: each child once per round.
                    let st = self.containers.entry(key).or_default();
                    if st.remaining.is_empty() {
                        st.remaining = c.playlist.iter().map(|p| p.0).collect();
                    }
                    let i = self.rng.next_u32() as usize % st.remaining.len();
                    st.remaining.swap_remove(i)
                } else {
                    // Normal random: weighted, avoiding the last N picks.
                    let hist = self.containers.get(&key).map(|s| s.history.clone()).unwrap_or_default();
                    let avoid = (c.avoid_repeat_count as usize).min(c.playlist.len().saturating_sub(1));
                    let recent = &hist[hist.len().saturating_sub(avoid)..];
                    let cands: Vec<(u32, f32)> = c
                        .playlist
                        .iter()
                        .filter(|p| !recent.contains(&p.0))
                        .map(|p| (p.0, if c.using_weight { p.1.max(0) as f32 } else { 1.0 }))
                        .collect();
                    let total: f32 = cands.iter().map(|c| c.1).sum();
                    let mut x = self.rng.f32() * total.max(1e-6);
                    let mut pick = cands.first().map_or(c.playlist[0].0, |c| c.0);
                    for (cid, w) in &cands {
                        if x < *w {
                            pick = *cid;
                            break;
                        }
                        x -= w;
                    }
                    let st = self.containers.entry(key).or_default();
                    st.history.push(pick);
                    if st.history.len() > 32 {
                        st.history.remove(0);
                    }
                    pick
                };
                self.pick(chosen, obj, out, depth + 1);
            }
            HircKind::Switch(s) => {
                let value = self.switch_value(obj, s.group_type, s.group_id).unwrap_or(s.default_switch);
                let nodes = s.switches.iter().find(|(sw, _)| *sw == value).map(|(_, n)| n.clone()).unwrap_or_default();
                for n in nodes {
                    self.pick(n, obj, out, depth + 1);
                }
            }
            HircKind::Layer(l) => {
                for n in l.children {
                    self.pick(n, obj, out, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// Sums the parent chain's parameters (with fresh random offsets).
    pub(crate) fn params(&mut self, sound: u32) -> VoiceParams {
        let mut p = VoiceParams { loops: 1, ..Default::default() };
        let mut id = sound;
        let mut positioned = false;
        for depth in 0..32 {
            let Some(n) = self.node(id).cloned() else { break };
            p.volume_db += n.prop(prop::VOLUME).unwrap_or(0.0);
            p.pitch_cents += n.prop(prop::PITCH).unwrap_or(0.0);
            p.lpf += n.prop(prop::LPF).unwrap_or(0.0);
            for r in &n.ranged {
                let x = self.rng.range(r.min, r.max);
                match r.id {
                    prop::VOLUME => p.volume_db += x,
                    prop::PITCH => p.pitch_cents += x,
                    prop::LPF => p.lpf += x,
                    _ => {}
                }
            }
            if depth == 0 {
                if let Some(l) = n.props.iter().find(|q| q.id == prop::LOOP) {
                    p.loops = l.raw;
                }
            }
            if !positioned && n.positioning.override_parent {
                positioned = true;
                if let Some(d3) = &n.positioning.three_d {
                    p.attenuation = Some(d3.attenuation_id).filter(|&a| a != 0);
                    p.spatialized = d3.spatialized;
                }
            }
            if p.max_instances.is_none() && n.adv.max_instances > 0 {
                p.max_instances = Some((id, n.adv.max_instances));
            }
            if p.bus == 0 && n.override_bus != 0 {
                p.bus = n.override_bus;
            }
            if n.parent == 0 {
                break;
            }
            id = n.parent;
        }
        p
    }

    fn sound_duration(&mut self, sound: u32) -> Option<f32> {
        self.pcm_for(sound).map(|p| p.duration_secs() as f32)
    }

    /// Decoded media of a sound object (cached).
    pub fn pcm_for(&mut self, sound: u32) -> Option<Arc<Pcm>> {
        let Some(HircKind::Sound(s)) = self.objects.get(&sound).map(|o| &o.kind) else { return None };
        let (plugin, src, file, stream_type) = (s.plugin, s.source_id, s.file_id, s.stream_type);
        self.pcm_for_media(plugin, src, file, stream_type)
    }

    /// Decoded media of a source (`AkBankSourceData` fields), cached by the
    /// file actually decoded. Streamed / prefetch sources read the stream
    /// archive entry named after `file` (prefetch sources keep only a head
    /// in the bank, under `src`), falling back to `src`.
    pub fn pcm_for_media(&mut self, plugin: u32, src: u32, file: u32, stream_type: u32) -> Option<Arc<Pcm>> {
        if plugin & 0xF == 2 {
            // Source plug-ins (Silence, tone generators): nothing to decode.
            return None;
        }
        let streamed = stream_type != 0;
        let key = if streamed && self.stream_index.contains_key(&file) { file } else { src };
        if let Some(c) = self.cache.get(&key) {
            return c.clone();
        }
        let from_stream =
            |e: &Self| e.stream_index.get(&key).and_then(|&(c, i)| e.streams[c].read_entry(&e.streams[c].cpk.entries[i]).ok());
        let from_bank = |e: &Self| match e.media.get(&src).copied() {
            Some(MediaLoc::Bank { bank, entry }) => {
                let b = &e.banks[bank];
                let o = b.data_offset + entry.offset as usize;
                b.bytes.get(o..o + entry.size as usize).map(<[u8]>::to_vec)
            }
            None => None,
        };
        // Streamed / prefetched sounds: the full file is in a stream archive
        // (a bank only holds the prefetch head).
        let bytes = if streamed { from_stream(self).or_else(|| from_bank(self)) } else { from_bank(self).or_else(|| from_stream(self)) };
        let pcm = match bytes {
            None => {
                self.stats.media_missing += 1;
                log::debug!("media {} not found", self.names.label(src));
                None
            }
            Some(b) => match decode_wem(&b, self.codebooks.as_ref()) {
                Ok(p) => Some(Arc::new(p)),
                Err(e) => {
                    self.stats.decode_errors += 1;
                    log::warn!("decoding media {src}: {e}");
                    None
                }
            },
        };
        self.cache.insert(key, pcm.clone());
        pcm
    }

    fn start_pending(&mut self, p: Pending) {
        let mut picks = Vec::new();
        self.pick(p.node, p.object, &mut picks, 0);
        for (sound, delay) in picks {
            let Some(pcm) = self.pcm_for(sound) else { continue };
            if pcm.frames() == 0 {
                continue;
            }
            let vp = self.params(sound);
            if let Some((node, max)) = vp.max_instances {
                let n = self.voices.iter().filter(|v| v.root == node || v.sound == node).count();
                if n >= max as usize {
                    self.stats.voices_culled += 1;
                    continue;
                }
            }
            let pitch = vp.pitch_cents + p.pitch_cents;
            let step = pcm.sample_rate as f64 / OUTPUT_RATE as f64 * 2f64.powf(pitch as f64 / 1200.0);
            let v = Voice {
                sound,
                root: p.node,
                event: p.event,
                object: p.object,
                bus: if vp.bus == 0 { crate::bus::MASTER_BUS } else { vp.bus },
                playing: p.playing,
                pcm,
                pos: 0.0,
                start: p.at.max(self.frame) + (delay.max(0.0) * OUTPUT_RATE as f32) as u64,
                gain: db_to_gain(vp.volume_db + p.volume_db),
                step,
                lpf: vp.lpf.clamp(0.0, 100.0),
                loops_left: vp.loops,
                attenuation: vp.attenuation,
                spatialized: vp.spatialized,
                lp_state: [0.0; 2],
                stopping: None,
                done: false,
            };
            if self.verbose {
                println!(
                    "  voice {} ({:.2} s, {} ch @ {} Hz) gain {:+.1} dB pitch {:+.0} c lpf {:.0} 3d {:?}",
                    self.names.label(sound),
                    v.pcm.duration_secs(),
                    v.pcm.channels,
                    v.pcm.sample_rate,
                    vp.volume_db + p.volume_db,
                    pitch,
                    v.lpf,
                    v.attenuation
                );
            }
            self.stats.voices_started += 1;
            self.voices.push(v);
        }
    }

    /// Distance gain, LPF add and (left, right) pan gains of a voice.
    fn spatial(&self, v: &Voice) -> (f32, f32, [f32; 2]) {
        let center = std::f32::consts::FRAC_1_SQRT_2;
        let Some(att_id) = v.attenuation else { return (1.0, 0.0, [center, center]) };
        let pos = self.positions.get(&v.object).copied().unwrap_or(self.listener.position);
        let rel = pos - self.listener.position;
        let dist = rel.length();
        let att: Option<&Attenuation> = match self.objects.get(&att_id).map(|o| &o.kind) {
            Some(HircKind::Attenuation(a)) => Some(a),
            _ => None,
        };
        let (mut gain, mut lpf, mut spread) = (1.0, 0.0, 0.0);
        if let Some(a) = att {
            if let Some(c) = a.curve(0) {
                gain = curve_gain(c, dist);
            }
            if let Some(c) = a.curve(2) {
                lpf = eval_curve(c, dist);
            }
            if let Some(c) = a.curve(3) {
                spread = eval_curve(c, dist).clamp(0.0, 100.0) / 100.0;
            }
        }
        let mut pan = 0.0;
        if v.spatialized && dist > 1e-3 {
            let fwd = self.listener.forward.normalize_or_zero();
            let right = fwd.cross(self.listener.up).normalize_or_zero();
            pan = (rel / dist).dot(right).clamp(-1.0, 1.0) * (1.0 - spread);
        }
        let ang = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        (gain, lpf, [ang.cos(), ang.sin()])
    }

    /// Mixes `out.len() / 2` stereo frames (interleaved) at 48 kHz and
    /// advances the clock.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = out.len() / 2;
        let end = self.frame + frames as u64;
        // Start everything due before the end of this block (voices carry
        // their exact start frame).
        let mut due = Vec::new();
        self.pending.retain(|p| {
            if p.at < end {
                due.push(p.clone());
                false
            } else {
                true
            }
        });
        due.sort_by_key(|p| p.at);
        for p in due {
            self.start_pending(p);
        }
        // Interactive music: transitions / scheduling for this block.
        self.music_update(frames);
        // Buses with sound this block drive the ducking (`bus.rs`).
        if !self.buses.is_empty() {
            let mut active: std::collections::HashSet<u32> = self.voices.iter().filter(|v| !v.done && v.start < end).map(|v| v.bus).collect();
            active.extend(self.pcm_streams.iter().filter(|s| s.queued() > 0 && !s.paused).map(|s| s.bus));
            self.music_active_buses(&mut active, frames);
            self.buses.update(&active, frames as u64, OUTPUT_RATE);
        }
        let mut voices = std::mem::take(&mut self.voices);
        for v in &mut voices {
            let (dist_gain, lpf_add, pan) = self.spatial(v);
            let (bus0, bus1) = self.buses.block_gain(v.bus);
            let bus_step = (bus1 - bus0) / frames.max(1) as f32;
            let src_ch = v.pcm.channels as usize;
            let src_frames = v.pcm.frames();
            // One-pole low-pass: LPF 0 = open, 100 = closed (Wwise's 0-100
            // scale mapped exponentially onto a cutoff).
            let lpf = (v.lpf + lpf_add).clamp(0.0, 100.0);
            let cutoff = 20000.0 * (0.01f32).powf(lpf / 100.0 * 1.5);
            let a = 1.0 - (-2.0 * std::f32::consts::PI * cutoff / OUTPUT_RATE as f32).exp();
            let g = v.gain * dist_gain * self.master_gain;
            // 2D stereo sources play straight through; mono and 3D sources pan.
            let gains = if v.attenuation.is_none() && src_ch >= 2 { [1.0, 1.0] } else { pan };
            for (i, o) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let f = self.frame + i as u64;
                if f < v.start {
                    continue;
                }
                if let Some(t) = v.stopping.as_mut() {
                    *t -= 1.0 / OUTPUT_RATE as f32;
                    if *t <= 0.0 {
                        v.done = true;
                        break;
                    }
                }
                let ip = v.pos as usize;
                if ip + 1 >= src_frames {
                    if v.loops_left != 1 {
                        if v.loops_left > 1 {
                            v.loops_left -= 1;
                        }
                        v.pos -= src_frames as f64;
                        continue;
                    }
                    v.done = true;
                    break;
                }
                let fr = (v.pos - ip as f64) as f32;
                let s = &v.pcm.samples;
                let mut lr = [0.0f32; 2];
                if src_ch == 1 {
                    let x = s[ip] + (s[ip + 1] - s[ip]) * fr;
                    lr = [x, x];
                } else {
                    for (c, y) in lr.iter_mut().enumerate() {
                        let a0 = s[ip * src_ch + c];
                        let a1 = s[(ip + 1) * src_ch + c];
                        *y = a0 + (a1 - a0) * fr;
                    }
                    if v.attenuation.is_some() {
                        let m = 0.5 * (lr[0] + lr[1]);
                        lr = [m, m];
                    }
                }
                let gb = g * (bus0 + bus_step * i as f32);
                for c in 0..2 {
                    v.lp_state[c] += a * (lr[c] - v.lp_state[c]);
                    o[c] += v.lp_state[c] * gb * gains[c];
                }
                v.pos += v.step;
            }
        }
        voices.retain(|v| !v.done);
        self.voices = voices;
        self.music_mix(out);
        for s in &mut self.pcm_streams {
            let (g0, g1) = self.buses.block_gain(s.bus);
            s.mix(out, g0 * self.master_gain, g1 * self.master_gain);
        }
        // Soft limiter: transparent below 0.75, smooth knee to ±1.
        for s in out.iter_mut() {
            let x = *s;
            if x.abs() > 0.75 {
                *s = x.signum() * (0.75 + 0.25 * ((x.abs() - 0.75) / 0.25).tanh());
            }
        }
        self.frame = end;
    }

    /// Renders `ticks` game ticks (800 frames each) into a new buffer.
    pub fn render_ticks(&mut self, ticks: usize) -> Vec<f32> {
        let mut buf = vec![0.0; ticks * FRAMES_PER_TICK * 2];
        self.render(&mut buf);
        buf
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::bnk::CurvePoint;

    #[test]
    fn curves() {
        let c = Curve {
            scaling: 2,
            points: vec![
                CurvePoint { from: 0.0, to: 0.0, interp: 9 },
                CurvePoint { from: 2.0, to: 0.0, interp: 4 },
                CurvePoint { from: 30.0, to: -1.0, interp: 4 },
            ],
        };
        assert!((curve_gain(&c, 1.0) - 1.0).abs() < 1e-6);
        assert!((curve_gain(&c, 16.0) - 0.5).abs() < 1e-6);
        assert!(curve_gain(&c, 50.0) < 1e-6);
    }

    #[test]
    fn rng_range() {
        let mut r = Rng::new(7);
        for _ in 0..1000 {
            let x = r.range(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&x));
        }
    }
}
