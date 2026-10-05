//! Deterministic capture harness: `--screenshot <png>` and `--record <mp4>`.
//!
//! The app runs without a window (no winit; Bevy's schedule runner) and the
//! game camera renders into an offscreen `Rgba8UnormSrgb` image. Time is
//! manual: every `App::update` runs exactly one fixed 60 Hz tick
//! (`TimeUpdateStrategy::FixedTimesteps(1)`), and the audio engine renders
//! the matching 800 samples offline (`audio.rs`). After each state change the
//! simulation is held (`SimGate`) until the renderer has compiled every
//! pipeline it needs (pipelines compile synchronously in captures), so no
//! captured frame misses an object. Each simulated frame is then copied from
//! the GPU (after the camera's whole schedule, UI included), tagged with its
//! index, mapped asynchronously and handed back to the main world, which
//! streams the frames in order into `ffmpeg` (libx264, crf 18, yuv420p as
//! the viewer) and finally muxes the soundtrack as AAC.

use crate::audio::GameAudio;
use crate::camera::{spawn_camera, GameCamera};
use crate::cli::Cli;
use crate::game::{AppState, GameClock, SimGate};
use crate::render::RenderStatus;
use anyhow::{bail, Context as ContextExt, Result};
use bevy::camera::RenderTarget;
use bevy::core_pipeline::schedule::camera_driver;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Buffer, BufferDescriptor, BufferUsages, Extent3d, MapMode, TexelCopyBufferInfo, TexelCopyBufferLayout, TextureFormat, TextureUsages};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderGraphSystems};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use crossbeam_channel::{Receiver, Sender};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Frames rendered after a state change before the gate may open.
const MIN_WARMUP_FRAMES: u32 = 6;
/// Consecutive frames without waiting pipelines needed to open the gate.
const IDLE_FRAMES: u32 = 3;

#[derive(Debug, Clone)]
pub enum CaptureKind {
    /// One frame: the frame showing `tick` of `state`.
    Screenshot { path: PathBuf, state: AppState, tick: u64 },
    /// `frames` consecutive simulated frames (title and stage).
    Record { path: PathBuf, frames: u32 },
}

/// What the render world copies this frame.
#[derive(Resource, Clone, Default)]
pub struct CaptureRequest {
    pub image: Option<AssetId<Image>>,
    pub frame: Option<u32>,
    pub tx: Option<Sender<(u32, Vec<u8>)>>,
    pub width: u32,
    pub height: u32,
}

impl ExtractResource<RenderApp> for CaptureRequest {
    type Source = CaptureRequest;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

struct VideoWriter {
    child: Child,
    frames: Option<Sender<Vec<u8>>>,
    thread: Option<std::thread::JoinHandle<Result<()>>>,
    video: PathBuf,
}

impl VideoWriter {
    fn start(video: &Path, w: u32, h: u32) -> Result<VideoWriter> {
        let mut child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-framerate", "60", "-i", "-"])
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"])
            .arg(video)
            .stdin(Stdio::piped())
            .spawn()
            .context("running ffmpeg (is it on PATH?)")?;
        let mut stdin = child.stdin.take().context("ffmpeg stdin")?;
        let (tx, rx) = crossbeam_channel::bounded::<Vec<u8>>(8);
        let thread = std::thread::spawn(move || -> Result<()> {
            for f in rx {
                stdin.write_all(&f)?;
            }
            Ok(())
        });
        Ok(VideoWriter { child, frames: Some(tx), thread: Some(thread), video: video.to_path_buf() })
    }

    fn push(&self, rgba: Vec<u8>) -> Result<()> {
        self.frames.as_ref().context("writer closed")?.send(rgba).map_err(|_| anyhow::anyhow!("ffmpeg writer stopped"))
    }

    fn finish(mut self) -> Result<PathBuf> {
        drop(self.frames.take());
        if let Some(t) = self.thread.take() {
            t.join().map_err(|_| anyhow::anyhow!("writer thread panicked"))??;
        }
        let status = self.child.wait()?;
        if !status.success() {
            bail!("ffmpeg failed: {status}");
        }
        Ok(self.video.clone())
    }
}

/// The capture in progress.
#[derive(Resource)]
pub struct Capture {
    pub kind: CaptureKind,
    pub image: Handle<Image>,
    pub width: u32,
    pub height: u32,
    rx: Receiver<(u32, Vec<u8>)>,
    tx: Sender<(u32, Vec<u8>)>,
    requested: u32,
    received: BTreeMap<u32, Vec<u8>>,
    written: u32,
    writer: Option<VideoWriter>,
    last_total: u64,
    state: Option<AppState>,
    warm: u32,
    idle: u32,
    open: bool,
    finished_requesting: bool,
    started: std::time::Instant,
    last_progress: std::time::Instant,
}

impl Capture {
    pub fn new(cli: &Cli, image: Handle<Image>) -> Result<Capture> {
        let kind = if let Some(p) = &cli.screenshot {
            let state = if cli.movie.is_some() && !cli.title { AppState::Movie } else if cli.stage.is_none() { AppState::Title } else { AppState::InGame };
            CaptureKind::Screenshot { path: p.clone(), state, tick: (cli.anim_time * GameClock::HZ).round().max(0.0) as u64 }
        } else if let Some(p) = &cli.record {
            CaptureKind::Record { path: p.clone(), frames: (cli.seconds * GameClock::HZ).round().max(1.0) as u32 }
        } else {
            bail!("not a capture run");
        };
        let (tx, rx) = crossbeam_channel::unbounded();
        let now = std::time::Instant::now();
        Ok(Capture {
            kind,
            image,
            width: cli.width,
            height: cli.height,
            rx,
            tx,
            requested: 0,
            received: BTreeMap::new(),
            written: 0,
            writer: None,
            last_total: u64::MAX,
            state: None,
            warm: 0,
            idle: 0,
            open: false,
            finished_requesting: false,
            started: now,
            last_progress: now,
        })
    }
}

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CaptureRequest>()
            .add_plugins(ExtractResourcePlugin::<CaptureRequest>::default())
            .add_systems(Startup, setup_capture.after(spawn_camera))
            .add_systems(PreUpdate, (receive_frames, gate).chain())
            .add_systems(Last, request_frame);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<Readbacks>()
            .add_systems(RenderGraph, copy_frame.in_set(RenderGraphSystems::Render).after(camera_driver))
            .add_systems(Render, map_frames.in_set(RenderSystems::Cleanup));
    }
}

/// The offscreen target the game camera renders into.
fn setup_capture(mut commands: Commands, cli: Res<Cli>, mut images: ResMut<Assets<Image>>, cams: Query<Entity, With<GameCamera>>) {
    let mut img = Image::new_target_texture(cli.width, cli.height, TextureFormat::Rgba8UnormSrgb, None);
    img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let handle = images.add(img);
    for e in &cams {
        commands.entity(e).insert(RenderTarget::Image(handle.clone().into()));
    }
    match Capture::new(&cli, handle) {
        Ok(c) => {
            info!("capture: {:?} at {}x{}", c.kind, c.width, c.height);
            commands.insert_resource(c);
        }
        Err(e) => error!("capture: {e:#}"),
    }
}

/// Holds the simulation until the renderer is warm after each state change.
fn gate(state: Res<State<AppState>>, status: Res<RenderStatus>, mut cap: ResMut<Capture>, mut sim: ResMut<SimGate>) {
    let s = *state.get();
    if cap.state != Some(s) {
        cap.state = Some(s);
        cap.warm = 0;
        cap.idle = 0;
        cap.open = false;
    }
    if !matches!(s, AppState::Title | AppState::InGame | AppState::Movie) || cap.finished_requesting {
        sim.open = false;
        return;
    }
    if !cap.open {
        cap.warm += 1;
        cap.idle = if status.waiting() == 0 { cap.idle + 1 } else { 0 };
        if cap.warm >= MIN_WARMUP_FRAMES && cap.idle >= IDLE_FRAMES {
            cap.open = true;
            info!("capture: {s:?} ready after {} frames", cap.warm);
        }
    }
    sim.open = cap.open;
}

/// Asks the render world to copy this frame when a tick ran.
fn request_frame(state: Res<State<AppState>>, clock: Res<GameClock>, mut cap: ResMut<Capture>, mut req: ResMut<CaptureRequest>) {
    req.frame = None;
    req.image = Some(cap.image.id());
    req.tx = Some(cap.tx.clone());
    req.width = cap.width;
    req.height = cap.height;
    let ticked = clock.total != cap.last_total && cap.last_total != u64::MAX;
    cap.last_total = clock.total;
    if !ticked || cap.finished_requesting {
        return;
    }
    // The tick that just ran (the clock already advanced past it).
    let shown = clock.tick.saturating_sub(1);
    match cap.kind.clone() {
        CaptureKind::Screenshot { state: want, tick, .. } => {
            if *state.get() == want && shown == tick {
                req.frame = Some(0);
                cap.requested = 1;
                cap.finished_requesting = true;
            }
        }
        CaptureKind::Record { frames, .. } => {
            if matches!(state.get(), AppState::Title | AppState::InGame | AppState::Movie) && cap.requested < frames {
                req.frame = Some(cap.requested);
                cap.requested += 1;
                if cap.requested == frames {
                    cap.finished_requesting = true;
                }
            }
        }
    }
}

/// Collects copied frames, streams them in order, finishes the capture.
fn receive_frames(mut cap: ResMut<Capture>, audio: Option<Res<GameAudio>>, mut exit: MessageWriter<AppExit>) {
    let cap = &mut *cap;
    while let Ok((i, data)) = cap.rx.try_recv() {
        cap.received.insert(i, data);
    }
    let result = (|| -> Result<bool> {
        match cap.kind.clone() {
            CaptureKind::Screenshot { path, .. } => {
                if let Some(rgba) = cap.received.remove(&0) {
                    save_png(&path, cap.width, cap.height, &rgba)?;
                    info!("wrote {} ({:.1} s)", path.display(), cap.started.elapsed().as_secs_f32());
                    return Ok(true);
                }
            }
            CaptureKind::Record { path, frames } => {
                while let Some(rgba) = cap.received.remove(&cap.written) {
                    if cap.writer.is_none() {
                        cap.writer = Some(VideoWriter::start(&with_suffix(&path, ".video.mp4"), cap.width, cap.height)?);
                    }
                    cap.writer.as_ref().unwrap().push(rgba)?;
                    cap.written += 1;
                    if cap.written.is_multiple_of(60) {
                        info!("capture: frame {}/{frames} ({:.0} s)", cap.written, cap.started.elapsed().as_secs_f32());
                    }
                }
                if cap.written == frames {
                    let video = cap.writer.take().context("no frames")?.finish()?;
                    finish_recording(&path, &video, frames, audio.as_deref())?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    })();
    match result {
        Ok(true) => {
            exit.write(AppExit::Success);
        }
        Ok(false) => {
            if cap.received.is_empty() && cap.last_progress.elapsed().as_secs() > 300 && cap.finished_requesting {
                error!("capture: frames stopped arriving");
                exit.write(AppExit::error());
            }
        }
        Err(e) => {
            error!("capture failed: {e:#}");
            exit.write(AppExit::error());
        }
    }
    if !cap.received.is_empty() || cap.written > 0 {
        cap.last_progress = std::time::Instant::now();
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Muxes the soundtrack (rendered in lockstep: 800 samples per frame) into
/// the video, as the viewer does (`-c:a aac -b:a 192k`).
fn finish_recording(out: &Path, video: &Path, frames: u32, audio: Option<&GameAudio>) -> Result<()> {
    let track = audio.and_then(|a| a.track.as_ref());
    match track {
        Some(track) if !track.is_empty() => {
            let want = frames as usize * mgrr_audio::FRAMES_PER_TICK * 2;
            let mut t = track.clone();
            t.resize(want, 0.0);
            let wav = with_suffix(out, ".audio.wav");
            mgrr_audio::wav::write_wav(&wav, mgrr_audio::OUTPUT_RATE, 2, &t)?;
            let rms = (t.iter().map(|s| s * s).sum::<f32>() / t.len().max(1) as f32).sqrt();
            let peak = t.iter().fold(0.0f32, |a, s| a.max(s.abs()));
            info!("soundtrack: {:.1} s, rms {rms:.4}, peak {peak:.3}", t.len() as f32 / 2.0 / mgrr_audio::OUTPUT_RATE as f32);
            let status = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-i"])
                .arg(video)
                .arg("-i")
                .arg(&wav)
                .args(["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest"])
                .arg(out)
                .status()
                .context("running ffmpeg")?;
            // MGRR_KEEP_WAV=1 keeps the soundtrack next to the mp4 (null tests).
            if std::env::var_os("MGRR_KEEP_WAV").is_none() {
                let _ = std::fs::remove_file(&wav);
            }
            let _ = std::fs::remove_file(video);
            if !status.success() {
                bail!("ffmpeg mux failed: {status}");
            }
        }
        _ => {
            if out.exists() {
                std::fs::remove_file(out)?;
            }
            std::fs::rename(video, out)?;
        }
    }
    info!("wrote {} ({frames} frames)", out.display());
    Ok(())
}

fn save_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    // The frame is shown opaque; the alpha channel holds whatever the game's
    // shaders write there (masks for later passes), so drop it.
    let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    PngEncoder::new_with_quality(file, CompressionType::Default, FilterType::Adaptive).write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)?;
    Ok(())
}

// ------------------------------------------------------------ render world

/// Readback buffers: free pool and copies waiting to be mapped.
#[derive(Resource, Default)]
struct Readbacks {
    free: Arc<Mutex<Vec<Buffer>>>,
    copied: Vec<(u32, Buffer)>,
}

fn padded_row(w: u32) -> u32 {
    (w * 4).div_ceil(256) * 256
}

/// After every camera rendered: copy the capture image into a buffer.
fn copy_frame(req: Option<Res<CaptureRequest>>, images: Res<RenderAssets<GpuImage>>, device: Res<RenderDevice>, mut rb: ResMut<Readbacks>, mut ctx: RenderContext) {
    let Some(req) = req else { return };
    let (Some(frame), Some(image)) = (req.frame, req.image) else { return };
    let Some(gpu) = images.get(image) else {
        warn!("capture image not ready for frame {frame}");
        return;
    };
    let (w, h) = (req.width, req.height);
    let row = padded_row(w);
    let size = row as u64 * h as u64;
    let buffer = {
        let mut free = rb.free.lock().unwrap();
        match free.iter().position(|b| b.size() == size) {
            Some(i) => free.swap_remove(i),
            None => device.create_buffer(&BufferDescriptor { label: Some("mgrr capture"), size, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false }),
        }
    };
    ctx.command_encoder().copy_texture_to_buffer(
        gpu.texture.as_image_copy(),
        TexelCopyBufferInfo { buffer: &buffer, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    rb.copied.push((frame, buffer));
}

/// After submission: map the copies; the callback sends the tight RGBA rows.
fn map_frames(req: Option<Res<CaptureRequest>>, device: Res<RenderDevice>, mut rb: ResMut<Readbacks>) {
    let Some(req) = req else { return };
    let Some(tx) = req.tx.clone() else { return };
    let (w, h) = (req.width, req.height);
    let pool = rb.free.clone();
    for (frame, buffer) in rb.copied.drain(..) {
        let free = pool.clone();
        let b2 = buffer.clone();
        let tx = tx.clone();
        buffer.slice(..).map_async(MapMode::Read, move |r| {
            if r.is_err() {
                return;
            }
            let row = padded_row(w) as usize;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            {
                let Ok(data) = b2.slice(..).get_mapped_range() else { return };
                for y in 0..h as usize {
                    out.extend_from_slice(&data[y * row..y * row + w as usize * 4]);
                }
            }
            b2.unmap();
            let _ = tx.send((frame, out));
            free.lock().unwrap().push(b2);
        });
    }
    let _ = device.wgpu_device().poll(bevy::render::render_resource::PollType::Poll);
}
