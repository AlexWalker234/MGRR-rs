//! The codec manager (`0x01B36100`, `docs/radio.md`): plays the phase's
//! radio sequences (`Codec_<phase>.rad`) step by step.
//!
//! * `start` (`0x00938DB0`): a sequence by name hash; while one plays, others
//!   wait in a FIFO of 16 (`0x00937770`, duplicates refused by `0x00936BC0`);
//!   the playing one is never restarted.
//! * window step (`0x0093A590`): open / close a character's face window and
//!   wait for it.
//! * talk step (`0x0093A7A0`): clear the subtitle, post the line's voice
//!   event, show its subtitle (event = hash of the line id), set the face's
//!   talk motion; the line lasts while the voice plays and at least 1000 ms
//!   (`0x0163D158`); with `d` = 1 the voice is stopped and the face reset
//!   (expression 100) at its end.
//! * wait step (`0x0093A6C0`): `Entry::wait_ms`.
//! * end (`0x0093A230`): the hash joins the "ended" list (`CodecSeqEnd`
//!   conditions), the voice stops, the subtitle clears (`0x00937530`), the
//!   next queued sequence starts.
//! * `end` (`cActCodecEnd`, `0x00939EF0`): stops the named sequence (not
//!   recorded as ended) and closes its windows; `end_all` also clears the
//!   queue.
//!
//! Time is in milliseconds (the exe's clock `0x00DF81D0`); here 1000/60 per
//! tick.

use mgrr_formats::rad::{Command, Rad, Record};
use std::collections::VecDeque;
use std::sync::Arc;

/// Minimum length of a talk step (ms, `0x0163D158`).
pub const MIN_LINE_MS: f32 = 1000.0;
/// Queue length (`0x00937770`: 16 slots).
pub const QUEUE: usize = 16;

/// Characters the window step ignores (`0x0093A590`: none / special ids).
fn no_window(character: u32) -> bool {
    matches!(character, 0 | 0xD | 0xE | 99 | 0x62)
}

/// The face motion of an expression (`0x00984810`): `0x101` talk (row 1),
/// rows 2 / 3 / 4 for expressions 2 / 1 / 4, `0x1x` = the second talk
/// variant, 100 = the idle pose of the current row.
pub fn face_motion(expression: u32, current: u32) -> u32 {
    match expression {
        1 => 0x301,
        2 => 0x201,
        4 => 0x401,
        0x10 => 0x102,
        0x11 => 0x302,
        0x12 => 0x202,
        0x14 => 0x402,
        100 => match current & 0xF00 {
            0x300 => 0x300,
            0x200 => 0x200,
            0x400 => 0x400,
            _ => 0x100,
        },
        _ => 0x101,
    }
}

/// What the codec manager drives (the Bevy side implements it).
pub trait CodecHost {
    /// Posts the line's voice event (2D); its playing id.
    fn post_voice(&mut self, line: &str) -> Option<u32>;
    fn voice_playing(&self, id: u32) -> bool;
    fn stop_voice(&mut self, id: u32);
    /// Shows a subtitle (MCD event id) or clears it.
    fn subtitle(&mut self, event: Option<u32>);
    /// Opens / closes a character's face window.
    fn window(&mut self, character: u32, open: bool);
    /// The window reached the asked state.
    fn window_done(&self, character: u32, open: bool) -> bool;
    /// Closes every face window (forced end).
    fn close_windows(&mut self);
    /// The face's motion (`face_motion`).
    fn face(&mut self, character: u32, motion: u32);
    /// A sequence started / ended (logs, BGM codec states of forced kinds).
    fn started(&mut self, _name: &str, _kind: u32) {}
    fn ended(&mut self, _name: &str, _kind: u32) {}
}

#[derive(Debug, Clone)]
struct Playing {
    record: usize,
    entry: usize,
    /// Step state (the exe's `+0x2C`).
    step: u8,
    elapsed: f32,
    wait: f32,
    voice: Option<u32>,
    /// A window step asked for a window (closed on a forced end).
    windows: bool,
}

#[derive(Default)]
pub struct CodecManager {
    pub rad: Option<Arc<Rad>>,
    current: Option<Playing>,
    queue: VecDeque<usize>,
    /// Hashes of the sequences that played to their end.
    pub ended: Vec<u32>,
    face: u32,
    /// Lines shown so far (logs, tests).
    pub lines: Vec<String>,
}

impl CodecManager {
    pub fn new(rad: Option<Arc<Rad>>) -> Self {
        CodecManager { rad, face: 0x100, ..Default::default() }
    }

    fn record(&self, i: usize) -> Option<&Record> {
        self.rad.as_ref().and_then(|r| r.records.get(i))
    }

    /// The playing sequence's name.
    pub fn playing(&self) -> Option<&str> {
        self.current.as_ref().and_then(|p| self.record(p.record)).map(|r| r.name.as_str())
    }

    pub fn is_playing(&self) -> bool {
        self.current.is_some()
    }

    pub fn has_ended(&self, hash: u32) -> bool {
        self.ended.contains(&hash)
    }

    /// `cActCodecStart`: starts or queues a sequence by name; false if the
    /// phase has no such sequence.
    pub fn start(&mut self, name: &str, host: &mut dyn CodecHost) -> bool {
        let hash = mgrr_formats::mcd::label_hash(name);
        let Some(i) = self.rad.as_ref().and_then(|r| r.records.iter().position(|x| x.hash == hash)) else { return false };
        match &self.current {
            Some(p) if p.record == i => {}
            Some(_) => {
                if self.queue.len() < QUEUE && !self.queue.contains(&i) {
                    self.queue.push_back(i);
                }
            }
            None => self.begin(i, host),
        }
        true
    }

    fn begin(&mut self, i: usize, host: &mut dyn CodecHost) {
        let Some(r) = self.record(i).cloned() else { return };
        self.current = Some(Playing { record: i, entry: 0, step: 0, elapsed: 0.0, wait: 0.0, voice: None, windows: false });
        host.started(&r.name, r.kind);
    }

    /// `cActCodecEnd`: stops the sequence if it is the playing one.
    pub fn end(&mut self, name: &str, host: &mut dyn CodecHost) {
        let hash = mgrr_formats::mcd::label_hash(name);
        if self.current.as_ref().and_then(|p| self.record(p.record)).is_some_and(|r| r.hash == hash) {
            self.finish(false, true, host);
        }
    }

    /// `cActCodecEndAll`.
    pub fn end_all(&mut self, host: &mut dyn CodecHost) {
        self.queue.clear();
        if self.current.is_some() {
            self.finish(false, true, host);
        }
    }

    /// `0x00937530` + the queue: the end of the playing sequence.
    fn finish(&mut self, completed: bool, forced: bool, host: &mut dyn CodecHost) {
        let Some(p) = self.current.take() else { return };
        let (name, hash, kind) = self.record(p.record).map_or((String::new(), 0, 0), |r| (r.name.clone(), r.hash, r.kind));
        if completed && !self.ended.contains(&hash) {
            self.ended.push(hash);
        }
        if let Some(v) = p.voice {
            host.stop_voice(v);
        }
        host.subtitle(None);
        if forced && p.windows {
            host.close_windows();
        }
        host.ended(&name, kind);
        if let Some(next) = self.queue.pop_front() {
            self.begin(next, host);
        }
    }

    /// One 60 Hz frame (`dt_ms` = 1000 / 60).
    pub fn tick(&mut self, dt_ms: f32, host: &mut dyn CodecHost) {
        // A few zero-time steps may run in one frame (as the exe's loop over
        // steps that finish at once).
        for _ in 0..8 {
            let Some(p) = self.current.as_ref() else { return };
            let Some(rec) = self.record(p.record) else {
                self.current = None;
                return;
            };
            let Some(entry) = rec.entries.get(p.entry).cloned() else {
                self.finish(true, false, host);
                continue;
            };
            let version = self.rad.as_ref().map_or(1, |r| r.version);
            let advance = match &entry.command {
                Command::Window { open, character, placement: _ } => self.window_step(*open, *character, host),
                Command::Talk { character, line, line_hash, expression, expression_alt, stop_at_end } => {
                    // The exe takes `e` (99: the default talk) unless game
                    // flag 0x30 is set; that flag is not set in a new game.
                    let _ = expression;
                    self.talk_step(*character, line, *line_hash, *expression_alt, *stop_at_end, dt_ms, host)
                }
                Command::Wait { .. } => {
                    let ms = entry.wait_ms(version).unwrap_or(0.0);
                    let p = self.current.as_mut().unwrap();
                    if p.step == 0 {
                        p.step = 1;
                        p.wait = ms;
                        p.elapsed = 0.0;
                    }
                    p.elapsed += dt_ms;
                    p.elapsed > p.wait
                }
                Command::Other { .. } => true,
            };
            if !advance {
                return;
            }
            let p = self.current.as_mut().unwrap();
            p.entry += 1;
            p.step = 0;
            p.elapsed = 0.0;
            p.wait = 0.0;
            p.voice = None;
            // Steps that took time end the frame (one step per frame).
            if !matches!(entry.command, Command::Other { .. }) {
                return;
            }
        }
    }

    fn window_step(&mut self, open: bool, character: u32, host: &mut dyn CodecHost) -> bool {
        if no_window(character) {
            return true;
        }
        let p = self.current.as_mut().unwrap();
        match p.step {
            0 => {
                host.window(character, open);
                p.windows |= open;
                p.step = 1;
                false
            }
            1 => {
                if host.window_done(character, open) {
                    p.step = 2;
                }
                false
            }
            _ => true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn talk_step(&mut self, character: u32, line: &str, line_hash: u32, expression: u32, stop_at_end: bool, dt_ms: f32, host: &mut dyn CodecHost) -> bool {
        let step = self.current.as_ref().unwrap().step;
        match step {
            0 => {
                host.subtitle(None);
                let voice = if line.is_empty() { None } else { host.post_voice(line) };
                host.subtitle(Some(line_hash));
                self.face = face_motion(expression, self.face);
                host.face(character, self.face);
                if !line.is_empty() {
                    self.lines.push(line.to_string());
                }
                let p = self.current.as_mut().unwrap();
                p.voice = voice;
                p.elapsed = 0.0;
                p.step = if stop_at_end { 1 } else { 2 };
                false
            }
            1 => {
                let p = self.current.as_mut().unwrap();
                p.elapsed += dt_ms;
                let talking = p.voice.is_some_and(|v| host.voice_playing(v));
                if !talking && p.elapsed > MIN_LINE_MS {
                    p.step = 2;
                }
                false
            }
            _ => {
                if stop_at_end {
                    if let Some(v) = self.current.as_mut().unwrap().voice.take() {
                        host.stop_voice(v);
                    }
                    self.face = face_motion(100, self.face);
                    host.face(character, self.face);
                }
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::rad::Entry;

    #[derive(Default)]
    struct Host {
        log: Vec<String>,
        voice_left: u32,
        window_open: bool,
    }

    impl CodecHost for Host {
        fn post_voice(&mut self, line: &str) -> Option<u32> {
            self.log.push(format!("voice {line}"));
            self.voice_left = 90; // 1.5 s
            Some(7)
        }
        fn voice_playing(&self, _id: u32) -> bool {
            self.voice_left > 0
        }
        fn stop_voice(&mut self, _id: u32) {
            self.log.push("stop".into());
        }
        fn subtitle(&mut self, event: Option<u32>) {
            if let Some(e) = event {
                self.log.push(format!("sub {e:x}"));
            }
        }
        fn window(&mut self, c: u32, open: bool) {
            self.window_open = open;
            self.log.push(format!("window {c} {open}"));
        }
        fn window_done(&self, _c: u32, open: bool) -> bool {
            self.window_open == open
        }
        fn close_windows(&mut self) {
            self.log.push("close all".into());
        }
        fn face(&mut self, _c: u32, m: u32) {
            self.log.push(format!("face {m:x}"));
        }
    }

    fn talk(line: &str) -> Entry {
        Entry {
            raw: [0; 8],
            command: Command::Talk { character: 1, line: line.into(), line_hash: mgrr_formats::mcd::label_hash(line), expression: 2, expression_alt: 99, stop_at_end: true },
        }
    }

    fn rad() -> Arc<Rad> {
        let wait = Entry { raw: [0, 2, 300, 0, 0, 0, 0, 0], command: Command::Wait { raw: 300 } };
        let win = |open| Entry { raw: [0; 8], command: Command::Window { open, character: 1, placement: 0 } };
        Arc::new(Rad {
            version: 1,
            records: vec![
                Record { number: 0, kind: 1, hash: mgrr_formats::mcd::label_hash("a"), name: "a".into(), entries: vec![talk("L1")] },
                Record { number: 1, kind: 1, hash: mgrr_formats::mcd::label_hash("b"), name: "b".into(), entries: vec![win(true), talk("L2"), wait, talk("L3"), win(false)] },
            ],
        })
    }

    /// A line lasts while its voice plays (1.5 s here, > the 1 s minimum);
    /// a second start waits in the queue; the end is recorded.
    #[test]
    fn sequence_and_queue() {
        let mut m = CodecManager::new(Some(rad()));
        let mut h = Host::default();
        assert!(m.start("a", &mut h));
        assert!(m.start("b", &mut h));
        assert!(!m.start("zz", &mut h));
        let mut ticks = 0;
        while m.is_playing() && ticks < 2000 {
            h.voice_left = h.voice_left.saturating_sub(1);
            m.tick(1000.0 / 60.0, &mut h);
            ticks += 1;
        }
        assert_eq!(m.lines, ["L1", "L2", "L3"]);
        assert!(m.has_ended(mgrr_formats::mcd::label_hash("a")) && m.has_ended(mgrr_formats::mcd::label_hash("b")));
        // a: 1.5 s; b: window, 1.5 s, 0.3 s, 1.5 s, window → about 5 s.
        assert!((280..340).contains(&ticks), "{ticks} ticks");
        assert!(h.log.iter().any(|l| l == "window 1 true") && h.log.iter().any(|l| l == "window 1 false"));
        assert!(h.log.contains(&"face 101".to_string()) && h.log.contains(&"face 100".to_string()));
    }
}
