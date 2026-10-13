//! Command line. The capture options mirror `mgrr-viewer`'s so the same
//! command lines produce comparable screenshots and recordings.

use anyhow::{bail, Context, Result};
use bevy::math::Vec3;
use bevy::prelude::Resource;
use clap::Parser;
use std::path::PathBuf;

/// Raiden's default motion script in game: idle, run start, ninja run in
/// place, the attack chain, then idle again (looping). DEVIATION: no player
/// controller yet (subsystem 11); this is the viewer's UI-milestone sequence.
pub const DEFAULT_ANIM: &str = "pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,\
pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85,pl0010_0000";

#[derive(Parser, Debug, Clone, Resource)]
#[command(
    name = "mgrr",
    about = "METAL GEAR RISING: REVENGEANCE on Bevy (title -> stage). Headless: --screenshot / --record."
)]
pub struct Cli {
    /// Stage loaded after the title: a phase (`pa10`, `pa10:road_start`) or rooms (`ra01,ra03`).
    /// Given without --title, the game starts directly in the stage.
    #[arg(long)]
    pub stage: Option<String>,
    /// Start at the title screen (the default unless --stage is given alone).
    #[arg(long)]
    pub title: bool,
    /// Render offscreen and save one frame (stage time --anim-time, or title time
    /// with --title and no --stage) as PNG, then exit.
    #[arg(long)]
    pub screenshot: Option<PathBuf>,
    /// Render offscreen at exactly 60 fps, with the audio rendered in lockstep, and
    /// encode an MP4 with ffmpeg, then exit.
    #[arg(long)]
    pub record: Option<PathBuf>,
    /// Recording length in seconds (title prelude included).
    #[arg(long, default_value_t = 10.0)]
    pub seconds: f32,
    /// Capture size.
    #[arg(long, default_value_t = 1920)]
    pub width: u32,
    #[arg(long, default_value_t = 1080)]
    pub height: u32,
    /// MSAA sample count (1 or 4).
    #[arg(long, default_value_t = 4)]
    pub msaa: u32,
    /// Time of --screenshot in seconds.
    #[arg(long, default_value_t = 1.0)]
    pub anim_time: f32,
    /// Fixed stage camera: `ex,ey,ez,tx,ty,tz` (world space).
    #[arg(long, allow_negative_numbers = true, value_delimiter = ',')]
    pub camera: Vec<f32>,
    /// Scripted stage camera `t:ex,ey,ez:tx,ty,tz;...` (seconds; eye; target),
    /// relative to the player start (+Z = his facing). Catmull-Rom interpolated.
    #[arg(long, allow_hyphen_values = true)]
    pub camera_path: Option<String>,
    /// Raiden's motion script: `name[:seconds],...` (each looping for its
    /// time, cross-faded over --fade; the last one loops forever).
    #[arg(long, value_delimiter = ',')]
    pub anim: Vec<String>,
    /// DAT holding Raiden's motions.
    #[arg(long, default_value = "pl/pl0010.dat")]
    pub anim_dat: String,
    /// Default seconds per motion of --anim.
    #[arg(long, default_value_t = 5.0)]
    pub anim_seconds: f32,
    /// Cross-fade length in seconds.
    #[arg(long, default_value_t = 0.25)]
    pub fade: f32,
    /// Extra effects `<pack>:<id>@x,y,z[@start[@every[@scale]]]` (player-relative).
    #[arg(long, allow_hyphen_values = true)]
    pub fx: Vec<String>,
    /// Sound event posted for each --fx effect when it fires.
    #[arg(long, default_value = "wp1010_se_grenade_explosion")]
    pub fx_sound: String,
    /// Don't play the stage's ambient effects.
    #[arg(long)]
    pub no_stage_fx: bool,
    /// Spawn the effects of `fx::KNOWN_GAPS` too (types our fx pass draws
    /// wrongly, e.g. `pl000f` 206 / 333 lens flares; skipped by default).
    #[arg(long)]
    pub fx_known_gaps: bool,
    /// No sword / sword trail.
    #[arg(long)]
    pub no_sword: bool,
    /// Sword trail effect (two-point strip EST).
    #[arg(long, default_value = "pl/pl000f.dat:000")]
    pub trail: String,
    /// Don't place Raiden.
    #[arg(long)]
    pub no_player: bool,
    /// Raiden's costume (index into the game's costume table, 0 = Custom
    /// Body, 14 = the prologue's Standard Body); default: what the game
    /// picks for the phase (`mgrr_stage::costume`).
    #[arg(long)]
    pub costume: Option<usize>,
    /// HUD style: `auto` (the phase's: white in the prologue), `white`, `black`.
    #[arg(long, default_value = "auto")]
    pub hud_style: String,
    /// Blade Mode energy rules: `auto` (the phase's), `prologue` (the
    /// prologue gauge: no drain, no slow motion outside a chance) or `cells`
    /// (fuel cells: drain, the Blade Mode slow while there is energy).
    #[arg(long, default_value = "auto")]
    pub blade_rules: String,
    /// Extra fuel cells for `cells` rules (beyond the energy bar).
    #[arg(long, default_value_t = 0)]
    pub fuel_cells: usize,
    /// Enemy corps of the phase's `EnemySet` to place: `corps[,corps..]` or
    /// `none` (default: the sub-phase's `EnemyRequest`, pa10 `start` → 0).
    #[arg(long)]
    pub enemies: Option<String>,
    /// The `--enemies` corps come one after another (each when the previous
    /// one is cleared) instead of all at once.
    #[arg(long)]
    pub waves: bool,
    /// Difficulty: `easy`, `normal` (default), `hard`, `very-hard` /
    /// `very_hard`, `revengeance` (picks the `EnemySet` groups — the exe's
    /// `Difficulty & (1 << difficulty)` test in `0x00CA6270` — and the
    /// enemies' parameters). R-00's Gekkos (pa10 corps 10 / 21) are in
    /// `Difficulty` 24 groups: Very Hard and Revengeance only.
    #[arg(long, default_value = "normal")]
    pub difficulty: String,
    /// Extra enemies (DEV ONLY, never part of a default run):
    /// `<object>[:SetType]@dx,dz[@yaw°]` relative to Raiden's start (+Z =
    /// his facing), e.g. `em0030:1@0,14@180` (a Gekko, which the retail
    /// R-00 places only on Very Hard / Revengeance).
    #[arg(long, allow_hyphen_values = true)]
    pub spawn: Vec<String>,
    /// Boss battles (dev / captures): the boss starts with this ratio of
    /// its hit points (e.g. `0.05`).
    #[arg(long)]
    pub boss_hp: Option<f32>,
    /// Boss battles (dev / captures): start RAY's battle at a later part:
    /// `roof` (the second half), `run` / `stream` (the missile run: the
    /// roof body at 10 hit points), `arm` (the left-arm QTE), `final` (the
    /// last QTE and the free cut).
    #[arg(long)]
    pub boss_start: Option<String>,
    /// Obsolete: the tower after RAY's left-arm QTE always plays now.
    #[arg(long, hide = true)]
    pub ray_tower: bool,
    /// No audio at all.
    #[arg(long)]
    pub no_sound: bool,
    /// No BGM.
    #[arg(long)]
    pub no_music: bool,
    /// Banks loaded for the stage (Init.bnk and the stage's BGM banks are always loaded).
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "pl/pl0010.dat,pl/pl0102.dat,pl/ple010_us.dat,core.dat,em/em0012.dat,em/eme012_us.dat,wp/wp0030.dat,wp/wp004f.dat,wp/wp1003.dat,em/em003f.dat,wp/wp0302.dat"
    )]
    pub sound_banks: Vec<String>,
    /// Timed BGM actions `seconds:group=value` or `seconds:event`.
    #[arg(long)]
    pub music_state_at: Vec<String>,
    /// Timed enemy for the BGM director `seconds:distance[:combat]` or `seconds:none`.
    #[arg(long)]
    pub enemy_at: Vec<String>,
    /// Accepted for mgrr-viewer compatibility: the HUD is always on in game.
    #[arg(long)]
    pub hud: bool,
    /// Hide the HUD and subtitles.
    #[arg(long)]
    pub no_hud: bool,
    /// Draw with the stand-in WESL shaders instead of the game's own D3D9
    /// shaders translated from the install (A/B comparison).
    #[arg(long)]
    pub standin_shaders: bool,
    /// No colour-grading post pass (the GAD filter, filter00.pso).
    #[arg(long)]
    pub no_filter: bool,
    /// No glare (bloom, `render::glare`).
    #[arg(long)]
    pub no_glare: bool,
    /// HUD values over time `seconds:life=..,energy=..,cells=..,bp=..,state=..`
    /// (without any, the viewer's demo script runs).
    #[arg(long)]
    pub hud_at: Vec<String>,
    /// Subtitle lines `seconds:seq[:duration]` (ckmsg of the phase).
    #[arg(long)]
    pub subtitle_at: Vec<String>,
    /// No radio (the phase's trigger list, codec sequences, voices).
    #[arg(long)]
    pub no_radio: bool,
    /// Start radio sequences by hand `seconds:name` (`pa10_009`; names in
    /// `Codec_<phase>.rad`, `docs/radio.md`), on top of the triggers.
    #[arg(long)]
    pub codec_at: Vec<String>,
    /// Captures: seconds of title before the stage (the fade to black ends here).
    #[arg(long, default_value_t = 8.0)]
    pub title_seconds: f32,
    /// Captures: time of the key press on the title (default --title-seconds - 2; < 0 never).
    #[arg(long, allow_negative_numbers = true)]
    pub press_at: Option<f32>,
    /// Captures: time the menu entry is confirmed (default --title-seconds - 0.6; < 0 never).
    #[arg(long, allow_negative_numbers = true)]
    pub confirm_at: Option<f32>,
    /// Play the stage from an input script (keys / mouse / pad per time range,
    /// `docs/player.md`); the devices are ignored. Makes captures of play
    /// deterministic.
    #[arg(long)]
    pub input_script: Option<PathBuf>,
    /// Write a playtest report (big hits, stun locks, falls, stuck enemies,
    /// frame times; `crate::playtest`) to this file.
    #[arg(long)]
    pub playtest: Option<PathBuf>,
    /// Interactive runs: quit after this many seconds of stage (playtests
    /// of the real frame rate).
    #[arg(long)]
    pub exit_after: Option<f32>,
    /// Write the input of the stage session as an input script.
    #[arg(long)]
    pub record_input: Option<PathBuf>,
    /// Scripted menu input `[title/]seconds:action[+action]` (`up`, `down`,
    /// `left`, `right`, `confirm`, `cancel`, `pause`, `any`): stage seconds
    /// (they keep counting while paused), or title seconds with `title/`.
    #[arg(long)]
    pub menu_at: Vec<String>,
    /// Captures: drive the title menu interactively (`--menu-at title/..`)
    /// instead of the scripted press / confirm.
    #[arg(long)]
    pub title_menu: bool,
    /// Interactive window size.
    #[arg(long, default_value_t = 1600)]
    pub window_width: u32,
    #[arg(long, default_value_t = 900)]
    pub window_height: u32,
    /// Scene event (movie) to play before the stage, hex like the game's
    /// `ev%04x` (`--movie 0` = `movie/ev0000.usm`, R-00's opening). Without
    /// it a NEW GAME / CONTINUE from the title plays ev0000 interactively.
    #[arg(long)]
    pub movie: Option<String>,
    /// Never play movies (stage triggers and the title skip them).
    #[arg(long)]
    pub no_movies: bool,
    /// Captures: pause and skip the playing movie at this many seconds of
    /// the movie (the event pause menu's "skip").
    #[arg(long)]
    pub skip_at: Option<f32>,
    /// Plays the phase's in-engine event `ev<hex>` (`pa15.evn`) at this many
    /// seconds of the stage: `cf01@1.0` (dev; the triggers start them in play).
    #[arg(long)]
    pub cutscene: Vec<String>,
}

impl Cli {
    pub fn validate(&self) -> Result<()> {
        if self.msaa != 1 && self.msaa != 4 {
            bail!("--msaa must be 1 or 4");
        }
        if self.screenshot.is_some() && self.record.is_some() {
            bail!("--screenshot and --record are separate runs");
        }
        if self.width == 0 || self.height == 0 {
            bail!("--width/--height must be positive");
        }
        Ok(())
    }

    /// Headless capture run (`--screenshot` or `--record`).
    pub fn capture(&self) -> bool {
        self.screenshot.is_some() || self.record.is_some()
    }

    /// The title screen runs first.
    pub fn starts_with_title(&self) -> bool {
        self.title || self.stage.is_none()
    }

    /// `--movie` as an event id.
    pub fn movie_event(&self) -> Option<u32> {
        self.movie.as_deref().and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("ev").trim_start_matches("0x"), 16).ok())
    }

    /// The stage loaded after the title (or directly).
    pub fn stage_id(&self) -> &str {
        self.stage.as_deref().unwrap_or("pa10")
    }

    /// Key press time on the title in captures (`None` = never).
    pub fn press_time(&self) -> Option<f32> {
        let p = self.press_at.unwrap_or(self.title_seconds - 2.0);
        (p >= 0.0).then_some(p)
    }

    /// Menu confirm time on the title in captures (`None` = never). The fade to
    /// black (0.6 s) then ends the title at --title-seconds.
    pub fn confirm_time(&self) -> Option<f32> {
        // A title-only capture stays on the title.
        if self.capture() && self.stage.is_none() {
            return None;
        }
        let c = self.confirm_at.unwrap_or(self.title_seconds - crate::title::FADE_SECONDS);
        (c >= 0.0).then_some(c)
    }

    /// Difficulty index (0 Easy, 1 Normal, 2 Hard, 3 Very Hard, 4 Revengeance).
    pub fn difficulty_index(&self) -> u32 {
        match self.difficulty.to_ascii_lowercase().as_str() {
            "easy" | "0" => 0,
            "hard" | "2" => 2,
            "very-hard" | "very_hard" | "veryhard" | "vh" | "3" => 3,
            "revengeance" | "rev" | "4" => 4,
            _ => 1,
        }
    }

    /// Raiden is driven by the player controller (input), not by an `--anim`
    /// motion script.
    pub fn play_mode(&self) -> bool {
        self.anim.is_empty()
    }

    /// Raiden's motion script as (motion name, seconds) pairs.
    pub fn motion_script(&self) -> Result<Vec<(String, f32)>> {
        let specs: Vec<String> = if self.anim.is_empty() {
            DEFAULT_ANIM.split(',').map(str::to_string).collect()
        } else {
            self.anim.clone()
        };
        specs
            .iter()
            .map(|spec| {
                let (name, secs) = match spec.split_once(':') {
                    Some((n, s)) => (n.to_string(), s.parse::<f32>().with_context(|| format!("--anim {spec}"))?),
                    None => (spec.clone(), self.anim_seconds.max(0.1)),
                };
                Ok((name.trim_end_matches(".mot").to_string(), secs.max(0.05)))
            })
            .collect()
    }
}

/// Parses `x,y,z`.
pub fn parse_vec3(s: &str) -> Result<Vec3> {
    let n: Vec<f32> = s.split(',').map(|x| x.trim().parse::<f32>()).collect::<std::result::Result<_, _>>()?;
    if n.len() != 3 {
        bail!("expected x,y,z in {s:?}");
    }
    Ok(Vec3::new(n[0], n[1], n[2]))
}

/// Parses an `--fx` spec: `<pack>:<id>@x,y,z[@start[@every[@scale]]]`.
pub fn parse_fx_spec(spec: &str) -> Result<(String, Vec3, f32, f32, f32)> {
    let mut parts = spec.split('@');
    let name = parts.next().unwrap_or_default().to_string();
    let pos = match parts.next() {
        Some(p) => parse_vec3(p).with_context(|| format!("--fx position in {spec}"))?,
        None => Vec3::ZERO,
    };
    let start = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(0.0);
    let every = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(0.0);
    let scale = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(1.0);
    Ok((name, pos, start, every, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_script_parses() {
        let cli = Cli::parse_from(["mgrr"]);
        let s = cli.motion_script().unwrap();
        assert_eq!(s.first().unwrap().0, "pl0010_0000");
        assert!((s[1].1 - 0.6).abs() < 1e-6);
        assert_eq!(s.last().unwrap().1, 5.0);
        assert!(cli.starts_with_title());
        assert_eq!(cli.stage_id(), "pa10");
    }

    #[test]
    fn fx_spec() {
        let (n, p, a, e, s) = parse_fx_spec("core:333@3,0,8@6@4@0.6").unwrap();
        assert_eq!(n, "core:333");
        assert_eq!(p, Vec3::new(3.0, 0.0, 8.0));
        assert_eq!((a, e, s), (6.0, 4.0, 0.6));
    }

    #[test]
    fn title_times() {
        let cli = Cli::parse_from(["mgrr", "--title", "--stage", "pa10", "--record", "x.mp4", "--title-seconds", "8", "--press-at", "6"]);
        assert_eq!(cli.press_time(), Some(6.0));
        assert!((cli.confirm_time().unwrap() - 7.4).abs() < 1e-5);
        let cli = Cli::parse_from(["mgrr", "--title", "--press-at", "-1", "--screenshot", "t.png"]);
        assert_eq!(cli.press_time(), None);
        assert_eq!(cli.confirm_time(), None);
    }
}
