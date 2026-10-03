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
        Ok(SoundRuntime { engine, _output: output, cues: Vec::new(), next: 0, track: Vec::new(), ticks: 0 })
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
