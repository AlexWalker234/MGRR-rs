//! MGR:R model viewer and progress-capture harness.
//!
//! Interactive: `mgrr-viewer [vfs path]` (left drag rotates, wheel zooms,
//! 1/2/3 = lit/albedo/normals, G flips normal-map green, Esc quits).
//! Headless: `--screenshot out.png` renders one 1920x1080 frame offscreen;
//! `--record out.mp4 --seconds N` renders a 60 fps turntable to PNG frames
//! under `re/` and encodes them with ffmpeg. Captures are game content: keep
//! them in `progress/` or `re/` (both git-ignored).

use anyhow::{bail, Context, Result};
use clap::{Parser, ValueEnum};
use glam::Vec3;
use mgrr_render::material::PipelineKind;
use mgrr_render::{capture_frame, DebugView, Gpu, GpuModel, OrbitCamera, RenderOptions, Renderer, CAPTURE_FORMAT};
use mgrr_vfs::object::ObjectFiles;
use mgrr_vfs::Vfs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    }
}

fn load_model(renderer: &Renderer, vfs: &Vfs, cli: &Cli) -> Result<GpuModel> {
    let files = ObjectFiles::load(vfs, &cli.path).with_context(|| format!("loading {}", cli.path))?;
    let (wmb, tex) = files.model()?;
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
    Ok(model)
}

fn camera_for(model: &GpuModel, cli: &Cli, aspect: f32, yaw_deg: f32) -> OrbitCamera {
    let (lo, hi) = model.visible_bounds().unwrap_or((Vec3::splat(-1.0), Vec3::splat(1.0)));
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
    let model = load_model(&renderer, vfs, cli)?;
    let targets = renderer.create_targets(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let opts = options(cli);

    if let Some(out) = &cli.screenshot {
        let cam = camera_for(&model, cli, aspect, cli.yaw);
        let rgba = capture_frame(&renderer, &targets, &model, &cam, &opts)?;
        ensure_parent(out)?;
        save_png(out, cli.width, cli.height, rgba, false)?;
        println!("wrote {}", out.display());
    }

    if let Some(out) = &cli.record {
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        // One distance for the whole turntable so the model doesn't pump in and out.
        let distance = (0..72).map(|k| camera_for(&model, cli, aspect, cli.yaw + k as f32 * 5.0).distance).fold(0.0, f32::max);
        let dir = PathBuf::from("re").join("tmp").join(format!("record_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let mut workers: std::collections::VecDeque<std::thread::JoinHandle<Result<()>>> = Default::default();
        for i in 0..frames {
            // One full revolution, starting at the screenshot's yaw.
            let yaw = cli.yaw + 360.0 * i as f32 / frames as f32;
            let mut cam = camera_for(&model, cli, aspect, yaw);
            cam.distance = distance;
            let rgba = capture_frame(&renderer, &targets, &model, &cam, &opts)?;
            let path = dir.join(format!("frame_{i:05}.png"));
            let (w, h) = (cli.width, cli.height);
            if workers.len() >= 8 {
                workers.pop_front().unwrap().join().expect("png worker panicked")?;
            }
            workers.push_back(std::thread::spawn(move || save_png(&path, w, h, rgba, true)));
            if i % 60 == 0 {
                println!("frame {i}/{frames}");
            }
        }
        for w in workers {
            w.join().expect("png worker panicked")?;
        }
        ensure_parent(out)?;
        let out_abs = std::path::absolute(out)?;
        let status = std::process::Command::new("ffmpeg")
            .current_dir(&dir)
            .args(["-y", "-loglevel", "error", "-framerate", "60", "-i", "frame_%05d.png"])
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"])
            .arg(&out_abs)
            .status()
            .context("running ffmpeg (is it on PATH?)")?;
        std::fs::remove_dir_all(&dir)?;
        if !status.success() {
            bail!("ffmpeg failed: {status}");
        }
        println!("wrote {} ({frames} frames)", out.display());
    }
    Ok(())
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
            let model = load_model(&renderer, &self.vfs, &self.cli)?;
            let targets = renderer.create_targets(config.width, config.height);
            let camera = camera_for(&model, &self.cli, config.width as f32 / config.height as f32, self.cli.yaw);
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
    let vfs = Vfs::open_default()?;
    if cli.screenshot.is_some() || cli.record.is_some() {
        headless(&cli, &vfs)
    } else {
        window::run(cli, vfs)
    }
}
