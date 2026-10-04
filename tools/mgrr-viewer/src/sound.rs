//! Sound in the viewer: `--sound <event>` auditioning, and in stage mode the
//! animation sequence's `SeTrack` events (footsteps, swings, voice) on
//! Raiden plus the `--fx` effects' sounds, mixed by `mgrr-audio`.
//!
//! The game posts `SeTrack` events when the motion passes their
//! `StartTime`; we replay that schedule from the viewer's motion sequence
//! (looping motions repeat their events every loop). Headless `--record`
//! renders the mixer offline in lockstep with the 60 fps frames (800 samples
//! per frame at 48 kHz) and muxes the WAV into the mp4.

use super::*;
use mgrr_audio::bgm::{self, BgmDirector, EnemyInfo};
use mgrr_audio::{GameObject, Listener, SoundEngine, FRAMES_PER_TICK, OUTPUT_RATE};
use std::sync::Mutex;

/// Raiden's game object.
pub const PLAYER: GameObject = 1;
/// First game object used for `--fx` emitters.
const FX_OBJECT: GameObject = 100;

/// A timed event post.
#[derive(Debug, Clone)]
pub struct Cue {
    pub time: f32,
    pub event: u32,
    pub object: GameObject,
    pub label: String,
}

pub struct SoundRuntime {
    pub engine: Arc<Mutex<SoundEngine>>,
    _output: Option<mgrr_audio::device::AudioOutput>,
    pub cues: Vec<Cue>,
    next: usize,
    /// Rendered soundtrack (offline mode), interleaved stereo.
    pub track: Vec<f32>,
    /// Ticks rendered offline.
    ticks: u64,
    /// BGM: director + timed music actions.
    pub music: Option<MusicRuntime>,
}

/// A timed music action (`--music-state-at`, `--enemy-at`).
#[derive(Debug, Clone)]
pub enum MusicCue {
    /// State (and global switch) group = value.
    Set(u32, u32, String),
    Event(String),
    Enemy(Option<EnemyInfo>),
}

/// The BGM side of the viewer: the game's BGM director (phase-start events
/// and the stealth/battle status logic) ticked at 60 Hz, plus scripted
/// state changes / events / enemies.
pub struct MusicRuntime {
    pub director: BgmDirector,
    cues: Vec<(f32, MusicCue)>,
    next: usize,
    enemy: Option<EnemyInfo>,
    /// Director ticks run so far.
    ticks: u64,
    /// Lines already printed from the director / music logs.
    printed: (usize, usize),
}

fn parse_music_cues(cli: &Cli, names: &mgrr_audio::Names) -> Result<Vec<(f32, MusicCue)>> {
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

/// Loads the BGM banks: `sound/bgm/BGM*.bnk`, the stage DATs and --music-banks.
fn load_music_banks(e: &mut SoundEngine, vfs: &Vfs, dats: &[String]) {
    for b in ["sound/bgm/BGM.bnk", "sound/bgm/BGM_DLC2.bnk", "sound/bgm/BGM_DLC3.bnk"].iter().map(|s| s.to_string()).chain(dats.iter().cloned()) {
        let r = if b.ends_with(".bnk") {
            vfs.read_any(&b).map_err(anyhow::Error::from).and_then(|bytes| Ok(e.load_bank(&b, bytes).map(|_| vec![b.clone()])?))
        } else {
            e.load_dat_banks(vfs, &b).map_err(anyhow::Error::from)
        };
        match r {
            Ok(n) => println!("music banks from {b}: {n:?}"),
            Err(err) => println!("music banks from {b}: {err}"),
        }
    }
}

impl MusicRuntime {
    /// Boots the BGM director, starts the phase (`phase`, `subphase`) or
    /// the `--music` event, and preloads the music's media.
    pub fn start(e: &mut SoundEngine, vfs: &Vfs, cli: &Cli, phase: Option<(&str, &str)>, dats: &[String]) -> Result<MusicRuntime> {
        let t0 = std::time::Instant::now();
        let mut dats: Vec<String> = dats.to_vec();
        dats.extend(cli.music_banks.iter().cloned());
        load_music_banks(e, vfs, &dats);
        let number = phase.and_then(|(p, _)| bgm::phase_number(p)).unwrap_or(0);
        let mut director = BgmDirector::new(number);
        director.boot(e);
        for s in &cli.music_state {
            let (g, v) = s.split_once('=').context("--music-state group=value")?;
            let (g, v) = (e.names.resolve(g), e.names.resolve(v));
            e.set_state(g, v);
            e.set_switch(0, g, v);
        }
        let start_event = match (&cli.music, phase) {
            (Some(m), _) => Some(m.clone()),
            (None, Some((_, sub))) => Some(format!("bgm_pstart_p{number:03x}_{sub}")),
            (None, None) => None,
        };
        if let Some(ev) = &start_event {
            let n = e.preload_music(e.names.resolve(ev));
            println!("music: preloaded {n} media for {ev} ({:.1} s)", t0.elapsed().as_secs_f32());
        }
        match (&cli.music, phase) {
            (None, Some((_, sub))) => director.phase_start(e, sub),
            (Some(m), _) => {
                if phase.is_some() {
                    director.phase_start_common(e);
                }
                if !e.post_event_name(m, 0) {
                    bail!("music event {m} is not in the loaded banks {:?} (add --music-banks)", e.bank_names());
                }
            }
            (None, None) => {}
        }
        let cues = parse_music_cues(cli, &e.names)?;
        let rt = MusicRuntime { director, cues, next: 0, enemy: None, ticks: 0, printed: (0, 0) };
        Ok(rt)
    }

    /// Plays a stand-alone music `event` (e.g. the title's `bgm_pstart_pf09`)
    /// from the banks in `dats` (+ `sound/bgm/BGM*.bnk`), after `bgm_init`.
    pub fn start_event(e: &mut SoundEngine, vfs: &Vfs, event: &str, dats: &[String]) -> Result<MusicRuntime> {
        load_music_banks(e, vfs, dats);
        let mut director = BgmDirector::new(0);
        director.boot(e);
        let n = e.preload_music(e.names.resolve(event));
        println!("music: preloaded {n} media for {event}");
        if !e.post_event_name(event, 0) {
            bail!("music event {event} is not in the loaded banks {:?}", e.bank_names());
        }
        Ok(MusicRuntime { director, cues: Vec::new(), next: 0, enemy: None, ticks: 0, printed: (0, 0) })
    }

    /// Runs director ticks up to time `t` (60 Hz), applying due cues.
    pub fn advance(&mut self, e: &mut SoundEngine, t: f32) {
        let target = (t * 60.0).floor() as u64 + 1;
        while self.ticks < target {
            let tt = self.ticks as f32 / 60.0;
            while let Some((ct, cue)) = self.cues.get(self.next).filter(|c| c.0 <= tt + 1e-4) {
                match cue {
                    MusicCue::Set(g, v, label) => {
                        e.set_state(*g, *v);
                        e.set_switch(0, *g, *v);
                        println!("music {ct:.2}s: set {label}");
                    }
                    MusicCue::Event(name) => {
                        let ok = e.post_event_name(name, 0);
                        println!("music {ct:.2}s: post {name}{}", if ok { "" } else { " (not in banks)" });
                    }
                    MusicCue::Enemy(en) => {
                        self.enemy = *en;
                        println!("music {ct:.2}s: enemy {en:?}");
                    }
                }
                self.next += 1;
            }
            self.director.tick(e, self.enemy);
            self.ticks += 1;
        }
        // Echo what the director posted and what the music did.
        for l in &self.director.log[self.printed.0..] {
            println!("bgm director {t:.2}s: {l}");
        }
        self.printed.0 = self.director.log.len();
        for m in &e.music_log()[self.printed.1..] {
            println!("music {:.3}s: {}", m.at as f64 / OUTPUT_RATE as f64, m.what);
        }
        self.printed.1 = e.music_log().len();
    }
}

/// `SeTrack` events of one motion: (StartTime seconds, EventName).
pub fn se_events(dat: &Dat, motion: &str) -> Vec<(f32, String)> {
    let Some(bytes) = dat.get(&format!("{motion}_0_seq.bxm")) else { return Vec::new() };
    let Ok(bxm) = mgrr_formats::bxm::Bxm::parse(bytes) else { return Vec::new() };
    let Some(track) = bxm.root.find("SeTrack") else { return Vec::new() };
    let mut out: Vec<(f32, String)> = track
        .children_named("Seq")
        .filter_map(|s| Some((s.attr("StartTime")?.parse().ok()?, s.attr("EventName")?.to_string())))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

impl SoundRuntime {
    /// Engine with Init.bnk + the given DAT banks; `realtime` opens the audio
    /// device (window mode).
    pub fn new(vfs: &Vfs, banks: &[String], realtime: bool) -> Result<SoundRuntime> {
        let t0 = std::time::Instant::now();
        let mut engine = SoundEngine::from_install(vfs)?;
        engine.verbose = std::env::var_os("MGRR_SOUND_VERBOSE").is_some();
        for b in banks {
            let r = if b.ends_with(".bnk") { engine.load_bank(b, vfs.read_any(b)?).map(|_| vec![b.clone()]) } else { engine.load_dat_banks(vfs, b) };
            match r {
                Ok(n) => println!("sound banks from {b}: {n:?}"),
                Err(e) => println!("sound banks from {b}: {e}"),
            }
        }
        // Raiden's defaults: concrete footsteps; blade = the pl0102 sword the
        // viewer attaches (its swish media live in pl0102.bnk).
        let n = &engine.names;
        let (rigid, conc) = (n.resolve("RigidAttrTypes"), n.resolve("conc"));
        let (wep, blade) = (n.resolve("pl_wep1_type"), n.resolve("pl0102"));
        engine.set_switch(PLAYER, rigid, conc);
        engine.set_state(wep, blade);
        println!("sound engine ready ({} banks, {:.1} s)", engine.bank_names().len(), t0.elapsed().as_secs_f32());
        let engine = Arc::new(Mutex::new(engine));
        let output = if realtime {
            match mgrr_audio::device::AudioOutput::start(engine.clone()) {
                Ok(o) => {
                    println!("audio output {} Hz, {} channels", o.sample_rate, o.channels);
                    Some(o)
                }
                Err(e) => {
                    println!("no audio output: {e}");
                    None
                }
            }
        } else {
            None
        };
        Ok(SoundRuntime { engine, _output: output, cues: Vec::new(), next: 0, track: Vec::new(), ticks: 0, music: None })
    }

    pub fn add_cue(&mut self, time: f32, name: &str, object: GameObject) {
        let event = self.engine.lock().unwrap().names.resolve(name);
        self.cues.push(Cue { time, event, object, label: name.to_string() });
    }

    /// Schedules the `SeTrack` events of an animation sequence on the player.
    pub fn add_animation(&mut self, dat: &Dat, anim: &Animator) {
        for (i, name) in anim.names.iter().enumerate() {
            let start = anim.segment_start(i);
            let last = i + 1 == anim.names.len();
            let len = anim.durations[i];
            let period = anim.player.motions[i].loop_frames() / FRAMES_PER_SECOND;
            let events = se_events(dat, name);
            // The last motion loops forever: cover 60 s.
            let span = if last { 60.0 } else { len };
            let mut k = 0;
            while period > 0.05 && k as f32 * period < span {
                for (t, ev) in &events {
                    let local = k as f32 * period + t;
                    if local < span {
                        self.add_cue(start + local, ev, PLAYER);
                    }
                }
                k += 1;
            }
        }
        self.sort();
    }

    /// Schedules a sound for an effect that fires at `start` (+ `every`).
    pub fn add_fx(&mut self, name: &str, index: usize, pos: Vec3, start: f32, every: f32) {
        let obj = FX_OBJECT + index as GameObject;
        self.engine.lock().unwrap().set_position(obj, pos);
        let mut t = start;
        while t < 120.0 {
            self.add_cue(t, name, obj);
            if every <= 0.0 {
                break;
            }
            t += every;
        }
        self.sort();
    }

    fn sort(&mut self) {
        self.cues.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    pub fn set_listener(&self, eye: Vec3, target: Vec3, player: Vec3) {
        let mut e = self.engine.lock().unwrap();
        e.listener = Listener { position: eye, forward: (target - eye).normalize_or_zero(), up: Vec3::Y };
        e.set_position(PLAYER, player);
    }

    /// Real time: posts every cue up to `t`.
    pub fn post_until(&mut self, t: f32) {
        let mut e = self.engine.lock().unwrap();
        if let Some(m) = self.music.as_mut() {
            m.advance(&mut e, t);
        }
        while let Some(c) = self.cues.get(self.next).filter(|c| c.time <= t) {
            if !e.post_event(c.event, c.object) {
                log::info!("sound event {} not playable", c.label);
            }
            self.next += 1;
        }
    }

    /// Offline: posts the cues of the tick starting at `t` (placed at their
    /// exact sample) and renders one tick into `track`.
    pub fn render_tick(&mut self, t: f32) {
        let mut e = self.engine.lock().unwrap();
        if let Some(m) = self.music.as_mut() {
            m.advance(&mut e, t);
        }
        let tick_end = t + 1.0 / 60.0;
        while let Some(c) = self.cues.get(self.next).filter(|c| c.time < tick_end) {
            let delay = ((c.time - t).max(0.0) * OUTPUT_RATE as f32) as u64;
            if !e.post_event_delayed(c.event, c.object, delay) {
                log::info!("sound event {} not playable", c.label);
            }
            self.next += 1;
        }
        let n = self.track.len();
        self.track.resize(n + FRAMES_PER_TICK * 2, 0.0);
        e.render(&mut self.track[n..]);
        self.ticks += 1;
    }

    /// Writes the offline soundtrack.
    pub fn write_track(&self, path: &Path) -> Result<()> {
        mgrr_audio::wav::write_wav(path, OUTPUT_RATE, 2, &self.track)?;
        let rms = (self.track.iter().map(|s| s * s).sum::<f32>() / self.track.len().max(1) as f32).sqrt();
        let peak = self.track.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        let st = self.engine.lock().unwrap().stats.clone();
        println!("soundtrack: {:.1} s, rms {rms:.4}, peak {peak:.3}; {st:?}", self.track.len() as f32 / 2.0 / OUTPUT_RATE as f32);
        Ok(())
    }
}

/// `--music <event>` without a stage: boot the BGM director (`bgm_init`),
/// post the event and play --seconds of it on the audio device, or render
/// them to --sound-wav, applying --music-state-at / --enemy-at on the way.
pub fn audition_music(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let mut rt = SoundRuntime::new(vfs, &[], cli.sound_wav.is_none())?;
    {
        let mut e = rt.engine.lock().unwrap();
        // Phase-specific events (`bgm_pa10_statusSB_*`) need the phase number:
        // take it from a `bgm_pstart_p<phase>_...` event name.
        let phase = cli.music.as_deref().and_then(|m| m.strip_prefix("bgm_pstart_")).and_then(|r| r.split('_').next()).map(str::to_string);
        let m = MusicRuntime::start(&mut e, vfs, cli, None, &[])?;
        rt.music = Some(m);
        if let (Some(p), Some(m)) = (phase.and_then(|p| bgm::phase_number(&p)), rt.music.as_mut()) {
            m.director.phase = p;
        }
    }
    let seconds = cli.seconds.max(1.0);
    if let Some(out) = &cli.sound_wav {
        let ticks = (seconds * 60.0).ceil() as u64;
        for i in 0..ticks {
            rt.render_tick(i as f32 / 60.0);
        }
        ensure_parent(out)?;
        rt.write_track(out)?;
        println!("wrote {}", out.display());
        return Ok(());
    }
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs_f32() < seconds {
        rt.post_until(t0.elapsed().as_secs_f32());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}

/// `--sound <event>` without a stage: play the event through the audio
/// device (or render it to `--sound-wav`), `--sound-repeat` times.
pub fn audition(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let event = cli.sound.as_deref().unwrap();
    let rt = SoundRuntime::new(vfs, &cli.sound_banks, cli.sound_wav.is_none())?;
    {
        let mut e = rt.engine.lock().unwrap();
        e.verbose = true;
        for s in &cli.sound_set {
            let (g, v) = s.split_once('=').context("--sound-set group=value")?;
            let (g, v) = (e.names.resolve(g), e.names.resolve(v));
            e.set_switch(0, g, v);
            e.set_switch(PLAYER, g, v);
            e.set_state(g, v);
        }
        let id = e.names.resolve(event);
        if !e.has_event(id) {
            bail!("event {event} ({id}) is not in the loaded banks {:?} (add --sound-banks)", e.bank_names());
        }
    }
    let id = rt.engine.lock().unwrap().names.resolve(event);
    if let Some(out) = &cli.sound_wav {
        let mut track = Vec::new();
        let mut e = rt.engine.lock().unwrap();
        for _ in 0..cli.sound_repeat.max(1) {
            e.post_event(id, 0);
            let mut ticks = 0;
            while (e.active() > 0 || ticks < 30) && ticks < 60 * 20 {
                track.extend(e.render_ticks(1));
                ticks += 1;
            }
        }
        ensure_parent(out)?;
        mgrr_audio::wav::write_wav(out, OUTPUT_RATE, 2, &track)?;
        println!("wrote {} ({:.2} s)", out.display(), track.len() as f32 / 2.0 / OUTPUT_RATE as f32);
        return Ok(());
    }
    for _ in 0..cli.sound_repeat.max(1) {
        rt.engine.lock().unwrap().post_event(id, 0);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let t0 = std::time::Instant::now();
        while rt.engine.lock().unwrap().active() > 0 && t0.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    Ok(())
}
