//! UI in the viewer (`mgrr-ui`): the title screen (`--title`), layout
//! previews (`--ui hud_black:22`), and the HUD + subtitle overlay of stage
//! mode (`--hud`). The UI pass draws into a non-sRGB view of the frame
//! (gamma-space blending like the game's D3D9 UI).

use super::*;
use crate::sound::{MusicRuntime, SoundRuntime, PLAYER};
use mgrr_render::ui::{UiBlend, UiDrawList, UiPass, UiTexMode, UiTexture};
use mgrr_ui::hud::{self, PlayerHud};
use mgrr_ui::movie::AlphaMovie;
use mgrr_ui::subtitle::{self, Subtitles};
use mgrr_ui::title::{self, TitleScreen};
use mgrr_ui::{LayoutInstance, UiLibrary};

/// One `--hud-at` key.
#[derive(Debug, Clone, Default)]
struct HudKey {
    t: f32,
    life: Option<f32>,
    energy: Option<f32>,
    cells: Option<u32>,
    bp: Option<u32>,
    state: Option<u32>,
}

fn parse_hud_keys(specs: &[String]) -> Result<Vec<HudKey>> {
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

/// Demo when no --hud-at is given: energy charging, a hit at 3.5 s (shake,
/// life drops), recovery, a fuel cell gained.
fn demo_hud_keys() -> Vec<HudKey> {
    let k = |t: f32, life: Option<f32>, energy: Option<f32>, cells: Option<u32>, state: Option<u32>| HudKey { t, life, energy, cells, bp: None, state };
    vec![
        k(0.0, Some(1.0), Some(0.35), Some(2), None),
        k(1.0, None, Some(0.8), None, None),
        k(3.5, Some(0.58), None, None, Some(16)),
        k(5.0, None, Some(1.0), Some(3), Some(3)),
        k(6.5, Some(0.9), None, None, None),
    ]
}

fn parse_subtitles(specs: &[String]) -> Result<Vec<(f32, u32, f32)>> {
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

/// `package:idhex` of `--ui`.
fn parse_layout(spec: &str) -> Result<(String, u32)> {
    let (p, id) = spec.split_once(':').with_context(|| format!("--ui {spec}: expected package:id (e.g. hud_black:22)"))?;
    Ok((p.trim().to_string(), u32::from_str_radix(id.trim().trim_start_matches("0x"), 16)?))
}

/// Shared UI state: pass, library, the screens in use, the frame's quads.
pub struct UiOverlay {
    pub pass: UiPass,
    pub lib: UiLibrary,
    pub hud: Option<PlayerHud>,
    pub subs: Option<Subtitles>,
    pub title: Option<TitleScreen>,
    pub previews: Vec<LayoutInstance>,
    pub list: UiDrawList,
    hud_keys: Vec<HudKey>,
    next_key: usize,
    /// Multiplies the HUD + subtitle alpha (stage fade-in).
    pub hud_alpha: f32,
    /// Full-screen black over everything (fades), 0..1.
    pub black: f32,
    time: f32,
}

impl UiOverlay {
    /// `phase` (`pa10`) selects the subtitle bank.
    pub fn new(renderer: &Renderer, vfs: &Vfs, cli: &Cli, phase: Option<&str>, with_title: bool) -> Result<UiOverlay> {
        let t0 = std::time::Instant::now();
        let mut pass = UiPass::new(renderer);
        let mut lib = UiLibrary::new(vfs, renderer, &mut pass)?;
        let mut names: Vec<String> = cli.ui_packages.clone();
        if cli.hud {
            names.extend(hud::PACKAGES.iter().chain(subtitle::PACKAGES.iter()).map(|s| s.to_string()));
        }
        if with_title {
            names.extend(title::PACKAGES.iter().map(|s| s.to_string()));
        }
        let layouts: Vec<(String, u32)> = cli.ui.iter().map(|s| parse_layout(s)).collect::<Result<_>>()?;
        names.extend(layouts.iter().map(|l| l.0.clone()));
        for n in &names {
            lib.load_package(vfs, renderer, &mut pass, n).with_context(|| format!("UI package {n}"))?;
        }
        // The scanline grid of the `cUIEx0501` program (core/coreui.dtt).
        if let Some(g) = lib.texture(mgrr_ui::package::GRID_TEXTURE) {
            pass.set_grid(renderer, g);
        }
        // The phase's gauge: the white one in the prologue.
        let category = phase.and_then(mgrr_stage::costume::phase_number).map_or(0, mgrr_stage::costume::player_category);
        let hud = if cli.hud { Some(PlayerHud::new(&lib, hud::HudStyle::for_category(category))?) } else { None };
        let mut subs = None;
        if cli.hud {
            if let Some(p) = phase {
                match lib.load_ckmsg(vfs, renderer, &mut pass, p) {
                    Ok(_) => {
                        let mut s = Subtitles::new(&lib, &format!("ckmsg_{p}"))?;
                        let cues = if cli.subtitle_at.is_empty() { vec![(1.5, 5, 3.2), (5.5, 13, 3.5)] } else { parse_subtitles(&cli.subtitle_at)? };
                        for (t, seq, d) in cues {
                            s.add(t, d, seq);
                        }
                        subs = Some(s);
                    }
                    Err(e) => println!("no subtitles: {e}"),
                }
            }
        }
        let mut previews = Vec::new();
        for (p, id) in &layouts {
            let mut l = LayoutInstance::new(&lib, p, *id)?;
            for &s in &cli.ui_state {
                l.play_state(&lib, s);
            }
            println!("UI layout {p}{id:04x}: {} nodes, timeline {:.2} s", l.clocks.len(), l.uid(&lib).duration());
            previews.push(l);
        }
        let title = if with_title {
            let logo = match vfs.read_any(title::LOGO_MOVIE).map_err(anyhow::Error::from).and_then(|b| {
                AlphaMovie::decode(&b, &PathBuf::from("re").join("tmp").join(format!("movie_{}", std::process::id())))
            }) {
                Ok(m) => {
                    let [_, _, w, h] = m.crop;
                    let tex = pass.add_rgba(renderer, w, h, &m.frames[0]);
                    println!("title logo: {} frames {}x{} at {:.0} fps (crop {:?})", m.frames.len(), m.frame_size[0], m.frame_size[1], m.fps, m.crop);
                    Some((m, tex))
                }
                Err(e) => {
                    println!("no title logo movie: {e:#}");
                    None
                }
            };
            Some(TitleScreen::new(&lib, logo)?)
        } else {
            None
        };
        let hud_keys = if cli.hud_at.is_empty() { demo_hud_keys() } else { parse_hud_keys(&cli.hud_at)? };
        println!("UI ready: packages {names:?} ({:.1} s)", t0.elapsed().as_secs_f32());
        Ok(UiOverlay { pass, lib, hud, subs, title, previews, list: UiDrawList::default(), hud_keys, next_key: 0, hud_alpha: 1.0, black: 0.0, time: 0.0 })
    }

    /// Only the title screen (the prelude of a stage recording).
    pub fn title_only(renderer: &Renderer, vfs: &Vfs) -> Result<UiOverlay> {
        let cli = Cli::parse_from(["mgrr-viewer"]);
        UiOverlay::new(renderer, vfs, &cli, None, true)
    }

    /// Advances the HUD / subtitles / previews to `t` (stage seconds).
    pub fn update_stage(&mut self, t: f32) {
        let dt = (t - self.time).max(0.0);
        self.time = t;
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
        }
        if let Some(s) = self.subs.as_mut() {
            s.update(&self.lib, t);
            s.layout.tint[3] = self.hud_alpha;
        }
        for p in &mut self.previews {
            p.update(dt);
        }
    }

    /// Rebuilds the frame's quads (and uploads the logo frame).
    pub fn build(&mut self, renderer: &Renderer) {
        self.list.clear();
        let mut misses = 0;
        if let Some(t) = &self.title {
            t.upload_logo(renderer, &self.pass);
            misses += t.draw(&self.lib, &mut self.list);
        }
        for p in &self.previews {
            misses += mgrr_ui::draw::draw_layout(&self.lib, p, &mut self.list);
        }
        if let Some(h) = &self.hud {
            misses += h.draw(&self.lib, &mut self.list);
        }
        if let Some(s) = &self.subs {
            misses += s.draw(&self.lib, &mut self.list);
        }
        if self.black > 0.0 {
            self.list.rect(UiTexture::WHITE, UiBlend::Alpha, UiTexMode::Rgba, [0.0, 0.0, 1280.0, 720.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 0.0, self.black.min(1.0)]);
        }
        if misses > 0 {
            log::info!("UI: {misses} unresolved atlas entries / textures");
        }
    }

    pub fn draw(&mut self, renderer: &Renderer, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, w: u32, h: u32, clear: bool) {
        let clear = clear.then_some(wgpu::Color::BLACK);
        self.pass.draw(renderer, enc, view, w, h, &self.list, clear);
    }
}

/// Title audio: the title BGM, the logo's thunder at 0 and the start sound
/// at the key press (offline track for recordings, or the audio device).
pub fn title_sound(vfs: &Vfs, press_at: Option<f32>, realtime: bool) -> Option<SoundRuntime> {
    let mut s = match SoundRuntime::new(vfs, &["core.dat".to_string()], realtime) {
        Ok(s) => s,
        Err(e) => {
            println!("no title sound: {e}");
            return None;
        }
    };
    {
        let mut e = s.engine.lock().unwrap();
        match MusicRuntime::start_event(&mut e, vfs, title::BGM_EVENT, &["phf/pf09.dat".to_string()]) {
            Ok(m) => {
                drop(e);
                s.music = Some(m);
            }
            Err(err) => println!("no title music: {err}"),
        }
    }
    s.add_cue(0.05, title::LOGO_SOUND, PLAYER);
    if let Some(p) = press_at {
        s.add_cue(p, title::START_SOUND, PLAYER);
    }
    Some(s)
}

/// `--press-at`, defaulting to 2 s before the end of the title.
pub fn press_time(cli: &Cli) -> Option<f32> {
    let p = cli.press_at.unwrap_or(cli.title_seconds - 2.0);
    (p >= 0.0).then_some(p)
}

/// Steps the title to `t` in 60 Hz ticks, pressing at `press`.
pub fn step_title(ui: &mut UiOverlay, from: f32, to: f32, press: Option<f32>) {
    let mut t = from;
    while t < to - 1e-6 {
        let dt = (to - t).min(1.0 / 60.0);
        if let Some(tt) = ui.title.as_mut() {
            if press.is_some_and(|p| p >= t && p < t + dt) {
                tt.press(&ui.lib);
            }
            tt.update(&ui.lib, dt);
        }
        t += dt;
    }
    for p in &mut ui.previews {
        p.update(to - from);
    }
}

/// `--title` / `--ui` without a stage: screenshot and/or recording over black.
pub fn headless(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let (gpu, _) = Gpu::new(None)?;
    println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
    let renderer = Renderer::new(&gpu, CAPTURE_FORMAT, 1);
    let (w, h) = (cli.width, cli.height);
    let press = press_time(cli);
    if let Some(out) = &cli.screenshot {
        let mut ui = UiOverlay::new(&renderer, vfs, cli, None, cli.title)?;
        step_title(&mut ui, 0.0, cli.anim_time, press);
        ui.build(&renderer);
        println!("UI: {} quads in {} batches", ui.list.quad_count(), ui.list.batches.len());
        let rgba = mgrr_render::capture_views(&renderer, w, h, |enc, _, unorm| ui.draw(&renderer, enc, unorm, w, h, true))?;
        ensure_parent(out)?;
        save_png(out, w, h, rgba, false)?;
        println!("wrote {}", out.display());
    }
    if let Some(out) = &cli.record {
        let mut ui = UiOverlay::new(&renderer, vfs, cli, None, cli.title)?;
        let mut sound = if cli.title && !cli.no_sound { title_sound(vfs, press, false) } else { None };
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        let mut sink = FrameSink::new()?;
        for i in 0..frames {
            let t = i as f32 / 60.0;
            if i > 0 {
                step_title(&mut ui, t - 1.0 / 60.0, t, press);
            }
            if let Some(s) = sound.as_mut() {
                s.render_tick(t);
            }
            ui.build(&renderer);
            let rgba = mgrr_render::capture_views(&renderer, w, h, |enc, _, unorm| ui.draw(&renderer, enc, unorm, w, h, true))?;
            sink.push(w, h, rgba)?;
        }
        let audio = match &sound {
            Some(s) => {
                let p = sink.audio_path();
                s.write_track(&p)?;
                Some(p)
            }
            None => None,
        };
        sink.finish(out, audio.as_deref())?;
    }
    Ok(())
}

// ------------------------------------------------------------------ window

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    ui: UiOverlay,
    _sound: Option<SoundRuntime>,
    start: std::time::Instant,
    last: f32,
}

struct App {
    cli: Cli,
    vfs: Vfs,
    state: Option<State>,
    error: Option<anyhow::Error>,
}

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<State> {
        let attrs = Window::default_attributes().with_title("mgrr-viewer - UI").with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(el.create_window(attrs)?);
        let w2 = window.clone();
        let factory = move |inst: &wgpu::Instance| -> Result<wgpu::Surface<'static>> { Ok(inst.create_surface(w2.clone())?) };
        let (gpu, surface) = Gpu::new(Some(&factory))?;
        let surface = surface.expect("surface");
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![format.remove_srgb_suffix()],
        };
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu, format, 1);
        let ui = UiOverlay::new(&renderer, &self.vfs, &self.cli, None, self.cli.title)?;
        let sound = if self.cli.title && !self.cli.no_sound { title_sound(&self.vfs, None, true) } else { None };
        println!("title: any key = press, Esc quits");
        Ok(State { window, surface, config, renderer, ui, _sound: sound, start: std::time::Instant::now(), last: 0.0 })
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_none() {
            match self.init(el) {
                Ok(s) => self.state = Some(s),
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(s) = self.state.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                s.config.width = size.width.max(1);
                s.config.height = size.height.max(1);
                s.surface.configure(&s.renderer.device, &s.config);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match event.logical_key.as_ref() {
                Key::Named(NamedKey::Escape) => el.exit(),
                // Menu cursor (MENU is listed top to bottom; wraps around).
                Key::Named(k @ (NamedKey::ArrowUp | NamedKey::ArrowDown))
                    if s.ui.title.as_ref().is_some_and(|t| t.phase == title::TitlePhase::Menu) =>
                {
                    if let Some(t) = s.ui.title.as_mut() {
                        if t.move_cursor(&s.ui.lib, k == NamedKey::ArrowDown) {
                            if let Some(snd) = s._sound.as_ref() {
                                let mut e = snd.engine.lock().unwrap();
                                let id = e.names.resolve(title::CURSOR_SOUND);
                                e.post_event(id, PLAYER);
                            }
                        }
                    }
                }
                _ => {
                    if let Some(t) = s.ui.title.as_mut() {
                        t.press(&s.ui.lib);
                        if let Some(snd) = s._sound.as_ref() {
                            let id = snd.engine.lock().unwrap().names.resolve(title::START_SOUND);
                            snd.engine.lock().unwrap().post_event(id, PLAYER);
                        }
                    }
                }
            },
            WindowEvent::RedrawRequested => {
                let now = s.start.elapsed().as_secs_f32();
                step_title(&mut s.ui, s.last, now, None);
                s.last = now;
                if let Some(snd) = s._sound.as_mut() {
                    snd.post_until(now);
                }
                let frame = match s.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    _ => {
                        s.surface.configure(&s.renderer.device, &s.config);
                        s.window.request_redraw();
                        return;
                    }
                };
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(s.config.format.remove_srgb_suffix()),
                    ..Default::default()
                });
                s.ui.build(&s.renderer);
                let mut enc = s.renderer.device.create_command_encoder(&Default::default());
                s.ui.draw(&s.renderer, &mut enc, &view, s.config.width, s.config.height, true);
                s.renderer.queue.submit([enc.finish()]);
                s.window.pre_present_notify();
                s.renderer.queue.present(frame);
                s.window.request_redraw();
            }
            _ => {}
        }
    }
}

pub fn run_window(cli: Cli, vfs: Vfs) -> Result<()> {
    let el = EventLoop::new()?;
    let mut app = App { cli, vfs, state: None, error: None };
    el.run_app(&mut app)?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
