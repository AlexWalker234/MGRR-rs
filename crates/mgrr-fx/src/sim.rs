//! The effect simulation: effect instances, record emitters and the objects
//! they emit, one step per 1/60 s (scaled by the world time scale).
//!
//! The engine's structure, re-expressed (`docs/fx.md` has the addresses):
//! * an **effect instance** (`espEmtEst`, update `0x00F201E0`) starts each
//!   record of its EST whose group (`PART+0x14`) matches the instance's
//!   group (0xFF for effects started by the game) once its age crosses the
//!   record's start delay (`EMIF+0x08`, `0x00F12490`);
//! * a started record is an **emitter** (`espEmt<EMIF+4>`): it emits
//!   `EMIF` count objects every `interval + 1` frames for `duration` frames
//!   (`0x00F1E9A0`), at its own position (`EMMV`);
//! * every emitted **object** is of the record's PART type (`esp<NN>`): it
//!   moves by `MOVE` (`0x00EDCEA0` init, `0x00F0B160` step), animates its
//!   flipbook (`0x00ED4FF0` / `0x00EDFDA0`) and draws or acts by type:
//!   billboards, particles with a trail strip, GPU multi-particle bursts,
//!   lights, sounds, and the spawners that start more effect instances
//!   (`esp01` `0x00F207D0`, `esp02` `0x00F270E0`, the screen-space flare
//!   `esp18` `0x00F32A90`).
//!
//! The game scales per-frame factors for variable time steps; we step with
//! `dt` = the world time scale in frames (1 at full speed), applying rates
//! as `x · dt` and per-frame multipliers as `m^dt`.

use crate::rng::Rng;
use crate::{EffectLibrary, PackId, RecordDef, CORE_PACK};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use mgrr_formats::est::{Move, Part, TexInfo};
use std::collections::VecDeque;
use std::sync::Arc;

/// How a sprite is composited: the game's blend table `0x016DFCF0`
/// (`TEX+0x25`; D3D9 src, dst, op).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Blend {
    /// 0: SrcAlpha, InvSrcAlpha, Add.
    Alpha,
    /// 1: SrcAlpha, One, Add.
    Additive,
    /// 2: SrcAlpha, One, RevSubtract.
    Subtract,
    /// 3: DestColor, InvSrcAlpha, Add (colour pre-multiplied by alpha).
    Multiply,
    /// 4: SrcAlpha, One, Max.
    Max,
    /// 5: InvDestColor, InvSrcAlpha, Add.
    Screen,
    /// 6: One, InvSrcAlpha, Add (pre-multiplied).
    Premultiplied,
    /// 7: DestColor, InvBlendFactor, Add.
    MultiplyFactor,
    /// 8: DestColor, InvBlendFactor, Min.
    MinFactor,
    /// 9: blending off.
    Opaque,
    /// 10: DestColor, One, Add (pre-multiplied).
    MultiplyAdd,
}

impl Blend {
    /// `TEX+0x25`.
    pub fn from_index(i: u8) -> Blend {
        match i {
            0 => Blend::Alpha,
            1 => Blend::Additive,
            2 => Blend::Subtract,
            3 => Blend::Multiply,
            4 => Blend::Max,
            5 => Blend::Screen,
            6 | 13 | 15 => Blend::Premultiplied,
            7 => Blend::MultiplyFactor,
            8 => Blend::MinFactor,
            9 => Blend::Opaque,
            10 | 14 => Blend::MultiplyAdd,
            _ => Blend::Alpha,
        }
    }

    /// The game's table index (draw-work `+0x12`).
    pub fn index(self) -> u8 {
        match self {
            Blend::Alpha => 0,
            Blend::Additive => 1,
            Blend::Subtract => 2,
            Blend::Multiply => 3,
            Blend::Max => 4,
            Blend::Screen => 5,
            Blend::Premultiplied => 6,
            Blend::MultiplyFactor => 7,
            Blend::MinFactor => 8,
            Blend::Opaque => 9,
            Blend::MultiplyAdd => 10,
        }
    }

    /// Blends adding light (drawn after the alpha-blended ones when sorting).
    pub fn is_additive(self) -> bool {
        matches!(self, Blend::Additive | Blend::Max | Blend::MultiplyAdd)
    }
}

/// `0x00F26850`: blend modes 3 / 6 / 10 / 12 / 15 set the object's flag
/// `0x20`, which makes the draw multiply the colour by its alpha
/// (`0x00F46F60`, draw flag `0x100`; mode 15 also forces alpha 1).
fn premultiplies(index: u8) -> bool {
    matches!(index, 3 | 6 | 10 | 12 | 15)
}

/// How the mask texture combines (the shader chosen by `0x00F5B4E0`):
/// `espshaderbase` (no mask), `espshadermask` (alpha = mask alpha) or
/// `espshaderalmask` (alpha = texture alpha × mask alpha).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MaskMode {
    #[default]
    None,
    Replace,
    Multiply,
    /// Shimmer family (`espshadershimmer*`): the texture is a distortion map;
    /// the frame behind is sampled at the screen position offset by
    /// `(tex.xy − 0.5) · (−0.1, 0.1) · rate`, tinted by the colour; alpha =
    /// the texture's own alpha × colour alpha.
    Shimmer,
    /// The same with the alpha from the mask texture (`PART` mask flag).
    ShimmerMask,
}

impl MaskMode {
    pub fn is_shimmer(self) -> bool {
        matches!(self, MaskMode::Shimmer | MaskMode::ShimmerMask)
    }

    /// The value the effects shader reads (`fx.wgsl` `params.y`).
    pub fn shader_value(self) -> f32 {
        match self {
            MaskMode::None => 0.0,
            MaskMode::Replace => 1.0,
            MaskMode::Multiply => 2.0,
            MaskMode::Shimmer => 3.0,
            MaskMode::ShimmerMask => 4.0,
        }
    }
}

/// A texture frame: pack, texture file id, frame (WTA entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TexKey {
    pub pack: u16,
    pub file: u16,
    pub frame: u16,
}

impl TexKey {
    pub fn as_u64(self) -> u64 {
        (self.pack as u64) << 32 | (self.file as u64) << 16 | self.frame as u64
    }
}

/// Where a sprite lives.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Space {
    /// World space, camera-facing.
    #[default]
    World,
    /// Screen space (`PART` bone -3, `0x00EFD280`): `position.xy` in pixels
    /// of the 1280×720 screen from its centre (y up), size in pixels. The
    /// flare spawner's source point (world) hides it when occluded.
    Screen { source: Option<Vec3> },
}

/// One quad to draw.
#[derive(Debug, Clone, Copy)]
pub struct Sprite {
    pub position: Vec3,
    /// In-plane rotation (radians).
    pub rotation: f32,
    /// Width, height in metres (pixels in screen space).
    pub size: Vec2,
    /// Quad pivot in UV units (0.5, 0.5 = centred).
    pub pivot: Vec2,
    /// RGBA as the game's constant colour (may exceed 1).
    pub color: Vec4,
    /// UV of the top-left and bottom-right corners (flips swap them).
    pub uv: [f32; 4],
    pub texture: TexKey,
    pub mask: Option<TexKey>,
    pub mask_mode: MaskMode,
    pub blend: Blend,
    /// Soft-particle fade distance in metres (0 = off).
    pub soft: f32,
    pub space: Space,
    /// World-space right / up axes of an oriented quad (`PART+4` bit
    /// `0x100000`: the object's X/Y/Z rotation turns the quad in 3D instead
    /// of facing the camera; e.g. core 006's slash arc lies in the swing
    /// plane and spins about it). `None` = camera-facing.
    pub axes: Option<(Vec3, Vec3)>,
    /// Shimmer refraction strength (`TEX+0x28`; with `MaskMode::Shimmer*`).
    pub rate: f32,
}

/// `PART+4` bit: the quad is oriented by the object's 3D rotation (278 of
/// the 331 core billboard records with it have X / Y rotations or spins,
/// 14 of the 904 without).
pub const PART_FLAG_ORIENTED: u32 = 0x0010_0000;

/// A point light an effect carries (PART type 8, `esp08`).
#[derive(Debug, Clone, Copy)]
pub struct Light {
    pub position: Vec3,
    pub color: Vec3,
    pub radius: f32,
}

/// A sound an effect posts (PART type 25, `esp25`): the Wwise event id in
/// `FWK` shorts 1–2.
#[derive(Debug, Clone, Copy)]
pub struct SoundCue {
    pub event: u32,
    pub position: Vec3,
}

/// The camera, for screen-space flares and trails.
#[derive(Debug, Clone, Copy)]
pub struct ViewInfo {
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub forward: Vec3,
    /// Unit vector toward the sun (the stage's key light): sun flares sit
    /// 1000 m from the camera along it (`0x009CDEB0`).
    pub sun: Option<Vec3>,
}

/// What the object of a PART type does (class `esp<NN>`, vtables in
/// `docs/fx.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindClass {
    /// 0 / 10 / 13 / 35: camera-facing quads (`cEspDrawWork`).
    Billboard,
    /// 7: an ambient volume around the camera (`esp07`, init `0x00F2F020`,
    /// update `0x00F0DD70`): billboards wrapped in a box ahead of the camera.
    Ambient,
    /// 3 / 24 / 27 / 29 / 31 / 33 / 50: a quad trailing a strip of its past
    /// positions (`cEspStrip` draw `0x00F27760`).
    Trail,
    /// 40..48: GPU multi-particle bursts (`cEspDrawWorkMulti`,
    /// `espshadermultimoveparticle*`).
    Multi,
    /// 1: starts a group / another effect where it is (`esp01`).
    Spawner,
    /// 2: model attachment that may start a sub-effect (`esp02`).
    SubEffect,
    /// 18: screen-space flare spawner (`esp18`).
    Flare,
    /// 8: point light.
    Light,
    /// 25: sound.
    Sound,
    /// 105: sets bit FWK[0] of the global effect flags while it lives
    /// (`esp105`, `0x009E2360` / `0x009E23C0`); spawners can require one.
    Flag,
    /// 12 / 60: effect models (`MJ*` blocks); drawn by the caller.
    Model,
    /// 5 / 6 / 21 / 34: two-point strips (`trail.rs`).
    Strip2p,
    /// 19: screen-space sprites anchored at the projection of their frame's
    /// origin (`esp19`): the enemies' attack warnings (core 320 / 319 red,
    /// 318 yellow, started by `esp02` on the head bone from the attack
    /// motions' `EffectTrack`): a bright point, long horizontal lines sweeping
    /// out (positions and velocities in pixels, sizes in 100 px), a wide tint.
    Projected,
    /// Not simulated (camera shake, vibration, post filters, ...).
    Unsupported,
}

pub fn class_of(kind: i16) -> KindClass {
    match kind {
        0 | 10 | 13 | 35 => KindClass::Billboard,
        19 => KindClass::Projected,
        7 => KindClass::Ambient,
        3 | 24 | 27 | 29 | 31 | 33 | 50 => KindClass::Trail,
        // 47 (vtable `0x016D97C4`, init `0x00F380E0`) is a model whose
        // FWK[0] parts scatter with FVWK random offsets / rotations
        // (`0x00EF5B10` / `0x00EF5CA0`): debris, drawn as a model, not
        // particles. Drawn as a burst it put a ring of fire balls around
        // every parry (core 053 record 1).
        47 => KindClass::Model,
        40..=43 | 45 | 46 | 48 => KindClass::Multi,
        1 => KindClass::Spawner,
        2 => KindClass::SubEffect,
        18 => KindClass::Flare,
        8 => KindClass::Light,
        25 => KindClass::Sound,
        105 => KindClass::Flag,
        12 | 60 => KindClass::Model,
        5 | 6 | 21 | 34 => KindClass::Strip2p,
        _ => KindClass::Unsupported,
    }
}

/// PART types simulated as plain billboard particles (kept for callers).
pub fn is_billboard(part: &Part) -> bool {
    class_of(part.kind) == KindClass::Billboard
}

/// Whether the effect simulation runs a record at all.
pub fn is_simulated(r: &RecordDef) -> bool {
    r.part.flags & Part::FLAG_DISABLED == 0
        && !matches!(class_of(r.part.kind), KindClass::Unsupported | KindClass::Strip2p)
        // Effect models: those with a model block (`MJSG`) are drawn.
        && !(class_of(r.part.kind) == KindClass::Model && r.model.is_none())
        && !debug_skipped(r.part.kind)
}

/// Debug aid: `MGRR_FX_SKIP_KINDS=7,18` leaves those PART types out.
fn debug_skipped(kind: i16) -> bool {
    static SKIP: std::sync::OnceLock<Vec<i16>> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| std::env::var("MGRR_FX_SKIP_KINDS").map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect()).unwrap_or_default())
        .contains(&kind)
}

/// Shader family 1 (`TEX+0x2E`): the selector table `0x016E1C18` sends it
/// to `0x00F5B790`, which picks by `TEX+0x2F` among draw types 5 / 6 / 0xC /
/// 0x62 = `g_EspShaderShimmer`, `…ShimmerSubFade`, `…Shimmer_TexBlend`,
/// `…ShimmerSoftPt` (draw table `0x016E30A8`): refraction of the frame,
/// whose texture is a distortion map. Drawing these as colour sprites gave
/// the slash arcs (core 006) and the sword trail their opaque white sheets.
pub fn is_shimmer(t: &TexInfo) -> bool {
    t.shader == 1
}

/// Debug aid: `MGRR_FX_ONLY=53:1,53:5` runs only those records (EST id :
/// record index) of the effects it names; other effects are untouched.
fn debug_record_ok(id: u32, record: usize) -> bool {
    static ONLY: std::sync::OnceLock<Vec<(u32, usize)>> = std::sync::OnceLock::new();
    let only = ONLY.get_or_init(|| {
        std::env::var("MGRR_FX_ONLY")
            .map(|v| {
                v.split(',')
                    .filter_map(|s| {
                        let (a, b) = s.trim().split_once(':')?;
                        Some((a.parse().ok()?, b.parse().ok()?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    !only.iter().any(|&(e, _)| e == id) || only.contains(&(id, record))
}

/// The variant bits (`PART+0x20`): records carrying colour-set bits only
/// run when the effect's variant shares one (Raiden's blue / red sets).
pub const VARIANT_MASK: u32 = 0x0600_0000;
/// The default colour set (blue).
pub const VARIANT_DEFAULT: u32 = 0x0200_0000;
/// The red / orange colour set.
pub const VARIANT_RED: u32 = 0x0400_0000;

fn variant_ok(r: &RecordDef, variant: u32) -> bool {
    let v = r.part.variant & VARIANT_MASK;
    v == 0 || v & variant != 0
}

#[derive(Debug, Clone)]
struct Flip {
    u: bool,
    v: bool,
}

/// One sub-particle of a multi-particle burst (the vertex inputs of
/// `espshadermultimoveparticle*.vso`: random position, direction, delay,
/// size and alpha factors).
#[derive(Debug, Clone, Copy)]
struct Sub {
    pos: Vec3,
    dir: Vec3,
    delay: f32,
    size: f32,
    alpha: f32,
    phase: f32,
}

#[derive(Debug, Clone)]
struct Particle {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    rot: Vec3,
    spin: Vec3,
    size: Vec2,
    base_size: Vec2,
    size_vel: Vec2,
    color: Vec4,
    base_color: Vec4,
    alpha_decay: f32,
    color_t: f32,
    size_t: f32,
    faded_in: bool,
    /// Flipbook: current frame (float), last frame, speed (frames / frame).
    frame: f32,
    frame_end: u16,
    frame_speed: f32,
    flip: Flip,
    /// The particle lives in world space (free from the effect transform).
    world: bool,
    dead: bool,
    /// Spawners: done.
    fired: bool,
    /// Trail history (newest first).
    trail: Option<VecDeque<Vec3>>,
    /// Multi-particle sub-particles.
    subs: Option<Vec<Sub>>,
}

#[derive(Debug, Clone)]
struct EmitterState {
    record: usize,
    /// Frames until the next spawn event (`+0x550`).
    timer: f32,
    /// Accumulated emission time (`+0x560`).
    emitted: f32,
    done: bool,
    rng: Rng,
    origin: Vec3,
    particles: Vec<Particle>,
}

/// Particle limit per emitter (safety cap; the game sizes buffers from EMIF).
const MAX_PARTICLES: usize = 2048;
/// Sub-particle cap of one multi burst.
const MAX_SUBS: usize = 1024;

/// The character an effect is attached to: world matrices of its root and
/// bones (by global bone id). Records with `PART` bone ≥ 0 follow that bone,
/// -1 the root (`0x00EFCBB0` / `0x00F2D190`); -2 records stay where the
/// effect started.
#[derive(Debug, Clone, Default)]
pub struct Attach {
    pub root: Mat4,
    /// (bone id, world matrix), sorted by id.
    pub bones: Vec<(i16, Mat4)>,
}

impl Attach {
    pub fn bone(&self, id: i16) -> Option<Mat4> {
        self.bones.binary_search_by_key(&id, |b| b.0).ok().map(|i| self.bones[i].1)
    }
}

/// Screen anchor of an instance started by a flare (`esp18`).
#[derive(Debug, Clone, Copy)]
pub struct ScreenAnchor {
    /// Pixel position from the screen centre (1280×720, y up).
    pub pixel: Vec2,
    pub source: Vec3,
    /// Fade of the flare (edges, distance).
    pub alpha: f32,
    pub params: FlareParams,
}

/// `esp18` settings (init `0x00F32270`, draw `0x00F32A90`).
#[derive(Debug, Clone, Copy, Default)]
pub struct FlareParams {
    /// FWK byte 0x12 = 1: the source is the sun, 1000 m from the camera
    /// (+ the record's offset).
    pub sun: bool,
    pub offset: Vec3,
    /// FWK[5]: < 0 widens the edge-fade band beyond the screen by
    /// |n| % of the half screen; ≥ 0 starts the fade n % inside.
    pub edge: f32,
    /// FWK[6] / FWK[7]: maximum distance and the distance the fade starts.
    pub far: f32,
    pub fade_from: f32,
    /// Hidden while the scene hides its source. DEVIATION (*inferred*): not
    /// for flares on a character's bone (Raiden's red eye at the Zandatsu's
    /// crush, `pl000f` 155, sits on his head bone, inside the head mesh: the
    /// depth test always hid it; the exe's helpers `0x00EDBF30` /
    /// `0x00EDC040` are not traced).
    pub occlude: bool,
}

/// A playing effect.
#[derive(Debug, Clone)]
pub struct EffectInstance {
    pub pack: PackId,
    pub id: u32,
    pub records: Arc<Vec<RecordDef>>,
    /// Effect → world.
    pub transform: Mat4,
    /// Frames simulated so far.
    pub frame: u32,
    /// Scale applied to particle sizes and spawn offsets (sequence `Scale`).
    pub scale: f32,
    /// Group of records this instance starts (0xFF = top level).
    pub group: u8,
    /// Colour-set bits (`VARIANT_DEFAULT`).
    pub variant: u32,
    /// Sub-id filter (0xFF = all).
    pub sub_id: u8,
    /// Alpha multiplier of everything drawn (flare fade).
    pub alpha: f32,
    /// The global effect flags (`0x01B78874`) of this step, set by the
    /// owner: bits of the live type-105 objects (`Effects::flags`).
    pub flags: u32,
    /// The owner ends this instance (no 10 s safety clear of endless
    /// objects); inherited by children.
    pub persistent: bool,
    /// Set for instances started by a flare: drawn in screen space.
    pub screen: Option<ScreenAnchor>,
    /// The camera's view-projection of the last step (`esp19` anchors).
    pub view_proj: Option<Mat4>,
    /// The character the effect follows (updated by its owner every tick).
    pub attach: Option<Arc<Attach>>,
    /// Bone the caller attached the effect to (`EffectTrack` `PartsNo`):
    /// overrides the bone of the top-level records (`0x00EFCBB0`).
    pub bone: Option<i16>,
    /// Offset / scale applied after an attachment frame.
    pub local: Mat4,
    age: f32,
    seed: u32,
    /// Records not started yet (start delay not reached).
    pending: Vec<usize>,
    emitters: Vec<EmitterState>,
    children: Vec<EffectInstance>,
    stopped: bool,
    /// Frames since every emitter stopped.
    idle: f32,
    /// The camera position / forward of the last step (camera-relative
    /// records, distance fades).
    eye: Vec3,
    fwd: Vec3,
    /// Lights and sounds of the last step.
    lights: Vec<Light>,
    sounds: Vec<SoundCue>,
}

impl EffectInstance {
    /// Starts effect `pack`/`id` with the top-level group.
    pub fn new(lib: &EffectLibrary, pack: PackId, id: u32, transform: Mat4, seed: u32) -> Option<EffectInstance> {
        EffectInstance::with_group(lib, pack, id, transform, seed, Part::TOP_GROUP, VARIANT_DEFAULT)
    }

    /// Starts the records of group `group` of effect `pack`/`id`.
    pub fn with_group(lib: &EffectLibrary, pack: PackId, id: u32, transform: Mat4, seed: u32, group: u8, variant: u32) -> Option<EffectInstance> {
        let def = lib.effect(pack, id)?;
        EffectInstance::from_def_group(def, pack, transform, seed, group, variant)
    }

    /// Starts a given table (e.g. an `.sst` with the id of an `.est`).
    pub fn from_def(def: &crate::EffectDef, pack: PackId, transform: Mat4, seed: u32) -> Option<EffectInstance> {
        EffectInstance::from_def_group(def, pack, transform, seed, Part::TOP_GROUP, VARIANT_DEFAULT)
    }

    fn from_def_group(def: &crate::EffectDef, pack: PackId, transform: Mat4, seed: u32, group: u8, variant: u32) -> Option<EffectInstance> {
        let id = def.id;
        let records = def.records.clone();
        let pending: Vec<usize> =
            records.iter().enumerate().filter(|(i, r)| r.part.group == group && variant_ok(r, variant) && is_simulated(r) && debug_record_ok(id, *i)).map(|(i, _)| i).collect();
        Some(EffectInstance {
            pack,
            id,
            records,
            transform,
            frame: 0,
            scale: 1.0,
            group,
            variant,
            sub_id: 0xFF,
            alpha: 1.0,
            flags: 0,
            persistent: false,
            screen: None,
            view_proj: None,
            attach: None,
            bone: None,
            local: Mat4::IDENTITY,
            age: 0.0,
            seed,
            pending,
            emitters: Vec::new(),
            children: Vec::new(),
            stopped: false,
            idle: 0.0,
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            lights: Vec::new(),
            sounds: Vec::new(),
        })
    }

    /// Changes the colour set before the effect starts its records (the
    /// pending ones are re-filtered).
    pub fn set_variant(&mut self, variant: u32) {
        self.variant = variant;
        let records = self.records.clone();
        let group = self.group;
        let id = self.id;
        self.pending = records.iter().enumerate().filter(|(i, r)| r.part.group == group && variant_ok(r, variant) && is_simulated(r) && debug_record_ok(id, *i)).map(|(i, _)| i).collect();
    }

    /// Nothing in this effect is simulated (no supported records).
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.emitters.is_empty() && self.children.is_empty()
    }

    /// Number of emitters running.
    pub fn emitter_count(&self) -> usize {
        self.emitters.len() + self.pending.len() + self.children.iter().map(|c| c.emitter_count()).sum::<usize>()
    }

    pub fn particle_count(&self) -> usize {
        self.emitters
            .iter()
            .map(|e| e.particles.iter().map(|p| p.subs.as_ref().map_or(1, |s| s.len())).sum::<usize>())
            .sum::<usize>()
            + self.children.iter().map(|c| c.particle_count()).sum::<usize>()
    }

    /// Everything started, every emitter done, every object and child gone.
    pub fn finished(&self) -> bool {
        (self.pending.is_empty() || self.stopped)
            && self.emitters.iter().all(|e| e.done && e.particles.is_empty())
            && self.children.iter().all(|c| c.finished())
    }

    /// Stops spawning (looping effects end once their objects fade).
    pub fn stop(&mut self) {
        self.stopped = true;
        self.pending.clear();
        for e in &mut self.emitters {
            e.done = true;
        }
        for c in &mut self.children {
            c.stop();
        }
    }

    /// The global effect flags this effect's live type-105 objects set
    /// (`esp105`: bit `FWK[0]` of `0x01B78874` while alive).
    pub fn own_flags(&self) -> u32 {
        let mut f = 0u32;
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) == KindClass::Flag && !e.particles.is_empty() {
                let bit = r.free_work.map_or(0, |w| w.shorts[0]).clamp(0, 31) as u32;
                f |= 1 << bit;
            }
        }
        self.children.iter().fold(f, |a, c| a | c.own_flags())
    }

    /// Lights of the last step (world space).
    pub fn lights(&self, out: &mut Vec<Light>) {
        out.extend_from_slice(&self.lights);
        for c in &self.children {
            c.lights(out);
        }
    }

    /// Sounds started during the last step (drained).
    pub fn take_sounds(&mut self, out: &mut Vec<SoundCue>) {
        out.append(&mut self.sounds);
        for c in &mut self.children {
            c.take_sounds(out);
        }
    }

    /// Effect → world frame of record `r`: its bone (or the caller's) on
    /// the attached character, the character's root for bone -1, else the
    /// effect's own transform.
    pub fn frame_of(&self, r: &RecordDef) -> Mat4 {
        // Bones -4..-13 (`0x00F2D190` flag 0x400, draw layers of
        // `0x009CC5A0`): *inferred* camera-relative (the sky haze of
        // R-00's room effects around the camera).
        if (-13..=-4).contains(&r.part.bone) {
            return Mat4::from_translation(self.eye) * Mat4::from_scale(Vec3::splat(scale_of(&self.transform)));
        }
        let Some(a) = &self.attach else { return self.transform };
        let mut bone = r.part.bone;
        if r.part.group == Part::TOP_GROUP && bone > Part::BONE_FREE {
            if let Some(b) = self.bone {
                bone = b;
            }
        }
        if r.emitter.substeps != 0 {
            bone = Part::BONE_FREE;
        }
        match bone {
            b if b >= 0 => a.bone(b).map_or(self.transform, |m| m * self.local),
            -1 => a.root * self.local,
            _ => self.transform,
        }
    }

    fn next_seed(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        self.seed
    }

    /// Advances one game frame scaled by `dt` (the world time scale).
    pub fn step(&mut self, lib: &EffectLibrary, dt: f32, view: Option<&ViewInfo>) {
        self.lights.clear();
        if let Some(v) = view {
            self.eye = v.eye;
            self.fwd = v.forward;
            self.view_proj = Some(v.view_proj);
        }
        let prev = if self.frame == 0 { -1.0 } else { self.age };
        if self.frame > 0 {
            self.age += dt;
        }
        // `0x00F12490`: start the records whose delay this step crossed.
        if !self.stopped {
            let (age, records) = (self.age, self.records.clone());
            let mut started = Vec::new();
            self.pending.retain(|&i| {
                let d = records[i].emitter.delay as f32;
                if prev < d && d <= age {
                    started.push(i);
                    false
                } else {
                    true
                }
            });
            for i in started {
                let r = &records[i];
                let seed = if r.part.seed != 0 { r.part.seed as u32 * 0x9E37 } else { self.next_seed() };
                let origin = r.emitter_movement.as_ref().map_or(Vec3::ZERO, |m| Vec3::from(m.offset));
                self.emitters.push(EmitterState {
                    record: i,
                    timer: 0.0,
                    emitted: 0.0,
                    done: false,
                    rng: Rng::new(seed.wrapping_mul(31).wrapping_add(i as u32 * 7919)),
                    origin,
                    particles: Vec::new(),
                });
            }
        }
        let scale = self.scale;
        let inst_alpha = self.alpha;
        let records = self.records.clone();
        let frames: Vec<Mat4> = self.emitters.iter().map(|e| self.frame_of(&records[e.record])).collect();
        let mut spawns: Vec<Spawn> = Vec::new();
        let mut lights = Vec::new();
        let mut sounds = Vec::new();
        let (eye, fwd, flags) = (self.eye, self.fwd, self.flags);
        for (e, &m) in self.emitters.iter_mut().zip(&frames) {
            let r = &records[e.record];
            let class = class_of(r.part.kind);
            for p in &mut e.particles {
                step_particle(p, r, dt);
                match class {
                    KindClass::Ambient => {
                        // World positions wrapped into the box around its
                        // centre (`0x00F0DD70`).
                        let c = ambient_centre(r, eye, fwd);
                        if !p.world {
                            p.pos += c;
                            p.world = true;
                        }
                        let (rr, hh) = ambient_box(r);
                        let wrap = |x: f32, h: f32| (x + h).rem_euclid(2.0 * h) - h;
                        let rel = p.pos - c;
                        p.pos = c + Vec3::new(wrap(rel.x, rr), wrap(rel.y, hh), wrap(rel.z, rr));
                    }
                    KindClass::Trail => {
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        let n = trail_samples(r);
                        if let Some(t) = p.trail.as_mut() {
                            t.push_front(world);
                            t.truncate(n);
                        }
                    }
                    KindClass::Spawner | KindClass::SubEffect | KindClass::Flare if !p.fired => {
                        p.fired = true;
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        if let Some(mut s) = spawn_request(r, flags, world, &mut e.rng) {
                            // The child takes the spawner object's own
                            // rotation too (e.g. `pl000f` 420's `esp02` tilts
                            // core 006's slash arc into the swing plane).
                            let q = Quat::from_rotation_z(p.rot.z) * Quat::from_rotation_y(p.rot.y) * Quat::from_rotation_x(p.rot.x);
                            s.frame = m * Mat4::from_quat(q);
                            spawns.push(s);
                        }
                        // `esp01` kills itself once it has spawned.
                        if class == KindClass::Spawner {
                            p.dead = true;
                        }
                    }
                    KindClass::Sound if !p.fired => {
                        p.fired = true;
                        let event = r.free_work.map_or(0, |f| f.u32_at(1));
                        if event != 0 {
                            let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                            sounds.push(SoundCue { event, position: world });
                        }
                    }
                    KindClass::Light => {
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        let a = p.color.w.clamp(0.0, 8.0);
                        if a > 0.01 && p.size.x > 0.0 {
                            lights.push(Light { position: world, color: p.color.truncate() * a * inst_alpha, radius: p.size.x * scale_of(&m) });
                        }
                    }
                    _ => {}
                }
            }
            e.particles.retain(|p| !p.dead && p.alive(r));
            if !e.done {
                emit(e, r, scale, &m, dt);
            }
        }
        self.lights = lights;
        self.sounds.extend(sounds);
        for s in spawns {
            self.start_child(lib, s, view);
        }
        // Flares: follow their source on the screen.
        if let Some(v) = view {
            for c in &mut self.children {
                if let Some(anchor) = c.screen.as_mut() {
                    flare_anchor(v, anchor);
                    c.alpha = anchor.alpha;
                }
            }
        }
        for c in &mut self.children {
            c.flags = self.flags;
            c.step(lib, dt, view);
        }
        self.children.retain(|c| !c.finished());
        // DEVIATION (safety): objects that never end (no lifetime, no fade,
        // no flipbook end) are cleared 10 s after the last emitter stopped;
        // the game ends them with the effect's owner. Owner-managed
        // instances (`persistent`: room `.sst` tables) keep them.
        if !self.persistent && self.pending.is_empty() && self.emitters.iter().all(|e| e.done) {
            self.idle += dt;
            if self.idle > 600.0 {
                self.kill();
            }
        }
        self.frame += 1;
    }

    /// Stops spawning and removes the objects that would never end on their
    /// own (no lifetime, no fade, no flipbook end): the motion that started
    /// the effect is over. DEVIATION / inferred: the engine's `EffectTrack`
    /// bookkeeping is not traced; looping QTE motions otherwise stack their
    /// glows every loop.
    pub fn release(&mut self) {
        let records = self.records.clone();
        // Records still waiting for their start delay play unless they are
        // endless or emit forever.
        self.pending.retain(|&i| !endless(&records[i]) && records[i].emitter.duration != 0);
        for e in &mut self.emitters {
            let r = &records[e.record];
            if r.emitter.duration == 0 {
                e.done = true;
            }
            if endless(r) {
                e.done = true;
                e.particles.clear();
            }
        }
        for c in &mut self.children {
            c.release();
        }
    }

    /// Removes everything at once (the owner is gone).
    pub fn kill(&mut self) {
        self.stopped = true;
        self.pending.clear();
        for e in &mut self.emitters {
            e.done = true;
            e.particles.clear();
        }
        self.children.clear();
    }

    fn start_child(&mut self, lib: &EffectLibrary, s: Spawn, view: Option<&ViewInfo>) {
        let (pack, id) = match s.target {
            Target::OwnGroup => (self.pack, self.id),
            Target::Core(id) => (CORE_PACK, id),
            Target::Own(id) => (self.pack, id),
        };
        let seed = self.next_seed();
        let (rot, scale) = {
            let (sc, rot, _) = s.frame.to_scale_rotation_translation();
            (rot, sc)
        };
        let transform = Mat4::from_scale_rotation_translation(scale, rot, s.at);
        let Some(mut child) = EffectInstance::with_group(lib, pack, id, transform, seed, s.group, self.variant) else { return };
        child.scale = self.scale;
        child.persistent = self.persistent;
        if let Some(params) = s.flare {
            let mut anchor = ScreenAnchor { pixel: Vec2::ZERO, source: s.at, alpha: 0.0, params };
            if let Some(v) = view {
                flare_anchor(v, &mut anchor);
            }
            child.alpha = anchor.alpha;
            child.screen = Some(anchor);
        } else if let Some(a) = self.screen {
            child.screen = Some(a);
        }
        if !child.is_empty() {
            self.children.push(child);
        }
    }

    /// Appends this frame's sprites.
    pub fn sprites(&self, lib: &EffectLibrary, out: &mut Vec<Sprite>) {
        for e in &self.emitters {
            let r = &self.records[e.record];
            let m = self.frame_of(r);
            let ms = scale_of(&m);
            let class = class_of(r.part.kind);
            if !matches!(class, KindClass::Billboard | KindClass::Multi | KindClass::Trail | KindClass::Light | KindClass::Ambient | KindClass::Projected) {
                continue;
            }
            let centre = (class == KindClass::Ambient).then(|| ambient_centre(r, self.eye, self.fwd));
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            // `esp19`: anchored at the projection of the record's frame
            // (*inferred*: the class's draw is not traced; behind the camera
            // nothing is drawn).
            let projected = (class == KindClass::Projected).then(|| {
                let vp = self.view_proj?;
                let c = vp * m.w_axis.truncate().extend(1.0);
                (c.w > 1e-4).then(|| Vec2::new(c.x / c.w * 640.0, c.y / c.w * 360.0))
            });
            if projected == Some(None) {
                continue;
            }
            let projected = projected.flatten();
            let is_screen = self.screen.is_some() || r.part.bone == Part::BONE_SCREEN || projected.is_some();
            for p in &e.particles {
                if p.color.w <= 0.0 || p.size.x <= 0.0 {
                    continue;
                }
                let (texture, mask) = look.keys(r, p);
                let uv = match (p.flip.u, p.flip.v) {
                    (false, false) => [0.0, 0.0, 1.0, 1.0],
                    (true, false) => [1.0, 0.0, 0.0, 1.0],
                    (false, true) => [0.0, 1.0, 1.0, 0.0],
                    (true, true) => [1.0, 1.0, 0.0, 0.0],
                };
                let color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                let (pos, size, space) = if is_screen {
                    // Screen space (`0x00EFD280`): positions and sizes in
                    // units of 100 pixels of the 1280×720 screen, around the
                    // flare's anchor (the screen centre without one).
                    let anchor = projected.or(self.screen.map(|a| a.pixel)).unwrap_or(Vec2::ZERO);
                    let px = if projected.is_some() { anchor + p.pos.truncate() } else { anchor + p.pos.truncate() * 100.0 };
                    (px.extend(0.0), Vec2::new(p.size.x, p.size.x * p.size.y) * 100.0, Space::Screen { source: self.screen.filter(|a| a.params.occlude).map(|a| a.source) })
                } else {
                    let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                    (world, Vec2::new(p.size.x, p.size.x * p.size.y) * ms, Space::World)
                };
                let mut color = color;
                if space == Space::World {
                    if let Some(c) = centre {
                        // `0x00F0DD70` clamps the faded alpha to [0, 1].
                        color.w = (color.w * ambient_alpha(r, pos - c)).clamp(0.0, 1.0);
                    }
                    color.w *= camera_fade(&r.texture, pos, self.eye);
                    // PART+8 0x800 (`0x00EFED20`): × the manager's pitch
                    // fade (`0x00F416F0`: 1 − (|sin pitch| − 0.6) / 0.4).
                    if r.part.flags2 & 0x800 != 0 {
                        let s = self.fwd.normalize_or_zero().y.abs();
                        if s > 0.6 {
                            color.w *= (1.0 - (s.min(1.0) - 0.6) / 0.4).clamp(0.0, 1.0);
                        }
                    }
                    if color.w <= 0.0 {
                        continue;
                    }
                }
                let oriented = r.part.flags & PART_FLAG_ORIENTED != 0 && space == Space::World && class == KindClass::Billboard;
                let axes = oriented.then(|| {
                    // X, then Y, then Z (the MOT convention: Rz·Ry·Rx) in the
                    // record's frame.
                    let q = Quat::from_rotation_z(p.rot.z) * Quat::from_rotation_y(p.rot.y) * Quat::from_rotation_x(p.rot.x);
                    let (_, fr, _) = m.to_scale_rotation_translation();
                    let fr = fr * q;
                    (fr * Vec3::X, fr * Vec3::Y)
                });
                let base = Sprite {
                    position: pos,
                    rotation: if oriented { 0.0 } else { p.rot.z },
                    axes,
                    rate: if look.shimmer { look.rate } else { 0.0 },
                    size,
                    pivot: Vec2::from(r.texture.pivot),
                    color,
                    uv,
                    texture,
                    mask,
                    mask_mode: look.mask_mode,
                    blend: look.blend,
                    // DEVIATION: the ambient haze (`esp07`, no soft flag)
                    // fades into the scene over half its size; hard
                    // intersections of 14 m sprites with the ground showed
                    // as straight lines across the screen.
                    soft: if class == KindClass::Ambient && look.soft == 0.0 { size.x * 0.5 } else { look.soft },
                    space,
                };
                match &p.subs {
                    // Streaks (`ribbons`).
                    Some(_) if class == KindClass::Multi && is_polyline(r) => {}
                    Some(subs) if class == KindClass::Multi => {
                        multi_sprites(r, p, subs, &base, if p.world { Mat4::IDENTITY } else { m }, ms, out);
                    }
                    // Trail objects draw only their strip (`ribbons`).
                    _ if class == KindClass::Trail => {}
                    // DEVIATION: lights (`esp08`) are drawn as glows on the
                    // surfaces within their radius, the way the effect
                    // shader `espshaderpointlight3d` masks a sprite by its
                    // distance to the scene depth (the engine's light
                    // manager is not reproduced).
                    _ if class == KindClass::Light => {
                        let r = base.size.x.max(0.01);
                        out.push(Sprite { size: Vec2::splat(2.0 * r), soft: -r, rotation: 0.0, pivot: Vec2::splat(0.5), ..base });
                    }
                    _ => out.push(base),
                }
            }
        }
        for c in &self.children {
            c.sprites(lib, out);
        }
    }

    /// Appends this frame's trail strips (camera-facing, world space) and
    /// effect models (as world-space triangles).
    pub fn ribbons(&self, lib: &EffectLibrary, eye: Vec3, out: &mut Vec<crate::trail::Ribbon>) {
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) == KindClass::Model {
                self.model_triangles(lib, r, e, eye, out);
                continue;
            }
            if class_of(r.part.kind) == KindClass::Multi && is_polyline(r) && self.screen.is_none() {
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let m = self.frame_of(r);
                let ms = scale_of(&m);
                for p in &e.particles {
                    let Some(subs) = &p.subs else { continue };
                    if p.color.w <= 0.0 || p.size.x <= 0.0 {
                        continue;
                    }
                    let (texture, _) = look.keys(r, p);
                    let mut color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    let at = if p.world { p.pos } else { m.transform_point3(p.pos) };
                    color.w *= camera_fade(&r.texture, at, eye);
                    polyline_ribbons(r, p, subs, if p.world { Mat4::IDENTITY } else { m }, ms, eye, color, texture, look.blend, out);
                }
                continue;
            }
            if class_of(r.part.kind) != KindClass::Trail {
                continue;
            }
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            for p in &e.particles {
                let Some(t) = &p.trail else { continue };
                if t.len() < 2 || p.color.w <= 0.0 {
                    continue;
                }
                let (texture, _) = look.keys(r, p);
                let color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                let width = p.size.x * scale_of(&self.frame_of(r));
                let mut rb = trail_ribbon(t, eye, width, color, texture, look.blend);
                rb.shimmer = look.shimmer.then_some(look.rate);
                out.push(rb);
            }
        }
        for c in &self.children {
            c.ribbons(lib, eye, out);
        }
    }
}

impl EffectInstance {
    /// Effect model objects (`esp12` / `esp60`): the record's model
    /// (`MJSG`) at the object's position, X→Y→Z rotation (with its spin) and
    /// size (x for X / Z, x · y for Y, like the sprites' height), drawn with
    /// the `MJCM` texture, the object's colour × the vertex colour and the
    /// record's blend. Core 339 (Blade Mode's slash: thin half-ring arcs
    /// `0048` sweeping round, blue / orange sets) and the parry ring of core
    /// 006 are such models. DEVIATION (*inferred*): the `ModelShader*`
    /// constants (`MJCM` UV animation, `MJDT` curves) are not traced; the
    /// model is drawn unlit with the fx pass, depth-tested.
    fn model_triangles(&self, lib: &EffectLibrary, r: &RecordDef, e: &EmitterState, eye: Vec3, out: &mut Vec<crate::trail::Ribbon>) {
        use crate::trail::RibbonVertex;
        let Some((model, tex)) = r.model else { return };
        let Some(mesh) = lib.model(self.pack, model) else { return };
        let Some(look) = Look::of(lib, self.pack, r) else { return };
        // The model's own texture (its `.wta` / `.wtp`); `MJCM+0` otherwise.
        let own = (crate::MODEL_TEXTURE | model) as u16;
        let (file, (tp, tf)) = match lib.texture(self.pack, own) {
            Some(t) => (own, t),
            None => match lib.texture(self.pack, tex) {
                Some(t) => (tex, t),
                None => return,
            },
        };
        let texture = TexKey { pack: tp as u16, file, frame: (r.texture.frame as usize % tf.frames.max(1)) as u16 };
        let m = self.frame_of(r);
        let ms = scale_of(&m);
        for p in &e.particles {
            if p.color.w <= 0.0 || p.size.x <= 0.0 {
                continue;
            }
            let mut color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
            let at = if p.world { p.pos } else { m.transform_point3(p.pos) };
            color.w *= camera_fade(&r.texture, at, eye);
            if color.w <= 0.0 {
                continue;
            }
            let q = Quat::from_rotation_z(p.rot.z) * Quat::from_rotation_y(p.rot.y) * Quat::from_rotation_x(p.rot.x);
            let s = Vec3::new(p.size.x, p.size.x * p.size.y, p.size.x);
            let w = if p.world {
                let (_, fr, _) = m.to_scale_rotation_translation();
                Mat4::from_translation(p.pos) * Mat4::from_quat(fr) * Mat4::from_scale_rotation_translation(s * ms, q, Vec3::ZERO)
            } else {
                m * Mat4::from_scale_rotation_translation(s, q, p.pos)
            };
            let mut vertices = Vec::with_capacity(mesh.indices.len());
            for &i in &mesh.indices {
                let i = i as usize;
                let c = mesh.colors[i];
                vertices.push(RibbonVertex {
                    position: w.transform_point3(Vec3::from(mesh.positions[i])),
                    uv: Vec2::from(mesh.uvs[i]),
                    // DEVIATION (*inferred*): the model shader's alpha profile
                    // (`MJCM` / `MJDT`) is not traced; the crescent models'
                    // V runs from their rim (0) to their ridge (~0.75) under a
                    // plain white texture, so the alpha follows V: a soft
                    // blade-edge instead of a solid band.
                    color: color * Vec4::new(c[0], c[1], c[2], c[3] * smoothstep(0.0, 0.75, mesh.uvs[i][1])),
                });
            }
            // DEVIATION (*inferred*): drawn additively (glowing blade arcs as
            // in footage) when the record asks for plain alpha blending.
            let blend = if look.blend == Blend::Alpha { Blend::Additive } else { look.blend };
            let mut rb = crate::trail::Ribbon { vertices, texture, blend, shimmer: None };
            if look.shimmer {
                rb.shimmer = Some(look.rate);
            }
            out.push(rb);
        }
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn scale_of(m: &Mat4) -> f32 {
    m.x_axis.truncate().length()
}

/// Per-record draw parameters.
struct Look {
    tex_pack: PackId,
    frames: usize,
    mask: Option<(PackId, usize)>,
    mask_mode: MaskMode,
    blend: Blend,
    premultiply: bool,
    soft: f32,
    /// Shimmer family (`is_shimmer`): refraction of the frame.
    shimmer: bool,
    /// Its strength (`TEX+0x28`).
    rate: f32,
}

impl Look {
    fn of(lib: &EffectLibrary, pack: PackId, r: &RecordDef) -> Option<Look> {
        let t = &r.texture;
        // DEVIATION: frame-buffer textures (0xFE / 0xFF as the colour
        // texture) are not drawn.
        if (0xFC..0x120).contains(&t.texture) {
            return None;
        }
        let (tex_pack, file) = lib.texture(pack, t.texture)?;
        let masked = r.part.flags & Part::FLAG_MASK_TEXTURE != 0;
        let mask = masked.then(|| lib.texture(pack, t.mask_texture)).flatten().map(|(p, f)| (p, f.frames.max(1)));
        let mask_mode = match mask {
            None => MaskMode::None,
            Some(_) if r.part.flags2 & Part::FLAG2_ALPHA_MASK != 0 => MaskMode::Multiply,
            Some(_) => MaskMode::Replace,
        };
        let soft = if r.part.flags2 & Part::FLAG2_SOFT != 0 && t.soft_range.abs() >= 0.01 { t.soft_range.abs() } else { 0.0 };
        let shimmer = is_shimmer(t);
        Some(Look {
            tex_pack,
            frames: file.frames.max(1),
            mask,
            // The shimmer family takes its alpha from the mask texture
            // (`g_Sampler2` = draw work +0x1C) when the record has one, else
            // from the distortion map itself (`0x00F26B40`).
            mask_mode: match (shimmer, mask.is_some()) {
                (true, true) => MaskMode::ShimmerMask,
                (true, false) => MaskMode::Shimmer,
                _ => mask_mode,
            },
            blend: Blend::from_index(t.blend),
            premultiply: !shimmer && premultiplies(t.blend),
            soft,
            shimmer,
            rate: t.rate,
        })
    }

    fn keys(&self, r: &RecordDef, p: &Particle) -> (TexKey, Option<TexKey>) {
        let frame = (p.frame.round().max(0.0) as usize).min(self.frames - 1);
        let tex = TexKey { pack: self.tex_pack as u16, file: r.texture.texture, frame: frame as u16 };
        let mask = self.mask.map(|(mp, mf)| {
            let f = if r.part.flags & Part::FLAG_MASK_ANIMATES != 0 { frame } else { r.texture.mask_frame as usize };
            TexKey { pack: mp as u16, file: r.texture.mask_texture, frame: (f % mf) as u16 }
        });
        (tex, mask)
    }

    /// The draw colour (`0x00F46F60`): the HDR boost of `MOVE` flag
    /// `0x10000` and the pre-multiplied blends.
    fn color(&self, r: &RecordDef, c: Vec4) -> Vec4 {
        let mut c = c;
        if r.movement.flags & 0x0001_0000 != 0 && c.w > 0.0 {
            let k = (1.0 / c.w) * 0.075 + 1.0;
            c = Vec4::new(c.x * k, c.y * k, c.z * k, c.w);
        }
        if self.premultiply {
            c = Vec4::new(c.x * c.w, c.y * c.w, c.z * c.w, if r.texture.blend == 15 { 1.0 } else { c.w });
        }
        c
    }
}

#[derive(Debug, Clone, Copy)]
enum Target {
    OwnGroup,
    Core(u32),
    Own(u32),
}

#[derive(Debug, Clone, Copy)]
struct Spawn {
    target: Target,
    group: u8,
    at: Vec3,
    /// Started by a flare (`esp18`): the child is drawn in screen space.
    flare: Option<FlareParams>,
    /// The spawner's frame (rotation and scale of the child).
    frame: Mat4,
}

/// What a spawner record starts (`esp01` init `0x00F2D7B0`, `esp02` init
/// `0x00F2DC30`, `esp18` init `0x00F32270`).
fn spawn_request(r: &RecordDef, flags: u32, at: Vec3, rng: &mut Rng) -> Option<Spawn> {
    let f = r.free_work.unwrap_or(mgrr_formats::est::FreeWork { shorts: [0; 16] });
    let s = &f.shorts;
    // The global effect flag a spawner needs (`0x009D4800`: bits 2..6 for
    // the condition values 1..5).
    let gate = |c: i32| (1..=5).contains(&c) && flags & (1u32 << (c + 1)) == 0;
    match class_of(r.part.kind) {
        KindClass::Spawner | KindClass::Flare => {
            if class_of(r.part.kind) == KindClass::Spawner && gate(f.byte(0x13) as i8 as i32) {
                return None;
            }
            // FWK[0] mode: 0 = a group of this effect (FWK[2]); 1 = core
            // effect FWK[1]; 2 = this pack's effect FWK[1] (+ random up to
            // FWK[5], `0x00DDE2D0`).
            let mut id = s[1] as i32;
            if s[5] != 0 && class_of(r.part.kind) == KindClass::Spawner {
                let (a, b) = (s[1] as i32, s[5] as i32);
                if b >= a {
                    id = a + (rng.unit() * (b - a + 1) as f32) as i32;
                }
            }
            let (target, group) = match s[0] {
                0 => {
                    let g = (s[2] & 0xFF) as u8;
                    if g == r.part.group {
                        return None;
                    }
                    (Target::OwnGroup, g)
                }
                1 => (Target::Core(id.max(0) as u32), Part::TOP_GROUP),
                2 => (Target::Own(id.max(0) as u32), Part::TOP_GROUP),
                _ => return None,
            };
            let flare = (class_of(r.part.kind) == KindClass::Flare).then(|| FlareParams {
                sun: f.byte(0x12) == 1,
                offset: Vec3::from(r.movement.offset),
                edge: s[5] as f32,
                far: s[6].max(0) as f32,
                fade_from: s[7].max(0) as f32,
                occlude: r.part.bone < 0,
            });
            Some(Spawn { target, group, at, flare, frame: Mat4::IDENTITY })
        }
        KindClass::SubEffect => {
            // `esp02`: byte 0x13 starts a sub-effect once; FWK[1] picks
            // this effect's group (byte 0x14), a core effect or one of this
            // pack (FWK[2]) — the model attachment itself is not drawn.
            if f.byte(0x13) == 0 || gate(s[6] as i32) {
                return None;
            }
            let target = match s[1] {
                0 => Target::OwnGroup,
                1 => Target::Core(s[2].max(0) as u32),
                _ => Target::Own(s[2].max(0) as u32),
            };
            let group = if matches!(target, Target::OwnGroup) { f.byte(0x14) } else { Part::TOP_GROUP };
            if matches!(target, Target::OwnGroup) && group == r.part.group {
                return None;
            }
            Some(Spawn { target, group, at, flare: None, frame: Mat4::IDENTITY })
        }
        _ => None,
    }
}

/// `esp18` (`0x00F32A90`): the flare follows its source (its own position,
/// or the sun 1000 m from the camera, `0x009CDEB0`) projected to the
/// 1280×720 screen (`0x00EA0000`); it fades in the edge band (FWK[5]) and
/// between the fade-start and maximum distances (FWK[7] / FWK[6]), and is
/// hidden behind the camera; occlusion is tested by the renderer against
/// the scene depth at the source. DEVIATION: the facing-angle limits
/// (FWK[3] / FWK[4]) and the occlusion helpers `0x00EDBF30` / `0x00EDC040`
/// are not reproduced.
fn flare_anchor(v: &ViewInfo, a: &mut ScreenAnchor) {
    let p = a.params;
    if p.sun {
        let Some(sun) = v.sun else {
            a.alpha = 0.0;
            return;
        };
        a.source = v.eye + sun * 1000.0 + p.offset;
    }
    let c = v.view_proj * a.source.extend(1.0);
    if c.w <= 1e-4 {
        a.alpha = 0.0;
        return;
    }
    let ndc = c.truncate() / c.w;
    a.pixel = Vec2::new(ndc.x * 640.0, ndc.y * 360.0);
    let band = |d: f32, half: f32| {
        let (inner, outer) = if p.edge < 0.0 { (half, half * (1.0 - p.edge * 0.01)) } else { (half * (1.0 - p.edge * 0.01).max(0.0), half) };
        if outer <= inner {
            return if d.abs() <= outer { 1.0 } else { 0.0 };
        }
        1.0 - ((d.abs() - inner) / (outer - inner)).clamp(0.0, 1.0)
    };
    let mut alpha = band(a.pixel.x, 640.0) * band(a.pixel.y, 360.0);
    if p.far > 0.0 && !p.sun {
        let d = a.source.distance(v.eye);
        if d > p.far {
            alpha = 0.0;
        } else if p.fade_from > 0.0 && p.fade_from < p.far && d > p.fade_from {
            alpha *= 1.0 - (d - p.fade_from) / (p.far - p.fade_from);
        }
    }
    a.alpha = alpha;
}

/// Strip length of a trail particle: 4 + FWK[0] samples (as `cEspStrip2p`;
/// DEVIATION: `cEspStrip`'s own init `0x00F2DEC0` not traced).
fn trail_samples(r: &RecordDef) -> usize {
    let n = r.free_work.map_or(0, |f| f.shorts[0].max(0) as usize);
    (4 + n).min(64)
}

fn trail_ribbon(t: &VecDeque<Vec3>, eye: Vec3, width: f32, color: Vec4, texture: TexKey, blend: Blend) -> crate::trail::Ribbon {
    use crate::trail::RibbonVertex;
    let n = t.len();
    let pts: Vec<Vec3> = t.iter().copied().collect();
    let mut vertices = Vec::with_capacity(n * 6);
    let side_at = |i: usize| {
        let a = pts[i];
        let dir = if i + 1 < n { pts[i + 1] - a } else { a - pts[i - 1] };
        dir.cross(eye - a).normalize_or_zero() * (width * 0.5)
    };
    let last = (n - 1) as f32;
    for i in 0..n - 1 {
        let (s0, s1) = (side_at(i), side_at(i + 1));
        let (v0, v1) = (i as f32 / last, (i + 1) as f32 / last);
        // DEVIATION: the strip fades toward its tail.
        let c0 = Vec4::new(color.x, color.y, color.z, color.w * (1.0 - v0));
        let c1 = Vec4::new(color.x, color.y, color.z, color.w * (1.0 - v1));
        let a = RibbonVertex { position: pts[i] - s0, uv: Vec2::new(0.0, v0), color: c0 };
        let b = RibbonVertex { position: pts[i] + s0, uv: Vec2::new(1.0, v0), color: c0 };
        let c = RibbonVertex { position: pts[i + 1] - s1, uv: Vec2::new(0.0, v1), color: c1 };
        let d = RibbonVertex { position: pts[i + 1] + s1, uv: Vec2::new(1.0, v1), color: c1 };
        vertices.extend_from_slice(&[a, b, c, b, d, c]);
    }
    crate::trail::Ribbon { vertices, texture, blend, shimmer: None }
}

/// The sub-particles of a multi burst at the object's age (the formula of
/// `espshadermultimoveparticlebillbord.vso`): start delay `rand³ · FWK[1]`,
/// position `rand · extent + (velocity + rand · velocity range) · d(t) +
/// accel · t² / 2` with `d(t) = (1 − drag^t) / (1 − drag)`, size reduced by
/// `rand²`. DEVIATION: the shader constants come from CPU code not traced
/// (`0x00F1BE10` / `0x00F1C960`); they are taken from the record's MOVE.
fn multi_sprites(r: &RecordDef, p: &Particle, subs: &[Sub], base: &Sprite, m: Mat4, ms: f32, out: &mut Vec<Sprite>) {
    let mv = &r.movement;
    let vel = Vec3::from(mv.velocity);
    let range = Vec3::from(mv.velocity_random);
    let ext = Vec3::from(mv.spawn_extent);
    let accel = if mv.flags & Move::FLAG_ACCEL != 0 { Vec3::from(mv.accel) } else { Vec3::ZERO };
    let drag = mv.drag;
    let spin = mv.spin[2].to_radians();
    for s in subs {
        let t = p.age - s.delay;
        if t <= 0.001 {
            continue;
        }
        let d = if (drag - 1.0).abs() < 1e-5 || drag <= 0.0 { t } else { (1.0 - drag.powf(t)) / (1.0 - drag) };
        let local = p.pos + s.pos * ext + (vel + range * s.dir) * d + accel * (0.5 * t * t);
        let mut sp = *base;
        sp.position = m.transform_point3(local);
        sp.size = Vec2::new(p.size.x * s.size, p.size.x * p.size.y * s.size) * ms;
        sp.color.w *= s.alpha;
        sp.rotation = s.phase + spin * t;
        out.push(sp);
    }
}

/// Kind 45's draw selector (`FWK` byte 0x16, `0x00F37C90`: table
/// `0x016DF7D8` = draw types 0x5E / 0x5F): 0 = `espshaderpolyline` (each
/// sub-particle a camera-facing streak along its own trajectory), 1 =
/// `espshaderMultiDirBillbord`.
pub fn is_polyline(r: &RecordDef) -> bool {
    r.part.kind == 45 && r.free_work.is_none_or(|f| f.shorts[11] & 0xFF == 0)
}

/// A sub-particle's position (object space) `t` frames after the burst.
fn sub_position(r: &RecordDef, p: &Particle, s: &Sub, t: f32) -> Vec3 {
    let mv = &r.movement;
    let vel = Vec3::from(mv.velocity);
    let range = Vec3::from(mv.velocity_random);
    let ext = Vec3::from(mv.spawn_extent);
    let accel = if mv.flags & Move::FLAG_ACCEL != 0 { Vec3::from(mv.accel) } else { Vec3::ZERO };
    let drag = mv.drag;
    let t = t.max(0.0);
    let d = if (drag - 1.0).abs() < 1e-5 || drag <= 0.0 { t } else { (1.0 - drag.powf(t)) / (1.0 - drag) };
    p.pos + s.pos * ext + (vel + range * s.dir) * d + accel * (0.5 * t * t)
}

/// `espshaderpolyline.vso`: every sub-particle is a strip through its own
/// positions over the last `L` frames (the vertex's `v0.w` walks back in
/// time), facing the camera (`g_CamVec`), the texture's U across and V
/// along it. *Inferred* constants (the draw-work fill is not traced): `L` =
/// `1 + FWK[3] / 10` frames (the object's `+0x490`) plus a random part up
/// to `FWK[7] / 10`; half width `0.1 · size²` (the shader multiplies the
/// width constant in twice and by ±0.1).
#[allow(clippy::too_many_arguments)]
fn polyline_ribbons(r: &RecordDef, p: &Particle, subs: &[Sub], m: Mat4, ms: f32, eye: Vec3, color: Vec4, texture: TexKey, blend: Blend, out: &mut Vec<crate::trail::Ribbon>) {
    use crate::trail::RibbonVertex;
    let f = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let base_len = (1.0 + f[3] as f32 * 0.1).max(0.3);
    let rand_len = (f[7] as f32 * 0.1).max(0.0);
    let size = p.size.x * ms;
    let half = (0.1 * size * size).max(0.004);
    const SEGMENTS: usize = 4;
    let mut vertices = Vec::with_capacity(subs.len() * SEGMENTS * 6);
    for s in subs {
        let t = p.age - s.delay;
        if t <= 0.001 {
            continue;
        }
        let len = base_len + rand_len * (s.size * 2.0 - 1.0).abs();
        let mut pts = [Vec3::ZERO; SEGMENTS + 1];
        for (k, q) in pts.iter_mut().enumerate() {
            let tk = t - len * k as f32 / SEGMENTS as f32;
            *q = m.transform_point3(sub_position(r, p, s, tk));
        }
        if pts[0].distance_squared(pts[SEGMENTS]) < 1e-8 {
            continue;
        }
        let c = Vec4::new(color.x, color.y, color.z, color.w * s.alpha);
        for k in 0..SEGMENTS {
            let (a, b) = (pts[k], pts[k + 1]);
            let dir = b - a;
            let side = dir.cross(eye - a).normalize_or_zero() * half;
            let (v0, v1) = (k as f32 / SEGMENTS as f32, (k + 1) as f32 / SEGMENTS as f32);
            let w = |q: Vec3, u: f32, v: f32| RibbonVertex { position: q, uv: Vec2::new(u, v), color: c };
            vertices.extend_from_slice(&[w(a - side, 0.0, v0), w(a + side, 1.0, v0), w(b - side, 0.0, v1), w(a + side, 1.0, v0), w(b + side, 1.0, v1), w(b - side, 0.0, v1)]);
        }
    }
    if !vertices.is_empty() {
        out.push(crate::trail::Ribbon { vertices, texture, blend, shimmer: None });
    }
}

/// `0x00F1E9A0`: run spawn events while the timer is due.
fn emit(e: &mut EmitterState, r: &RecordDef, scale: f32, m: &Mat4, dt: f32) {
    let em = &r.emitter;
    e.timer -= dt;
    let mut guard = 0;
    while e.timer <= 0.0 && guard < 64 {
        guard += 1;
        if em.duration != 0 && (em.duration as f32 - 1.0) < e.emitted {
            e.done = true;
            return;
        }
        let mut interval = em.interval as f32 + 0.999_999 + em.interval_random as f32 * e.rng.unit();
        if em.interval_scale != 0 {
            interval *= em.interval_scale as f32;
        }
        if e.timer < -100.0 {
            e.timer = interval;
        } else {
            e.timer += interval;
        }
        e.emitted += interval + 1e-4;
        let extra = if em.count_random > 0 { (e.rng.unit() * (em.count_random as f32 + 1.0)) as i32 } else { 0 };
        let n = (em.count as i32 + extra).max(0) as usize;
        for _ in 0..n {
            if e.particles.len() >= MAX_PARTICLES {
                break;
            }
            let p = spawn(&mut e.rng, r, e.origin, scale, m);
            e.particles.push(p);
        }
    }
}

/// Objects of `r` never end on their own: no lifetime, no fading colour
/// animation, no flipbook that ends.
fn endless(r: &RecordDef) -> bool {
    if r.part.lifetime != 0 {
        return false;
    }
    let m = &r.movement;
    let colour = m.flags & Move::FLAG_COLOR_ANIM != 0 && r.part.flags2 & 0x1000_0000 == 0;
    let fades = colour && (m.color_mode == 1 || m.alpha_decay < 0.999);
    let t = &r.texture;
    let flipbook_ends = t.frame_count != 1 && t.frame_rate > 0 && t.anim_flags & (TexInfo::ANIM_LOOP | TexInfo::ANIM_HOLD) == 0;
    !fades && !flipbook_ends
}

/// `esp07` box: half sizes (R, H) from FWK[1] / FWK[2].
fn ambient_box(r: &RecordDef) -> (f32, f32) {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let rr = (s[1] as f32).max(0.01);
    (rr, rr + rr * s[2] as f32 / 100.0)
}

/// `esp07` (`0x00F0DD70`): the box centre (FWK[0] m ahead of the camera,
/// horizontally, + FVWK[0..2]) and the alpha of a particle at `p` (relative
/// to the centre): full within (1 − FWK[3] / 100) · R, gone at R.
fn ambient_centre(r: &RecordDef, eye: Vec3, fwd: Vec3) -> Vec3 {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::Z);
    let off = r.free_vec.map_or(Vec3::ZERO, |v| Vec3::new(v[0], v[1], v[2]));
    eye + flat * s[0] as f32 + off
}

fn ambient_alpha(r: &RecordDef, p: Vec3) -> f32 {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let (rr, _) = ambient_box(r);
    let full = (1.0 - s[3] as f32 / 100.0) * rr;
    let d = p.length();
    if d <= full {
        1.0
    } else if d >= rr || rr <= full {
        0.0
    } else {
        (rr - d) / (rr - full)
    }
}

/// Camera-distance fades of `TEX` (`0x00EDBF30` near, `0x00EDC040` far).
fn camera_fade(t: &TexInfo, pos: Vec3, eye: Vec3) -> f32 {
    let d = pos.distance(eye);
    let mut a = 1.0;
    if t.near + t.near_len != 0.0 {
        if d < t.near {
            a = 0.0;
        } else if d < t.near + t.near_len && t.near_len > 0.0 {
            a = (d - t.near) / t.near_len;
        }
    }
    if t.far_start + t.far_end != 0.0 && t.far_end > 0.0 {
        if d > t.far_end {
            a = 0.0;
        } else if d > t.far_start && t.far_end > t.far_start {
            a *= 1.0 - (d - t.far_start) / (t.far_end - t.far_start);
        }
    }
    a
}

fn rand3(rng: &mut Rng, base: [f32; 3], range: [f32; 3]) -> Vec3 {
    Vec3::new(base[0] + rng.signed() * range[0], base[1] + rng.signed() * range[1], base[2] + rng.signed() * range[2])
}

/// `0x00EDCEA0` (+ `0x00F119C0`, `0x00ED4FF0`): initial object state.
fn spawn(rng: &mut Rng, r: &RecordDef, origin: Vec3, scale: f32, m: &Mat4) -> Particle {
    let mv = &r.movement;
    let ext = Vec3::from(mv.spawn_extent);
    let shape = match mv.spawn_shape {
        0 => Vec3::new(rng.signed(), rng.signed(), rng.signed()) * ext,
        // DEVIATION: shapes 1–6 are sphere / hemisphere / disc variants
        // with different radial distributions; approximated by a uniform
        // direction scaled by a random radius.
        _ => {
            let z = rng.signed();
            let a = rng.unit() * std::f32::consts::TAU;
            let s = (1.0 - z * z).max(0.0).sqrt();
            Vec3::new(s * a.cos(), z, s * a.sin()) * ext * rng.unit().sqrt()
        }
    };
    let class = class_of(r.part.kind);
    // Multi bursts use the spawn box and velocity per sub-particle.
    let (pos, vel) = if class == KindClass::Multi {
        (origin + Vec3::from(mv.offset) * scale, Vec3::ZERO)
    } else if class == KindClass::Ambient {
        // `esp07` (`0x00F2F020`): anywhere in the box ±R × ±H × ±R around
        // its centre (R = FWK[1], H = R · (1 + FWK[2] / 100)).
        let (rr, hh) = ambient_box(r);
        (Vec3::new(rng.signed() * rr, rng.signed() * hh, rng.signed() * rr), rand3(rng, mv.velocity, mv.velocity_random) * scale)
    } else {
        let pos = origin + (Vec3::from(mv.offset) + shape) * scale;
        let vel = if mv.flags & Move::FLAG_POLAR_VELOCITY != 0 {
            // Polar form (0x00EDCEA0, flag 0x20000): speed w7 ± w10 along +X,
            // rotated by random angles ± w11 / ± w12 and then by the base
            // angles w8 / w9; angles are in units of 1000° (constant 17.4533
            // = 1000·π/180 at 0x016DF430). DEVIATION: the euler order of the
            // engine helper 0x00DDC1D0 (mode 3) is assumed to be Y·Z.
            const K: f32 = 17.453_293;
            let speed = mv.velocity[0] + rng.signed() * mv.velocity_random[0];
            let a = rng.signed() * mv.velocity_random[1] * K;
            let b = rng.signed() * mv.velocity_random[2] * K;
            let spread = Quat::from_rotation_y(a) * Quat::from_rotation_z(b);
            let base = Quat::from_rotation_y(mv.velocity[1] * K) * Quat::from_rotation_z(mv.velocity[2] * K);
            base * (spread * Vec3::new(speed, 0.0, 0.0)) * scale
        } else {
            rand3(rng, mv.velocity, mv.velocity_random) * scale
        };
        (pos, vel)
    };
    let deg = std::f32::consts::PI / 180.0;
    let rot = rand3(rng, mv.rotation, mv.rotation_random) * deg;
    let spin = rand3(rng, mv.spin, mv.spin_random) * deg;
    let size = Vec2::new(mv.size[0] + rng.signed() * mv.size_random[0], mv.size[1] + rng.signed() * mv.size_random[1]);
    let size = Vec2::new(size.x * scale, size.y);
    let size_vel = Vec2::new(
        mv.size_velocity[0] + rng.unit() * mv.size_velocity_random[0],
        mv.size_velocity[1] + rng.unit() * mv.size_velocity_random[1],
    );
    let mut color = Vec4::from(mv.color);
    for i in 0..4 {
        color[i] += rng.signed() * mv.color_random[i];
    }
    let alpha_decay = mv.alpha_decay - rng.unit() * mv.alpha_decay_random;
    let base_color = color;
    if mv.fade_in > 0 {
        color.w = 0.0;
    }
    // UV flips (`0x00F2D190`: PART+4 0x20000 / 0x10000, a coin each).
    let flip = Flip {
        u: r.part.flags & Part::FLAG_FLIP_U != 0 && rng.signed() < 0.0,
        v: r.part.flags & Part::FLAG_FLIP_V != 0 && rng.signed() < 0.0,
    };
    // Flipbook (`0x00ED4FF0`): start + random, end from the frame count,
    // speed TEX+0x1C × 0.01 (+ TEX+0x51 × 0.01 × rand).
    let t = &r.texture;
    let frames = r.frames.max(1) as u16;
    let mut start = t.frame as u16;
    if t.frame_random != 0 {
        start += ((t.frame_random as f32 + 1.0) * rng.unit() * 0.999).round() as u16;
    }
    let start = start.min(frames - 1);
    let end = if t.frame_count == 0 { frames - 1 } else { (t.frame as u16 + t.frame_count as u16).saturating_sub(1).min(frames - 1) };
    let mut speed = t.frame_rate as f32 * 0.01;
    if t.speed_random != 0 {
        speed += t.speed_random as f32 * 0.01 * rng.unit();
    }
    // Free (world-space) objects (`0x00EFCBB0`: EMIF+0x10 or bone -2) keep
    // their spawn transform.
    let world = (r.emitter.substeps != 0 || r.part.bone == Part::BONE_FREE) && r.part.bone != Part::BONE_SCREEN;
    let (pos, vel) = if world { (m.transform_point3(pos), m.transform_vector3(vel)) } else { (pos, vel) };
    let trail = (class == KindClass::Trail).then(VecDeque::new);
    let subs = (class == KindClass::Multi).then(|| {
        let f = r.free_work.unwrap_or(mgrr_formats::est::FreeWork { shorts: [0; 16] });
        let n = (f.shorts[0].max(1) as usize).min(MAX_SUBS);
        let spread = f.shorts[1].max(0) as f32;
        (0..n)
            .map(|_| {
                let d = rng.unit();
                Sub {
                    pos: Vec3::new(rng.signed(), rng.signed(), rng.signed()),
                    dir: Vec3::new(rng.signed(), rng.signed(), rng.signed()),
                    delay: d * d * d * spread,
                    size: 1.0 - {
                        let s = rng.unit();
                        s * s * 0.5
                    },
                    alpha: 1.0,
                    phase: rng.signed() * std::f32::consts::PI,
                }
            })
            .collect()
    });
    Particle {
        pos,
        vel,
        age: 0.0,
        rot,
        spin,
        size,
        base_size: size,
        size_vel: size_vel * Vec2::new(scale, 1.0),
        color,
        base_color,
        alpha_decay,
        color_t: 0.0,
        size_t: 0.0,
        faded_in: mv.fade_in <= 0,
        frame: start as f32,
        frame_end: end,
        frame_speed: speed,
        flip,
        world,
        dead: false,
        fired: false,
        trail,
        subs,
    }
}

impl Particle {
    /// `0x00EDB1A0` lifetime and `0x00EF9A10` alpha threshold.
    fn alive(&self, r: &RecordDef) -> bool {
        if r.part.lifetime != 0 && self.age > r.part.lifetime as f32 {
            return false;
        }
        let m = &r.movement;
        let colour_anim = m.flags & Move::FLAG_COLOR_ANIM != 0 && r.part.flags2 & 0x1000_0000 == 0;
        // Alpha below 0.01 after the fade-in kills the particle.
        !(colour_anim && self.faded_in && self.color.w < 0.01)
    }
}

/// Interpolates a key curve: times are fractions of `duration`.
fn curve<T: Copy + std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>>(t: f32, duration: f32, times: &[f32], values: &[T]) -> T {
    let mut prev_t = 0.0;
    let mut prev = values[0];
    for (k, (&tk, &v)) in times.iter().zip(values).enumerate() {
        let kt = tk * duration;
        if t <= kt {
            let span = kt - prev_t;
            let f = if span == 0.0 { 0.0 } else { (t - prev_t) / span };
            return prev * (1.0 - f) + v * f;
        }
        prev_t = kt;
        prev = values[k];
    }
    prev
}

fn advance_clock(clock: &mut f32, duration: f32, dt: f32) {
    *clock = (*clock + dt).min(duration);
}

/// One step of an object (`0x00F0B160` + `0x00EDFDA0`).
fn step_particle(p: &mut Particle, r: &RecordDef, dt: f32) {
    let m = &r.movement;
    p.age += dt;
    // 0x00EF8770: acceleration after its delay, drag, then move.
    if m.flags & Move::FLAG_ACCEL != 0 && m.accel_delay as f32 <= p.age {
        p.vel += Vec3::from(m.accel) * dt;
    }
    if m.drag != 1.0 {
        p.vel *= m.drag.max(0.0).powf(dt);
    }
    if p.subs.is_none() {
        p.pos += p.vel * dt;
    }
    // 0x00EF96E0: spin with its own drag.
    if m.flags & Move::FLAG_SPIN != 0 {
        if m.spin_drag != 1.0 {
            p.spin *= m.spin_drag.max(0.0).powf(dt);
        }
        p.rot += p.spin * dt;
    }
    // 0x00EFA0D0: size.
    if m.flags & Move::FLAG_SIZE_ANIM != 0 {
        match m.size_mode {
            0 => {
                p.size_vel *= Vec2::from(m.size_damping).max(Vec2::ZERO).powf(dt);
                p.size += p.size_vel * dt;
            }
            1 => {
                let dur = if m.size_curve_frames != 0 { m.size_curve_frames as f32 } else { r.part.lifetime.max(1) as f32 };
                advance_clock(&mut p.size_t, dur, dt);
                let v = curve(p.size_t, dur, &m.size_curve_times, &m.size_curve_values);
                p.size = Vec2::new(p.base_size.x * v, p.base_size.y * v);
            }
            _ => {}
        }
        p.size = p.size.max(Vec2::ZERO);
    }
    // 0x00EDFDA0: flipbook — no advance before TEX+0x27 frames or for a
    // single frame; past the end loop (bit 31), hold (bit 30) or die.
    let t = &r.texture;
    if t.frame as u16 != p.frame_end && p.age > t.frame_delay as f32 {
        p.frame += p.frame_speed * dt;
        let cur = p.frame.round();
        let frames = r.frames.max(1) as f32;
        if cur > p.frame_end as f32 || cur >= frames {
            if t.anim_flags & TexInfo::ANIM_HOLD != 0 {
                p.frame = if p.frame_end == 0 { frames - 1.0 } else { p.frame_end as f32 };
            } else if t.anim_flags & TexInfo::ANIM_LOOP != 0 {
                p.frame = t.frame as f32;
                if frames <= p.frame {
                    p.frame = frames - 1.0;
                }
            } else {
                p.dead = true;
            }
        }
    }
    // 0x00F0AEF0: fade-in, then the colour mode.
    if m.flags & Move::FLAG_COLOR_ANIM != 0 && r.part.flags2 & 0x1000_0000 == 0 {
        let fade_in = m.fade_in as f32;
        let tt = p.age;
        if tt <= fade_in {
            p.color.w = tt / fade_in * p.base_color.w;
            return;
        }
        if !p.faded_in {
            p.faded_in = true;
            p.color.w = p.base_color.w;
            return;
        }
        match m.color_mode {
            0 => {
                let hold = m.hold as f32 + fade_in;
                if hold < tt && p.alpha_decay != 1.0 {
                    p.color.w *= p.alpha_decay.max(0.0).powf(dt);
                }
                let rgb_delay = m.rgb_decay_delay as f32 + fade_in;
                if rgb_delay < tt {
                    p.color.x *= m.rgb_decay[0].max(0.0).powf(dt);
                    p.color.y *= m.rgb_decay[1].max(0.0).powf(dt);
                    p.color.z *= m.rgb_decay[2].max(0.0).powf(dt);
                }
            }
            1 => {
                let dur = if m.color_curve_frames != 0 { m.color_curve_frames as f32 } else { r.part.lifetime.max(1) as f32 };
                advance_clock(&mut p.color_t, dur, dt);
                let keys: [Vec4; 4] = std::array::from_fn(|i| Vec4::from(m.color_curve[i]));
                let c = curve(p.color_t, dur, &m.color_curve_times, &keys);
                p.color = p.base_color * c;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::est::{Emitter, TexInfo};

    fn record(duration: u16, count: u16, interval: u16) -> RecordDef {
        let mut mv = Move::from_bytes(&[0u8; 0x180]);
        mv.flags = Move::FLAG_ACCEL | Move::FLAG_COLOR_ANIM;
        mv.size = [1.0, 1.0];
        mv.drag = 1.0;
        mv.color = [1.0, 1.0, 1.0, 1.0];
        mv.alpha_decay = 0.9;
        mv.accel = [0.0, -0.01, 0.0];
        mv.velocity = [0.0, 0.1, 0.0];
        let mut em = Emitter::from_bytes(&[0u8; 0x30]);
        em.count = count;
        em.interval = interval;
        em.duration = duration;
        let mut part = Part::from_bytes(&[0u8; 0x40]);
        part.group = Part::TOP_GROUP;
        RecordDef {
            part,
            movement: mv,
            emitter: em,
            texture: TexInfo::from_bytes(&[0u8; 0xB0]),
            emitter_movement: None,
            free_work: None,
            free_vec: None,
            model: None,
            frames: 1,
        }
    }

    fn instance(records: Vec<RecordDef>) -> EffectInstance {
        let pending = (0..records.len()).collect();
        EffectInstance {
            pack: 0,
            id: 0,
            records: Arc::new(records),
            transform: Mat4::IDENTITY,
            frame: 0,
            scale: 1.0,
            group: Part::TOP_GROUP,
            variant: VARIANT_DEFAULT,
            sub_id: 0xFF,
            alpha: 1.0,
            flags: 0,
            persistent: false,
            screen: None,
            view_proj: None,
            attach: None,
            bone: None,
            local: Mat4::IDENTITY,
            age: 0.0,
            seed: 1,
            pending,
            emitters: Vec::new(),
            children: Vec::new(),
            stopped: false,
            idle: 0.0,
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            lights: Vec::new(),
            sounds: Vec::new(),
        }
    }

    fn lib() -> EffectLibrary {
        EffectLibrary::default()
    }

    #[test]
    fn one_burst_then_fade() {
        let lib = lib();
        let mut fx = instance(vec![record(1, 5, 0)]);
        fx.step(&lib, 1.0, None);
        assert_eq!(fx.particle_count(), 5);
        for _ in 0..10 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 5, "single burst only");
        let y = fx.emitters[0].particles[0].pos.y;
        assert!(y > 0.0);
        for _ in 0..200 {
            fx.step(&lib, 1.0, None);
        }
        assert!(fx.finished(), "alpha 0.9^n drops below 0.01 and the emitter is done");
    }

    #[test]
    fn continuous_interval() {
        let lib = lib();
        // interval 2 -> an event every 3 frames.
        let mut fx = instance(vec![record(0, 1, 2)]);
        for _ in 0..30 {
            fx.step(&lib, 1.0, None);
        }
        let n = fx.particle_count();
        assert!((9..=11).contains(&n), "{n}");
        assert!(!fx.finished());
    }

    #[test]
    fn start_delay_and_groups() {
        let lib = lib();
        let mut late = record(1, 1, 0);
        late.emitter.delay = 10;
        let mut child = record(1, 3, 0);
        child.part.group = 4;
        let mut fx = instance(vec![late, child]);
        // Only top-level records start.
        fx.pending.retain(|&i| fx.records[i].part.group == Part::TOP_GROUP);
        for _ in 0..10 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.emitters.len(), 0, "not started before frame 10");
        fx.step(&lib, 1.0, None);
        assert_eq!(fx.emitters.len(), 1);
        fx.step(&lib, 1.0, None);
        assert_eq!(fx.particle_count(), 1);
    }

    #[test]
    fn flipbook_dies_at_end() {
        let lib = lib();
        let mut r = record(1, 1, 0);
        r.movement.alpha_decay = 1.0;
        r.frames = 4;
        r.texture.frame_rate = 100; // one frame per game frame
        let mut fx = instance(vec![r.clone()]);
        for _ in 0..3 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 1);
        for _ in 0..4 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 0, "no loop / hold: the object dies after its last frame");
        r.texture.anim_flags = TexInfo::ANIM_LOOP;
        let mut fx = instance(vec![r]);
        for _ in 0..20 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 1, "looping flipbook keeps it");
    }

    #[test]
    fn blend_table() {
        assert_eq!(Blend::from_index(0), Blend::Alpha);
        assert_eq!(Blend::from_index(1), Blend::Additive);
        assert_eq!(Blend::from_index(2), Blend::Subtract);
        assert!(premultiplies(3) && !premultiplies(1));
    }
}
