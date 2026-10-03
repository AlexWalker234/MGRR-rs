//! `--stage <id>`: a stage/phase with Raiden at the player start.
//!
//! Window: fly camera (WASD move, Q/E down/up, Shift = fast, wheel = speed,
//! left or right drag = look), 1/2/3 lit/albedo/normals, Space pauses the
//! animation, Esc quits. Headless: `--screenshot` (camera from `--camera` or
//! the path's first key) and `--record` (scripted `--camera-path`).

use super::*;
use glam::Quat;
use mgrr_render::{capture_scene, FlyCamera, Instance, Lighting, ViewParams};
use mgrr_stage::gpu::GpuStage;
use mgrr_stage::{PlayerStart, Stage};

struct Scene {
    gpu: GpuStage,
    lighting: Lighting,
    start: PlayerStart,
    player: Option<(GpuModel, Option<Animator>)>,
}

impl Scene {
    fn load(renderer: &Renderer, vfs: &Vfs, cli: &Cli) -> Result<Scene> {
        let id = cli.stage.as_deref().unwrap();
        let t0 = std::time::Instant::now();
        let desc = mgrr_stage::resolve(vfs, id)?;
        println!(
            "stage {id}: folder {} common {:?} rooms {:?} sub-phase {:?} player {:?}",
            desc.stage_dir, desc.common_room, desc.rooms, desc.subphase, desc.player
        );
        let stage = Stage::load(vfs, desc)?;
        let s = &stage.stats;
        println!(
            "loaded {} rooms: {} map pieces, {} object instances ({} models), objects missing {:?}, without model {:?}",
            s.rooms,
            s.map_pieces,
            s.object_instances,
            stage.models.len(),
            s.objects_missing,
            s.objects_without_model
        );
        let gpu = GpuStage::upload(renderer, &stage)?;
        println!(
            "uploaded {} models, {} instances, {} triangles, {} textures; albedo slots resolved {}/{} ({:.1} s)",
            gpu.models.len(),
            gpu.instances.len(),
            gpu.triangle_count(),
            gpu.textures,
            gpu.albedo_resolved.0,
            gpu.albedo_resolved.1,
            t0.elapsed().as_secs_f32()
        );
        let lighting = match &stage.lighting {
            Some(l) => {
                println!(
                    "lighting (gad Work 0): key angles {:?} colour {:.2} ambient {:.2} fog {:.2} {:.0}..{:.0} m",
                    l.key_angles, l.key_color, l.ambient, l.fog_color, l.fog_near, l.fog_far
                );
                l.to_render()
            }
            None => {
                println!("no .gad lighting found; using the viewer rig");
                Lighting::camera_rig(&ViewParams::new(Vec3::new(0.0, 5.0, 10.0), Vec3::ZERO, 1.0, 1.0, 0.1))
            }
        };
        let start = stage.desc.player.unwrap_or_else(|| {
            let (lo, hi) = stage.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
            PlayerStart { position: (lo + hi) * 0.5, yaw_degrees: 0.0 }
        });
        let player = if cli.no_player {
            None
        } else {
            let files = ObjectFiles::load(vfs, &cli.path).with_context(|| format!("loading {}", cli.path))?;
            let (wmb, tex) = files.model()?;
            let anim = Animator::load(vfs, cli, &wmb)?;
            Some((GpuModel::upload(renderer, &wmb, &tex), anim))
        };
        Ok(Scene { gpu, lighting, start, player })
    }

    /// Poses Raiden at animation time `t`.
    fn animate(&mut self, queue: &wgpu::Queue, t: f32) {
        if let Some((model, Some(a))) = self.player.as_mut() {
            model.set_skin(queue, a.skin_at(t));
        }
    }

    fn instances(&self) -> Vec<Instance<'_>> {
        let mut v = self.gpu.render_instances();
        if let Some((model, _)) = &self.player {
            v.push(Instance { model, transform: self.start.transform(), cull: false });
        }
        v
    }

    /// Player-relative frame → world: +Z = the player's facing.
    fn to_world(&self, local: Vec3) -> Vec3 {
        self.start.position + Quat::from_rotation_y(self.start.yaw_degrees.to_radians()) * local
    }
}

/// One key of a camera path (player-relative coordinates).
#[derive(Debug, Clone, Copy)]
struct Key {
    t: f32,
    eye: Vec3,
    target: Vec3,
}

/// Default fly-through: front 3/4 close-up of Raiden, swing around behind
/// him, rise over his shoulder and fly out along his facing, then pull up
/// and back for an overview looking at him (tuned on pa10, R-00's start).
const DEFAULT_PATH: &str = "0:2.2,1.5,3.2:0,1.1,0; \
    3:-2.8,1.9,2.4:0,1.1,0; \
    5.5:-2.5,2.6,-3.5:0,1.3,4; \
    8:1,6,-2:0,2,25; \
    11:10,20,24:0,0,42; \
    15:4,8,11:0,1,0";

fn parse_path(spec: &str) -> Result<Vec<Key>> {
    let mut keys = Vec::new();
    for part in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let f: Vec<&str> = part.split(':').collect();
        let v3 = |s: &str| -> Result<Vec3> {
            let n: Vec<f32> = s.split(',').map(|x| x.trim().parse::<f32>()).collect::<std::result::Result<_, _>>()?;
            if n.len() != 3 {
                bail!("expected x,y,z in {s:?}");
            }
            Ok(Vec3::new(n[0], n[1], n[2]))
        };
        if f.len() != 3 {
            bail!("camera path key must be t:eye:target, got {part:?}");
        }
        keys.push(Key { t: f[0].trim().parse()?, eye: v3(f[1])?, target: v3(f[2])? });
    }
    if keys.is_empty() {
        bail!("empty camera path");
    }
    keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(keys)
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, s: f32) -> Vec3 {
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * ((2.0 * p1) + (p2 - p0) * s + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * s3)
}

/// (eye, target) on the path at time `t` (clamped to the key range).
fn sample_path(keys: &[Key], t: f32) -> (Vec3, Vec3) {
    let n = keys.len();
    if n == 1 || t <= keys[0].t {
        return (keys[0].eye, keys[0].target);
    }
    if t >= keys[n - 1].t {
        return (keys[n - 1].eye, keys[n - 1].target);
    }
    let i = keys.windows(2).position(|w| t >= w[0].t && t < w[1].t).unwrap_or(n - 2);
    let s = (t - keys[i].t) / (keys[i + 1].t - keys[i].t).max(1e-6);
    // Smooth start/stop of each segment keeps the speed changes gentle.
    let s = s * s * (3.0 - 2.0 * s);
    let k = |j: isize| keys[(i as isize + j).clamp(0, n as isize - 1) as usize];
    (
        catmull(k(-1).eye, k(0).eye, k(1).eye, k(2).eye, s),
        catmull(k(-1).target, k(0).target, k(1).target, k(2).target, s),
    )
}

fn view_for(scene: &Scene, keys: &[Key], t: f32, aspect: f32) -> ViewParams {
    let (e, tg) = sample_path(keys, t);
    ViewParams::new(scene.to_world(e), scene.to_world(tg), 50f32.to_radians(), aspect, 0.1)
}

pub fn headless(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let (gpu, _) = Gpu::new(None)?;
    println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
    let renderer = Renderer::new(&gpu, CAPTURE_FORMAT, cli.msaa);
    let mut scene = Scene::load(&renderer, vfs, cli)?;
    let targets = renderer.create_targets(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let opts = options(cli);
    let keys = parse_path(cli.camera_path.as_deref().unwrap_or(DEFAULT_PATH))?;

    if let Some(out) = &cli.screenshot {
        let view = if cli.camera.len() == 6 {
            let c = &cli.camera;
            ViewParams::new(Vec3::new(c[0], c[1], c[2]), Vec3::new(c[3], c[4], c[5]), 50f32.to_radians(), aspect, 0.1)
        } else {
            view_for(&scene, &keys, 0.0, aspect)
        };
        scene.animate(&renderer.queue, cli.anim_time);
        let t = std::time::Instant::now();
        let rgba = capture_scene(&renderer, &targets, &view, &scene.lighting, &scene.instances(), &opts)?;
        let st = renderer.last_stats();
        println!(
            "eye {:.1} -> {} instances ({} culled), {} draws ({} culled) in {:.0} ms",
            view.eye,
            st.instances,
            st.instances_culled,
            st.draws,
            st.draws_culled,
            t.elapsed().as_secs_f32() * 1000.0
        );
        ensure_parent(out)?;
        save_png(out, cli.width, cli.height, rgba, false)?;
        println!("wrote {}", out.display());
    }

    if let Some(out) = &cli.record {
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        let mut sink = FrameSink::new()?;
        for i in 0..frames {
            let t = i as f32 / 60.0;
            scene.animate(&renderer.queue, t);
            let view = view_for(&scene, &keys, t, aspect);
            let rgba = capture_scene(&renderer, &targets, &view, &scene.lighting, &scene.instances(), &opts)?;
            sink.push(cli.width, cli.height, rgba)?;
            if i % 60 == 0 {
                let st = renderer.last_stats();
                println!("frame {i}/{frames}: {} draws, {} culled", st.draws, st.draws_culled);
            }
        }
        sink.finish(out)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ window

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    targets: mgrr_render::RenderTargets,
    scene: Scene,
    camera: FlyCamera,
    options: RenderOptions,
    looking: bool,
    held: std::collections::HashSet<KeyCode>,
    speed: f32,
    anim_time: f32,
    paused: bool,
    last_tick: std::time::Instant,
    last_title: std::time::Instant,
}

struct App {
    cli: Cli,
    vfs: Vfs,
    state: Option<State>,
    error: Option<anyhow::Error>,
}

impl App {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<State> {
        let attrs = Window::default_attributes()
            .with_title(format!("mgrr-viewer - stage {}", self.cli.stage.as_deref().unwrap_or("")))
            .with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
        let window = Arc::new(el.create_window(attrs)?);
        let w2 = window.clone();
        let factory = move |inst: &wgpu::Instance| -> Result<wgpu::Surface<'static>> { Ok(inst.create_surface(w2.clone())?) };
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
        let scene = Scene::load(&renderer, &self.vfs, &self.cli)?;
        let keys = parse_path(self.cli.camera_path.as_deref().unwrap_or(DEFAULT_PATH))?;
        let (e, t) = sample_path(&keys, 0.0);
        let camera = FlyCamera::looking_at(scene.to_world(e), scene.to_world(t));
        let targets = renderer.create_targets(config.width, config.height);
        println!("fly camera: WASD move, Q/E down/up, Shift fast, wheel speed, drag to look, 1/2/3 views, Space pause");
        Ok(State {
            window,
            surface,
            config,
            renderer,
            targets,
            scene,
            camera,
            options: options(&self.cli),
            looking: false,
            held: Default::default(),
            speed: 8.0,
            anim_time: 0.0,
            paused: false,
            last_tick: std::time::Instant::now(),
            last_title: std::time::Instant::now(),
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

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        let Some(s) = self.state.as_mut() else { return };
        if let DeviceEvent::MouseMotion { delta } = event {
            if s.looking {
                s.camera.rotate(-delta.0 as f32 * 0.003, -delta.1 as f32 * 0.003);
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
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left | MouseButton::Right, .. } => {
                s.looking = state == ElementState::Pressed;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                s.speed = (s.speed * 1.25f32.powf(steps)).clamp(0.5, 500.0);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                if event.state == ElementState::Pressed {
                    s.held.insert(code);
                    match code {
                        KeyCode::Escape => el.exit(),
                        KeyCode::Digit1 => s.options.debug = DebugView::Lit,
                        KeyCode::Digit2 => s.options.debug = DebugView::Albedo,
                        KeyCode::Digit3 => s.options.debug = DebugView::Normals,
                        KeyCode::Space => s.paused = !s.paused,
                        KeyCode::KeyP => println!(
                            "camera eye {:.2} yaw {:.1} pitch {:.1}",
                            s.camera.position,
                            s.camera.yaw.to_degrees(),
                            s.camera.pitch.to_degrees()
                        ),
                        _ => {}
                    }
                } else {
                    s.held.remove(&code);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = std::time::Instant::now();
                let dt = (now - s.last_tick).as_secs_f32().min(0.1);
                s.last_tick = now;
                let h = |k| s.held.contains(&k);
                let mut mv = Vec3::ZERO;
                if h(KeyCode::KeyW) {
                    mv += s.camera.forward();
                }
                if h(KeyCode::KeyS) {
                    mv -= s.camera.forward();
                }
                if h(KeyCode::KeyD) {
                    mv += s.camera.right();
                }
                if h(KeyCode::KeyA) {
                    mv -= s.camera.right();
                }
                if h(KeyCode::KeyE) {
                    mv += Vec3::Y;
                }
                if h(KeyCode::KeyQ) {
                    mv -= Vec3::Y;
                }
                let fast = if h(KeyCode::ShiftLeft) || h(KeyCode::ShiftRight) { 4.0 } else { 1.0 };
                s.camera.position += mv.normalize_or_zero() * s.speed * fast * dt;
                if !s.paused {
                    s.anim_time += dt;
                }
                s.scene.animate(&s.renderer.queue, s.anim_time);

                let frame = match s.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    _ => {
                        s.surface.configure(&s.renderer.device, &s.config);
                        s.window.request_redraw();
                        return;
                    }
                };
                let aspect = s.config.width as f32 / s.config.height as f32;
                let view = s.camera.view_params(aspect);
                let out = frame.texture.create_view(&Default::default());
                let mut enc = s.renderer.device.create_command_encoder(&Default::default());
                let inst = s.scene.instances();
                s.renderer.render_scene(&mut enc, &out, &s.targets, &view, &s.scene.lighting, &inst, &s.options);
                s.renderer.queue.submit([enc.finish()]);
                s.window.pre_present_notify();
                s.renderer.queue.present(frame);
                if (now - s.last_title).as_secs_f32() > 0.5 {
                    let st = s.renderer.last_stats();
                    s.window.set_title(&format!(
                        "mgrr-viewer - stage {} - {} draws ({} culled) - speed {:.1} m/s - {:.0} fps",
                        self.cli.stage.as_deref().unwrap_or(""),
                        st.draws,
                        st.draws_culled,
                        s.speed,
                        1.0 / dt.max(1e-4)
                    ));
                    s.last_title = now;
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_path_parses_and_interpolates() {
        let keys = parse_path(DEFAULT_PATH).unwrap();
        assert!(keys.len() >= 4);
        let (e0, _) = sample_path(&keys, 0.0);
        assert!(e0.distance(keys[0].eye) < 1e-5);
        let (e1, _) = sample_path(&keys, keys[1].t);
        assert!(e1.distance(keys[1].eye) < 1e-4);
        let (e_end, _) = sample_path(&keys, 100.0);
        assert!(e_end.distance(keys.last().unwrap().eye) < 1e-5);
    }
}
