//! The game's 2D UI (`mgrr-ui`: UID layouts, MCD fonts, title screen, HUD,
//! subtitles) drawn by our UI pass (`render.rs`) over the 3D frame in the
//! game's 1280x720 layout space, blending in gamma space like D3D9.
//!
//! Layout clocks advance in the fixed step (`GameSet::Ui`, before the game
//! objects as in the original frame); the quads are rebuilt every rendered
//! frame and extracted to the render world.

pub mod alert;
pub mod boss;
pub mod combat;
pub mod enemy_target;
pub mod hit_area;
pub mod mouse_areas;
pub mod hud_state;
pub mod prim_work;
pub mod ui_ctrl;
pub mod menus;
pub mod pickup;
pub mod radar;
pub mod radar_icons;
pub mod radar_ctrl;
pub mod radar_map;
pub mod weakpoint;
pub mod render;

use crate::game::{AppState, GameClock, GameSet};
use crate::render::texture::{clamp_sampler, dds_image, solid_image};
use anyhow::{bail, Context as ContextExt, Result};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use mgrr_formats::dds::Dds;
use mgrr_render::ui::{UiBlend, UiDrawList, UiProgram, UiTexMode, UiTexture};
use mgrr_ui::hud::{self, HudStyle, PlayerHud};
use mgrr_ui::movie::AlphaMovie;
use mgrr_ui::subtitle::{self, Subtitles};
use mgrr_ui::title::{self, TitleScreen};
use mgrr_ui::{UiLibrary, UiTextureSink};

/// GPU images of UI textures; `UiTexture(i)` = `images[i]`, 0 = white.
#[derive(Default)]
pub struct UiImages {
    pub images: Vec<Handle<Image>>,
}

/// `mgrr-ui`'s texture sink for Bevy: DDS → `Image` (non-sRGB: the UI pass
/// works on gamma-space values, like `mgrr-render::ui`).
pub struct BevyUiSink<'a> {
    pub images: &'a mut Assets<Image>,
    pub table: &'a mut UiImages,
    pub bc: bool,
}

impl UiTextureSink for BevyUiSink<'_> {
    fn add_dds(&mut self, dds: &Dds) -> Option<UiTexture> {
        let img = dds_image(dds, false, self.bc, clamp_sampler())?;
        self.table.images.push(self.images.add(img));
        Some(UiTexture(self.table.images.len() as u32 - 1))
    }
}

impl BevyUiSink<'_> {
    /// A straight-RGBA8 texture that can be replaced later (movie frames).
    pub fn add_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> (UiTexture, Handle<Image>) {
        let mut img = Image::new(
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            TextureDimension::D2,
            rgba.to_vec(),
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        img.sampler = clamp_sampler();
        let h = self.images.add(img);
        self.table.images.push(h.clone());
        (UiTexture(self.table.images.len() as u32 - 1), h)
    }
}

/// `TutorialSet.tsd` (the newest pack's non-empty copy).
fn load_tutorial_sets(vfs: &mgrr_vfs::Vfs) -> Vec<mgrr_ui::tutorial::TutorialEntry> {
    for (dat, member) in mgrr_ui::tutorial::SET_FILES {
        let Ok(bytes) = vfs.read(dat) else { continue };
        let Ok(d) = mgrr_formats::dat::Dat::parse(&bytes) else { continue };
        let sets = d.get(member).map(mgrr_ui::tutorial::parse_sets).unwrap_or_default();
        if !sets.is_empty() {
            return sets;
        }
    }
    Vec::new()
}

/// One `--hud-at` key.
#[derive(Debug, Clone, Default)]
pub struct HudKey {
    pub t: f32,
    pub life: Option<f32>,
    pub energy: Option<f32>,
    pub cells: Option<u32>,
    pub bp: Option<u32>,
    pub state: Option<u32>,
}

pub fn parse_hud_keys(specs: &[String]) -> Result<Vec<HudKey>> {
    let mut keys = Vec::new();
    for s in specs {
        let (t, rest) = s.split_once(':').context("--hud-at seconds:life=..,energy=..")?;
        let mut k = HudKey { t: t.trim().parse()?, ..Default::default() };
        for kv in rest.split(',') {
            let (key, v) = kv.split_once('=').with_context(|| format!("--hud-at {s}: expected key=value"))?;
            match key.trim() {
                "life" => k.life = Some(v.trim().parse()?),
                "energy" => k.energy = Some(v.trim().parse()?),
                "cells" => k.cells = Some(v.trim().parse()?),
                "bp" => k.bp = Some(v.trim().parse()?),
                "state" => k.state = Some(v.trim().parse()?),
                other => bail!("--hud-at: unknown key {other}"),
            }
        }
        keys.push(k);
    }
    keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(keys)
}

/// Demo script (no gameplay yet; the viewer's): energy charging, a hit at
/// 3.5 s (shake, life drops), recovery, a fuel cell gained.
pub fn demo_hud_keys() -> Vec<HudKey> {
    let k = |t: f32, life: Option<f32>, energy: Option<f32>, cells: Option<u32>, state: Option<u32>| HudKey { t, life, energy, cells, bp: None, state };
    vec![
        k(0.0, Some(1.0), Some(0.35), Some(2), None),
        k(1.0, None, Some(0.8), None, None),
        k(3.5, Some(0.58), None, None, Some(16)),
        k(5.0, None, Some(1.0), Some(3), Some(3)),
        k(6.5, Some(0.9), None, None, None),
    ]
}

pub fn parse_subtitles(specs: &[String]) -> Result<Vec<(f32, u32, f32)>> {
    specs
        .iter()
        .map(|s| {
            let f: Vec<&str> = s.split(':').collect();
            if f.len() < 2 {
                bail!("--subtitle-at seconds:seq[:duration]");
            }
            Ok((f[0].trim().parse()?, f[1].trim().parse()?, f.get(2).map(|d| d.trim().parse()).transpose()?.unwrap_or(3.0)))
        })
        .collect()
}

/// The UI library, the screens in use and the fades.
#[derive(Resource)]
pub struct UiState {
    pub lib: UiLibrary,
    pub images: UiImages,
    pub bc: bool,
    pub title: Option<TitleScreen>,
    /// The logo movie's texture (frames replaced while it plays).
    logo: Option<(Handle<Image>, usize)>,
    pub hud: Option<PlayerHud>,
    pub subs: Option<Subtitles>,
    hud_keys: Vec<HudKey>,
    next_key: usize,
    hud_time: f32,
    /// Multiplies the HUD + subtitle alpha (stage fade-in).
    pub hud_alpha: f32,
    /// The HUD's values come from the played Raiden (no `--hud-at`).
    pub player_driven: bool,
    /// Full-screen black over everything (fades), 0..1.
    pub black: f32,
    /// The battle HUD (kanji, button prompt) in play mode.
    pub combat: Option<combat::CombatHud>,
    /// Raiden's target reticles (`cEnemyTarget`, `hud0021`) in play mode.
    pub enemy_target: Option<enemy_target::EnemyTargetHud>,
    /// Last frame's camera (clip from world, viewport size) for the fixed
    /// step's projections.
    pub cam_clip: Option<(Mat4, Vec2)>,
    /// The boss gauge (`hud0022`) in play mode.
    pub boss: Option<boss::BossHud>,
    /// Blade Mode's weak-point markers (`hud0025`) in play mode.
    pub weak: Option<weakpoint::WeakPointHud>,
    /// The pick-up markers over items on the ground (`hud0002`).
    pub pickup: Option<pickup::PickupHud>,
    /// The radar with the ALERT / CAUTION counter (`hud0512` / `hud0544`).
    pub radar: Option<radar::RadarHud>,
    /// The radar's map mesh and its inputs (`radar_map.rs`): Raiden's position, the map yaw.
    pub radar_map: Option<radar_map::RadarMap>,
    pub radar_view: (Vec3, f32),
    /// The enemy markers on the radar (`radar_icons.rs`) and the map zoom `+0xAC`.
    pub radar_icons: Option<radar_icons::RadarIcons>,
    pub radar_zoom: radar_map::ZoomState,
    /// Black of the game's events (the boss battle's stubbed cutscenes).
    pub event_black: f32,
    /// The screen fade of an in-engine event's Graphic command (RGBA,
    /// `0x00E7CAF0` → `0x00EC1AB0`; alpha 0 = none, `crate::cutscene`).
    pub event_fade: [f32; 4],
    /// The real-time radio window (`hud0016`, `crate::radio`).
    pub radio: Option<mgrr_ui::radio::RadioWindow>,
    /// A playing movie's frame texture (`crate::movie`): drawn full screen
    /// under everything else.
    pub movie: Option<UiTexture>,
    /// An in-engine event hides the boss gauge this frame (`crate::cutscene`).
    pub hide_boss: bool,
    /// The low-life redout (`hud0005` in the prologue, else `hud0018`).
    pub damage: Option<mgrr_ui::damage::DamageDisp>,
    /// Sound effects / BGM events the HUD started (posted by `update_hud`).
    pub sounds: Vec<&'static str>,
    /// The last `TutorialStart` (parameters) / `TutorialEnd` (`None`) of the
    /// phase triggers (`crate::radio`).
    pub tutorial_trigger: Option<Option<Vec<u32>>>,
    /// The combat manual (`hud0004`) and the set the triggers asked for.
    pub tutorial: Option<mgrr_ui::tutorial::TutorialDisp>,
    pub tutorial_set: Option<u32>,
    /// The stage is R-00's pa10 / pa15 (Blade Mode shows set 0x10).
    pub prologue_phase: bool,
    /// The pause menu (`pause0002`) and the game-over menu (`gameover0000`).
    pub pause: Option<mgrr_ui::pause::PauseMenu>,
    pub gameover: Option<mgrr_ui::pause::GameOverMenu>,
    /// "CHECKPOINT" (`cCheckPointDispParts`, `core0011`).
    pub checkpoint: Option<mgrr_ui::checkpoint::CheckpointDisp>,
    /// "COMBAT RESULTS" while the battle results are displayed.
    pub results: Option<mgrr_ui::results::ResultPanel>,
    /// The combat log (`cChainCombo`, `hud0039`), fed by `GameWork`.
    pub chain: Option<mgrr_ui::chain::ChainCombo>,
}

impl UiState {
    /// MessCommon + white texture; packages are loaded on demand.
    pub fn new(vfs: &mgrr_vfs::Vfs, images: &mut Assets<Image>, bc: bool) -> Result<UiState> {
        let mut table = UiImages::default();
        table.images.push(images.add(solid_image([255; 4], false)));
        let lib = UiLibrary::with_sink(vfs, &mut BevyUiSink { images, table: &mut table, bc })?;
        Ok(UiState {
            lib,
            images: table,
            bc,
            title: None,
            logo: None,
            hud: None,
            subs: None,
            hud_keys: Vec::new(),
            next_key: 0,
            hud_time: 0.0,
            hud_alpha: 1.0,
            player_driven: false,
            black: 0.0,
            combat: None,
            enemy_target: None,
            cam_clip: None,
            boss: None,
            weak: None,
            pickup: None,
            radar: None,
            radar_map: None,
            radar_view: (Vec3::ZERO, 0.0),
            radar_icons: None,
            radar_zoom: radar_map::ZoomState::default(),
            event_black: 0.0,
            event_fade: [0.0; 4],
            radio: None,
            movie: None,
            hide_boss: false,
            damage: None,
            sounds: Vec::new(),
            tutorial_trigger: None,
            tutorial: None,
            tutorial_set: None,
            prologue_phase: false,
            pause: None,
            gameover: None,
            checkpoint: None,
            results: None,
            chain: None,
        })
    }

    pub fn load_packages(&mut self, vfs: &mgrr_vfs::Vfs, images: &mut Assets<Image>, names: &[&str]) -> Result<()> {
        let mut sink = BevyUiSink { images, table: &mut self.images, bc: self.bc };
        for n in names {
            self.lib.load_package_with(vfs, &mut sink, n).with_context(|| format!("UI package {n}"))?;
        }
        Ok(())
    }

    /// Title screen: `title` package, the logo movie (decoded by
    /// `mgrr-movie`), `title0000` / `title0001`, the menu with the save's
    /// unlocks.
    pub fn open_title(&mut self, vfs: &mgrr_vfs::Vfs, images: &mut Assets<Image>, unlocks: title::TitleUnlocks) -> Result<()> {
        self.load_packages(vfs, images, &title::PACKAGES)?;
        let logo = match vfs.read_any(title::LOGO_MOVIE).map_err(anyhow::Error::from).and_then(|b| AlphaMovie::decode(&b)) {
            Ok(m) => {
                let [_, _, w, h] = m.crop;
                let mut sink = BevyUiSink { images, table: &mut self.images, bc: self.bc };
                let (tex, handle) = sink.add_rgba(w, h, &m.frames[0]);
                info!("title logo: {} frames {}x{} at {:.0} fps (crop {:?})", m.frames.len(), m.frame_size[0], m.frame_size[1], m.fps, m.crop);
                self.logo = Some((handle, 0));
                Some((m, tex))
            }
            Err(e) => {
                warn!("no title logo movie: {e:#}");
                None
            }
        };
        self.title = Some(TitleScreen::with_unlocks(&self.lib, logo, unlocks)?);
        Ok(())
    }

    pub fn close_title(&mut self) {
        self.title = None;
        self.logo = None;
    }

    /// HUD (the phase's gauge: `hud_white0022` in the prologue, else
    /// `hud_black0022`; `--hud-style` overrides) and radio subtitles
    /// (`core0006` + ckmsg of `phase`).
    pub fn open_hud(&mut self, vfs: &mgrr_vfs::Vfs, images: &mut Assets<Image>, phase: Option<&str>, cli: &crate::cli::Cli) -> Result<()> {
        let mut names: Vec<&str> = hud::PACKAGES.to_vec();
        names.extend(subtitle::PACKAGES);
        names.extend(mgrr_ui::radio::PACKAGES);
        names.extend(mgrr_ui::pause::PACKAGES);
        names.sort_unstable();
        names.dedup();
        self.load_packages(vfs, images, &names)?;
        let category = phase.and_then(mgrr_stage::costume::phase_number).map_or(0, mgrr_stage::costume::player_category);
        let style = match cli.hud_style.as_str() {
            "white" => HudStyle::White,
            "black" => HudStyle::Black,
            _ => HudStyle::for_category(category),
        };
        info!("HUD: {style:?} gauge (player category {category})");
        self.hud = Some(PlayerHud::new(&self.lib, style)?);
        self.subs = None;
        if let Some(p) = phase {
            let mut sink = BevyUiSink { images, table: &mut self.images, bc: self.bc };
            match self.lib.load_ckmsg_with(vfs, &mut sink, p) {
                Ok(_) => {
                    let mut s = Subtitles::new(&self.lib, &format!("ckmsg_{p}"))?;
                    // Play mode: the radio sets the lines (`crate::radio`);
                    // scripted runs keep the viewer's two demo lines.
                    let cues = if !cli.subtitle_at.is_empty() {
                        parse_subtitles(&cli.subtitle_at)?
                    } else if cli.play_mode() {
                        Vec::new()
                    } else {
                        vec![(1.5, 5, 3.2), (5.5, 13, 3.5)]
                    };
                    for (t, seq, d) in cues {
                        s.add(t, d, seq);
                    }
                    self.subs = Some(s);
                }
                Err(e) => warn!("no subtitles: {e}"),
            }
        }
        self.hud_keys = if !cli.hud_at.is_empty() {
            parse_hud_keys(&cli.hud_at)?
        } else if cli.play_mode() {
            // Played: the gauge shows the player's state (`update_hud`).
            vec![HudKey { t: 0.0, life: Some(1.0), energy: Some(0.0), cells: Some(0), ..Default::default() }]
        } else {
            demo_hud_keys()
        };
        self.player_driven = cli.hud_at.is_empty() && cli.play_mode();
        self.combat = if cli.play_mode() {
            match combat::CombatHud::new(&self.lib) {
                Ok(c) => Some(c),
                Err(e) => {
                    warn!("battle HUD: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        self.damage = match mgrr_ui::damage::DamageDisp::new(&self.lib, style == HudStyle::White) {
            Ok(d) => Some(d),
            Err(e) => {
                warn!("redout screen: {e:#}");
                None
            }
        };
        self.sounds.clear();
        self.boss = if cli.play_mode() {
            match boss::BossHud::new(&self.lib, category == 1) {
                Ok(b) => Some(b),
                Err(e) => {
                    warn!("boss gauge: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        self.weak = if cli.play_mode() {
            match weakpoint::WeakPointHud::new(&self.lib) {
                Ok(w) => Some(w),
                Err(e) => {
                    warn!("weak-point markers: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        self.pickup = if cli.play_mode() {
            match pickup::PickupHud::new(&self.lib) {
                Ok(w) => Some(w),
                Err(e) => {
                    warn!("pick-up markers: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        self.radar = if cli.play_mode() {
            match radar::RadarHud::new(&self.lib) {
                Ok(w) => Some(w),
                Err(e) => {
                    warn!("radar: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        self.radar_map = None;
        self.radar_zoom = radar_map::ZoomState::default();
        self.radar_icons = if cli.play_mode() { radar_icons::RadarIcons::new(&self.lib).map_err(|e| warn!("radar icons: {e:#}")).ok() } else { None };
        if let (Some(ph), true) = (phase.and_then(mgrr_stage::costume::phase_number), cli.play_mode()) {
            if let Some(mut m) = radar_map::RadarMap::load(vfs, ph) {
                if let Some(bytes) = m.dds.take() {
                    if let Ok(dds) = Dds::parse(&bytes) {
                        let mut sink = BevyUiSink { images, table: &mut self.images, bc: self.bc };
                        if let Some(t) = sink.add_dds(&dds) {
                            m.texture = t;
                        }
                    }
                }
                self.radar_map = Some(m);
            }
        }
        self.radio = match mgrr_ui::radio::RadioWindow::new(&self.lib) {
            Ok(w) => Some(w),
            Err(e) => {
                warn!("radio window: {e:#}");
                None
            }
        };
        // The combat manual (play mode): `TutorialSet.tsd` + the phase bank.
        self.tutorial = None;
        self.tutorial_set = None;
        self.tutorial_trigger = None;
        self.prologue_phase = matches!(phase, Some("pa10" | "pa15"));
        // `0x00D23B30`: `hud_white0021` in the prologue (`DAT_01BEA090` bit 31).
        self.enemy_target = if cli.play_mode() {
            match enemy_target::EnemyTargetHud::new(&self.lib, self.prologue_phase) {
                Ok(w) => Some(w),
                Err(e) => {
                    warn!("target reticles: {e:#}");
                    None
                }
            }
        } else {
            None
        };
        if let (Some(p), true) = (phase, cli.play_mode()) {
            let sets = load_tutorial_sets(vfs);
            if !sets.is_empty() && self.lib.banks.contains_key(&format!("ckmsg_{p}")) {
                match mgrr_ui::tutorial::TutorialDisp::new(&self.lib, sets, &format!("ckmsg_{p}")) {
                    Ok(t) => self.tutorial = Some(t),
                    Err(e) => warn!("combat manual: {e:#}"),
                }
            }
        }
        self.pause = None;
        self.gameover = None;
        self.checkpoint = match mgrr_ui::checkpoint::CheckpointDisp::new(&self.lib) {
            Ok(c) => Some(c),
            Err(e) => {
                warn!("checkpoint display: {e:#}");
                None
            }
        };
        self.chain = Some(mgrr_ui::chain::ChainCombo::new());
        self.next_key = 0;
        self.hud_time = 0.0;
        Ok(())
    }

    pub fn close_hud(&mut self) {
        self.hud = None;
        self.subs = None;
        self.combat = None;
        self.enemy_target = None;
        self.boss = None;
        self.weak = None;
        self.pickup = None;
        self.radar = None;
        self.radar_map = None;
        self.radar_icons = None;
        self.radio = None;
        self.damage = None;
        self.sounds.clear();
        self.tutorial = None;
        self.tutorial_set = None;
        self.pause = None;
        self.gameover = None;
        self.checkpoint = None;
        self.results = None;
        self.chain = None;
        self.hud_alpha = 1.0;
    }

    /// Advances the HUD / subtitles to stage time `t` (viewer `update_stage`).
    pub fn update_stage(&mut self, t: f32) {
        let dt = (t - self.hud_time).max(0.0);
        self.hud_time = t;
        if let Some(h) = self.hud.as_mut() {
            while let Some(k) = self.hud_keys.get(self.next_key).filter(|k| k.t <= t) {
                if let Some(v) = k.life {
                    h.life = v;
                }
                if let Some(v) = k.energy {
                    h.energy = v;
                }
                if let Some(v) = k.cells {
                    h.cells = v;
                }
                if let Some(v) = k.bp {
                    h.battle_points = v;
                }
                if let Some(s) = k.state {
                    h.play(&self.lib, s);
                }
                self.next_key += 1;
            }
            h.update(&self.lib, dt);
            h.layout.tint[3] = self.hud_alpha;
            self.sounds.extend(h.take_sounds());
            if let Some(d) = self.damage.as_mut() {
                // Driven by the life the gauge shows (the flags `0x00B7CC20` /
                // `0x00B7CB80` read the player's hit points).
                d.update(&self.lib, dt, h.life);
                d.layout.tint[3] = self.hud_alpha;
                self.sounds.extend(d.take_events());
            }
        }
        if let Some(s) = self.subs.as_mut() {
            s.update(&self.lib, t);
            s.layout.tint[3] = self.hud_alpha;
        }
    }

    /// This frame's quads.
    pub fn build(&self, list: &mut UiDrawList) {
        list.clear();
        let mut misses = 0;
        if let Some(m) = self.movie {
            // Black bars around the 16:9 picture (the UI pass scales the
            // 1280x720 layout uniformly, centred: letterbox / pillarbox).
            list.rect(UiTexture::WHITE, UiBlend::Alpha, UiTexMode::Rgba, [-4000.0, -4000.0, 9280.0, 8720.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);
            list.rect(m, UiBlend::Alpha, UiTexMode::Rgba, [0.0, 0.0, 1280.0, 720.0], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]);
        }
        if let Some(t) = &self.title {
            misses += t.draw(&self.lib, list);
        }
        if let Some(w) = &self.weak {
            misses += w.draw(&self.lib, list);
        }
        if let Some(w) = &self.pickup {
            misses += w.draw(&self.lib, list);
        }
        if let (Some(m), Some(w)) = (&self.radar_map, &self.radar) {
            if w.shown && w.radar_on {
                m.draw(list, self.radar_view.0, self.radar_view.1, self.radar_zoom.zoom);
            }
        }
        if let (Some(i), Some(w)) = (&self.radar_icons, &self.radar) {
            if w.shown && w.radar_on && self.radar_map.is_some() {
                misses += i.draw(&self.lib, list);
            }
        }
        if let Some(w) = &self.radar {
            misses += w.draw(&self.lib, list);
        }
        if let Some(d) = &self.damage {
            misses += d.draw(&self.lib, list);
        }
        if let Some(t) = &self.tutorial {
            misses += t.draw(&self.lib, list);
        }
        if let Some(t) = &self.enemy_target {
            misses += t.draw(&self.lib, list);
        }
        if let Some(c) = &self.combat {
            misses += c.draw(&self.lib, list);
        }
        if let Some(h) = &self.hud {
            misses += h.draw(&self.lib, list);
        }
        if let Some(b) = self.boss.as_ref().filter(|_| !self.hide_boss) {
            misses += b.draw(&self.lib, list);
        }
        if let Some(r) = &self.radio {
            misses += r.draw(&self.lib, list);
        }
        if let Some(s) = &self.subs {
            misses += s.draw(&self.lib, list);
        }
        if self.event_fade[3] > 0.0 {
            list.rect(UiTexture::WHITE, UiBlend::Alpha, UiTexMode::Rgba, [0.0, 0.0, 1280.0, 720.0], [0.0, 0.0, 1.0, 1.0], self.event_fade);
        }
        if let Some(c) = &self.chain {
            misses += c.draw(&self.lib, list);
        }
        if let Some(c) = &self.checkpoint {
            misses += c.draw(&self.lib, list);
        }
        if let Some(r) = &self.results {
            misses += r.draw(&self.lib, list);
        }
        if let Some(p) = &self.pause {
            misses += p.draw(&self.lib, list);
        }
        if let Some(g) = &self.gameover {
            misses += g.draw(&self.lib, list);
        }
        let black = self.black.max(self.event_black);
        if black > 0.0 {
            list.rect(UiTexture::WHITE, UiBlend::Alpha, UiTexMode::Rgba, [0.0, 0.0, 1280.0, 720.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 0.0, black.min(1.0)]);
        }
        if misses > 0 {
            debug!("UI: {misses} unresolved atlas entries / textures");
        }
    }
}

/// The combat log's frame (`0x00D2B040`) from the game work's chain.
fn update_chain(mut ui: ResMut<UiState>, work: Option<Res<crate::gamework::GameWork>>, paused: Res<menus::Paused>) {
    if paused.0 {
        return;
    }
    let ui = &mut *ui;
    let Some(w) = work else { return };
    let Some(c) = ui.chain.as_mut() else { return };
    // Dev: `MGRR_CHAIN_TEST=hits,parts,kills` shows the combat log with those counts.
    let (running, counts) = match std::env::var("MGRR_CHAIN_TEST").ok().and_then(|t| {
        let v: Vec<i32> = t.split(',').filter_map(|x| x.parse().ok()).collect();
        (v.len() == 3).then(|| [v[0], v[1], v[2]])
    }) {
        Some(c) => (true, c),
        None => (w.chain(), [w.hits, w.parts, w.kills]),
    };
    if let Err(e) = c.update(&ui.lib, running, counts) {
        warn!("combat log: {e:#}");
        ui.chain = None;
    }
}

/// This frame's UI quads (extracted to the render world).
#[derive(Resource, Clone, Default)]
pub struct UiFrame {
    pub vertices: Vec<mgrr_render::ui::UiVertex>,
    /// (texture, blend, program, vertex range, layout-space scissor of a
    /// `cUIDrawMask`, render state `0xB`).
    pub batches: Vec<(AssetId<Image>, UiBlend, UiProgram, std::ops::Range<u32>, Option<[f32; 4]>)>,
    /// White (the screen-space mask s14).
    pub white: AssetId<Image>,
    /// `grid_tex_01.wtb` (s15 of `uicustomobjshader`).
    pub grid: Option<AssetId<Image>>,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiFrame>()
            .init_resource::<menus::Paused>()
            .init_resource::<menus::Death>()
            // Pause / game over stop the world, not the UI and the sound.
            .configure_sets(FixedUpdate, (GameSet::Objects, GameSet::Motion, GameSet::Effects, GameSet::Collision, GameSet::Camera).run_if(menus::not_paused))
            .add_plugins(render::UiRenderPlugin)
            .add_systems(FixedUpdate, (menus::menus_tick, update_hud, menus::gauge_electricity, update_chain).chain().in_set(GameSet::Ui).run_if(in_state(AppState::InGame)))
            .add_systems(OnEnter(AppState::InGame), |mut p: ResMut<menus::Paused>, mut d: ResMut<menus::Death>| {
                p.0 = false;
                d.0 = None;
            })
            .add_systems(OnExit(AppState::InGame), |mut p: ResMut<menus::Paused>| p.0 = false)
            // Before the asset events: a replaced logo frame reaches this frame.
            .add_systems(PostUpdate, (place_marker.after(bevy::transform::TransformSystems::Propagate), upload_logo_frame, build_frame).chain().before(bevy::asset::AssetEventSystems))
            .add_systems(OnExit(AppState::InGame), |ui: Option<ResMut<UiState>>| {
                if let Some(mut ui) = ui {
                    ui.close_hud();
                }
            });
    }
}

/// HUD values and layouts of this tick; a played Raiden drives the gauge
/// (the life value of the previous tick: the UI list runs before the
/// objects, as in the original frame).
#[allow(clippy::too_many_arguments)]
pub fn update_hud(
    clock: Res<GameClock>,
    ui: Option<ResMut<UiState>>,
    status: Res<crate::player::PlayerStatus>,
    combat: Option<Res<crate::combat::Combat>>,
    (gauge, battle): (Option<Res<crate::boss::BossGauge>>, Option<Res<crate::boss::BossBattle>>),
    (weak_points, mut queue): (Option<Res<weakpoint::WeakPoints>>, ResMut<crate::audio::SoundQueue>),
    (pickup_marks, radar_marks, radio): (Option<Res<pickup::PickupMarks>>, Option<Res<radar_icons::RadarMarks>>, Option<Res<crate::radio::Radio>>),
    alert: Option<ResMut<crate::enemy::alert::AlertState>>,
    cams: Query<&GlobalTransform, With<crate::camera::GameCamera>>,
    (input, lock_parts, results): (Res<crate::input::PlayerInput>, Option<Res<crate::enemy::lockon::LockOnParts>>, Option<Res<crate::results::BattleResults>>),
) {
    if let Some(mut ui) = ui {
        let ui = &mut *ui;
        // The combat manual: the trigger's set, set 0x10 in R-00's Blade Mode
        // (`0x00C50D40`); rows light with their keys (*inferred* mapping).
        if let Some(t) = ui.tutorial_trigger.take() {
            ui.tutorial_set = t.and_then(|p| p.first().copied()).filter(|&id| id != u32::MAX);
        }
        if let Some(t) = ui.tutorial.as_mut() {
            use crate::input::action as ia;
            let pad = &input.pad;
            let blade = status.active && status.blade.is_some();
            let set = if blade && ui.prologue_phase && ui.tutorial_set.is_some() { Some(mgrr_ui::tutorial::SET_BLADE_MODE) } else { ui.tutorial_set };
            let held = if blade {
                [pad.held(ia::LIGHT_ATTACK), pad.held(ia::STRONG_ATTACK), pad.right.length_squared() > 1.0, false]
            } else {
                [pad.held(ia::LIGHT_ATTACK), pad.held(ia::STRONG_ATTACK), pad.held(ia::BLADE_MODE), false]
            };
            t.update(&ui.lib, 1.0 / GameClock::HZ, set.filter(|_| status.active), held);
        }
        if let (Some(w), Some(points)) = (ui.weak.as_mut(), weak_points.as_ref()) {
            let eye = cams.iter().next().map_or(status.position, |g| g.translation());
            for se in w.update(&ui.lib, 1.0 / GameClock::HZ, &points.0, eye) {
                queue.post(se, crate::player::PLAYER_OBJECT, clock.seconds());
            }
        }
        // Raiden's target reticles: the parts' marker flags (`0x00B85D20`)
        // through `0x00CD3050` / `0x00D3BDB0`, projected with last frame's camera.
        if let Some(t) = ui.enemy_target.as_mut() {
            let reqs = match (combat.as_ref(), lock_parts.as_ref(), status.active) {
                (Some(k), Some(lp), true) => enemy_target_requests(&k.targeting.marks, lp),
                _ => Vec::new(),
            };
            let clip = ui.cam_clip;
            let project = move |p: Vec3| -> Option<Vec2> { project_clip(clip?, p) };
            t.update(&ui.lib, 1.0 / GameClock::HZ, &reqs, status.position, &project);
        }
        if let (Some(w), Some(marks)) = (ui.pickup.as_mut(), pickup_marks.as_ref()) {
            let eye = cams.iter().next().map_or(status.position, |g| g.translation());
            w.update(&ui.lib, 1.0 / GameClock::HZ, &marks.0, eye);
        }
        // The radar and its counter: the director's calls of this tick.
        {
            let calls = alert.map(|mut a| std::mem::take(&mut a.calls)).unwrap_or_default();
            // The gameplay gate `0x00C2EAF0`: Raiden under control with the HUD up
            // (*inferred* for the event / UI-manager flags it reads), the battle
            // results not on screen (`DAT_01DC1308 == 0`), and in phase `0xA15` not
            // in RAY's second half (`radar_phase_off`).
            let ray_off = radio.as_ref().and_then(|r| r.triggers.as_ref()).is_some_and(|t| radar_phase_off(&t.phase, t.subphase()));
            let results_up = results.as_ref().is_some_and(|r| r.showing);
            let shown = status.active && ui.hud.is_some() && ui.hud_alpha > 0.0 && ui.movie.is_none() && !ray_off && !results_up;
            if let Some(m) = &ui.radar_map {
                // `0x00C46690`: the map yaw is the base yaw, or while the rotate flag
                // `+0xC0` holds (`DAT_01B77E44 == 0`, its image value) the game camera's heading.
                let yaw = cams.iter().next().map_or(m.base_yaw, |g| {
                    let f = g.forward();
                    radar_map::camera_yaw(f.x, f.z)
                });
                ui.radar_view = (status.position, yaw);
                // `0x00C46690`: the zoom `+0xAC` follows Raiden's run state (`ZoomState`): free run
                // (action `0x47` = `NinjaRun`) and `0x7A` (`FreeStrong`) lead; jump / fall / air attack only sustain it.
                let lead = matches!(status.state, "NinjaRun" | "FreeStrong");
                let sustain = matches!(status.state, "Jump" | "Fall" | "AirAttack");
                ui.radar_zoom.step(status.active, lead, sustain);
                let pr = radar_map::Projector::new(status.position, yaw, ui.radar_zoom.zoom);
                if let Some(icons) = ui.radar_icons.as_mut() {
                    let marks = radar_marks.as_ref().map_or(&[][..], |m| &m.0[..]);
                    // `0x00C2D880`: the phase's shown objectives, while Raiden exists.
                    let objectives = radio.as_ref().and_then(|r| r.triggers.as_ref()).filter(|_| status.active).map(|t| t.objectives.points()).unwrap_or_default();
                    icons.update(&ui.lib, 1.0 / GameClock::HZ, marks, &objectives, &pr);
                }
            }
            if let Some(r) = ui.radar.as_mut() {
                r.update(&ui.lib, 1.0 / GameClock::HZ, shown, &calls, &mut ui.sounds);
            }
        }
        if let (Some(c), true) = (ui.combat.as_mut(), status.active) {
            // Keep the last active device through idle QTE/cinematic frames.
            // A connected but idle controller must not replace PC prompts.
            if !input.raw.keys.is_empty() || input.raw.mouse != Vec2::ZERO {
                c.keyboard = true;
            } else if input.raw.buttons != 0
                || input.raw.stick.is_some_and(|v| v != Vec2::ZERO)
                || input.raw.cam_stick.is_some_and(|v| v != Vec2::ZERO) {
                c.keyboard = false;
            }
            let zandatsu = status.state == "Zandatsu";
            let prompt = combat.as_ref().is_some_and(|k| k.zandatsu_ready.is_some());
            // A boss event's button comes first, else the Zandatsu's B.
            let request = battle.as_ref().and_then(|b| b.prompt).or(combat.as_ref().and_then(|k| k.struggle_prompt)).or((prompt && !zandatsu).then_some(combat::ZANDATSU_MASK));
            c.update(&ui.lib, 1.0 / GameClock::HZ, status.zan_disp, zandatsu, request);
        }
        if let (Some(b), Some(g)) = (ui.boss.as_mut(), gauge.as_ref()) {
            b.update(&ui.lib, 1.0 / GameClock::HZ, g);
        }
        // The boss battle's fades (its stubbed cutscenes).
        ui.event_black = battle.as_ref().map_or(0.0, |b| b.fade);
        ui.hide_boss = false;
        if ui.player_driven && status.active {
            if let Some(h) = ui.hud.as_mut() {
                h.life = status.life;
                h.energy = status.energy;
                h.cells = status.cells;
            }
        }
        ui.update_stage(clock.seconds());
        // BGM events go to object 0 (their states reach the music).
        for se in std::mem::take(&mut ui.sounds) {
            let object = if se.starts_with("bgm_") { 0 } else { crate::player::PLAYER_OBJECT };
            queue.post(se, object, clock.seconds());
        }
    }
}

/// The logo movie's current frame into its texture (when it changes).
fn upload_logo_frame(ui: Option<ResMut<UiState>>, mut images: ResMut<Assets<Image>>) {
    let Some(mut ui) = ui else { return };
    let ui = &mut *ui;
    let (Some(title), Some((handle, shown))) = (ui.title.as_ref(), ui.logo.as_mut()) else { return };
    let (Some(idx), Some((_, frame))) = (title.logo_frame_index(), title.logo_frame()) else { return };
    if idx == *shown {
        return;
    }
    if let Some(mut img) = images.get_mut(&*handle) {
        img.data = Some(frame.to_vec());
        *shown = idx;
    }
}

/// `0x00C2EAF0`'s phase rule: in phase `0xA15` (`0x00932720`) the gate
/// fails while the sub-phase (`0x00D45A70`) is one of RAY's second half:
/// `btl_ray02_2_start`, `btl_ray02_2`, `btl_ray02_2_end`,
/// `btl_ray02_3_start`, `btl_ray02_3`, `btl_ray02_3_end`. Every other
/// phase / sub-phase passes it (the first half `btl_ray01` included).
///
/// Original: 0x00C2EAF0
pub fn radar_phase_off(phase: &str, subphase: &str) -> bool {
    const RAY: [&str; 6] = ["btl_ray02_2_start", "btl_ray02_2", "btl_ray02_2_end", "btl_ray02_3_start", "btl_ray02_3", "btl_ray02_3_end"];
    phase == "pa15" && RAY.contains(&subphase)
}

fn build_frame(ui: Option<Res<UiState>>, mut frame: ResMut<UiFrame>, mut list: Local<UiDrawList>) {
    frame.vertices.clear();
    frame.batches.clear();
    let Some(ui) = ui else { return };
    ui.build(&mut list);
    frame.vertices.extend_from_slice(&list.vertices);
    for b in &list.batches {
        let img = ui.images.images.get(b.texture.0 as usize).unwrap_or(&ui.images.images[0]);
        frame.batches.push((img.id(), b.blend, b.program, b.range.clone(), b.scissor));
    }
    frame.white = ui.images.images[0].id();
    frame.grid = ui.lib.texture(mgrr_ui::package::GRID_TEXTURE).and_then(|t| ui.images.images.get(t.0 as usize)).map(|h| h.id());
}

/// The lock-on marker on the locked enemy's screen point (after the camera
/// moved this frame).
fn place_marker(ui: Option<ResMut<UiState>>, cams: Query<(&Camera, &GlobalTransform), With<crate::camera::GameCamera>>, status: Res<crate::player::PlayerStatus>) {
    let Some(mut ui) = ui else { return };
    let ui = &mut *ui;
    // The white gauge's body lines start at Raiden's screen point (the
    // player object's position, `0x00D3C7D0` → `0x00D9FA80`).
    if let (Some(h), Ok((cam, gt))) = (ui.hud.as_mut(), cams.single()) {
        let size = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
        let in_front = (status.position - gt.translation()).dot(gt.forward().as_vec3()) > 0.05;
        h.body_point = (status.active && in_front)
            .then(|| cam.world_to_viewport(gt, status.position).ok())
            .flatten()
            .map(|v| (v / size * Vec2::new(1280.0, 720.0)).to_array());
    }
    // Weak points: the point and its projected size (the square's side in
    // layout pixels, `+0x50`).
    if let (Some(w), Ok((cam, gt))) = (ui.weak.as_mut(), cams.single()) {
        let size = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
        let scale = Vec2::new(1280.0, 720.0) / size;
        let right = gt.right().as_vec3();
        let in_front = |p: Vec3| (p - gt.translation()).dot(gt.forward().as_vec3()) > 0.05;
        w.place(&ui.lib, |p, r| {
            if !in_front(p) {
                return None;
            }
            let a = cam.world_to_viewport(gt, p).ok()? * scale;
            let b = cam.world_to_viewport(gt, p + right * (2.0 * r)).ok()? * scale;
            Some((a, (b - a).length()))
        });
    }
    // Pick-up markers: the item's projected point.
    if let (Some(w), Ok((cam, gt))) = (ui.pickup.as_mut(), cams.single()) {
        let size = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
        let scale = Vec2::new(1280.0, 720.0) / size;
        w.place(|p| {
            if (p - gt.translation()).dot(gt.forward().as_vec3()) <= 0.05 {
                return None;
            }
            Some(cam.world_to_viewport(gt, p).ok()? * scale)
        });
    }
    // Target reticles: this frame's camera; kept for the next fixed step.
    let Ok((cam, gt)) = cams.single() else {
        ui.cam_clip = None;
        return;
    };
    let size = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
    let clip = cam.clip_from_view() * gt.to_matrix().inverse();
    ui.cam_clip = Some((clip, size));
    if let Some(t) = ui.enemy_target.as_mut() {
        t.place(|p| project_clip((clip, size), p));
    }
}

/// A world point in the 1280×720 layout space through a camera's clip
/// matrix (`0x00D9FA80`'s role); `None` behind the camera.
fn project_clip((clip, _size): (Mat4, Vec2), p: Vec3) -> Option<Vec2> {
    let c = clip * p.extend(1.0);
    if c.w <= 0.05 {
        return None;
    }
    let ndc = c.truncate() / c.w;
    Some(Vec2::new((ndc.x + 1.0) * 0.5 * 1280.0, (1.0 - ndc.y) * 0.5 * 720.0))
}

/// The parts with marker flags (`0x00C4E820` copies the active parts in the
/// manager's order; `0x00CD3050` takes the enabled ones of live owners).
fn enemy_target_requests(marks: &crate::player::targeting::Marks, parts: &crate::enemy::lockon::LockOnParts) -> Vec<enemy_target::Request> {
    use crate::player::targeting::PartKey;
    parts
        .parts
        .iter()
        .filter(|p| p.enabled && p.alive)
        .filter_map(|p| {
            let k = Some(PartKey::of(p));
            let (lock, forced, attack) = (marks.lock == k, marks.forced == k, marks.attack == k);
            (lock || forced || attack).then(|| enemy_target::Request {
                owner: p.owner.to_bits(),
                bone: p.def.bone,
                world: p.pos,
                lock,
                forced,
                attack,
                gauge: None,
            })
        })
        .collect()
}
