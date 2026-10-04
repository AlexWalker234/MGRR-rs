//! Effects: `mgrr-fx` simulation in the fixed step and our Bevy render pass
//! (`render.rs`: instanced camera-facing sprites, ribbons, additive / alpha
//! blending, soft fade against the scene depth). See `docs/fx.md`.
//!
//! The simulation advances exactly one 1/60 s step per game tick, with the
//! viewer's timing: the frame of tick `k` shows the effects after `k` steps,
//! and step `j` samples the sword blade where it was at tick `j` (the trail).

pub mod render;

use crate::cli::{parse_fx_spec, Cli};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::player::Sword;
use crate::render::texture::{clamp_sampler, dds_image, TextureCache};
use crate::stage::StageInfo;
use anyhow::Result;
use bevy::prelude::*;
use mgrr_formats::dds::Dds;
use mgrr_fx::trail::TrailStyle;
use mgrr_fx::{EffectInstance, EffectLibrary, PackId, Ribbon, Sprite, TexKey, Trail};
use mgrr_render::fx::{FxBlend, FxKind, GpuRibbonVertex, GpuSprite};
use std::collections::HashMap;

/// Trail colour set: `PART+0x20` bit 0x02000000 (blue); 0x04000000 is red.
pub const TRAIL_VARIANT: u32 = 0x0200_0000;

/// An effect that (re)starts at a time (`--fx`).
#[derive(Debug, Clone)]
pub struct Scheduled {
    pub pack: PackId,
    pub id: u32,
    pub transform: Mat4,
    /// Restart period in seconds (0 = once).
    pub every: f32,
    pub next: f32,
}

/// A streak drawn this frame (bullet tracers, `enemy::gun`): a camera-facing
/// quad from `a` to `b` with the sword trail's core texture (DEVIATION: the
/// game's bullet trail is core EST 26, a PART type not simulated).
#[derive(Debug, Clone, Copy)]
pub struct Tracer {
    pub a: Vec3,
    pub b: Vec3,
    pub width: f32,
    pub color: Vec4,
}

/// The effect world: library, live effects, the sword trail.
#[derive(Resource)]
pub struct Effects {
    /// Streaks of this tick (rebuilt by their owners each tick).
    pub tracers: Vec<Tracer>,
    pub lib: EffectLibrary,
    pub live: Vec<EffectInstance>,
    pub scheduled: Vec<Scheduled>,
    pub trail: Option<(Trail, TrailStyle)>,
    /// Absolute (start, end) times the trail is on (`--anim` scripts).
    pub attack_windows: Vec<(f32, f32)>,
    /// The player's sword hit window of this tick (controller-driven Raiden);
    /// overrides `attack_windows`.
    pub sword_trail: Option<bool>,
    /// Steps simulated.
    pub frame: u64,
    seed: u32,
    /// Blade (base, tip) at the previous tick.
    last_blade: Option<(Vec3, Vec3)>,
    /// GPU images of texture frames, by `TexKey::as_u64`.
    images: HashMap<u64, Option<Handle<Image>>>,
    /// Spawn the `KNOWN_GAPS` effects anyway (`--fx-known-gaps`).
    pub show_known_gaps: bool,
}

/// KNOWN GAP (fx type not reproduced; CLAUDE.md §7 / §9): effects our
/// simulation draws wrongly enough to hide the scene, skipped until the fx
/// pass handles them. `pl000f` 206 (Raiden's parry against RAY's blade) and
/// 333 (the RAY QTE landing) are red lens flares: sprites tens of metres
/// wide with a horizontal streak that the game draws as a flare (screen
/// space, not traced); ours become screen-filling red rectangles.
/// `--fx-known-gaps` spawns them.
pub const KNOWN_GAPS: &[(&str, u32)] = &[("pl/pl000f.dat", 206), ("pl/pl000f.dat", 333)];

impl Effects {
    pub fn new(lib: EffectLibrary) -> Self {
        Effects {
            tracers: Vec::new(),
            lib,
            live: Vec::new(),
            scheduled: Vec::new(),
            trail: None,
            attack_windows: Vec::new(),
            sword_trail: None,
            frame: 0,
            seed: 1,
            last_blade: None,
            images: HashMap::new(),
            show_known_gaps: false,
        }
    }

    /// Clears everything but the core pack (stage unload).
    pub fn reset(&mut self) {
        self.lib.packs.truncate(1);
        self.live.clear();
        self.tracers.clear();
        self.scheduled.clear();
        self.trail = None;
        self.attack_windows.clear();
        self.sword_trail = None;
        self.frame = 0;
        self.seed = 1;
        self.last_blade = None;
        self.images.clear();
    }

    /// Starts an effect now; false when it has nothing to simulate.
    pub fn spawn(&mut self, pack: PackId, id: u32, transform: Mat4) -> bool {
        self.seed = self.seed.wrapping_add(0x9E37);
        if !self.show_known_gaps && self.lib.packs.get(pack).is_some_and(|p| KNOWN_GAPS.iter().any(|&(name, n)| n == id && p.name == name)) {
            debug!("fx {pack}:{id} skipped (KNOWN_GAPS)");
            return false;
        }
        match EffectInstance::new(&self.lib, pack, id, transform, self.seed) {
            Some(fx) if fx.emitter_count() > 0 => {
                self.live.push(fx);
                true
            }
            _ => false,
        }
    }

    pub fn time(&self) -> f32 {
        self.frame as f32 / mgrr_fx::STEP_HZ
    }

    /// One 1/60 s step (viewer `FxRuntime::step`).
    fn step(&mut self, trail_points: Option<(Vec3, Vec3, bool)>) {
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
            fx.step();
        }
        self.live.retain(|fx| !fx.finished());
        if let (Some((trail, _)), Some((b, tip, active))) = (self.trail.as_mut(), trail_points) {
            trail.step(b, tip, active);
        }
        self.frame += 1;
    }

    pub fn particle_count(&self) -> usize {
        self.live.iter().map(|f| f.particle_count()).sum()
    }

    /// Uploads every texture frame the live and scheduled effects and the
    /// trail can draw (all flipbook frames of their records' textures and
    /// masks). A new `Image` reaches the render world one frame after it is
    /// added, so a texture first uploaded when a sprite needs it would miss
    /// that frame (the trail's first frame in captures). Returns the count.
    pub fn preload_textures(&mut self, images: &mut Assets<Image>, bc: bool) -> usize {
        fn add(lib: &EffectLibrary, pack: PackId, records: &[mgrr_fx::RecordDef], keys: &mut Vec<TexKey>) {
            for r in records {
                let masked = r.part.flags & mgrr_formats::est::Part::FLAG_MASK_TEXTURE != 0;
                for (file, used) in [(r.texture.texture, true), (r.texture.mask_texture, masked)] {
                    let Some((p, f)) = lib.texture(pack, file).filter(|_| used) else { continue };
                    keys.extend((0..f.frames.max(1)).map(|frame| TexKey { pack: p as u16, file, frame: frame as u16 }));
                }
            }
        }
        let mut keys = Vec::new();
        for e in &self.live {
            add(&self.lib, e.pack, &e.records, &mut keys);
        }
        for s in &self.scheduled {
            if let Some(def) = self.lib.effect(s.pack, s.id) {
                add(&self.lib, s.pack, &def.records, &mut keys);
            }
        }
        if let Some((_, style)) = &self.trail {
            keys.extend(style.layers.iter().map(|l| l.texture));
        }
        keys.sort_by_key(|k| k.as_u64());
        keys.dedup();
        for k in &keys {
            self.image(*k, images, bc);
        }
        keys.len()
    }

    /// GPU image of a texture frame (sRGB, clamp), uploaded on first use.
    fn image(&mut self, key: TexKey, images: &mut Assets<Image>, bc: bool) -> Option<Handle<Image>> {
        let k = key.as_u64();
        if let Some(h) = self.images.get(&k) {
            return h.clone();
        }
        let h = self
            .lib
            .packs
            .get(key.pack as usize)
            .and_then(|p| p.textures.iter().find(|(id, _)| *id == key.file as u32))
            .and_then(|(_, f)| f.frame(key.frame as usize))
            .and_then(|bytes| Dds::parse(bytes).ok())
            .and_then(|dds| dds_image(&dds, true, bc, clamp_sampler()))
            .map(|img| images.add(img));
        if h.is_none() {
            warn!("fx texture {k:#x} could not be loaded");
        }
        self.images.insert(k, h.clone());
        h
    }
}

/// Loads the stage's effect packs, starts its ambient effects, the `--fx`
/// schedule and the sword trail.
pub fn load_stage_effects(fx: &mut Effects, vfs: &GameVfs, stage: &mgrr_stage::StageDesc, cli: &Cli, start: &mgrr_stage::PlayerStart) -> Result<Vec<PackId>> {
    fx.reset();
    fx.show_known_gaps = cli.fx_known_gaps;
    let mut room_packs = Vec::new();
    for room in stage.common_room.iter().chain(&stage.rooms) {
        let path = format!("{}/{room}.dat", stage.stage_dir);
        if let Some(p) = fx.lib.add_dat(vfs, &path)? {
            room_packs.push(p);
        }
    }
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
        info!("stage effects playing: {started:?}");
    }
    for spec in &cli.fx {
        let (name, pos, at, every, scale) = parse_fx_spec(spec)?;
        let (p, id) = fx.lib.resolve(vfs, &name)?;
        let world = start.transform() * Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(scale));
        fx.scheduled.push(Scheduled { pack: p, id, transform: world, every, next: at });
    }
    if !cli.no_sword && !cli.no_player {
        match fx.lib.resolve(vfs, &cli.trail) {
            Ok((p, id)) => match TrailStyle::from_effect(&fx.lib, p, id, TRAIL_VARIANT) {
                Some(style) => {
                    info!("sword trail {}: {} layers", cli.trail, style.layers.len());
                    fx.trail = Some((Trail::new(), style));
                }
                None => warn!("{} has no strip records", cli.trail),
            },
            Err(e) => warn!("no sword trail: {e}"),
        }
    }
    Ok(room_packs)
}

/// This frame's effect draws (extracted to the render world).
#[derive(Resource, Clone, Default)]
pub struct FxFrame {
    pub sprites: Vec<GpuSprite>,
    pub ribbons: Vec<GpuRibbonVertex>,
    pub batches: Vec<FxBatch>,
    /// Frame uniform (`fx.wgsl` `FxFrame`).
    pub uniform: render::FxUniform,
}

#[derive(Clone, Debug)]
pub struct FxBatch {
    pub kind: FxKind,
    pub blend: FxBlend,
    pub texture: AssetId<Image>,
    /// Mask texture (white without one, as the viewer).
    pub mask: AssetId<Image>,
    /// Instance range (sprites) or vertex range (ribbons).
    pub range: std::ops::Range<u32>,
}

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FxFrame>()
            .add_plugins(render::FxRenderPlugin)
            .add_systems(FixedUpdate, step_effects.in_set(GameSet::Effects).run_if(in_state(AppState::InGame)))
            .add_systems(
                PostUpdate,
                build_frame
                    .after(bevy::camera::CameraUpdateSystems)
                    .after(bevy::transform::TransformSystems::Propagate)
                    // Images added on first use reach the render world this frame.
                    .before(bevy::asset::AssetEventSystems),
            )
            .add_systems(OnExit(AppState::InGame), |mut fx: ResMut<Effects>| fx.reset());
    }
}

/// Fixed step: simulate up to this tick (one step per tick).
fn step_effects(clock: Res<GameClock>, mut fx: ResMut<Effects>, swords: Query<&Sword>) {
    let target = clock.tick;
    let blade = swords.iter().next().map(|s| (s.base, s.tip));
    while fx.frame < target {
        let tt = fx.time();
        let active = match fx.sword_trail {
            Some(on) => on,
            None => fx.attack_windows.iter().any(|&(b, e)| tt >= b - 0.1 && tt <= e + 0.12),
        };
        let points = if fx.trail.is_some() { fx.last_blade.map(|(b, t)| (b, t, active)) } else { None };
        fx.step(points);
    }
    fx.last_blade = blade;
}

/// Builds the draw list for the game camera (alpha sprites back to front,
/// then additive ones grouped by texture, then ribbons — the viewer's order).
#[allow(clippy::too_many_arguments)]
fn build_frame(
    state: Res<State<AppState>>,
    mut fx: Option<ResMut<Effects>>,
    stage: Option<Res<StageInfo>>,
    mut frame: ResMut<FxFrame>,
    mut images: ResMut<Assets<Image>>,
    textures: Option<Res<TextureCache>>,
    cams: Query<(&GlobalTransform, &Camera), With<crate::camera::GameCamera>>,
    mut sprites: Local<Vec<Sprite>>,
    mut ribbons: Local<Vec<Ribbon>>,
) {
    frame.sprites.clear();
    frame.ribbons.clear();
    frame.batches.clear();
    let (Some(fx), Some(stage), Ok((cam_t, cam))) = (fx.as_deref_mut(), stage, cams.single()) else { return };
    if *state.get() != AppState::InGame {
        return;
    }
    let Some(textures) = textures else { return };
    let (bc, white) = (textures.bc, textures.white.id());
    sprites.clear();
    ribbons.clear();
    for e in &fx.live {
        e.sprites(&fx.lib, &mut sprites);
    }
    if let Some((trail, style)) = &fx.trail {
        trail.ribbons(style, &mut ribbons);
    }
    let eye = cam_t.translation();
    let fwd = cam_t.forward().as_vec3();
    frame.uniform = render::FxUniform::new(cam_t, cam.clip_from_view(), &stage.lighting);
    let depth = |s: &Sprite| (s.position - eye).dot(fwd);
    let mut order: Vec<usize> = (0..sprites.len()).collect();
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&sprites[a], &sprites[b]);
        use mgrr_fx::Blend;
        match (sa.blend, sb.blend) {
            (Blend::Alpha, Blend::Alpha) => depth(sb).total_cmp(&depth(sa)),
            (Blend::Alpha, Blend::Additive) => std::cmp::Ordering::Less,
            (Blend::Additive, Blend::Alpha) => std::cmp::Ordering::Greater,
            (Blend::Additive, Blend::Additive) => sa.texture.as_u64().cmp(&sb.texture.as_u64()),
        }
    });
    let blend_of = |b: mgrr_fx::Blend| match b {
        mgrr_fx::Blend::Additive => FxBlend::Additive,
        mgrr_fx::Blend::Alpha => FxBlend::Alpha,
    };
    for i in order {
        let s = sprites[i];
        let Some(tex) = fx.image(s.texture, &mut images, bc) else { continue };
        let mask = s.mask.and_then(|m| fx.image(m, &mut images, bc)).map_or(white, |h| h.id());
        let idx = frame.sprites.len() as u32;
        frame.sprites.push(GpuSprite {
            position: s.position.to_array(),
            rotation: s.rotation,
            size: s.size.to_array(),
            pivot: s.pivot.to_array(),
            color: s.color.to_array(),
        });
        let blend = blend_of(s.blend);
        let texture = tex.id();
        match frame.batches.last_mut() {
            Some(b) if b.kind == FxKind::Sprites && b.texture == texture && b.mask == mask && b.blend == blend && b.range.end == idx => b.range.end += 1,
            _ => frame.batches.push(FxBatch { kind: FxKind::Sprites, blend, texture, mask, range: idx..idx + 1 }),
        }
    }
    // Tracers: one quad each, facing the camera, with the trail's core layer.
    if let Some(key) = fx.trail.as_ref().and_then(|(_, s)| s.layers.first().map(|l| l.texture)) {
        let tracers = fx.tracers.clone();
        for tr in tracers {
            let d = tr.b - tr.a;
            if d.length_squared() < 1e-6 {
                continue;
            }
            let side = d.cross((tr.a + tr.b) * 0.5 - eye).normalize_or_zero() * tr.width;
            let v = |p: Vec3, u: f32, w: f32| mgrr_fx::RibbonVertex { position: p, uv: Vec2::new(u, w), color: tr.color };
            let quad = vec![
                v(tr.a - side, 0.0, 0.0),
                v(tr.a + side, 1.0, 0.0),
                v(tr.b + side, 1.0, 1.0),
                v(tr.a - side, 0.0, 0.0),
                v(tr.b + side, 1.0, 1.0),
                v(tr.b - side, 0.0, 1.0),
            ];
            ribbons.push(Ribbon { vertices: quad, texture: key, blend: mgrr_fx::Blend::Additive });
        }
    }
    for rb in ribbons.iter() {
        let Some(tex) = fx.image(rb.texture, &mut images, bc) else { continue };
        let start = frame.ribbons.len() as u32;
        frame.ribbons.extend(rb.vertices.iter().map(|v| GpuRibbonVertex { position: v.position.to_array(), uv: v.uv.to_array(), color: v.color.to_array() }));
        let end = frame.ribbons.len() as u32;
        if end > start {
            frame.batches.push(FxBatch { kind: FxKind::Ribbon, blend: blend_of(rb.blend), texture: tex.id(), mask: white, range: start..end });
        }
    }
}
