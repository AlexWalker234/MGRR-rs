//! MGR:R model viewer and progress-capture harness.
//!
//! Interactive: `mgrr-viewer [vfs path]` (left drag rotates, wheel zooms,
//! 1/2/3 = lit/albedo/normals, G flips normal-map green, Space pauses the
//! animation, R restarts it, Esc quits). `--anim <mot>[,<mot>...]` plays
//! motions (`--anim-dat` when they live in another DAT).
//! Headless: `--screenshot out.png` renders one 1920x1080 frame offscreen;
//! `--record out.mp4 --seconds N` renders a 60 fps turntable to PNG frames
//! under `re/` and encodes them with ffmpeg. Captures are game content: keep
//! them in `progress/` or `re/` (both git-ignored).

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};
use glam::Vec3;
use glam::Mat4;
use mgrr_anim::{AnimPlayer, Motion, Pose, Skeleton, FRAMES_PER_SECOND};
use mgrr_formats::dat::Dat;
use mgrr_formats::mot::Mot;
use mgrr_formats::wmb::Wmb;
use mgrr_render::material::PipelineKind;
use mgrr_render::{
    capture_frame, capture_scene_fx, DebugView, Gpu, GpuModel, Lighting, OrbitCamera, RenderOptions, Renderer, CAPTURE_FORMAT,
};
use mgrr_vfs::object::ObjectFiles;
use mgrr_vfs::Vfs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod fx;
mod sound;
mod stage;
mod ui;

#[derive(Parser)]
#[command(about = "MGR:R model viewer (+ headless screenshot / turntable recording)")]
struct Cli {
    /// Object .dat inside the game's VFS.
    #[arg(default_value = "pl/pl0100.dat")]
    path: String,
    /// Render one frame offscreen and save it as PNG (no window).
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Render a turntable offscreen and encode it to MP4 with ffmpeg (no window).
    #[arg(long)]
    record: Option<PathBuf>,
    /// Turntable length in seconds (one full revolution).
    #[arg(long, default_value_t = 10.0)]
    seconds: f32,
    #[arg(long, default_value_t = 1920)]
    width: u32,
    #[arg(long, default_value_t = 1080)]
    height: u32,
    /// Camera yaw in degrees (0 = looking at the model's front).
    #[arg(long, default_value_t = 35.0, allow_negative_numbers = true)]
    yaw: f32,
    /// Camera pitch in degrees.
    #[arg(long, default_value_t = 8.0, allow_negative_numbers = true)]
    pitch: f32,
    /// Camera distance multiplier (< 1 zooms in).
    #[arg(long, default_value_t = 1.0)]
    zoom: f32,
    /// Look at this height inside the model's bounds (0 = bottom, 1 = top) instead of the centre.
    #[arg(long)]
    focus: Option<f32>,
    /// MSAA sample count (1 or 4).
    #[arg(long, default_value_t = 4)]
    msaa: u32,
    #[arg(long, value_enum, default_value_t = View::Lit)]
    view: View,
    /// Flip the green channel of normal maps.
    #[arg(long)]
    flip_green: bool,
    /// Also show damage variants / cut sections (`*_dam1`, `danmen*`, ...).
    #[arg(long)]
    all_meshes: bool,
    /// Hide draws using these material indices (debugging).
    #[arg(long, value_delimiter = ',')]
    hide_materials: Vec<usize>,
    /// Hide draws from these batch-data groups (debugging).
    #[arg(long, value_delimiter = ',')]
    hide_groups: Vec<usize>,
    /// Play motions (`.mot` names, e.g. `pl0010_0000`); several = a sequence,
    /// each looping for --anim-seconds, cross-faded over --fade.
    #[arg(long, value_delimiter = ',')]
    anim: Vec<String>,
    /// DAT holding the motions (default: the model's own DAT). Raiden's
    /// body is pl/pl0100.dat, his motions are in pl/pl0010.dat.
    #[arg(long)]
    anim_dat: Option<String>,
    /// Seconds each motion of a sequence plays before the next (the last one loops).
    #[arg(long, default_value_t = 5.0)]
    anim_seconds: f32,
    /// Cross-fade length in seconds.
    #[arg(long, default_value_t = 0.25)]
    fade: f32,
    /// Animation time of the screenshot, in seconds.
    #[arg(long, default_value_t = 1.0)]
    anim_time: f32,
    /// Apply the motion's root movement (MOT bone -1) instead of playing in place.
    #[arg(long)]
    root_motion: bool,
    /// Degrees the camera orbits during --record (default: 360 for a static
    /// model, 60 with --anim).
    #[arg(long, allow_negative_numbers = true)]
    orbit: Option<f32>,
    /// Render a stage instead of a model: a phase (`pa10`, `pa10:road_start`)
    /// or room list (`ra01,ra03`). Raiden (`path`, default pl0100) stands at
    /// the player start playing --anim (default idle). Window: fly camera.
    #[arg(long)]
    stage: Option<String>,
    /// Stage camera for --screenshot: `ex,ey,ez,tx,ty,tz` (eye, target).
    #[arg(long, allow_negative_numbers = true, value_delimiter = ',')]
    camera: Vec<f32>,
    /// Stage camera path for --record: `t:ex,ey,ez:tx,ty,tz;...` keys
    /// (seconds; eye; target), Catmull-Rom interpolated. Coordinates are
    /// relative to the player start, rotated so +Z is the player's facing.
    #[arg(long, allow_hyphen_values = true)]
    camera_path: Option<String>,
    /// Stage mode: don't place Raiden.
    #[arg(long)]
    no_player: bool,
    /// Stage mode: Raiden's costume (game costume table index; default: the
    /// one the game picks for the phase, 14 = the prologue's Standard Body).
    #[arg(long)]
    costume: Option<usize>,
    /// Preview one effect standalone: `<pack>:<id>` with pack `core`
    /// (core/coreeff.dat) or an object/room DAT (`pl/pl000f.dat:000`,
    /// `sta/ra00.dat:002`); restarted every --effect-every seconds.
    #[arg(long)]
    effect: Option<String>,
    #[arg(long, default_value_t = 2.5)]
    effect_every: f32,
    /// Stage mode: extra effects `<pack>:<id>@x,y,z[@start[@every[@scale]]]`
    /// (position relative to the player start like --camera-path).
    #[arg(long, allow_hyphen_values = true)]
    fx: Vec<String>,
    /// Stage mode: don't play the stage's ambient effects.
    #[arg(long)]
    no_stage_fx: bool,
    /// Stage mode: no sword (pl/pl0102.dat at bone 0x700) / trail.
    #[arg(long)]
    no_sword: bool,
    /// Sword trail effect (two-point strip EST).
    #[arg(long, default_value = "pl/pl000f.dat:000")]
    trail: String,
    /// Audition a sound event (name or decimal id): without --stage, plays it
    /// through the audio device (or renders it to --sound-wav) and exits.
    #[arg(long)]
    sound: Option<String>,
    /// DATs (or loose `sound/*.bnk`) whose Wwise banks to load (Init.bnk is
    /// always loaded).
    #[arg(long, value_delimiter = ',', default_value = "pl/pl0010.dat,pl/pl0102.dat,pl/ple010_us.dat,core.dat")]
    sound_banks: Vec<String>,
    /// Switch / state values for --sound, `group=value` (names or ids).
    #[arg(long, value_delimiter = ',')]
    sound_set: Vec<String>,
    /// --sound: render offline to this WAV instead of playing.
    #[arg(long)]
    sound_wav: Option<PathBuf>,
    #[arg(long, default_value_t = 1)]
    sound_repeat: u32,
    /// Stage mode: no sound.
    #[arg(long)]
    no_sound: bool,
    /// Stage mode: sound event posted for each --fx effect when it fires.
    #[arg(long, default_value = "wp1010_se_grenade_explosion")]
    fx_sound: String,
    /// Play a music event (e.g. `bgm_pstart_pa10_start`). Without --stage:
    /// plays it on the audio device (or renders --seconds of it to
    /// --sound-wav) and exits; with --stage it replaces the stage's BGM.
    #[arg(long)]
    music: Option<String>,
    /// Extra DATs / loose banks for --music (`sound/bgm/BGM*.bnk` and, in
    /// stage mode, the common room and phase DATs are always loaded).
    #[arg(long, value_delimiter = ',')]
    music_banks: Vec<String>,
    /// Initial state / switch values, `group=value,...` (names or ids).
    #[arg(long, value_delimiter = ',')]
    music_state: Vec<String>,
    /// Timed music actions: `seconds:group=value` sets a state (and global
    /// switch), `seconds:event` posts an event, e.g. `--music-state-at
    /// 12:bgm_High_Low=High`. Repeatable.
    #[arg(long)]
    music_state_at: Vec<String>,
    /// Timed enemy for the BGM director's stealth/battle logic:
    /// `seconds:distance[:combat]` (nearest enemy distance in metres, in
    /// combat or not), `seconds:none` = no enemy. Repeatable.
    #[arg(long)]
    enemy_at: Vec<String>,
    /// Stage mode: no BGM.
    #[arg(long)]
    no_music: bool,
    /// Title screen: logo movie, "PRESS ANY KEY", main menu, title BGM
    /// (window: any key = press, arrows move, Esc quits). With --stage and
    /// --record the title plays for --title-seconds, then fades to the stage.
    #[arg(long)]
    title: bool,
    #[arg(long, default_value_t = 8.0)]
    title_seconds: f32,
    /// Title: time of the key press (default --title-seconds - 2; < 0 never).
    #[arg(long, allow_negative_numbers = true)]
    press_at: Option<f32>,
    /// Stage mode: Raiden's HUD (hud_black0022: life, energy, fuel cells)
    /// and radio subtitles (ckmsg of the phase).
    #[arg(long)]
    hud: bool,
    /// HUD values over time: `seconds:life=0.6,energy=0.4,cells=1,bp=120,state=16`.
    /// Repeatable; without any, a short demo script runs.
    #[arg(long)]
    hud_at: Vec<String>,
    /// Subtitle line (sequence number in ckmsg_<phase>): `seconds:seq[:duration]`.
    /// Repeatable; without any, two R-00 radio lines are shown.
    #[arg(long)]
    subtitle_at: Vec<String>,
    /// Preview UI layouts `<package>:<id hex>` (e.g. `hud_black:22`), over
    /// black, or over the stage with --stage. --anim-time sets the time.
    #[arg(long, value_delimiter = ',')]
    ui: Vec<String>,
    /// States played on the --ui layouts at start (then advanced by time).
    #[arg(long, value_delimiter = ',')]
    ui_state: Vec<u32>,
    /// Extra UI packages loaded for --ui (atlases are shared: hud_black
    /// borrows hud's).
    #[arg(long, value_delimiter = ',')]
    ui_packages: Vec<String>,
}

/// Motion playback for the viewer: a fixed schedule of looping motions,
/// evaluated at an absolute time so headless frames are deterministic.
struct Animator {
    skeleton: Skeleton,
    player: AnimPlayer,
    /// Seconds each motion of the sequence plays (`name:seconds`, default
    /// --anim-seconds); the last one loops.
    durations: Vec<f32>,
    /// Motion names (without `.mot`).
    names: Vec<String>,
    fade: f32,
    root_motion: bool,
    pose: Pose,
    skin: Vec<Mat4>,
    world: Vec<Mat4>,
}

impl Animator {
    fn load(vfs: &Vfs, cli: &Cli, wmb: &Wmb) -> Result<Option<Animator>> {
        if cli.anim.is_empty() {
            return Ok(None);
        }
        let dat_path = cli.anim_dat.as_deref().unwrap_or(&cli.path);
        let bytes = vfs.read(dat_path).with_context(|| format!("loading {dat_path}"))?;
        let dat = Dat::parse(&bytes)?;
        let skeleton = Skeleton::from_wmb(wmb);
        let mut motions = Vec::new();
        let mut durations = Vec::new();
        let mut names = Vec::new();
        for spec in &cli.anim {
            let (name, secs) = match spec.split_once(':') {
                Some((n, s)) => (n.to_string(), s.parse::<f32>().with_context(|| format!("--anim {spec}"))?),
                None => (spec.clone(), cli.anim_seconds.max(0.1)),
            };
            durations.push(secs.max(0.05));
            names.push(name.trim_end_matches(".mot").to_string());
            let file = if name.ends_with(".mot") { name.clone() } else { format!("{name}.mot") };
            let Some(data) = dat.get(&file) else {
                bail!("{file} not found in {dat_path} (Raiden's motions: --anim-dat pl/pl0010.dat)");
            };
            let mot = Mot::parse(data).with_context(|| format!("parsing {file}"))?;
            let m = Motion::bind(&mot, &skeleton);
            println!(
                "motion {}: {} frames ({:.2} s), {} records unresolved, {} on ignored tracks",
                m.name,
                m.frame_count,
                m.frame_count as f32 / FRAMES_PER_SECOND,
                m.unresolved,
                m.ignored_tracks
            );
            motions.push(m);
        }
        Ok(Some(Animator {
            skeleton,
            player: AnimPlayer::new(motions),
            durations,
            names,
            fade: cli.fade.max(0.0),
            root_motion: cli.root_motion,
            pose: Pose::default(),
            skin: Vec::new(),
            world: Vec::new(),
        }))
    }

    /// (motion index, time into it) at absolute time `t`.
    fn segment(&self, t: f32) -> (usize, f32) {
        let mut start = 0.0;
        for (i, &d) in self.durations.iter().enumerate() {
            if t < start + d || i + 1 == self.durations.len() {
                return (i, t - start);
            }
            start += d;
        }
        (0, t)
    }

    /// Absolute start time of motion `i` of the sequence.
    fn segment_start(&self, i: usize) -> f32 {
        self.durations.iter().take(i).sum()
    }

    /// Poses the skeleton at absolute time `t` (seconds) and returns the
    /// skinning matrices.
    fn skin_at(&mut self, t: f32) -> &[Mat4] {
        let (seg, local) = self.segment(t);
        if seg > 0 {
            self.player.play(seg - 1, true, 0.0);
            self.player.update(self.durations[seg - 1]);
        }
        let fade = if seg > 0 { self.fade * FRAMES_PER_SECOND } else { 0.0 };
        self.player.play(seg, true, fade);
        self.player.update(local);
        self.player.pose(&self.skeleton, &mut self.pose);
        let object = if self.root_motion {
            let r = &self.pose.root_motion;
            Mat4::from_rotation_translation(r.rotation, r.translation)
        } else {
            Mat4::IDENTITY
        };
        self.skeleton.skin_matrices(&self.pose, object, &mut self.skin);
        &self.skin
    }

    /// Model-space matrix of bone `id` in the pose of the last `skin_at`.
    fn bone_world(&mut self, id: i16) -> Option<Mat4> {
        let i = self.skeleton.index_of(id)?;
        self.skeleton.world_matrices(&self.pose, &mut self.world);
        self.world.get(i).copied()
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum View {
    Lit,
    Albedo,
    Normals,
}

fn options(cli: &Cli) -> RenderOptions {
    RenderOptions {
        debug: match cli.view {
            View::Lit => DebugView::Lit,
            View::Albedo => DebugView::Albedo,
            View::Normals => DebugView::Normals,
        },
        flip_normal_green: cli.flip_green,
        time: 0.0,
    }
}

fn load_model(renderer: &Renderer, vfs: &Vfs, cli: &Cli) -> Result<(GpuModel, Option<Animator>)> {
    let files = ObjectFiles::load(vfs, &cli.path).with_context(|| format!("loading {}", cli.path))?;
    let (wmb, tex) = files.model()?;
    let anim = Animator::load(vfs, cli, &wmb)?;
    let mut model = GpuModel::upload(renderer, &wmb, &tex);
    if cli.all_meshes {
        model.draws.iter_mut().for_each(|d| d.visible = true);
    }
    for d in &mut model.draws {
        if cli.hide_materials.contains(&d.material) || cli.hide_groups.contains(&d.batch_group) {
            d.visible = false;
        }
    }
    let s = &model.stats;
    println!(
        "{}: {} draws, {} triangles, textures {} BC / {} CPU-decoded, {} refs not in the object's WTA",
        cli.path,
        s.draws,
        s.triangles,
        s.textures_bc,
        s.textures_cpu,
        s.textures_missing.len()
    );
    for (i, name) in model.shader_names.iter().enumerate() {
        let p = model.shading(i).map(|s| s.pipeline).unwrap_or(PipelineKind::Opaque);
        log::info!("material {i:>3} {name:<12} -> {p:?}");
    }
    if !s.unknown_shaders.is_empty() {
        println!("unknown shader families (drawn as opaque): {:?}", s.unknown_shaders);
    }
    for d in &model.draws {
        log::info!(
            "draw mesh {:<24} group {} material {:>2} {} tris{}",
            model.mesh_names[d.mesh],
            d.batch_group,
            d.material,
            d.index_count / 3,
            if d.visible { "" } else { " (hidden)" }
        );
    }
    Ok((model, anim))
}

type Bounds = (Vec3, Vec3);

fn union(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (a, b) => a.or(b),
    }
}

fn camera_for(bounds: Option<Bounds>, cli: &Cli, aspect: f32, yaw_deg: f32) -> OrbitCamera {
    let (lo, hi) = bounds.unwrap_or((Vec3::splat(-1.0), Vec3::splat(1.0)));
    let mut cam = OrbitCamera::frame_bounds(lo, hi, aspect, yaw_deg.to_radians(), cli.pitch.to_radians());
    cam.distance *= cli.zoom;
    if let Some(f) = cli.focus {
        cam.target.y = lo.y + (hi.y - lo.y) * f;
    }
    cam
}

fn ensure_parent(p: &Path) -> Result<()> {
    if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    Ok(())
}

fn save_png(path: &Path, w: u32, h: u32, rgba: Vec<u8>, fast: bool) -> Result<()> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let (c, f) = if fast { (CompressionType::Fast, FilterType::Sub) } else { (CompressionType::Default, FilterType::Adaptive) };
    PngEncoder::new_with_quality(file, c, f).write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)?;
    Ok(())
}

fn headless(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let (gpu, _) = Gpu::new(None)?;
    println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
    let renderer = Renderer::new(&gpu, CAPTURE_FORMAT, cli.msaa);
    let (mut model, mut anim) = load_model(&renderer, vfs, cli)?;
    let targets = renderer.create_targets(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let opts = options(cli);

    if let Some(out) = &cli.screenshot {
        let mut bounds = model.visible_bounds();
        if let Some(a) = anim.as_mut() {
            let skin = a.skin_at(cli.anim_time);
            model.set_skin(&renderer.queue, skin);
            bounds = model.skinned_bounds(skin);
        }
        let cam = camera_for(bounds, cli, aspect, cli.yaw);
        let rgba = capture_frame(&renderer, &targets, &model, &cam, &opts)?;
        ensure_parent(out)?;
        save_png(out, cli.width, cli.height, rgba, false)?;
        println!("wrote {}", out.display());
    }

    if let Some(out) = &cli.record {
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        let orbit = cli.orbit.unwrap_or(if anim.is_some() { 60.0 } else { 360.0 });
        // One framing for the whole recording (bounds over the sampled poses,
        // max distance over the orbit) so the model doesn't pump in and out.
        let mut bounds = model.visible_bounds();
        if let Some(a) = anim.as_mut() {
            bounds = None;
            for k in (0..frames).step_by(5) {
                let skin = a.skin_at(k as f32 / 60.0);
                bounds = union(bounds, model.skinned_bounds(skin));
            }
        }
        let distance = (0..=72)
            .map(|k| camera_for(bounds, cli, aspect, cli.yaw + orbit * k as f32 / 72.0).distance)
            .fold(0.0, f32::max);
        let mut sink = FrameSink::new()?;
        for i in 0..frames {
            // Orbit `orbit` degrees, starting at the screenshot's yaw.
            let yaw = cli.yaw + orbit * i as f32 / frames as f32;
            let mut cam = camera_for(bounds, cli, aspect, yaw);
            cam.distance = distance;
            if let Some(a) = anim.as_mut() {
                model.set_skin(&renderer.queue, a.skin_at(i as f32 / 60.0));
            }
            let rgba = capture_frame(&renderer, &targets, &model, &cam, &opts)?;
            sink.push(cli.width, cli.height, rgba)?;
            if i % 60 == 0 {
                println!("frame {i}/{frames}");
            }
        }
        sink.finish(out, None)?;
    }
    Ok(())
}

/// Writes captured frames as PNGs under `re/tmp/record_<pid>/` (8 encoder
/// threads), then encodes them to MP4 with ffmpeg and deletes them.
struct FrameSink {
    dir: PathBuf,
    count: usize,
    workers: std::collections::VecDeque<std::thread::JoinHandle<Result<()>>>,
}

impl FrameSink {
    fn new() -> Result<Self> {
        let dir = PathBuf::from("re").join("tmp").join(format!("record_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(FrameSink { dir, count: 0, workers: Default::default() })
    }

    fn push(&mut self, w: u32, h: u32, rgba: Vec<u8>) -> Result<()> {
        let path = self.dir.join(format!("frame_{:05}.png", self.count));
        self.count += 1;
        if self.workers.len() >= 8 {
            self.workers.pop_front().unwrap().join().expect("png worker panicked")?;
        }
        self.workers.push_back(std::thread::spawn(move || save_png(&path, w, h, rgba, true)));
        Ok(())
    }

    /// Path for a soundtrack WAV inside the frame folder.
    fn audio_path(&self) -> PathBuf {
        self.dir.join("audio.wav")
    }

    /// Encodes the frames (plus `audio`, a WAV muxed as AAC) to `out`.
    fn finish(mut self, out: &Path, audio: Option<&Path>) -> Result<()> {
        for w in self.workers.drain(..) {
            w.join().expect("png worker panicked")?;
        }
        ensure_parent(out)?;
        let out_abs = std::path::absolute(out)?;
        let mut cmd = std::process::Command::new("ffmpeg");
        cmd.current_dir(&self.dir).args(["-y", "-loglevel", "error", "-framerate", "60", "-i", "frame_%05d.png"]);
        if let Some(a) = audio {
            cmd.arg("-i").arg(std::path::absolute(a)?).args(["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "192k", "-shortest"]);
        }
        let status = cmd
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"])
            .arg(&out_abs)
            .status()
            .context("running ffmpeg (is it on PATH?)")?;
        std::fs::remove_dir_all(&self.dir)?;
        if !status.success() {
            bail!("ffmpeg failed: {status}");
        }
        println!("wrote {} ({} frames)", out.display(), self.count);
        Ok(())
    }
}

// ------------------------------------------------------------------ window

mod window {
    use super::*;
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::keyboard::{Key, NamedKey};
    use winit::window::{Window, WindowId};

    struct State {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        renderer: Renderer,
        targets: mgrr_render::RenderTargets,
        model: GpuModel,
        camera: OrbitCamera,
        options: RenderOptions,
        dragging: bool,
        last_cursor: Option<(f64, f64)>,
        anim: Option<Animator>,
        /// Animation clock (seconds) and the wall-clock instant it was last advanced.
        anim_time: f32,
        last_tick: std::time::Instant,
        paused: bool,
    }

    pub struct App {
        cli: Cli,
        vfs: Vfs,
        state: Option<State>,
        error: Option<anyhow::Error>,
    }

    impl App {
        fn init(&mut self, el: &ActiveEventLoop) -> Result<State> {
            let attrs = Window::default_attributes()
                .with_title(format!("mgrr-viewer - {}", self.cli.path))
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
            let window = Arc::new(el.create_window(attrs)?);
            let w2 = window.clone();
            let factory =
                move |inst: &wgpu::Instance| -> Result<wgpu::Surface<'static>> { Ok(inst.create_surface(w2.clone())?) };
            let (gpu, surface) = Gpu::new(Some(&factory))?;
            let surface = surface.expect("surface");
            println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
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
                view_formats: vec![],
            };
            surface.configure(&gpu.device, &config);
            let renderer = Renderer::new(&gpu, format, self.cli.msaa);
            let (model, anim) = load_model(&renderer, &self.vfs, &self.cli)?;
            let targets = renderer.create_targets(config.width, config.height);
            let camera =
                camera_for(model.visible_bounds(), &self.cli, config.width as f32 / config.height as f32, self.cli.yaw);
            Ok(State {
                window,
                surface,
                config,
                renderer,
                targets,
                model,
                camera,
                options: options(&self.cli),
                dragging: false,
                last_cursor: None,
                anim,
                anim_time: 0.0,
                last_tick: std::time::Instant::now(),
                paused: false,
            })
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
                    s.targets = s.renderer.create_targets(s.config.width, s.config.height);
                    s.window.request_redraw();
                }
                WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                    s.dragging = state == ElementState::Pressed;
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let p = (position.x, position.y);
                    if let (true, Some(l)) = (s.dragging, s.last_cursor) {
                        s.camera.rotate(-(p.0 - l.0) as f32 * 0.008, (p.1 - l.1) as f32 * 0.008);
                        s.window.request_redraw();
                    }
                    s.last_cursor = Some(p);
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let steps = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                    };
                    s.camera.zoom(steps);
                    s.window.request_redraw();
                }
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                    match event.logical_key.as_ref() {
                        Key::Named(NamedKey::Escape) => el.exit(),
                        Key::Character("1") => s.options.debug = DebugView::Lit,
                        Key::Character("2") => s.options.debug = DebugView::Albedo,
                        Key::Character("3") => s.options.debug = DebugView::Normals,
                        Key::Character("g") | Key::Character("G") => {
                            s.options.flip_normal_green = !s.options.flip_normal_green
                        }
                        Key::Named(NamedKey::Space) => s.paused = !s.paused,
                        Key::Character("r") | Key::Character("R") => s.anim_time = 0.0,
                        _ => {}
                    }
                    s.window.request_redraw();
                }
                WindowEvent::RedrawRequested => {
                    let frame = match s.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                        _ => {
                            s.surface.configure(&s.renderer.device, &s.config);
                            s.window.request_redraw();
                            return;
                        }
                    };
                    let now = std::time::Instant::now();
                    if !s.paused {
                        s.anim_time += (now - s.last_tick).as_secs_f32();
                    }
                    s.last_tick = now;
                    if let Some(a) = s.anim.as_mut() {
                        s.model.set_skin(&s.renderer.queue, a.skin_at(s.anim_time));
                        s.window.request_redraw();
                    }
                    let view = frame.texture.create_view(&Default::default());
                    let mut enc = s.renderer.device.create_command_encoder(&Default::default());
                    s.renderer.render(&mut enc, &view, &s.targets, &s.model, &s.camera, &s.options);
                    s.renderer.queue.submit([enc.finish()]);
                    s.window.pre_present_notify();
                    s.renderer.queue.present(frame);
                }
                _ => {}
            }
        }
    }

    pub fn run(cli: Cli, vfs: Vfs) -> Result<()> {
        let el = EventLoop::new()?;
        let mut app = App { cli, vfs, state: None, error: None };
        el.run_app(&mut app)?;
        match app.error {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    if cli.msaa != 1 && cli.msaa != 4 {
        bail!("--msaa must be 1 or 4");
    }
    let mut cli = cli;
    let vfs = Vfs::open_default()?;
    if cli.music.is_some() && cli.stage.is_none() {
        return sound::audition_music(&cli, &vfs);
    }
    if cli.sound.is_some() && cli.stage.is_none() {
        return sound::audition(&cli, &vfs);
    }
    if cli.effect.is_some() {
        if cli.screenshot.is_none() && cli.record.is_none() {
            bail!("--effect is headless only: add --screenshot and/or --record");
        }
        return fx::preview(&cli, &vfs);
    }
    if cli.stage.is_none() && (cli.title || !cli.ui.is_empty()) {
        return if cli.screenshot.is_some() || cli.record.is_some() { ui::headless(&cli, &vfs) } else { ui::run_window(cli, vfs) };
    }
    if cli.stage.is_some() {
        if cli.anim.is_empty() && cli.path == "pl/pl0100.dat" {
            cli.anim = vec!["pl0010_0000".into()];
            cli.anim_dat.get_or_insert_with(|| "pl/pl0010.dat".into());
        }
        return if cli.screenshot.is_some() || cli.record.is_some() {
            stage::headless(&cli, &vfs)
        } else {
            stage::run_window(cli, vfs)
        };
    }
    if cli.screenshot.is_some() || cli.record.is_some() {
        headless(&cli, &vfs)
    } else {
        window::run(cli, vfs)
    }
}
