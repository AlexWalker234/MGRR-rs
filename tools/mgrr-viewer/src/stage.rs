//! `--stage <id>`: a stage/phase with Raiden at the player start.
//!
//! Window: fly camera (WASD move, Q/E down/up, Shift = fast, wheel = speed,
//! left or right drag = look), 1/2/3 lit/albedo/normals, Space pauses the
//! animation, Esc quits. Headless: `--screenshot` (camera from `--camera` or
//! the path's first key) and `--record` (scripted `--camera-path`).

use super::*;
use glam::Quat;
use crate::fx::FxRuntime;
use mgrr_fx::trail::TrailStyle;
use mgrr_fx::{EffectLibrary, Trail};
use mgrr_render::{FlyCamera, Instance, Lighting, ViewParams};
use mgrr_stage::gpu::GpuStage;
use mgrr_stage::{PlayerStart, Stage};

/// A costume part (hair, visor, sheath, face) following the body's bones
/// (`mgrr_stage::costume`, `mgrr_anim::attach`).
struct ScenePart {
    model: GpuModel,
    part: mgrr_anim::AttachedPart,
    skinned: bool,
    world: Vec<Mat4>,
    skin: Vec<Mat4>,
}

struct Scene {
    gpu: GpuStage,
    lighting: Lighting,
    start: PlayerStart,
    player: Option<(GpuModel, Option<Animator>)>,
    parts: Vec<ScenePart>,
    /// Effect-pack models drawn as scenery (the sea: `wtr` water surfaces).
    water: Vec<GpuModel>,
    /// Raiden's sword (pl/pl0102.dat) and its current world transform.
    sword: Option<(GpuModel, Mat4)>,
    fx: Option<FxRuntime>,
    /// Absolute (start, end) times when the sword trail is on.
    attack_windows: Vec<(f32, f32)>,
    /// Sound: animation SeTrack events, --fx explosions (mgrr-audio).
    sound: Option<crate::sound::SoundRuntime>,
    /// HUD / subtitles / layout previews (mgrr-ui), drawn over the scene.
    ui: Option<crate::ui::UiOverlay>,
}

/// Sword bone of pl0100 the blade (pl0102, blade along +Z) is held by: the
/// right-hand helper 0x700 (also `PartsNo` 1792 of the attack hit volumes).
const SWORD_BONE: i16 = 0x700;
/// Blade segment of pl0102 used for the trail (bone 0 = grip at the origin,
/// tip bone 0x001 at (0, 0.019, 0.938)).
const BLADE_BASE: Vec3 = Vec3::new(0.0, 0.004, 0.16);
const BLADE_TIP: Vec3 = Vec3::new(0.0, 0.019, 0.938);
/// Trail colour set: `PART+8` bit 0x02000000 (blue); 0x04000000 is red.
const TRAIL_VARIANT: u32 = 0x0200_0000;

/// Effect-pack models whose materials are water (`wtr*`): the R-00 sea
/// (`sta/ra00.dat` → `ra00.eff` model 0100, a 4.4 × 4.6 km plane at y = 7)
/// and harbour patches. DEVIATION: the game places them through its effect
/// system; their vertices are already in stage space, so we draw them at
/// the identity transform.
fn water_models(renderer: &Renderer, lib: &EffectLibrary) -> Vec<GpuModel> {
    let mut out = Vec::new();
    for pack in lib.packs.iter().skip(1) {
        for m in &pack.models {
            let Ok(dat) = Dat::parse(&m.dat) else { continue };
            let Some(wmb) = dat.find_ext("wmb").and_then(|e| dat.bytes(e)).and_then(|b| Wmb::parse(b).ok()) else {
                continue;
            };
            if !wmb.materials.iter().any(|mat| mat.shader_name.to_ascii_lowercase().starts_with("wtr")) {
                continue;
            }
            let dtt = Dat::parse(&m.dtt).ok();
            let tex = dat
                .find_ext("wta")
                .and_then(|e| {
                    let wtp = dtt.as_ref().and_then(|d| d.find_ext("wtp")).and_then(|w| dtt.as_ref()?.bytes(w)).unwrap_or(&[]);
                    mgrr_formats::wta::TextureSet::from_wta_wtp(dat.bytes(e)?, wtp).ok()
                })
                .unwrap_or_default();
            println!(
                "water model {}:{:04x}: {} triangles, bounds {:?}",
                pack.name,
                m.id,
                wmb.batches.iter().map(|b| b.index_count / 3).sum::<u32>(),
                wmb.bounds
            );
            out.push(GpuModel::upload(renderer, &wmb, &tex));
        }
    }
    out
}

impl Scene {
    fn load(renderer: &Renderer, vfs: &Vfs, cli: &Cli, realtime_audio: bool) -> Result<Scene> {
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
        // Raiden (the default path) is put together as the game does for the
        // phase: costume body + parts, hair textures from the wig.
        let raiden = cli.path == "pl/pl0100.dat";
        let loadout = raiden.then(|| {
            let phase = stage.desc.phase.as_deref().and_then(mgrr_stage::costume::phase_number).unwrap_or(0);
            let mut l = mgrr_stage::costume::Loadout::for_phase(phase, &Default::default());
            if let Some(c) = cli.costume {
                l = mgrr_stage::costume::Loadout::with_costume(l.category, c.min(mgrr_stage::costume::COSTUMES.len() - 1), l.wig.max(0), l.blade);
            }
            l
        });
        let mut parts = Vec::new();
        let player = if cli.no_player {
            None
        } else if let Some(l) = loadout {
            let (body, anim, p) = load_costume(renderer, vfs, cli, &l)?;
            parts = p;
            Some((body, anim))
        } else {
            let files = ObjectFiles::load(vfs, &cli.path).with_context(|| format!("loading {}", cli.path))?;
            let (wmb, tex) = files.model()?;
            let anim = Animator::load(vfs, cli, &wmb)?;
            Some((GpuModel::upload(renderer, &wmb, &tex), anim))
        };

        // Effects: core pack + the stage's room packs (common room first).
        let mut lib = EffectLibrary::load_core(vfs)?;
        let mut room_packs = Vec::new();
        for room in stage.desc.common_room.iter().chain(&stage.desc.rooms) {
            let path = format!("{}/{room}.dat", stage.desc.stage_dir);
            if let Some(p) = lib.add_dat(vfs, &path)? {
                room_packs.push(p);
            }
        }
        let water = water_models(renderer, &lib);
        let mut fx = FxRuntime::new(renderer, lib);
        if !cli.no_stage_fx {
            // Ambient (looping) stage effects; EMMV holds their world position.
            let mut started = Vec::new();
            for &p in &room_packs {
                let ids: Vec<u32> = fx.lib.packs[p]
                    .effects
                    .iter()
                    .filter(|e| !e.sst)
                    .filter(|e| e.records.iter().any(|r| mgrr_fx::sim::is_billboard(&r.part) && r.emitter.duration == 0))
                    .map(|e| e.id)
                    .collect();
                for id in ids {
                    if fx.spawn(p, id, Mat4::IDENTITY) {
                        started.push(format!("{}:{id:03}", fx.lib.packs[p].name));
                    }
                }
            }
            println!("stage effects playing: {started:?}");
        }
        for spec in &cli.fx {
            let (name, pos, at, every, scale) = crate::fx::parse_fx_spec(spec)?;
            let (p, id) = fx.lib.resolve(vfs, &name)?;
            let world = Mat4::from_rotation_translation(Quat::from_rotation_y(start.yaw_degrees.to_radians()), start.position)
                * Mat4::from_translation(pos)
                * Mat4::from_scale(Vec3::splat(scale));
            fx.schedule(p, id, world, at, every);
        }

        // Sword + trail.
        let mut sword = None;
        let mut attack_windows = Vec::new();
        if !cli.no_sword && raiden && player.is_some() {
            let blade = loadout.and_then(|l| mgrr_stage::costume::object_path(l.blade_id())).unwrap_or_else(|| "pl/pl0102.dat".into());
            let files = ObjectFiles::load(vfs, &blade)?;
            let (wmb, tex) = files.model()?;
            sword = Some((GpuModel::upload(renderer, &wmb, &tex), Mat4::IDENTITY));
            match fx.lib.resolve(vfs, &cli.trail) {
                Ok((p, id)) => match TrailStyle::from_effect(&fx.lib, p, id, TRAIL_VARIANT) {
                    Some(style) => {
                        println!("sword trail {}: {} layers", cli.trail, style.layers.len());
                        fx.trail = Some((Trail::new(), style));
                    }
                    None => println!("{} has no strip records", cli.trail),
                },
                Err(e) => println!("no sword trail: {e}"),
            }
            if let Some((_, Some(a))) = &player {
                let dat_path = cli.anim_dat.as_deref().unwrap_or(&cli.path);
                let bytes = vfs.read(dat_path)?;
                let dat = Dat::parse(&bytes)?;
                for (i, name) in a.names.iter().enumerate() {
                    let s = a.segment_start(i);
                    for (b, e) in crate::fx::attack_windows(&dat, name) {
                        attack_windows.push((s + b, s + e));
                    }
                }
                println!("attack windows: {attack_windows:.2?}");
            }
        }
        let mut sound = None;
        if !cli.no_sound {
            match crate::sound::SoundRuntime::new(vfs, &cli.sound_banks, realtime_audio) {
                Ok(mut s) => {
                    if let Some((_, Some(a))) = &player {
                        let dat_path = cli.anim_dat.as_deref().unwrap_or(&cli.path);
                        let bytes = vfs.read(dat_path)?;
                        s.add_animation(&Dat::parse(&bytes)?, a);
                    }
                    let rot = Quat::from_rotation_y(start.yaw_degrees.to_radians());
                    for (i, spec) in cli.fx.iter().enumerate() {
                        let (_, pos, at, every, _) = crate::fx::parse_fx_spec(spec)?;
                        s.add_fx(&cli.fx_sound, i, start.position + rot * pos, at, every);
                    }
                    if let Some(ev) = &cli.sound {
                        s.add_cue(0.5, ev, crate::sound::PLAYER);
                    }
                    // BGM: the phase's start event (bgm_pstart_p<phase>_<sub-phase>)
                    // from the common room's / phase's banks, or --music.
                    let d = &stage.desc;
                    if !cli.no_music && (d.phase.is_some() || cli.music.is_some()) {
                        let mut dats: Vec<String> = d.common_room.iter().map(|r| format!("{}/{r}.dat", d.stage_dir)).collect();
                        if let Some(p) = &d.phase {
                            dats.push(format!("ph{}/{p}.dat", &p[1..2]));
                        }
                        let phase = d.phase.as_deref().map(|p| (p, d.subphase.as_deref().unwrap_or("start")));
                        let mut e = s.engine.lock().unwrap();
                        match crate::sound::MusicRuntime::start(&mut e, vfs, cli, phase, &dats) {
                            Ok(m) => {
                                drop(e);
                                s.music = Some(m);
                            }
                            Err(err) => println!("no music: {err}"),
                        }
                    }
                    let preview: Vec<String> = s.cues.iter().take(16).map(|c| format!("{:.2}s {}", c.time, c.label)).collect();
                    println!("sound cues: {} (first: {preview:?})", s.cues.len());
                    sound = Some(s);
                }
                Err(e) => println!("no sound: {e}"),
            }
        }
        let ui = if cli.hud || !cli.ui.is_empty() {
            Some(crate::ui::UiOverlay::new(renderer, vfs, cli, stage.desc.phase.as_deref(), false)?)
        } else {
            None
        };
        Ok(Scene { gpu, lighting, start, player, parts, water, sword, fx: Some(fx), attack_windows, sound, ui })
    }

    /// Advances the UI to stage time `t` and rebuilds its quads.
    fn update_ui(&mut self, renderer: &Renderer, t: f32) {
        if let Some(ui) = self.ui.as_mut() {
            ui.update_stage(t);
            ui.build(renderer);
        }
    }

    /// World positions of the blade base and tip at animation time `t`
    /// (poses the skeleton).
    fn blade_at(&mut self, t: f32) -> Option<(Mat4, Vec3, Vec3)> {
        let (_, Some(a)) = self.player.as_mut()? else { return None };
        a.skin_at(t);
        let m = self.start.transform() * a.bone_world(SWORD_BONE)?;
        Some((m, m.transform_point3(BLADE_BASE), m.transform_point3(BLADE_TIP)))
    }

    /// Poses Raiden at animation time `t` and advances the effects to `t`.
    fn animate(&mut self, queue: &wgpu::Queue, t: f32) {
        if let Some(mut fx) = self.fx.take() {
            let windows = self.attack_windows.clone();
            let has_trail = fx.trail.is_some();
            fx.advance_to(t, |tt| {
                if !has_trail {
                    return None;
                }
                let active = windows.iter().any(|&(b, e)| tt >= b - 0.1 && tt <= e + 0.12);
                self.blade_at(tt).map(|(_, b, tip)| (b, tip, active))
            });
            self.fx = Some(fx);
        }
        if let Some((m, _, _)) = self.blade_at(t) {
            if let Some((_, xf)) = self.sword.as_mut() {
                *xf = m;
            }
        }
        if let Some((model, Some(a))) = self.player.as_mut() {
            model.set_skin(queue, a.skin_at(t));
            // Parts follow the body's bones of this pose.
            let mut body = Vec::new();
            a.skeleton.world_matrices(&a.pose, &mut body);
            let skel = &a.skeleton;
            for p in &mut self.parts {
                let mut world = std::mem::take(&mut p.world);
                p.part.world_matrices(|id| skel.index_of(id).and_then(|i| body.get(i).copied()), &mut world);
                if p.skinned {
                    let mut skin = std::mem::take(&mut p.skin);
                    p.part.skin_matrices(&world, &mut skin);
                    p.model.set_skin(queue, &skin);
                    p.skin = skin;
                }
                p.world = world;
            }
        } else if let Some((_, None)) = &self.player {
            // No motion: parts at the bind pose of the body.
            for p in &mut self.parts {
                let mut world = std::mem::take(&mut p.world);
                p.part.world_matrices(|_| None, &mut world);
                p.world = world;
            }
        }
    }

    fn instances(&self) -> Vec<Instance<'_>> {
        let mut v = self.gpu.render_instances();
        if let Some((model, _)) = &self.player {
            v.push(Instance { model, transform: self.start.transform(), cull: false });
        }
        for p in &self.parts {
            let transform = if p.skinned { self.start.transform() } else { self.start.transform() * p.part.object_matrix(&p.world, 1) };
            v.push(Instance { model: &p.model, transform, cull: false });
        }
        if let Some((model, xf)) = &self.sword {
            v.push(Instance { model, transform: *xf, cull: false });
        }
        for w in &self.water {
            v.push(Instance { model: w, transform: Mat4::IDENTITY, cull: true });
        }
        v
    }

    /// Builds this frame's effect draw list for `view`.
    fn prepare_fx(&mut self, renderer: &Renderer, targets: &mgrr_render::RenderTargets, view: &ViewParams) {
        if let Some(fx) = self.fx.as_mut() {
            fx.prepare(renderer, targets, view, &self.lighting);
        }
    }

    fn fx_draw(&self) -> Option<(&mgrr_render::fx::FxPass, &mgrr_render::fx::FxDrawList)> {
        self.fx.as_ref().map(|f| (&f.pass, &f.list))
    }

    /// Listener = camera; Raiden's sound position = his chest.
    fn update_listener(&self, eye: Vec3, target: Vec3) {
        if let Some(s) = &self.sound {
            s.set_listener(eye, target, self.to_world(Vec3::new(0.0, 1.0, 0.0)));
        }
    }

    /// Player-relative frame → world: +Z = the player's facing.
    fn to_world(&self, local: Vec3) -> Vec3 {
        self.start.position + Quat::from_rotation_y(self.start.yaw_degrees.to_radians()) * local
    }
}

/// Raiden as the game builds him for `loadout` (`mgrr_stage::costume`): the
/// body (meshes hidden per the costume rules) with its animator, and the
/// parts, all looking textures up in the wig's hair, their own set, then the
/// body's.
fn load_costume(renderer: &Renderer, vfs: &Vfs, cli: &Cli, l: &mgrr_stage::costume::Loadout) -> Result<(GpuModel, Option<Animator>, Vec<ScenePart>)> {
    use mgrr_stage::costume::{hair_override, object_name, object_path};
    let body_path = object_path(l.body()).context("body object id")?;
    println!(
        "player: category {} costume {} body {body_path} parts {:?} blade {:?} wig {:?}",
        l.category,
        l.costume,
        l.parts().iter().filter_map(|p| object_name(p.id)).collect::<Vec<_>>(),
        object_name(l.blade_id()),
        l.wig_id().and_then(object_name)
    );
    let files = ObjectFiles::load(vfs, &body_path)?;
    let (wmb, tex) = files.model()?;
    let anim = Animator::load(vfs, cli, &wmb)?;
    let wig_files = l.wig_id().and_then(object_path).and_then(|p| ObjectFiles::load(vfs, &p).ok());
    let wig_tex = wig_files.as_ref().and_then(|f| f.model().ok()).map(|(_, t)| t);
    let hair = wig_tex.as_ref().map(|t| hair_override(&l.hair_texture_swaps(), t)).unwrap_or_default();
    let mut lib = mgrr_render::TextureLibrary::new();
    let mut body = GpuModel::upload_shared(renderer, &wmb, &[&hair, &tex], &mut lib);
    set_visible(&mut body, |n| l.body_mesh_visible(n));
    let mut parts = Vec::new();
    for p in l.parts() {
        let Some(path) = object_path(p.id) else { continue };
        let Ok(pf) = ObjectFiles::load(vfs, &path) else { continue };
        let (pwmb, ptex) = pf.model()?;
        let mut model = GpuModel::upload_shared(renderer, &pwmb, &[&hair, &ptex, &tex], &mut lib);
        set_visible(&mut model, |n| p.mesh_visible(n));
        let skeleton = Skeleton::from_wmb(&pwmb);
        let mut part = mgrr_anim::AttachedPart::new(skeleton, &p.links);
        let name = object_name(p.id).unwrap_or_default();
        let dat = Dat::parse(&pf.dat)?;
        if let Some(m) = dat.get(&format!("{name}_0000.mot")).and_then(|b| Mot::parse(b).ok()) {
            let m = Motion::bind(&m, &part.skeleton);
            part.apply_motion(&m, 0.0);
        }
        println!("part {path} ({:?}): links {:x?}", p.kind, part.links);
        parts.push(ScenePart { model, part, skinned: !pwmb.bone_sets.is_empty(), world: Vec::new(), skin: Vec::new() });
    }
    Ok((body, anim, parts))
}

/// Hides draws whose mesh name fails `visible` (on top of the defaults).
fn set_visible(model: &mut GpuModel, visible: impl Fn(&str) -> bool) {
    for d in &mut model.draws {
        if let Some(n) = model.mesh_names.get(d.mesh) {
            d.visible &= visible(n);
        }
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

/// Renders the scene (and the UI overlay, if any) offscreen.
fn capture(renderer: &Renderer, targets: &mgrr_render::RenderTargets, scene: &mut Scene, view: &ViewParams, opts: &RenderOptions) -> Result<Vec<u8>> {
    let mut ui = scene.ui.take();
    let (w, h) = (targets.width, targets.height);
    let r = {
        let inst = scene.instances();
        let fx = scene.fx_draw();
        mgrr_render::capture_views(renderer, w, h, |enc, srgb, unorm| {
            renderer.render_scene_fx(enc, srgb, targets, view, &scene.lighting, &inst, opts, fx);
            if let Some(u) = ui.as_mut() {
                u.draw(renderer, enc, unorm, w, h, false);
            }
        })
    };
    scene.ui = ui;
    r
}

pub fn headless(cli: &Cli, vfs: &Vfs) -> Result<()> {
    let (gpu, _) = Gpu::new(None)?;
    println!("adapter: {} (BC textures: {})", gpu.adapter_name(), gpu.bc);
    let renderer = Renderer::new(&gpu, CAPTURE_FORMAT, cli.msaa);
    let mut scene = Scene::load(&renderer, vfs, cli, false)?;
    let targets = renderer.create_targets(cli.width, cli.height);
    let aspect = cli.width as f32 / cli.height as f32;
    let mut opts = options(cli);
    let keys = parse_path(cli.camera_path.as_deref().unwrap_or(DEFAULT_PATH))?;

    if let Some(out) = &cli.screenshot {
        let view = if cli.camera.len() == 6 {
            let c = &cli.camera;
            ViewParams::new(Vec3::new(c[0], c[1], c[2]), Vec3::new(c[3], c[4], c[5]), 50f32.to_radians(), aspect, 0.1)
        } else {
            view_for(&scene, &keys, cli.anim_time, aspect)
        };
        scene.animate(&renderer.queue, cli.anim_time);
        opts.time = cli.anim_time;
        scene.prepare_fx(&renderer, &targets, &view);
        scene.update_ui(&renderer, cli.anim_time);
        let t = std::time::Instant::now();
        let rgba = capture(&renderer, &targets, &mut scene, &view, &opts)?;
        if let Some(fx) = &scene.fx {
            println!("effects: {} live, {} particles, {} ribbon vertices, {} fx batches", fx.live.len(), fx.particle_count(), fx.list.ribbon_vertices.len(), fx.list.batches.len());
        }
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
        if cli.screenshot.is_some() {
            // The effects only run forwards; start over.
            scene = Scene::load(&renderer, vfs, cli, false)?;
        }
        let frames = (cli.seconds * 60.0).round().max(1.0) as u32;
        let mut sink = FrameSink::new()?;
        // Optional title prelude: the title screen, a key press, a fade to
        // black, then the stage fading in with its HUD.
        let (w, h) = (cli.width, cli.height);
        let title_frames = if cli.title { (cli.title_seconds * 60.0).round() as u32 } else { 0 };
        let mut title_ui = if cli.title { Some(crate::ui::UiOverlay::title_only(&renderer, vfs)?) } else { None };
        let press = crate::ui::press_time(cli);
        let mut title_sound = if cli.title && !cli.no_sound { crate::ui::title_sound(vfs, press, false) } else { None };
        const FADE: f32 = 0.6;
        for i in 0..frames {
            if i < title_frames {
                let t = i as f32 / 60.0;
                let ui = title_ui.as_mut().unwrap();
                if i > 0 {
                    crate::ui::step_title(ui, t - 1.0 / 60.0, t, press);
                }
                ui.black = ((t - (cli.title_seconds - FADE)) / FADE).clamp(0.0, 1.0);
                if let Some(s) = title_sound.as_mut() {
                    s.render_tick(t);
                }
                ui.build(&renderer);
                let rgba = mgrr_render::capture_views(&renderer, w, h, |enc, _, unorm| ui.draw(&renderer, enc, unorm, w, h, true))?;
                sink.push(w, h, rgba)?;
                continue;
            }
            let t = (i - title_frames) as f32 / 60.0;
            scene.animate(&renderer.queue, t);
            opts.time = t;
            let view = view_for(&scene, &keys, t, aspect);
            let (e, tg) = sample_path(&keys, t);
            scene.update_listener(scene.to_world(e), scene.to_world(tg));
            if let Some(s) = scene.sound.as_mut() {
                s.render_tick(t);
            }
            scene.prepare_fx(&renderer, &targets, &view);
            if let Some(ui) = scene.ui.as_mut() {
                if title_frames > 0 {
                    ui.black = (1.0 - t / FADE).clamp(0.0, 1.0);
                    ui.hud_alpha = ((t - FADE) / 0.4).clamp(0.0, 1.0);
                }
            }
            scene.update_ui(&renderer, t);
            let rgba = capture(&renderer, &targets, &mut scene, &view, &opts)?;
            sink.push(w, h, rgba)?;
            if i % 60 == 0 {
                let st = renderer.last_stats();
                println!("frame {i}/{frames}: {} draws, {} culled", st.draws, st.draws_culled);
            }
        }
        let p = sink.audio_path();
        let audio = match (&title_sound, &scene.sound) {
            (Some(ts), Some(s)) => {
                // The title's track, then the stage's (which starts at stage time 0).
                let mut track = ts.track.clone();
                track.resize(title_frames as usize * mgrr_audio::FRAMES_PER_TICK * 2, 0.0);
                track.extend_from_slice(&s.track);
                mgrr_audio::wav::write_wav(&p, mgrr_audio::OUTPUT_RATE, 2, &track)?;
                Some(p)
            }
            (None, Some(s)) if title_frames == 0 => {
                s.write_track(&p)?;
                Some(p)
            }
            (Some(ts), None) => {
                ts.write_track(&p)?;
                Some(p)
            }
            _ => None,
        };
        sink.finish(out, audio.as_deref())?;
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
            // The UI pass renders through a non-sRGB view (gamma-space blending).
            view_formats: vec![format.remove_srgb_suffix()],
        };
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu, format, self.cli.msaa);
        let scene = Scene::load(&renderer, &self.vfs, &self.cli, true)?;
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
                s.scene.update_listener(s.camera.position, s.camera.position + s.camera.forward());
                if let Some(snd) = s.scene.sound.as_mut() {
                    snd.post_until(s.anim_time);
                }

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
                s.options.time = s.anim_time;
                s.scene.prepare_fx(&s.renderer, &s.targets, &view);
                s.scene.update_ui(&s.renderer, s.anim_time);
                let mut ui = s.scene.ui.take();
                {
                    let inst = s.scene.instances();
                    s.renderer.render_scene_fx(
                        &mut enc,
                        &out,
                        &s.targets,
                        &view,
                        &s.scene.lighting,
                        &inst,
                        &s.options,
                        s.scene.fx_draw(),
                    );
                }
                if let Some(u) = ui.as_mut() {
                    let unorm = frame.texture.create_view(&wgpu::TextureViewDescriptor {
                        format: Some(s.config.format.remove_srgb_suffix()),
                        ..Default::default()
                    });
                    u.draw(&s.renderer, &mut enc, &unorm, s.config.width, s.config.height, false);
                }
                s.scene.ui = ui;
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
