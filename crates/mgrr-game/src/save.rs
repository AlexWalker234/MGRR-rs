//! Save data (subsystem 17): what the game keeps between sessions and how
//! checkpoints write it, after the exe's save block (`0x01B5D1E0..`, copied
//! to the live globals by `0x009C83F0` / `0x009C8990`):
//!
//! | Exe | What | Here |
//! |---|---|---|
//! | `0x01B762C0` | file × difficulty clear table (10 × 5 u32; `0x009C51B0` reads it) | `clears` |
//! | `0x01B76470` / `+4` | the checkpoint: phase id + sub-phase name (`0x009C6820` kind 0, from `0x00D4F310`) | `checkpoint` |
//! | `0x01B77CD0` | the chapter CONTINUE starts (`0x00A4D650`; −1 = none) | `chapter` |
//! | `+0x7250` / `+0x7254` | difficulty, Easy Assist (`0x009C8990`) | `difficulty`, `assist` |
//! | `0x01B6EFE0` (`0x009C6820` kind 3) | customize: costume / blade / wig, BP, skills | `costume`, `blade`, `wig`, `battle_points` |
//!
//! **When the game saves** (*exe*): `0x00D4F310` writes the checkpoint
//! record (phase + sub-phase) at a phase start (`0x00D5E1A0`) and whenever a
//! sub-phase marked `isRestartPoint YES` in `<phase>_sub.bxm` begins
//! (`0x00D5E5E0`, flag `+0x188`), then starts the save task (`0x009C8C00`);
//! the HUD shows "CHECKPOINT" (`cCheckPointDispParts`, `core0011`).
//! **NEW GAME** (`0x009C8990`) keeps the clear table and the unlocks, clears
//! the checkpoint and stores the difficulty / assist; **CONTINUE**
//! (`0x00A4D650`) jumps to the checkpoint's phase and sub-phase.
//!
//! DEVIATION: the port keeps its own text file (`%APPDATA%\MGRR-rs\save\
//! slot0.sav`, or `MGRR_SAVE_DIR`), never the game's `Documents` save; the
//! VR / collection / codec records are not modelled yet. Captures use a
//! fresh in-memory save unless `MGRR_SAVE_DIR` is set.

use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet};
use bevy::prelude::*;
use mgrr_ui::title::TitleUnlocks;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Files of the clear table: R-00 … R-07, the two DLC stories.
pub const FILES: usize = 10;
pub const DIFFICULTIES: usize = 5;

/// A checkpoint record (`0x009C6820` kind 0: phase id + sub-phase name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// Phase id (`0xA10` = pa10).
    pub phase: u32,
    pub subphase: String,
}

impl Checkpoint {
    /// The stage id the loader takes (`pa10:road_start`).
    pub fn stage_id(&self) -> String {
        format!("p{:03x}:{}", self.phase, self.subphase)
    }

    /// The file (chapter) of the phase (`0x009C45F0`: R-00 for `0xAxx`, else
    /// the phase's hundreds digit).
    pub fn file(&self) -> i32 {
        match self.phase & 0xF00 {
            0xA00 => 0,
            0xC00 => 8,
            0xD00 => 9,
            0 => -1,
            n => (n >> 8) as i32,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaveData {
    /// `0x01B762C0`: non-zero = file cleared on that difficulty.
    pub clears: [[u32; DIFFICULTIES]; FILES],
    pub checkpoint: Option<Checkpoint>,
    /// `0x01B77CD0`.
    pub chapter: i32,
    pub difficulty: u32,
    pub assist: bool,
    /// 0 Raiden, 1 Jetstream, 2 Blade Wolf.
    pub story: u32,
    pub costume: u32,
    pub blade: u32,
    pub wig: u32,
    pub battle_points: u32,
    /// Play time in seconds.
    pub play_time: f64,
}

impl Default for SaveData {
    fn default() -> Self {
        SaveData { clears: [[0; DIFFICULTIES]; FILES], checkpoint: None, chapter: -1, difficulty: 1, assist: false, story: 0, costume: 0, blade: 0, wig: 0, battle_points: 0, play_time: 0.0 }
    }
}

impl SaveData {
    /// `0x009C51B0(file, −1)`: files 0..=`file` all cleared on one difficulty.
    pub fn cleared_through(&self, file: usize) -> bool {
        (0..DIFFICULTIES).any(|d| (0..=file.min(FILES - 1)).all(|f| self.clears[f][d] != 0))
    }

    /// `0x009C7000`: any clear, or a checkpoint inside the story.
    pub fn story_progress(&self) -> bool {
        self.clears.iter().flatten().any(|&c| c != 0) || self.checkpoint.as_ref().is_some_and(|c| (0..8).contains(&c.file()))
    }

    /// The menu unlocks (`0x009A6590` / `0x009A6BA0` / `0x009A6EE0`).
    pub fn unlocks(&self) -> TitleUnlocks {
        let story_on = |d: usize| self.clears[7][d] != 0;
        TitleUnlocks {
            continue_game: self.checkpoint.is_some(),
            vr_missions: self.checkpoint.is_some(),
            collection: false,
            cutscenes: self.cleared_through(7) && self.clears[8].iter().any(|&c| c != 0) && self.clears[9].iter().any(|&c| c != 0),
            codecs: self.cleared_through(7),
            chapter: self.clears.iter().flatten().any(|&c| c != 0),
            customize: self.clears.iter().flatten().any(|&c| c != 0),
            jetstream: false,
            blade_wolf: false,
            // `0x009C7D30`: cleared on Normal or Hard; `0x009C7DA0`: Hard or
            // Very Hard.
            very_hard: story_on(1) || story_on(2),
            revengeance: story_on(2) || story_on(3),
            story_progress: self.story_progress(),
        }
    }

    /// NEW GAME (`0x009C8990`): the results and unlocks stay.
    pub fn new_game(&mut self, difficulty: u32, assist: bool, story: u32) {
        self.checkpoint = None;
        self.chapter = 0;
        self.difficulty = difficulty;
        self.assist = assist && difficulty == 0;
        self.story = story;
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from("# MGRR-rs save (not the game's format)\nversion 1\n");
        for (f, row) in self.clears.iter().enumerate() {
            let _ = writeln!(s, "clear {f} {}", row.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
        }
        if let Some(c) = &self.checkpoint {
            let _ = writeln!(s, "checkpoint {:03x} {}", c.phase, c.subphase);
        }
        let _ = writeln!(s, "chapter {}", self.chapter);
        let _ = writeln!(s, "difficulty {}", self.difficulty);
        let _ = writeln!(s, "assist {}", u8::from(self.assist));
        let _ = writeln!(s, "story {}", self.story);
        let _ = writeln!(s, "costume {}", self.costume);
        let _ = writeln!(s, "blade {}", self.blade);
        let _ = writeln!(s, "wig {}", self.wig);
        let _ = writeln!(s, "bp {}", self.battle_points);
        let _ = writeln!(s, "playtime {:.3}", self.play_time);
        s
    }

    /// Reads `to_text`'s format; unknown lines are skipped.
    pub fn from_text(text: &str) -> SaveData {
        let mut d = SaveData::default();
        for line in text.lines() {
            let mut w = line.split_whitespace();
            let (Some(k), rest) = (w.next(), w.collect::<Vec<_>>()) else { continue };
            let n = |i: usize| rest.get(i).and_then(|v| v.parse::<i64>().ok());
            match k {
                "clear" => {
                    if let Some(f) = n(0).filter(|&f| (0..FILES as i64).contains(&f)) {
                        for di in 0..DIFFICULTIES {
                            d.clears[f as usize][di] = n(di + 1).unwrap_or(0) as u32;
                        }
                    }
                }
                "checkpoint" => {
                    if let (Some(p), Some(sub)) = (rest.first().and_then(|v| u32::from_str_radix(v, 16).ok()), rest.get(1)) {
                        d.checkpoint = Some(Checkpoint { phase: p, subphase: sub.to_string() });
                    }
                }
                "chapter" => d.chapter = n(0).unwrap_or(-1) as i32,
                "difficulty" => d.difficulty = n(0).unwrap_or(1).clamp(0, 4) as u32,
                "assist" => d.assist = n(0) == Some(1),
                "story" => d.story = n(0).unwrap_or(0) as u32,
                "costume" => d.costume = n(0).unwrap_or(0) as u32,
                "blade" => d.blade = n(0).unwrap_or(0) as u32,
                "wig" => d.wig = n(0).unwrap_or(0) as u32,
                "bp" => d.battle_points = n(0).unwrap_or(0) as u32,
                "playtime" => d.play_time = rest.first().and_then(|v| v.parse().ok()).unwrap_or(0.0),
                _ => {}
            }
        }
        d
    }
}

/// The save of the session (`None` path = in memory only).
#[derive(Resource, Debug, Default)]
pub struct Save {
    pub data: SaveData,
    pub path: Option<PathBuf>,
    /// Checkpoints written this session (sub-phase names), for logs / tests.
    pub written: Vec<String>,
}

/// `%APPDATA%\MGRR-rs\save` (or `MGRR_SAVE_DIR`).
pub fn save_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("MGRR_SAVE_DIR") {
        return Some(PathBuf::from(d));
    }
    std::env::var_os("APPDATA").map(|a| Path::new(&a).join("MGRR-rs").join("save"))
}

impl Save {
    pub fn load(cli: &Cli) -> Save {
        let path = if cli.capture() && std::env::var("MGRR_SAVE_DIR").is_err() { None } else { save_dir().map(|d| d.join("slot0.sav")) };
        let data = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| SaveData::from_text(&t)).unwrap_or_default();
        if let Some(p) = &path {
            info!("save: {} ({})", p.display(), if data.checkpoint.is_some() { "checkpoint" } else { "no checkpoint" });
        }
        Save { data, path, written: Vec::new() }
    }

    /// Writes the file (the save task `0x009C8C00`).
    pub fn write(&self) {
        let Some(p) = &self.path else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::write(p, self.data.to_text()) {
            warn!("save {}: {e}", p.display());
        }
    }

    /// `0x00D4F310`: the checkpoint record, then the save task.
    pub fn checkpoint(&mut self, phase: u32, subphase: &str) {
        self.data.checkpoint = Some(Checkpoint { phase, subphase: subphase.to_string() });
        self.data.chapter = self.data.checkpoint.as_ref().map_or(-1, Checkpoint::file);
        self.written.push(subphase.to_string());
        info!("checkpoint p{phase:03x}:{subphase}");
        self.write();
    }
}

/// The stage session: phase, sub-phases with `isRestartPoint`, the last
/// sub-phase seen.
#[derive(Resource, Debug, Default)]
pub struct CheckpointWatch {
    pub phase: Option<u32>,
    pub restart_points: Vec<String>,
    pub last: Option<String>,
    /// The HUD shows "CHECKPOINT" (taken by the UI).
    pub show: bool,
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CheckpointWatch>()
            .add_systems(Startup, |mut commands: Commands, cli: Res<Cli>| commands.insert_resource(Save::load(&cli)))
            // After the object tasks (the trigger runner moves the sub-phase).
            .add_systems(FixedUpdate, watch_checkpoints.in_set(GameSet::Camera).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut save: ResMut<Save>, clock: Res<GameClock>| {
                save.data.play_time += clock.seconds() as f64;
            });
    }
}

/// `0x00D5E1A0` / `0x00D5E5E0`: the phase start and every restart-point
/// sub-phase save a checkpoint.
fn watch_checkpoints(mut watch: ResMut<CheckpointWatch>, mut save: ResMut<Save>, radio: Option<Res<crate::radio::Radio>>, cli: Res<Cli>) {
    if !cli.play_mode() {
        return;
    }
    let Some(phase) = watch.phase else { return };
    let current = radio.as_ref().and_then(|r| r.triggers.as_ref()).map(|t| t.subphase().to_string());
    let Some(sub) = current else { return };
    if watch.last.as_deref() == Some(sub.as_str()) {
        return;
    }
    let first = watch.last.is_none();
    watch.last = Some(sub.clone());
    if first {
        // The phase start: the checkpoint record without the display.
        save.checkpoint(phase, &sub);
    } else if watch.restart_points.iter().any(|r| r.eq_ignore_ascii_case(&sub)) {
        save.checkpoint(phase, &sub);
        watch.show = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_unlocks() {
        let mut d = SaveData::default();
        assert_eq!(d.unlocks(), TitleUnlocks::default());
        d.checkpoint = Some(Checkpoint { phase: 0xA10, subphase: "road_start".into() });
        d.clears[0][1] = 1;
        d.new_game(0, true, 0);
        d.checkpoint = Some(Checkpoint { phase: 0xA10, subphase: "road_start".into() });
        let t = d.to_text();
        let e = SaveData::from_text(&t);
        assert_eq!(d, e);
        assert_eq!(e.checkpoint.as_ref().unwrap().stage_id(), "pa10:road_start");
        assert_eq!(e.checkpoint.as_ref().unwrap().file(), 0);
        let u = e.unlocks();
        assert!(u.continue_game && u.story_progress && u.chapter && !u.very_hard);
        let mut f = e.clone();
        for file in 0..8 {
            f.clears[file][1] = 1;
        }
        assert!(f.unlocks().very_hard && !f.unlocks().revengeance && f.unlocks().codecs);
    }
}
