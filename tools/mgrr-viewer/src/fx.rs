//! Effects in the viewer: stage ambient effects, scheduled effects
//! (`--fx`), the standalone preview (`--effect`) and the sword trail.
//! The simulation advances in fixed 1/60 s steps up to the scene time, so
//! headless frames are deterministic.

use super::*;
use mgrr_fx::trail::TrailStyle;
use mgrr_fx::{EffectInstance, EffectLibrary, PackId, Ribbon, Sprite, Trail};
use mgrr_render::fx::{FxDrawList, FxPass};
use mgrr_render::ViewParams;

/// An effect that (re)starts at a time.
pub struct Scheduled {
    pub pack: PackId,
    pub id: u32,
    pub transform: Mat4,
    /// Restart period in seconds (0 = once).
    pub every: f32,
    pub next: f32,
}

pub struct FxRuntime {
    pub lib: EffectLibrary,
    pub pass: FxPass,
    pub live: Vec<EffectInstance>,
    pub scheduled: Vec<Scheduled>,
    /// (trail, style) driven by the caller each step.
    pub trail: Option<(Trail, TrailStyle)>,
    pub list: FxDrawList,
    sprites: Vec<Sprite>,
    ribbons: Vec<Ribbon>,
    /// Steps simulated.
    pub frame: u64,
    seed: u32,
    /// The camera the simulation sees (billboards, fades).
    pub view: Option<mgrr_fx::ViewInfo>,
}

impl FxRuntime {
    pub fn new(renderer: &Renderer, lib: EffectLibrary) -> FxRuntime {
        FxRuntime {
            lib,
            pass: FxPass::new(renderer),
            live: Vec::new(),
            scheduled: Vec::new(),
            trail: None,
            list: FxDrawList::default(),
            sprites: Vec::new(),
            ribbons: Vec::new(),
            frame: 0,
            seed: 1,
            view: None,
        }
    }

    /// Starts an effect now; returns false when it has nothing to simulate.
    pub fn spawn(&mut self, pack: PackId, id: u32, transform: Mat4) -> bool {
        self.seed = self.seed.wrapping_add(0x9E37);
        match EffectInstance::new(&self.lib, pack, id, transform, self.seed) {
            Some(fx) if !fx.is_empty() => {
                self.live.push(fx);
                true
            }
            _ => false,
        }
    }

    pub fn schedule(&mut self, pack: PackId, id: u32, transform: Mat4, start: f32, every: f32) {
        self.scheduled.push(Scheduled { pack, id, transform, every, next: start });
    }

    /// Current simulation time (seconds).
    pub fn time(&self) -> f32 {
        self.frame as f32 / mgrr_fx::STEP_HZ
    }

    /// One 1/60 s step. `trail_points` = this step's (base, tip, active).
    pub fn step(&mut self, trail_points: Option<(Vec3, Vec3, bool)>) {
        let t = self.time();
        let mut due = Vec::new();
        for s in &mut self.scheduled {
            if s.next <= t {
                due.push((s.pack, s.id, s.transform));
                s.next = if s.every > 0.0 { s.next + s.every } else { f32::INFINITY };
            }
        }
        for (p, id, m) in due {
            self.spawn(p, id, m);
        }
        for fx in &mut self.live {
            fx.step(&self.lib, 1.0, self.view.as_ref());
        }
        self.live.retain(|fx| !fx.finished());
        if let (Some((trail, _)), Some((b, tip, active))) = (self.trail.as_mut(), trail_points) {
            trail.step(b, tip, active);
        }
        self.frame += 1;
    }

    /// Steps until the simulation reaches time `t` (never backwards).
    pub fn advance_to(&mut self, t: f32, mut trail_points: impl FnMut(f32) -> Option<(Vec3, Vec3, bool)>) {
        while self.time() + 0.5 / mgrr_fx::STEP_HZ < t {
            let p = trail_points(self.time());
            self.step(p);
        }
    }

    /// Builds the draw list for this view and uploads it.
    pub fn prepare(&mut self, renderer: &Renderer, targets: &mgrr_render::RenderTargets, view: &ViewParams, lighting: &Lighting) {
        self.sprites.clear();
        self.ribbons.clear();
        for fx in &self.live {
            fx.sprites(&self.lib, &mut self.sprites);
            fx.ribbons(&self.lib, view.eye, &mut self.ribbons);
        }
        if let Some((trail, style)) = &self.trail {
            trail.ribbons(style, &mut self.ribbons);
        }
        mgrr_fx::gpu::build_draw_list(&self.lib, renderer, &mut self.pass, view, &self.sprites, &self.ribbons, &mut self.list);
        self.pass.prepare(renderer, targets, view, lighting, &self.list);
    }

    pub fn particle_count(&self) -> usize {
        self.live.iter().map(|f| f.particle_count()).sum()
    }
}

/// Attack windows (seconds) of a motion from its `<motion>_0_seq.bxm`
/// `AttackTrack` entries on the sword (`PartsNo` 0x700 = 1792).
pub fn attack_windows(dat: &Dat, motion: &str) -> Vec<(f32, f32)> {
    let Some(bytes) = dat.get(&format!("{motion}_0_seq.bxm")) else { return Vec::new() };
    let Ok(bxm) = mgrr_formats::bxm::Bxm::parse(bytes) else { return Vec::new() };
    let Some(track) = bxm.root.find("AttackTrack") else { return Vec::new() };
    let mut out: Vec<(f32, f32)> = track
        .children_named("Seq")
        .filter(|s| s.attr("PartsNo") == Some("1792"))
        .filter_map(|s| Some((s.attr("StartTime")?.parse().ok()?, s.attr("EndTime")?.parse().ok()?)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.dedup();
    out
}

/// Parses `--fx` specs: `<pack>:<id>@x,y,z[@start[@every[@scale]]]`.
pub fn parse_fx_spec(spec: &str) -> Result<(String, Vec3, f32, f32, f32)> {
    let mut parts = spec.split('@');
    let name = parts.next().unwrap_or_default().to_string();
    let pos = match parts.next() {
        Some(p) => {
            let v: Vec<f32> = p.split(',').map(|x| x.trim().parse::<f32>()).collect::<std::result::Result<_, _>>()?;
            if v.len() != 3 {
                bail!("--fx position must be x,y,z in {spec}");
            }
            Vec3::new(v[0], v[1], v[2])
        }
        None => Vec3::ZERO,
    };
    let start = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(0.0);
    let every = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(0.0);
    let scale = parts.next().map(str::parse::<f32>).transpose()?.unwrap_or(1.0);
    Ok((name, pos, start, every, scale))
}

// ------------------------------------------------------------- --effect

/// `--effect <pack>:<id>`: the effect alone at the origin, restarted every
/// `--effect-every` seconds; orbit camera.
pub fn preview(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let spec = cli.effect.as_deref().unwrap();
    let (gpu, _) = Gpu::new(None)?;
    println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
    let renderer = Renderer::new(&gpu, CAPTURE_FORMAT, cli.msaa);
    let mut lib = EffectLibrary::load_core(vfs)?;
    let (pack, id) = lib.resolve(vfs, spec)?;
    describe(&lib, pack, id);
    let mut rt = FxRuntime::new(&renderer, lib);
    rt.schedule(pack, id, Mat4::IDENTITY, 0.0, cli.effect_every);
    let targets = renderer.create_targets(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let opts = options(cli);
    let r = cli.zoom * 6.0;
    let cam_at = |yaw: f32| {
        let (y, p) = (yaw.to_radians(), cli.pitch.to_radians());
        let target = Vec3::new(0.0, 1.0, 0.0);
        let eye = target + Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) * r;
        ViewParams::new(eye, target, 50f32.to_radians(), aspect, 0.05)
    };
    let frame = |rt: &mut FxRuntime, t: f32, yaw: f32| -> Result<Vec<u8>> {
        let view = cam_at(yaw);
        rt.view = Some(view_info(&view));
        rt.advance_to(t, |_| None);
        let mut lighting = Lighting::camera_rig(&view);
        lighting.bg_top = Vec3::splat(0.02);
        lighting.bg_bottom = Vec3::splat(0.005);
        rt.prepare(&renderer, &targets, &view, &lighting);
        capture_scene_fx(&renderer, &targets, &view, &lighting, &[], &opts, Some((&rt.pass, &rt.list)))
    };
    if let Some(out) = &cli.screenshot {
        let rgba = frame(&mut rt, cli.anim_time, cli.yaw)?;
        println!("t={:.2}s: {} live effects, {} particles", rt.time(), rt.live.len(), rt.particle_count());
        ensure_parent(out)?;
        save_png(out, cli.width, cli.height, rgba, false)?;
        println!("wrote {}", out.display());
    }
    if let Some(out) = &cli.record {
        let mut rt = FxRuntime::new(&renderer, rt.lib.clone());
        rt.schedule(pack, id, Mat4::IDENTITY, 0.0, cli.effect_every);
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        let orbit = cli.orbit.unwrap_or(60.0);
        let mut sink = FrameSink::new()?;
        for i in 0..frames {
            let t = i as f32 / 60.0;
            let rgba = frame(&mut rt, t, cli.yaw + orbit * i as f32 / frames as f32)?;
            sink.push(cli.width, cli.height, rgba)?;
        }
        sink.finish(out, None)?;
    }
    Ok(())
}

/// The simulation's view of a viewer camera.
pub fn view_info(v: &ViewParams) -> mgrr_fx::ViewInfo {
    let fwd = v.forward();
    let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(fwd);
    mgrr_fx::ViewInfo { view_proj: v.view_proj(), eye: v.eye, forward: fwd, right, up, sun: None }
}

/// Prints the records of an effect.
pub fn describe(lib: &EffectLibrary, pack: PackId, id: u32) {
    let Some(def) = lib.effect(pack, id) else { return };
    println!("effect {}:{id:03} ({} records)", lib.packs[pack].name, def.records.len());
    for (i, r) in def.records.iter().enumerate() {
        let m = &r.movement;
        println!(
            "  {i:>2} type {:>3} flags {:08x}/{:08x} move {:08x} life {:>3} tex {:>3}[{}] {:?} emit {}x every {} for {} | size {:.2}x{:.2} vel {:?} ±{:?} acc {:?} drag {:.2} rgba {:?} decay {:.2}",
            r.part.kind,
            r.part.flags,
            r.part.flags2,
            m.flags,
            r.part.lifetime,
            r.texture.texture,
            r.texture.frame,
            mgrr_fx::Blend::from_index(r.texture.blend),
            r.emitter.count,
            r.emitter.interval,
            r.emitter.duration,
            m.size[0],
            m.size[1],
            m.velocity,
            m.velocity_random,
            m.accel,
            m.drag,
            m.color,
            m.alpha_decay
        );
    }
}
