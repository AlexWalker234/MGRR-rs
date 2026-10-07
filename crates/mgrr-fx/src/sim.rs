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

use crate::esp::{self, Blocks, Esp, StepCtx};
use crate::esp_attr::{AttrCall, AttrProxy};
use crate::esp_debris::{DebrisProxy, RayFn};
use crate::esp_beam::BeamProxy;
use crate::esp_strip::StripProxy;
use crate::esp_tile::TileProxy;
use crate::esp_trail::TrailProxy;
use crate::esp_flare::FlareProxy;
use crate::esp_light::LightProxy;
use crate::esp_model::{ModelBlocks, ModelDraw, ModelProxy, ShellDraw, ShellProxy};
use crate::esp_screen::ScreenProxy;
use crate::esp_shake::{ShakeProxy, ShakeRequest as EspShake};
use crate::esp_multi::{Multi, MultiDraw};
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
    /// The game's draw work: the draw type (its shader, `esp::DRAW_SHADERS`)
    /// and constants, for the renderer running the game's effect shaders.
    /// `None` = drawn by the stand-in shader.
    pub draw: Option<esp::DrawWork>,
    /// The second frame of a texture-blended flipbook (`+0x20`).
    pub blend_texture: Option<TexKey>,
    /// The texture repeats at one texel per screen pixel (screen-space
    /// type 13, the Blade Mode hexagon frame: *inferred*); the mask still
    /// spans the quad.
    pub tile: bool,
}

/// `PART+4` bit: the quad is oriented by the object's 3D rotation (278 of
/// the 331 core billboard records with it have X / Y rotations or spins,
/// 14 of the 904 without).
pub const PART_FLAG_ORIENTED: u32 = 0x0010_0000;

/// One GPU multi-particle draw: the draw work, its textures and blend.
#[derive(Debug, Clone, Copy)]
pub struct MultiOut {
    pub draw: MultiDraw,
    pub texture: TexKey,
    pub mask: Option<TexKey>,
    pub blend: Blend,
    /// The plain draw work (flags, address modes).
    pub work: esp::DrawWork,
}

/// A point light an effect carries (PART type 8, `esp08`).
#[derive(Debug, Clone, Copy)]
pub struct Light {
    pub position: Vec3,
    pub color: Vec3,
    pub radius: f32,
}

/// A sound of an `esp25` object (init `0x00F34D30`, update `0x00F18B70`):
/// the Wwise event id is `(FWK s0 · 10000 + s1) · 10000 + s2` (the decimal
/// digits of the id split in three; e.g. em0200's `em0200_se_dmg_spark`
/// 1855810879 = 18 / 5581 / 879), posted once at the object's world
/// position (`0x00E5E130`) on its sound object; with `FWK` s3 = 1 the
/// object lives on and moves its sound (`0x00E58E40`) every update
/// (`post` false), else it ends after posting.
#[derive(Debug, Clone, Copy)]
pub struct SoundCue {
    pub event: u32,
    pub position: Vec3,
    /// The object's own sound object (unique per `esp25` object).
    pub object: u64,
    /// Post the event (first update) or only move the object.
    pub post: bool,
}

/// `esp25`'s fields: (event, follow, owner-gated); `None` = the init fails
/// (no id, s3 > 1, byte 0x10 without `PART+0x10` = −1).
fn sound_params(r: &RecordDef) -> Option<(u32, bool, bool)> {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let id = (s[0] as i32).wrapping_mul(10000).wrapping_add(s[1] as i32).wrapping_mul(10000).wrapping_add(s[2] as i32) as u32;
    let follow = s[3] as i32;
    let gated = r.free_work.is_some_and(|f| f.byte(0x10) != 0);
    let detach = esp::Blk(r.raw.block(0).unwrap_or(&[])).s(0x10);
    if id == 0 || follow > 1 || (gated && detach != -1) {
        return None;
    }
    Some((id, follow != 0, gated))
}

/// Sound objects of `esp25` objects (`SoundCue::object`).
static SOUND_OBJECTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A camera-shake request of an `esp20` object (update `0x00F17840` →
/// `cCameraShake` request `0x00DB1FC0`), made every frame the object lives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShakeRequest {
    /// Amplitude: the object's alpha × the distance falloff × the
    /// instance alpha (`+0x25C · local_3c · +0x124`).
    pub amplitude: f32,
    /// Half period in frames: the object's width × 3.0 × the falloff
    /// (`+0x250 · 3.0 · local_3c`).
    pub period: f32,
    /// `FWK` byte 0: a request below the running shake's priority is
    /// dropped.
    pub priority: i8,
    /// `FWK` byte 4 = 1: an axis shake (`0x00DA39C0`): eye and target
    /// offsets for this frame (camera-yaw space: x right, y up, z ahead) =
    /// the object's `PSSA` / `RTSA` sine animations × the amplitude
    /// (`+0x170` / `+0x1C0`; *inferred*: the sine evaluation).
    pub axis: Option<(Vec3, Vec3)>,
}

/// A screen post effect of an `esp09` object (`0x00F2F550` / `0x00F14960`,
/// drawn by `espshaderscreenblur`): a zoom blur of the frame around
/// `centre` (UV, y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenBlur {
    pub centre: Vec2,
    /// The object's colour (`g_MatrialColor`; alpha = blend weight).
    pub color: Vec4,
    /// The object's width (screen units of 100 px for bone -3).
    pub size: f32,
}

/// The camera, for screen-space flares and trails.
#[derive(Debug, Clone, Copy)]
pub struct ViewInfo {
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub forward: Vec3,
    /// Camera axes in world space (the billboard basis, `0x00F0CCE0`).
    pub right: Vec3,
    pub up: Vec3,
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
    /// 41 / 45: GPU multi-particle objects translated (`esp_multi`): drawn by
    /// the game's shaders over the static particle sets.
    MultiGpu,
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
    /// 12: effect models (`esp_model::ModelProxy`, `MJ*` blocks); handed to
    /// the model renderer (`models`).
    Model,
    /// 60: a shell pass over the model the object is attached to
    /// (`esp_model::ShellProxy`); handed to the owner's renderer (`shells`).
    Shell,
    /// 114 (`0x009D94E0` / `0x009D95D0`, no draw): while the camera is
    /// within `FVWK` f0 m (0 = anywhere) it requests the global value
    /// `FWK` s0 (0..2) at priority s1 (`0x009CF120`: the frame's highest
    /// priority wins; `0x009F3EC0` stores it in `0x01BE5568`, which phase
    /// scripts also set; its reader is not found). `global_value`.
    GlobalValue,
    /// 32: bouncing debris models (`esp_debris::DebrisProxy`); drawn as
    /// effect models (`models`).
    Debris,
    /// 5 / 6 / 21 / 34: `cEspStrip2p` strips translated
    /// (`esp_strip::StripProxy`: 5 two points, 6 a bone chain, 21 a
    /// camera-facing trail, 34 the object's Y axis), drawn as ribbons.
    Strip,
    /// 28: a beam from its bone to a ray hit (`esp_beam::BeamProxy`, RAY's
    /// lasers), drawn as a camera-facing band.
    Beam,
    /// 19: screen-space sprites anchored at the projection of their frame's
    /// origin (`esp19`): the enemies' attack warnings (core 320 / 319 red,
    /// 318 yellow, started by `esp02` on the head bone from the attack
    /// motions' `EffectTrack`): a bright point, long horizontal lines sweeping
    /// out (positions and velocities in pixels, sizes in 100 px), a wide tint.
    Projected,
    /// 104: an attribute call (`esp_attr`): asks the game for the effect of
    /// an `EffectAttr.bxm` call on the surface below (`take_attr_calls`).
    AttrCall,
    /// 20: the camera shake (`esp_shake`; `shakes`).
    Shake,
    /// 9: a full-screen overlay, mostly the radial screen blur (`esp_screen`).
    Overlay,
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
        41 | 45 => KindClass::MultiGpu,
        104 => KindClass::AttrCall,
        20 => KindClass::Shake,
        9 => KindClass::Overlay,
        40 | 42 | 43 | 46 | 48 => KindClass::Multi,
        1 => KindClass::Spawner,
        2 => KindClass::SubEffect,
        18 => KindClass::Flare,
        8 => KindClass::Light,
        25 => KindClass::Sound,
        105 => KindClass::Flag,
        // 11 (`0x00F38C30` / `0x00F22F80` → `0x00F15360`) runs type 12's code
        // on a class 0x10 bytes larger (its jack at `+0x460`).
        11 | 12 => KindClass::Model,
        60 => KindClass::Shell,
        114 => KindClass::GlobalValue,
        32 => KindClass::Debris,
        5 | 6 | 21 | 34 => KindClass::Strip,
        28 => KindClass::Beam,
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
        && !matches!(class_of(r.part.kind), KindClass::Unsupported)
        // Effect models: those with a model block (`MJSG`) are drawn.
        && !(matches!(class_of(r.part.kind), KindClass::Model | KindClass::Shell) && r.model.is_none())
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

/// An emitted object: the translated `cEsp` state (`esp::Esp`) plus what
/// the classes not translated yet keep (trail history, burst
/// sub-particles). The other fields mirror the object after each step for
/// the drawing code: world position, drawn rotation, size (x, y / x),
/// colour, frame.
#[derive(Debug, Clone)]
struct Particle {
    esp: Esp,
    /// The multi-particle state (`KindClass::MultiGpu`).
    multi: Option<Multi>,
    /// The attribute-call state (`KindClass::AttrCall`).
    attr: Option<AttrProxy>,
    /// The camera-shake state (`KindClass::Shake`).
    shake: Option<ShakeProxy>,
    /// The screen overlay / blur state (`KindClass::Overlay`).
    overlay: Option<ScreenProxy>,
    /// The lens-flare state (`KindClass::Flare`).
    flare: Option<FlareProxy>,
    /// The light state (`KindClass::Light`).
    light: Option<LightProxy>,
    /// The effect model state (`KindClass::Model`, type 12).
    model: Option<ModelProxy>,
    /// The shell state (`KindClass::Shell`, type 60).
    shell: Option<ShellProxy>,
    /// The debris state (`KindClass::Debris`, type 32).
    debris: Option<DebrisProxy>,
    /// The strip state (`KindClass::Strip`, types 5 / 34).
    strip: Option<StripProxy>,
    /// The beam state (`KindClass::Beam`, type 28).
    beam: Option<BeamProxy>,
    /// The tiled / border-faded quad (type 13).
    tile: Option<TileProxy>,
    /// `esp25`: its sound object.
    sound_obj: u64,
    /// The translated `cEspStrip` (types 3 / 24).
    trail2: Option<TrailProxy>,
    /// `esp19` mode 1: the followed bone's world position (`+0x460`) and
    /// whether it stopped following (`+0x470` = 2).
    anchor: Option<Vec3>,
    anchor_frozen: bool,
    pos: Vec3,
    age: f32,
    rot: Vec3,
    size: Vec2,
    color: Vec4,
    frame: f32,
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

impl Particle {
    /// Mirrors the object's state into the drawing fields.
    fn sync(&mut self) {
        let o = &self.esp;
        self.world = o.bone != Part::BONE_SCREEN;
        self.pos = o.wpos.truncate();
        self.age = o.age;
        self.rot = o.wrot.truncate();
        let x = o.draw_size.x;
        self.size = Vec2::new(x, if x != 0.0 { o.draw_size.y / x } else { 0.0 });
        self.color = o.col;
        self.frame = o.frame as f32;
        self.flip = Flip { u: o.f38 & 0x8_0000 != 0, v: o.f38 & 0x4_0000 != 0 };
        self.dead = o.dead();
    }
}

#[derive(Debug, Clone)]
struct EmitterState {
    record: usize,
    /// The translated record emitter (`espEmt<EMIF+4>`).
    emt: esp::Emitter,
    /// The bone the record's objects follow, when the effect is attached.
    bone: Option<i16>,
    done: bool,
    /// Generator of the parts not translated yet (spawner choices, burst
    /// sub-particles).
    rng: Rng,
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

/// One effect model to draw this step (`esp12`): the pack whose model list
/// holds `draw.model` (own pack or core) and what the model renderer needs
/// (`esp_model::ModelDraw`).
#[derive(Debug, Clone)]
pub struct ModelOut {
    pub pack: PackId,
    /// The pack the effect's textures are looked up in first (then core).
    pub effect_pack: PackId,
    pub draw: ModelDraw,
    /// The record's blend (`TEX+0x25`), for the stand-in drawing only.
    pub blend: Blend,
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
    /// The owner ends this instance (room `.sst` tables, ended by their
    /// area): not reported by the endless-object diagnostic; inherited by
    /// children.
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
    /// The instance's generator (`+0x114`) and the seed handed to started
    /// records (`+0x4D0`).
    rng: esp::EspRng,
    seed_acc: u32,
    /// Camera axes of the last step (billboards).
    cam_right: Vec3,
    cam_up: Vec3,
    /// Unit vector toward the sun of the last step (sun flares).
    sun: Option<Vec3>,
    /// Records not started yet (start delay not reached).
    pending: Vec<usize>,
    emitters: Vec<EmitterState>,
    children: Vec<EffectInstance>,
    stopped: bool,
    /// Attribute calls of type-104 objects not yet taken (`take_attr_calls`).
    attr_calls: Vec<AttrCall>,
    /// Frames since every emitter stopped.
    idle: f32,
    /// The camera position / forward of the last step (camera-relative
    /// records, distance fades).
    eye: Vec3,
    fwd: Vec3,
    /// Lights and sounds of the last step.
    lights: Vec<Light>,
    sounds: Vec<SoundCue>,
    /// Camera shakes and screen blurs of the last step.
    shakes: Vec<ShakeRequest>,
    blurs: Vec<ScreenBlur>,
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
            rng: esp::EspRng(seed),
            seed_acc: seed,
            cam_right: Vec3::X,
            cam_up: Vec3::Y,
            sun: None,
            pending,
            emitters: Vec::new(),
            children: Vec::new(),
            stopped: false,
            attr_calls: Vec::new(),
            idle: 0.0,
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            lights: Vec::new(),
            sounds: Vec::new(),
            shakes: Vec::new(),
            blurs: Vec::new(),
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

    /// The global value the live type-114 objects request this step
    /// (`0x009D95D0` → `0x009CF120`): (value, priority) of the highest
    /// priority (later requests win ties, `>=`).
    pub fn global_value(&self) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32)> = None;
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) != KindClass::GlobalValue {
                continue;
            }
            let Some((value, prio, dist)) = global_request(r) else { continue };
            for p in &e.particles {
                if p.dead || (dist > 0.0 && self.eye.distance(p.esp.wpos.truncate()) > dist) {
                    continue;
                }
                if best.is_none_or(|b| b.1 <= prio) {
                    best = Some((value, prio));
                }
            }
        }
        for c in &self.children {
            if let Some(v) = c.global_value() {
                if best.is_none_or(|b| b.1 <= v.1) {
                    best = Some(v);
                }
            }
        }
        best
    }

    /// The first live beam's (`esp28`) start and end in the world, as the
    /// effect controller hands them to its owner (`0x00EA9EC0` /
    /// `0x00EA9F00`, read by the laser bullet `0x00ACC6E0`).
    pub fn beam(&self) -> Option<(Vec3, Vec3)> {
        for e in &self.emitters {
            for p in &e.particles {
                if let Some(b) = &p.beam {
                    if !p.esp.dead() {
                        return Some((b.start, b.points[0]));
                    }
                }
            }
        }
        self.children.iter().find_map(|c| c.beam())
    }

    /// Lights of the last step (world space).
    pub fn lights(&self, out: &mut Vec<Light>) {
        out.extend_from_slice(&self.lights);
        for c in &self.children {
            c.lights(out);
        }
    }

    /// Camera-shake requests of the last step.
    pub fn shakes(&self, out: &mut Vec<ShakeRequest>) {
        out.extend_from_slice(&self.shakes);
        for c in &self.children {
            c.shakes(out);
        }
    }

    /// Screen blurs (`esp09`) of the last step.
    pub fn screen_blurs(&self, out: &mut Vec<ScreenBlur>) {
        out.extend_from_slice(&self.blurs);
        for c in &self.children {
            c.screen_blurs(out);
        }
    }

    /// Sounds started during the last step (drained).
    /// Moves out the attribute calls (type 104) of the last steps.
    pub fn take_attr_calls(&mut self, out: &mut Vec<AttrCall>) {
        out.append(&mut self.attr_calls);
        for c in &mut self.children {
            c.take_attr_calls(out);
        }
    }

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

    /// The bone a record's emitter follows on the attached character
    /// (`0x00EFCBB0`): its id and world matrix (-1 = the root). `None` =
    /// not attached (free, screen or camera-relative records).
    fn bone_of(&self, r: &RecordDef) -> Option<(i16, Mat4)> {
        if (-13..=-4).contains(&r.part.bone) {
            return None;
        }
        let a = self.attach.as_ref()?;
        let mut bone = r.part.bone;
        if r.part.group == Part::TOP_GROUP && bone > Part::BONE_FREE {
            if let Some(b) = self.bone {
                bone = b;
            }
        }
        match bone {
            b if b >= 0 => a.bone(b).map(|m| (b, m)),
            -1 => Some((-1, a.root)),
            _ => None,
        }
    }

    /// The frame an emitter starts from (`+0x4E0`, the instance's matrix):
    /// the offset after the bone for attached records, else the effect's
    /// transform (the camera-relative frame for bones -4..-13).
    fn emitter_base(&self, r: &RecordDef, attached: bool) -> Mat4 {
        if attached {
            self.local
        } else {
            self.frame_of(r)
        }
    }

    /// Advances one game frame scaled by `dt` (the world time scale).
    pub fn step(&mut self, lib: &EffectLibrary, dt: f32, view: Option<&ViewInfo>) {
        self.step_with(lib, dt, view, None);
    }

    /// `step` with the world's ray test (the debris of type 32 bounce on
    /// it, `esp_debris::RayFn`).
    pub fn step_with(&mut self, lib: &EffectLibrary, dt: f32, view: Option<&ViewInfo>, ray: Option<RayFn>) {
        self.lights.clear();
        self.shakes.clear();
        self.blurs.clear();
        if let Some(v) = view {
            self.eye = v.eye;
            self.fwd = v.forward;
            self.cam_right = v.right;
            self.cam_up = v.up;
            self.view_proj = Some(v.view_proj);
            self.sun = v.sun;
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
                // `0x00F12490`: the instance's seed advances by a random
                // 0..0xFFFF per record started (`+0x4D0`).
                self.seed_acc = self.seed_acc.wrapping_add(self.rng.int(0, 0xFFFF) & 0xFFFF);
                let seed = self.seed_acc;
                let (bone, bone_m) = match self.bone_of(r) {
                    Some((b, m)) => (b, Some(m)),
                    None => (r.part.bone, None),
                };
                let base = self.emitter_base(r, bone_m.is_some());
                let emt = esp::Emitter::init(&Blocks::emitter(&r.raw), &r.raw, base, seed, bone, bone_m);
                self.emitters.push(EmitterState {
                    record: i,
                    emt,
                    bone: bone_m.map(|_| bone),
                    done: false,
                    rng: Rng::new(seed.wrapping_mul(31).wrapping_add(i as u32 * 7919)),
                    particles: Vec::new(),
                });
            }
        }
        let scale = self.scale;
        let inst_alpha = self.alpha;
        let records = self.records.clone();
        let frames: Vec<Mat4> = self.emitters.iter().map(|e| self.frame_of(&records[e.record])).collect();
        // The bones the attached emitters follow, this step.
        let bones: Vec<Option<Mat4>> = self
            .emitters
            .iter()
            .map(|e| {
                let a = self.attach.as_ref()?;
                match e.bone? {
                    b if b >= 0 => a.bone(b),
                    _ => Some(a.root),
                }
            })
            .collect();
        let bases: Vec<Mat4> = self.emitters.iter().zip(&bones).map(|(e, b)| self.emitter_base(&records[e.record], b.is_some())).collect();
        let mut spawns: Vec<Spawn> = Vec::new();
        let mut lights = Vec::new();
        let mut sounds = Vec::new();
        let mut shakes = Vec::new();
        // The screen blurs (`esp09`) draw with the game's shader through
        // the effect draws (`esp_screen`); none go to the separate pass.
        let blurs: Vec<ScreenBlur> = Vec::new();
        let (eye, fwd, flags) = (self.eye, self.fwd, self.flags);
        // tan(fov / 2) of the camera (`0x00FE0AC0`): 1 / the projection's y scale.
        let fov_tan = self.view_proj.map_or(0.466, |vp| {
            let k = Vec3::new(vp.x_axis.y, vp.y_axis.y, vp.z_axis.y).length();
            if k > 0.0 { 1.0 / k } else { 0.466 }
        });
        let mut emissions = Vec::new();
        let view_proj = self.view_proj;
        let mut attr_calls = Vec::new();
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        // The followed model's bones (−1 its root): the strips' second
        // point (`0x00A12290`).
        let attach = self.attach.clone();
        let bone_of = move |id: i16| -> Option<Mat4> {
            let a = attach.as_ref()?;
            if id == -1 {
                Some(a.root)
            } else {
                a.bone(id)
            }
        };
        for (((e, &m), &bone), &base) in self.emitters.iter_mut().zip(&frames).zip(&bones).zip(&bases) {
            let r = &records[e.record];
            let class = class_of(r.part.kind);
            let blocks = Blocks::object(&r.raw);
            for p in &mut e.particles {
                // `0x00F12A40` (the shared object step).
                let ctx = StepCtx { time_scale: dt, bone: if p.esp.attached { bone } else { None } };
                if let Some(ov) = &p.overlay {
                    p.esp.col.w = ov.alpha;
                }
                if let Some(mp) = p.model.as_mut() {
                    // `0x00F23160` → `0x00F15F30`.
                    mp.step(&mut p.esp, &blocks, &ModelBlocks::of(&r.raw), &ctx, eye);
                } else if let Some(sp) = p.shell.as_mut() {
                    // `0x009E5290` → `0x009DBA90`.
                    sp.step(&mut p.esp, &blocks, &ModelBlocks::of(&r.raw), &ctx, eye);
                } else if let Some(tp) = p.tile.as_mut() {
                    // `0x00F16B60`.
                    tp.step(&mut p.esp, fwd, |o| o.step(&blocks, &ctx));
                } else if let Some(tr) = p.trail2.as_mut() {
                    // `0x00F12E40` / `0x00F2A260`.
                    p.esp.step(&blocks, &ctx);
                    tr.step(&mut p.esp, ctx.bone.as_ref(), ray, &bone_of);
                } else if let Some(bp) = p.beam.as_mut() {
                    // `0x00F23880`.
                    p.esp.step(&blocks, &ctx);
                    bp.step(&mut p.esp, ctx.bone.as_ref(), ray, None);
                } else if let Some(sp) = p.strip.as_mut() {
                    // `0x00F13B20` / `0x00F1A9B0`.
                    p.esp.step(&blocks, &ctx);
                    sp.step(&p.esp, ctx.bone.as_ref(), &bone_of);
                } else if let Some(dp) = p.debris.as_mut() {
                    // `0x00F2A8A0`: the shared step, the bounces; the draw's
                    // visibility (`0x00F04AC0`).
                    p.esp.step(&blocks, &ctx);
                    if let Some(g) = dp.collide(&mut p.esp, ray) {
                        spawns.push(Spawn { target: Target::OwnGroup, group: g.group, at: g.at, flare: None, frame: esp::euler_xyz(g.rot) });
                    }
                    p.esp.vis = p.esp.visibility(&blocks.tex, eye);
                } else {
                    match p.multi.as_mut() {
                        Some(mu) => mu.step(&mut p.esp, &blocks, &ctx, eye, fov_tan),
                        None => p.esp.step(&blocks, &ctx),
                    }
                }
                // `0x00F14960`: the screen position and its fades.
                if let Some(ov) = p.overlay.as_mut() {
                    ov.update(&mut p.esp, view_proj, eye);
                }
                // `0x009F6AA0`: the attribute call, once.
                if let Some(a) = p.attr.as_mut() {
                    if !p.esp.dead() {
                        if let Some(c) = a.fire(&mut p.esp, &blocks, &cam) {
                            attr_calls.push(c);
                        }
                    }
                }
                // `0x00F17840`: the camera shake, every update.
                if let Some(sp) = &p.shake {
                    if !p.esp.dead() {
                        if let Some(s) = sp.fire(&p.esp, &blocks, eye, inst_alpha) {
                            shakes.push(match s {
                                EspShake::Jitter { amp, period, priority, .. } => ShakeRequest { amplitude: amp, period, priority: priority as i8, axis: None },
                                EspShake::Axis { pos, rot, priority } => ShakeRequest { amplitude: 1.0, period: 1.0, priority: priority as i8, axis: Some((pos, rot)) },
                            });
                        }
                    }
                }
                if class == KindClass::Ambient {
                    // World positions wrapped into the box around its
                    // centre (`0x00F0DD70`).
                    let c = ambient_centre(r, eye, fwd);
                    let (rr, hh) = ambient_box(r);
                    let wrap = |x: f32, h: f32| (x + h).rem_euclid(2.0 * h) - h;
                    let rel = p.esp.pos.truncate() - c;
                    let w = c + Vec3::new(wrap(rel.x, rr), wrap(rel.y, hh), wrap(rel.z, rr));
                    let d = w - p.esp.pos.truncate();
                    p.esp.pos += d.extend(0.0);
                    p.esp.wpos += d.extend(0.0);
                }
                p.sync();
                match class {
                    KindClass::Trail => {
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        let n = trail_samples(r);
                        if let Some(t) = p.trail.as_mut() {
                            t.push_front(world);
                            t.truncate(n);
                        }
                    }
                    KindClass::Spawner | KindClass::SubEffect if !p.fired => {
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
                    // `0x00F17700`: mode 1 follows the owner's bone until the
                    // object's age crosses `PART+0x10` (`0x00F39810`).
                    KindClass::Projected => {
                        if let Some(b) = projected_bone(r) {
                            if !p.anchor_frozen {
                                match bone_of(b) {
                                    Some(m) => p.anchor = Some(m.w_axis.truncate()),
                                    None => {
                                        p.dead = true;
                                        continue;
                                    }
                                }
                                let d = esp::Blk(r.raw.block(0).unwrap_or(&[])).s(0x10) as f32;
                                if p.esp.prev < d && d <= p.esp.age {
                                    p.anchor_frozen = true;
                                }
                            }
                        }
                    }
                    // `0x00F18B70`: post once, then follow or end.
                    KindClass::Sound => {
                        let Some((event, follow, _)) = sound_params(r) else {
                            p.dead = true;
                            continue;
                        };
                        let position = p.esp.wpos.truncate();
                        if !p.fired {
                            p.fired = true;
                            p.sound_obj = 0x00E5_0000_0000 | SOUND_OBJECTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            sounds.push(SoundCue { event, position, object: p.sound_obj, post: true });
                        } else if follow {
                            sounds.push(SoundCue { event, position, object: p.sound_obj, post: false });
                        }
                        if !follow {
                            p.dead = true;
                        }
                    }
                    // `0x00F00AD0`: the light handed to the scene.
                    KindClass::Light => {
                        if let Some(l) = p.light.as_ref().and_then(|lp| lp.light(&p.esp, &blocks, eye, inst_alpha)) {
                            if l.radius.x > 0.0 {
                                lights.push(Light { position: l.position, color: l.color, radius: l.radius.x });
                            }
                        }
                    }
                    _ => {}
                }
            }
            e.particles.retain(|p| !p.dead);
            if !e.done {
                // `0x00F1DAD0`: the emitter's step and the objects it creates
                // (`0x00F2D190` each, then scaled by the emitter).
                e.emt.base = base;
                let ctx = StepCtx { time_scale: dt, bone };
                emissions.clear();
                e.emt.step(&Blocks::emitter(&r.raw), &ctx, &mut emissions);
                for em in &emissions {
                    if e.particles.len() >= MAX_PARTICLES {
                        break;
                    }
                    let s = esp::Spawn {
                        matrix: em.matrix,
                        seed: em.seed,
                        bone: e.emt.obj.bone,
                        bone_matrix: if e.emt.obj.attached && r.emitter.substeps == 0 { bone } else { None },
                        frames: r.frames as u32,
                        inst_scale: scale,
                    };
                    let mut o = Esp::init(&blocks, &s);
                    e.emt.adopt(&mut o, &blocks.mv, em.rot_add);
                    let multi = if class == KindClass::MultiGpu {
                        match Multi::init(&mut o, &blocks, &r.raw) {
                            Some(m) => Some(m),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F38E60`: the effect model and its jack.
                    let model = if class == KindClass::Model {
                        let id = r.model.map_or(0, |m| m.0);
                        let batches = lib.model_pack(self.pack, id).and_then(|p| lib.packs[p].meshes.iter().find(|(i, _)| *i == id)).map(|(_, m)| m.batches.len());
                        let pack = self.pack;
                        let frames = |f: u16| lib.texture(pack, f).map(|(_, t)| t.frames.min(u16::MAX as usize) as u16);
                        match ModelProxy::init(&mut o, &blocks, &ModelBlocks::of(&r.raw), batches, frames) {
                            Some(m) => Some(m),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F35BC0`: the debris model.
                    let mut debris_start = None;
                    let debris = if class == KindClass::Debris {
                        let id = blocks.tex.h(4) as u32;
                        let batches = lib.model_pack(self.pack, id).and_then(|p| lib.packs[p].meshes.iter().find(|(i, _)| *i == id)).map(|(_, m)| m.batches.len());
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match DebrisProxy::init(&mut o, &blocks, &blk(8), &blk(7), batches) {
                            Some((d, start)) => {
                                debris_start = start.map(|g| g.group);
                                Some(d)
                            }
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // The `cEspStrip` trails (`esp_trail`): 3 `0x00F2DF00`, 24
                    // `0x00F34B70`, 27 `0x00F34FF0`, 29 `0x00F35560`, 31
                    // `0x00F358C0`, 33 `0x00F35FA0`, 50 `0x00F38380`.
                    let trail2 = if class == KindClass::Trail {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        let bm = s.bone_matrix;
                        o.world(&blocks, bm.as_ref());
                        match TrailProxy::init(r.part.kind, &mut o, &blk(8), &blk(7), bm.as_ref(), &bone_of) {
                            Some(t) => Some(t),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F34080`: mode 1 needs bone −3 and a model.
                    if class == KindClass::Projected && projected_bone(r).is_some() && (r.part.bone != Part::BONE_SCREEN || bone_of(-1).is_none()) {
                        continue;
                    }
                    // `0x009D94E0`: type 114's fields must be valid.
                    if class == KindClass::GlobalValue && global_request(r).is_none() {
                        continue;
                    }
                    // `0x00F2FBC0`: the tiled quad.
                    let tile = if r.part.kind == 13 {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match TileProxy::init(&mut o, &blocks.tex, &blk(8), &blk(7)) {
                            Some(t) => Some(t),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F2E570` / `0x00F360D0`: the strips.
                    let strip = if class == KindClass::Strip {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        let bm = s.bone_matrix;
                        o.world(&blocks, bm.as_ref());
                        o.draw_size(&blocks, bm.as_ref());
                        let sp = match r.part.kind {
                            34 => StripProxy::init_34(&mut o, &blk(8), &blk(7), bm.as_ref()),
                            6 => StripProxy::init_6(&o, &blk(8), &blk(7), &bone_of),
                            21 => StripProxy::init_21(&mut o, &blocks.tex, &blk(8), &blk(7), bm.as_ref()),
                            _ => StripProxy::init_5(&mut o, &blocks, &blk(8), &blk(7), bm.as_ref(), &bone_of),
                        };
                        match sp {
                            Some(sp) => Some(sp),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F352F0`: the beam.
                    let beam = if class == KindClass::Beam {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        o.world(&blocks, s.bone_matrix.as_ref());
                        o.draw_size(&blocks, s.bone_matrix.as_ref());
                        match BeamProxy::init(&mut o, &blk(8), &blk(7)) {
                            Some(b) => Some(b),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x009F5C20`: the shell over the model followed.
                    let shell = if class == KindClass::Shell {
                        let pack = self.pack;
                        let frames = |f: u16| lib.texture(pack, f).map(|(_, t)| t.frames.min(u16::MAX as usize) as u16);
                        match ShellProxy::init(&mut o, &blocks, &ModelBlocks::of(&r.raw), frames) {
                            Some(s) => Some(s),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    let attr = if class == KindClass::AttrCall {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match AttrProxy::init(&mut o, &blocks, &blk(8), &blk(7), em.matrix, s.bone_matrix.as_ref()) {
                            Some(a) => Some(a),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    o.world(&blocks, s.bone_matrix.as_ref());
                    o.draw_size(&blocks, s.bone_matrix.as_ref());
                    let mut p = new_particle(o, r, &mut e.rng);
                    p.multi = multi;
                    p.attr = attr;
                    p.model = model;
                    p.shell = shell;
                    p.debris = debris;
                    p.strip = strip;
                    p.beam = beam;
                    p.tile = tile;
                    p.trail2 = trail2;
                    if let Some(group) = debris_start {
                        spawns.push(Spawn { target: Target::OwnGroup, group, at: p.esp.wpos.truncate(), flare: None, frame: Mat4::IDENTITY });
                    }
                    if class == KindClass::Light {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        p.light = Some(LightProxy::init(&blk(8), &blk(7)));
                    }
                    if class == KindClass::Flare {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match FlareProxy::init(&mut p.esp, &blocks.mv, &blk(8), &blk(7)) {
                            Some(f) => p.flare = Some(f),
                            None => continue,
                        }
                    }
                    if class == KindClass::Overlay {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match ScreenProxy::init(&mut p.esp, &blocks.tex, &blk(8), &blk(7)) {
                            Some(s) => p.overlay = Some(s),
                            None => continue,
                        }
                    }
                    if class == KindClass::Shake {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        p.shake = Some(ShakeProxy::init(&blk(8), &blk(7)));
                    }
                    e.particles.push(p);
                }
                e.done = e.emt.done;
            }
        }
        self.lights = lights;
        self.sounds.extend(sounds);
        self.attr_calls.extend(attr_calls);
        self.shakes = shakes;
        self.blurs = blurs;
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
            c.step_with(lib, dt, view, ray);
        }
        self.children.retain(|c| !c.finished());
        // Objects without lifetime / fade / flipbook end live until their
        // owner stops them (`Effects::stop_id` / `stop_all` / `fade_owner`,
        // `0x00EAA5B0` / `0x00EAA6E0` / `0x00F430B0`): objects outlive their
        // instance in the exe and nothing else ends them. Diagnostic only:
        // an instance whose emitters all stopped 10 s ago but still has
        // objects is reported once (an owner stop not wired yet).
        if !self.persistent && self.pending.is_empty() && self.emitters.iter().all(|e| e.done) {
            let before = self.idle;
            self.idle += dt;
            if before <= 600.0 && self.idle > 600.0 && self.particle_count() > 0 {
                log::debug!("fx {}:{}: {} objects 10 s after its emitters stopped (no owner stop)", self.pack, self.id, self.particle_count());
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
            } else if r.part.lifetime == 0 {
                // Owner-ended objects with a colour animation (pl000f 368's
                // light in Sam's finish event) hold their last colour and
                // would outlive the motion: they stop with it too (*inferred*).
                e.done = true;
                for p in &mut e.particles {
                    p.esp.stop(0.0, 0.01, false);
                }
            }
        }
        for c in &mut self.children {
            c.release();
        }
    }

    /// The owner's stop (`0x00F430B0` / `0x00EAA5B0` → `0x00EDBE30` on each
    /// live object and emitter): after `delay` frames everything fades out
    /// over `fade` frames (0 becomes 0.01); objects whose movement block
    /// has 0x8000 are left alone unless `all` (emitters: their `EMMV`,
    /// taken as the record's `MOVE` here).
    pub fn fade_out(&mut self, delay: f32, fade: f32, all: bool) {
        let fade = if fade == 0.0 { 0.01 } else { fade };
        self.stop_objects(delay, fade, all);
    }

    /// `0x00EDBE30` on every live object and emitter of this effect, as
    /// the effect controller's stops call it (`0x00EAA5B0` by id: every
    /// object, `all`; `0x00EAA6E0`: all but the movement flag 0x8000):
    /// after `delay` frames they fade out over `fade` frames — a fade of 0
    /// hides them at once (`stop_fade` 0) and they end next step.
    pub fn stop_objects(&mut self, delay: f32, fade: f32, all: bool) {
        self.pending.clear();
        let records = self.records.clone();
        for e in &mut self.emitters {
            let keep = !all && records[e.record].movement.flags & 0x8000 != 0;
            if keep {
                continue;
            }
            if e.emt.obj.f30 & 0xC000_0000 == 0 {
                e.emt.obj.stop(delay, fade, false);
            }
            for p in &mut e.particles {
                if p.esp.f30 & 0xC000_0000 == 0 {
                    p.esp.stop(delay, fade, false);
                }
            }
        }
        for c in &mut self.children {
            c.stop_objects(delay, fade, all);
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

    /// Every emitter and object with its state (verification output of
    /// `mgrr-tool fx-sim`).
    pub fn debug_dump(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for e in &self.emitters {
            let r = &self.records[e.record];
            let o = &e.emt.obj;
            let _ = writeln!(
                s,
                "rec {:>2} kind {:>3} emt age {:.2} timer {:.3} emitted {:.3} spawned {} done {} pos {:.3?} draw {:.3?} col {:.3?} objs {}",
                e.record,
                r.part.kind,
                o.age,
                e.emt.timer,
                e.emt.emitted,
                e.emt.spawned,
                e.done,
                o.pos.truncate(),
                o.draw_size,
                o.col,
                e.particles.len()
            );
            for p in &e.particles {
                let o = &p.esp;
                let _ = writeln!(
                    s,
                    "   age {:.2} wpos {:.4?} vel {:.4?} rot {:.3?} draw {:.4?} col {:.4?} frame {} rng {:08x} f30 {:08x}",
                    o.age,
                    o.wpos.truncate(),
                    o.vel.truncate(),
                    o.wrot.truncate(),
                    o.draw_size,
                    o.col,
                    o.frame,
                    o.rng.0,
                    o.f30
                );
                // Type 12: the jack (`+0x450..`) and the model's batches.
                if let Some(m) = &p.model {
                    let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
                    let d = m.draw(o, &Blocks::object(&r.raw), &ModelBlocks::of(&r.raw), &cam, None, 1.0);
                    let _ = writeln!(
                        s,
                        "     model {:04x} batches {}..={} {:?} vis {} col {:.4?} world t {:.4?} x {:.4?} y {:.4?} z {:.4?}",
                        d.model,
                        d.first,
                        d.last,
                        d.shader,
                        d.visible,
                        d.color,
                        d.world.w_axis.truncate(),
                        d.world.x_axis.truncate(),
                        d.world.y_axis.truncate(),
                        d.world.z_axis.truncate()
                    );
                    let _ = writeln!(s, "     consts {:?}", d.consts);
                    for t in &d.textures {
                        let _ = writeln!(s, "     tex kind {} file {} frame {} uv {:.4?}", t.kind, t.file, t.frame, t.uv);
                    }
                }
            }
        }
        for c in &self.children {
            let _ = writeln!(s, "child {}:{:03} group {}", c.pack, c.id, c.group);
            s.push_str(&c.debug_dump());
        }
        s
    }

    /// Appends this frame's GPU multi-particle draws (types 41 / 45).
    pub fn multi_draws(&self, lib: &EffectLibrary, out: &mut Vec<MultiOut>) {
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) != KindClass::MultiGpu {
                continue;
            }
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            let blocks = Blocks::object(&r.raw);
            for p in &e.particles {
                let Some(m) = &p.multi else { continue };
                let vis = p.esp.visibility(&blocks.tex, self.eye);
                let color = p.esp.draw_color(&blocks.mv, vis) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                if color.w <= 0.0 {
                    continue;
                }
                let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                let world = p.esp.oriented_matrix(&blocks.tex, &cam, bone.as_ref());
                let draw = m.draw_work(&p.esp, &blocks, &r.raw, world, color, self.fwd);
                if draw.count == 0 || draw.draw_type == 0 {
                    continue;
                }
                let (texture, mask) = look.keys(r, p);
                out.push(MultiOut { draw, texture, mask, blend: look.blend, work: p.esp.draw_work(&blocks.tex) });
            }
        }
        for c in &self.children {
            c.multi_draws(lib, out);
        }
    }

    /// Appends this frame's sprites.
    pub fn sprites(&self, lib: &EffectLibrary, out: &mut Vec<Sprite>) {
        for e in &self.emitters {
            let r = &self.records[e.record];
            let m = self.frame_of(r);
            let ms = 1.0;
            let blocks = Blocks::object(&r.raw);
            let (mv, tex) = (blocks.mv, blocks.tex);
            let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
            let class = class_of(r.part.kind);
            if !matches!(class, KindClass::Billboard | KindClass::Multi | KindClass::Trail | KindClass::Light | KindClass::Ambient | KindClass::Projected | KindClass::Overlay | KindClass::Flare) {
                continue;
            }
            // `0x00F32A90`: the flares' elements.
            if class == KindClass::Flare {
                if let Some(vp) = self.view_proj {
                    for p in &e.particles {
                        if let Some(fp) = &p.flare {
                            self.flare_sprites(lib, r, &blocks, fp, p, vp, out);
                        }
                    }
                }
                continue;
            }
            let centre = (class == KindClass::Ambient).then(|| ambient_centre(r, self.eye, self.fwd));
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            // `esp19` (draw `0x00F342B0`): the object drawn on the screen at
            // the projection (`0x00EA0000`) of its world position, or (mode
            // 1) of the followed bone plus its own pixel offset.
            // DEVIATION: behind the camera nothing is drawn; the occlusion
            // query (`FVWK` f1, `0x00EC9D50` / `0x00ECA1E0`) is not run.
            let project = |w: Vec3| -> Option<Vec2> {
                let vp = self.view_proj?;
                let c = vp * w.extend(1.0);
                (c.w > 1e-4).then(|| Vec2::new(c.x / c.w * 640.0, c.y / c.w * 360.0))
            };
            let is_projected = class == KindClass::Projected;
            let mode1 = is_projected && projected_bone(r).is_some();
            let is_screen = self.screen.is_some() || r.part.bone == Part::BONE_SCREEN || is_projected;
            for p in &e.particles {
                if p.color.w <= 0.0 || p.size.x <= 0.0 {
                    continue;
                }
                let projected = if !is_projected {
                    None
                } else if mode1 {
                    match p.anchor.and_then(project) {
                        Some(a) => Some(a + Vec2::new(p.pos.x, -p.pos.y)),
                        None => continue,
                    }
                } else {
                    match project(p.pos) {
                        Some(a) => Some(a),
                        None => continue,
                    }
                };
                let (texture, mask) = look.keys(r, p);
                // `0x00F2F790`: the overlay's full-screen quad.
                if let Some(ov) = &p.overlay {
                    let (q, drawn) = ov.quad(&p.esp, &tex);
                    out.push(Sprite {
                        position: q.centre(),
                        rotation: 0.0,
                        axes: Some((q.x.normalize_or_zero(), q.y.normalize_or_zero())),
                        rate: 0.0,
                        size: Vec2::new(q.x.length(), q.y.length()),
                        pivot: Vec2::splat(0.5),
                        draw: Some(drawn.draw_work(&tex)),
                        blend_texture: None,
                        color: drawn.draw_color(&mv, drawn.stop_fade()) * Vec4::new(1.0, 1.0, 1.0, self.alpha),
                        uv: [0.0, 0.0, 1.0, 1.0],
                        texture,
                        mask,
                        mask_mode: look.mask_mode,
                        blend: look.blend,
                        soft: 0.0,
                        space: Space::Screen { source: None },
                        tile: false,
                    });
                    continue;
                }
                let uv = match (p.flip.u, p.flip.v) {
                    (false, false) => [0.0, 0.0, 1.0, 1.0],
                    (true, false) => [1.0, 0.0, 0.0, 1.0],
                    (false, true) => [0.0, 1.0, 1.0, 0.0],
                    (true, true) => [1.0, 1.0, 0.0, 0.0],
                };
                let color = if is_screen { look.color(r, p.color) } else { p.esp.draw_color(&mv, p.esp.visibility(&tex, self.eye)) } * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                let (pos, size, space) = if is_screen {
                    // Screen space (`0x00EFD280`): positions and sizes in
                    // units of 100 pixels of the 1280×720 screen, around the
                    // flare's anchor (the screen centre without one).
                    let anchor = projected.or(self.screen.map(|a| a.pixel)).unwrap_or(Vec2::ZERO);
                    // Records placed on the screen themselves (no flare anchor)
                    // give their position in pixels from the centre, y down
                    // (*inferred* from core 355, the black gauge's electricity;
                    // kept from the front-end branch).
                    let px = match (projected, self.screen) {
                        (Some(_), _) => anchor,
                        (None, Some(_)) => anchor + p.pos.truncate() * 100.0,
                        (None, None) => Vec2::new(p.pos.x, -p.pos.y),
                    };
                    (px.extend(0.0), Vec2::new(p.size.x, p.size.x * p.size.y) * 100.0, Space::Screen { source: self.screen.filter(|a| a.params.occlude).map(|a| a.source) })
                } else {
                    let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                    (world, Vec2::new(p.size.x, p.size.x * p.size.y), Space::World)
                };
                let mut color = color;
                if space == Space::World {
                    if let Some(c) = centre {
                        // `0x00F0DD70` clamps the faded alpha to [0, 1].
                        color.w = (color.w * ambient_alpha(r, pos - c)).clamp(0.0, 1.0);
                    }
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
                // The quad as the game builds it (`0x00F20370`: `0x00F0D230`
                // oriented, `0x00F0CCE0` camera-facing).
                let quad = (space == Space::World && matches!(class, KindClass::Billboard | KindClass::Ambient)).then(|| {
                    if p.esp.f38 & PART_FLAG_ORIENTED != 0 {
                        let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                        p.esp.oriented(&tex, &cam, bone.as_ref())
                    } else {
                        p.esp.billboard(&tex, &cam)
                    }
                });
                // Screen records placed by themselves (no flare anchor):
                // the game's screen quad (`0x00EFD280`), turned into our
                // screen space (pixels from the centre, y up).
                let quad = quad.or_else(|| {
                    (is_screen && projected.is_none() && self.screen.is_none() && class == KindClass::Billboard && r.part.kind != 13).then(|| {
                        let q = p.esp.screen(&tex);
                        let up = |v: Vec3| Vec3::new(v.x, -v.y, 0.0);
                        let o = q.origin;
                        esp::Quad { origin: Vec3::new(o.x - 640.0, 360.0 - o.y, 0.0), x: up(q.x), y: up(q.y) }
                    })
                });
                let color = if quad.is_some() && is_screen { p.esp.draw_color(&mv, p.esp.visibility(&tex, self.eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha) } else { color };
                let (pos, size, axes) = match quad {
                    Some(q) => (q.centre(), Vec2::new(q.x.length(), q.y.length()), Some((q.x.normalize_or_zero(), q.y.normalize_or_zero()))),
                    None => (pos, size, None),
                };
                if size.x <= 0.0 || size.y <= 0.0 {
                    continue;
                }
                // World-space type 13 draws its 9-slice (`ribbons`).
                if p.tile.is_some() && space == Space::World {
                    continue;
                }
                let base = Sprite {
                    position: pos,
                    rotation: if quad.is_some() { 0.0 } else { p.rot.z },
                    axes,
                    rate: if look.shimmer { look.rate } else { 0.0 },
                    size,
                    pivot: if quad.is_some() { Vec2::splat(0.5) } else { Vec2::from(r.texture.pivot) },
                    draw: quad.map(|_| p.esp.draw_work(&tex)),
                    blend_texture: (p.esp.f38 & 0x80 != 0).then_some(TexKey { frame: p.esp.frame_next.min(look.frames.saturating_sub(1) as u16), ..texture }),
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
                    tile: r.part.kind == 13 && space != Space::World && self.screen.is_none(),
                };
                match &p.subs {
                    // Streaks (`ribbons`).
                    Some(_) if class == KindClass::Multi && is_polyline(r) => {}
                    Some(subs) if class == KindClass::Multi => {
                        multi_sprites(r, p, subs, &base, if p.world { Mat4::IDENTITY } else { m }, ms, out);
                    }
                    // Trail objects draw only their strip (`ribbons`).
                    _ if class == KindClass::Trail => {}
                    // Attribute calls draw nothing (`0x009CFE70`).
                    _ if class == KindClass::AttrCall || class == KindClass::Shake => {}
                    // Lights (`esp08`) draw nothing: `0x00F00AD0` only hands
                    // the light to the light manager (`render::lights`).
                    // Drawing them as `espshaderpointlight3d` glows washed
                    // whatever stood near a light solid white.
                    _ if class == KindClass::Light => {}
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
        self.model_triangles(lib, out);
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) == KindClass::Model {
                continue;
            }
            // `0x00F2FF00`: world-space type 13 (the 9-slice quads).
            if r.part.kind == 13 && self.screen.is_none() && r.part.bone != Part::BONE_SCREEN {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
                for p in &e.particles {
                    let Some(tp) = &p.tile else { continue };
                    let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                    let q = if p.esp.f38 & PART_FLAG_ORIENTED != 0 { p.esp.oriented(&blocks.tex, &cam, bone.as_ref()) } else { p.esp.billboard(&blocks.tex, &cam) };
                    let mut vis = p.esp.visibility(&blocks.tex, eye);
                    if r.part.flags2 & 0x800 != 0 {
                        let s = self.fwd.normalize_or_zero().y.abs();
                        if s > 0.6 {
                            vis *= (1.0 - (s.min(1.0) - 0.6) / 0.4).clamp(0.0, 1.0);
                        }
                    }
                    let v = tp.draw(&p.esp, &q, vis, r.texture.blend, blocks.tex.f(10), self.alpha);
                    if v.is_empty() {
                        continue;
                    }
                    let (texture, _) = look.keys(r, p);
                    let vertices = v.iter().map(|t| RibbonVertex { position: t.position, uv: t.uv, color: t.color }).collect();
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate) });
                }
                continue;
            }
            // `0x00F2A550`: the beams' bands (`0x00EF1C70` positions,
            // `0x00ED8B40` UVs, `0x00EFFA20` colour).
            if class_of(r.part.kind) == KindClass::Beam {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                for p in &e.particles {
                    let Some(bp) = &p.beam else { continue };
                    let color = p.esp.draw_color(&blocks.mv, p.esp.visibility(&blocks.tex, eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let pos = bp.positions(eye, p.esp.draw_size.x, p.esp.draw_size.y);
                    let uv = bp.uvs(p.esp.f38);
                    let mut vertices = Vec::with_capacity(pos.len() * 3);
                    for i in 0..pos.len().min(uv.len()).saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: pos[k], uv: uv[k], color });
                        }
                    }
                    let (texture, _) = look.keys(r, p);
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate) });
                }
                continue;
            }
            // `0x00F27B30`: the strips' triangle strips.
            if class_of(r.part.kind) == KindClass::Strip {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                for p in &e.particles {
                    let Some(sp) = &p.strip else { continue };
                    let color = p.esp.draw_color(&blocks.mv, p.esp.visibility(&blocks.tex, eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let v = if sp.kind == 21 { sp.vertices_21(p.esp.f38, self.fwd, p.esp.draw_size.truncate()) } else { sp.vertices(p.esp.f38) };
                    let mut vertices = Vec::with_capacity(v.len() * 3);
                    for i in 0..v.len().saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: v[k].0, uv: v[k].1, color });
                        }
                    }
                    let (texture, _) = look.keys(r, p);
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate) });
                }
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
            let blocks = Blocks::object(&r.raw);
            for p in &e.particles {
                // `0x00F27760`: the translated trails' ribbons.
                if let Some(tr) = &p.trail2 {
                    use crate::trail::RibbonVertex;
                    let color = p.esp.draw_color(&blocks.mv, p.esp.visibility(&blocks.tex, eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let v = tr.vertices(&p.esp, self.fwd, eye, blocks.tex.f(2));
                    let mut vertices = Vec::with_capacity(v.len() * 3);
                    for i in 0..v.len().saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: v[k].0, uv: v[k].1, color });
                        }
                    }
                    let (texture, _) = look.keys(r, p);
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate) });
                    continue;
                }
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

/// The fx pass draws the effect models' stand-in triangles; cleared by a
/// host whose model renderer draws `models` with the game's shaders.
pub static MODEL_STAND_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

impl EffectInstance {
    /// The effect models (`esp12`) of this step, for the model renderer
    /// (`esp_model::ModelDraw`: model, world matrix, batch range, `Vfx*`
    /// shader, colour, constants, textures).
    pub fn models(&self, lib: &EffectLibrary, out: &mut Vec<ModelOut>) {
        self.own_models(lib, out);
        for c in &self.children {
            c.models(lib, out);
        }
    }

    /// The shells (`esp60`) of this step, for the renderer of the model
    /// this effect follows (`attach`); `(effect pack, draw)`.
    pub fn shells(&self, out: &mut Vec<(PackId, ShellDraw)>) {
        for e in &self.emitters {
            for p in &e.particles {
                if let Some(d) = p.shell.as_ref().and_then(|s| s.draw(&p.esp, self.alpha)) {
                    out.push((self.pack, d));
                }
            }
        }
        for c in &self.children {
            c.shells(out);
        }
    }

    fn own_models(&self, lib: &EffectLibrary, out: &mut Vec<ModelOut>) {
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        for e in &self.emitters {
            let r = &self.records[e.record];
            if !matches!(class_of(r.part.kind), KindClass::Model | KindClass::Debris) {
                continue;
            }
            let blocks = Blocks::object(&r.raw);
            let mb = ModelBlocks::of(&r.raw);
            for p in &e.particles {
                let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                let draw = match (&p.model, &p.debris) {
                    (Some(mp), _) => mp.draw(&p.esp, &blocks, &mb, &cam, bone.as_ref(), self.alpha),
                    (None, Some(dp)) => dp.draw(&p.esp, &blocks, &cam, bone.as_ref(), self.alpha),
                    _ => continue,
                };
                let Some(pack) = lib.model_pack(self.pack, draw.model as u32) else { continue };
                out.push(ModelOut { pack, effect_pack: self.pack, draw, blend: Blend::from_index(r.texture.blend) });
            }
        }
    }

    /// Stand-in drawing of the effect models (`models`) as world-space
    /// triangles in the fx pass, until the model renderer draws them with
    /// their `Vfx*` shaders. DEVIATION: unlit, the colour map (`MJCM`, kind
    /// 1, at its frame and UV transform `uv · (su, −sv) + offset`; else the
    /// model's own texture) × the draw colour × the vertex colour, the
    /// record's blend (alpha drawn additive, *inferred*: the glowing arcs of
    /// footage); the fresnel / distortion / normal / mask maps are not used.
    fn model_triangles(&self, lib: &EffectLibrary, out: &mut Vec<crate::trail::Ribbon>) {
        use crate::trail::RibbonVertex;
        if !MODEL_STAND_IN.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let mut models = Vec::new();
        self.own_models(lib, &mut models);
        for m in &models {
            let d = &m.draw;
            if !d.visible {
                continue;
            }
            let Some(mesh) = lib.model(m.pack, d.model as u32) else { continue };
            let cm = d.textures.iter().find(|t| t.kind == 1);
            let (texture, uv) = match cm.and_then(|t| lib.texture(m.effect_pack, t.file).map(|(tp, tf)| (t, tp, tf))) {
                Some((t, tp, tf)) => (TexKey { pack: tp as u16, file: t.file, frame: (t.frame as usize % tf.frames.max(1)) as u16 }, t.uv),
                None => {
                    let own = (crate::MODEL_TEXTURE | d.model as u32) as u16;
                    let Some((tp, _)) = lib.texture(m.pack, own) else { continue };
                    (TexKey { pack: tp as u16, file: own, frame: 0 }, [1.0, 1.0, 0.0, 0.0])
                }
            };
            let mut vertices = Vec::new();
            for (bi, &(start, count)) in mesh.batches.iter().enumerate() {
                if bi < d.first as usize || bi > d.last as usize {
                    continue;
                }
                for &i in &mesh.indices[start as usize..(start + count) as usize] {
                    let i = i as usize;
                    let c = mesh.colors[i];
                    let t = mesh.uvs[i];
                    vertices.push(RibbonVertex {
                        position: d.world.transform_point3(Vec3::from(mesh.positions[i])),
                        uv: Vec2::new(t[0] * uv[0] + uv[2], t[1] * uv[1].abs() + uv[3]),
                        color: d.color * Vec4::new(c[0], c[1], c[2], c[3]),
                    });
                }
            }
            if vertices.is_empty() {
                continue;
            }
            let blend = if m.blend == Blend::Alpha { Blend::Additive } else { m.blend };
            out.push(crate::trail::Ribbon { vertices, texture, blend, shimmer: None });
        }
    }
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

/// `esp19` mode 1 (`FWK` s0 = 1, init `0x00F34080`): the owner's bone
/// (`FWK` s1, −1 = the model's own position) whose projection anchors the
/// object's pixel offsets.
fn projected_bone(r: &RecordDef) -> Option<i16> {
    let f = r.free_work?;
    (f.shorts[0] == 1).then_some(f.shorts[1])
}

/// Type 114's (value `FWK` s0, priority s1, camera distance `FVWK` f0);
/// `None` = the init fails (`0x009D94E0`: value 0..2, priority ≥ 0,
/// distance ≥ 0).
fn global_request(r: &RecordDef) -> Option<(i32, i32, f32)> {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let dist = r.free_vec.map_or(0.0, |v| v[0]);
    let (value, prio) = (s[0] as i32, s[1] as i32);
    ((0..3).contains(&value) && prio >= 0 && dist >= 0.0).then_some((value, prio, dist))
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

/// A new object of record `r` (`esp<NN>`), with what the classes not
/// translated yet add: the trail history, the burst's sub-particles.
fn new_particle(o: Esp, r: &RecordDef, rng: &mut Rng) -> Particle {
    let class = class_of(r.part.kind);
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
    let mut p = Particle {
        esp: o,
        multi: None,
        attr: None,
        shake: None,
        overlay: None,
        flare: None,
        light: None,
        model: None,
        shell: None,
        debris: None,
        strip: None,
        beam: None,
        tile: None,
        sound_obj: 0,
        trail2: None,
        anchor: None,
        anchor_frozen: false,
        pos: Vec3::ZERO,
        age: 0.0,
        rot: Vec3::ZERO,
        size: Vec2::ZERO,
        color: Vec4::ZERO,
        frame: 0.0,
        flip: Flip { u: false, v: false },
        world: true,
        dead: false,
        fired: false,
        trail,
        subs,
    };
    p.sync();
    p
}

impl EffectInstance {
    /// `0x00F32A90`: the elements of a lens flare (`esp_flare`) as screen
    /// quads of draw type 1 (`0x00F29530`), occluded at the source when the
    /// flare queries it (*inferred*: our depth test at the source stands in
    /// for the occlusion query `0x00EC9D50` / `0x00ECA1E0`).
    #[allow(clippy::too_many_arguments)]
    fn flare_sprites(&self, lib: &EffectLibrary, r: &RecordDef, blocks: &Blocks, fp: &FlareProxy, p: &Particle, vp: Mat4, out: &mut Vec<Sprite>) {
        let source = if fp.sun {
            // `0x009CDEB0`: the sun 1000 m from the camera, + the record's
            // offset; no sun, no flare (`0x009CDEA0`).
            let Some(sun) = self.sun else { return };
            self.eye + sun * 1000.0 + Vec3::new(blocks.mv.f(1), blocks.mv.f(2), blocks.mv.f(3))
        } else {
            p.esp.wpos.truncate()
        };
        // The element records (`0x00F32270`).
        let (pack, list): (PackId, &[RecordDef]) = match fp.mode {
            0 => (self.pack, &self.records[..]),
            1 => match lib.effect(CORE_PACK, fp.est as u32) {
                Some(d) => (CORE_PACK, &d.records[..]),
                None => return,
            },
            _ => match lib.effect(self.pack, fp.est as u32) {
                Some(d) => (self.pack, &d.records[..]),
                None => return,
            },
        };
        let recs: Vec<&RecordDef> = list.iter().filter(|e| e.part.flags & 0x2000_0000 == 0 && e.part.group == fp.group).collect();
        let elements: Vec<(Blocks, u32, u32)> = recs.iter().map(|e| (Blocks::object(&e.raw), e.part.flags, e.part.flags2)).collect();
        let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
        let list = fp.draw(&p.esp, blocks, source, vp, self.eye, bone.as_ref(), &elements);
        for el in list {
            let er = recs[el.index];
            let Some(look) = Look::of(lib, pack, er) else { continue };
            let eb = &elements[el.index].0;
            let mut o = Esp { f30: 0x100, bone: -3, draw_type: 1, blend: eb.tex.b(0x25), ..Esp::default() };
            o.wpos = Vec3::new(el.pixel.x, el.pixel.y, 0.0).extend(1.0);
            o.wrot = el.rot.extend(0.0);
            o.draw_size = Vec3::new(el.size.x, el.size.y, 1.0);
            let q = o.screen(&eb.tex);
            let up = |v: Vec3| Vec3::new(v.x, -v.y, 0.0);
            let qo = q.origin;
            let q = esp::Quad { origin: Vec3::new(qo.x - 640.0, 360.0 - qo.y, 0.0), x: up(q.x), y: up(q.y) };
            let frame = (eb.tex.b(0x1E) as usize).min(look.frames - 1) as u16;
            let texture = TexKey { pack: look.tex_pack as u16, file: er.texture.texture, frame };
            out.push(Sprite {
                position: q.centre(),
                rotation: 0.0,
                axes: Some((q.x.normalize_or_zero(), q.y.normalize_or_zero())),
                rate: 0.0,
                size: Vec2::new(q.x.length(), q.y.length()),
                pivot: Vec2::splat(0.5),
                draw: Some(o.draw_work(&eb.tex)),
                blend_texture: None,
                color: look.color(er, el.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha),
                uv: [0.0, 0.0, 1.0, 1.0],
                texture,
                mask: None,
                mask_mode: look.mask_mode,
                blend: look.blend,
                soft: 0.0,
                space: Space::Screen { source: fp.query.then_some(source) },
                tile: false,
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawRecord;
    use mgrr_formats::est::{Emitter, TexInfo};

    fn put_f(b: &mut [u8], w: usize, v: f32) {
        b[w * 4..w * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_h(b: &mut [u8], off: usize, v: u16) {
        b[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// A record as raw blocks: moving (accel -0.01, speed 0.1 up), alpha
    /// × 0.9 per frame, `count` objects every `interval + 1` frames for
    /// `duration` frames.
    struct Raw {
        part: Vec<u8>,
        mv: Vec<u8>,
        emif: Vec<u8>,
        tex: Vec<u8>,
        frames: usize,
    }

    impl Raw {
        fn new(duration: u16, count: u16, interval: u16) -> Raw {
            let mut part = vec![0u8; 0x40];
            part[0x14] = Part::TOP_GROUP;
            put_h(&mut part, 0xE, (-2i16) as u16);
            let mut mv = vec![0u8; 0x180];
            mv[0..4].copy_from_slice(&(Move::FLAG_ACCEL | Move::FLAG_COLOR_ANIM).to_le_bytes());
            put_f(&mut mv, 0x21, 1.0);
            put_f(&mut mv, 0x20, 1.0);
            put_f(&mut mv, 0x0D, 1.0);
            for w in 0x32..0x36 {
                put_f(&mut mv, w, 1.0);
            }
            put_f(&mut mv, 0x3E, 0.9);
            put_f(&mut mv, 0x3B, 1.0);
            put_f(&mut mv, 0x3C, 1.0);
            put_f(&mut mv, 0x3D, 1.0);
            put_f(&mut mv, 0x0F, -0.01);
            put_f(&mut mv, 0x08, 0.1);
            let mut emif = vec![0u8; 0x30];
            put_h(&mut emif, 0, count);
            put_h(&mut emif, 2, interval);
            put_h(&mut emif, 0xA, duration);
            let mut tex = vec![0u8; 0xB0];
            put_f(&mut tex, 0, 1.0);
            Raw { part, mv, emif, tex, frames: 1 }
        }

        fn def(&self) -> RecordDef {
            let mut blocks = vec![Vec::new(); mgrr_formats::est::BLOCK_TYPES.len()];
            blocks[0] = self.part.clone();
            blocks[1] = self.mv.clone();
            blocks[2] = self.emif.clone();
            blocks[3] = self.tex.clone();
            RecordDef {
                part: Part::from_bytes(&self.part),
                movement: Move::from_bytes(&self.mv),
                emitter: Emitter::from_bytes(&self.emif),
                texture: TexInfo::from_bytes(&self.tex),
                emitter_movement: None,
                free_work: None,
                free_vec: None,
                model: None,
                pos_sine: None,
                rot_sine: None,
                frames: self.frames,
                raw: Arc::new(RawRecord { blocks }),
            }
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
            rng: esp::EspRng(1),
            seed_acc: 1,
            cam_right: Vec3::X,
            cam_up: Vec3::Y,
            sun: None,
            pending,
            emitters: Vec::new(),
            children: Vec::new(),
            stopped: false,
            attr_calls: Vec::new(),
            idle: 0.0,
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            lights: Vec::new(),
            sounds: Vec::new(),
            shakes: Vec::new(),
            blurs: Vec::new(),
        }
    }

    fn lib() -> EffectLibrary {
        EffectLibrary::default()
    }

    #[test]
    fn one_burst_then_fade() {
        let lib = lib();
        let mut fx = instance(vec![Raw::new(1, 5, 0).def()]);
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
        // interval 2 -> an event every 2.999999 frames (`0x00F1DAD0`).
        let mut fx = instance(vec![Raw::new(0, 1, 2).def()]);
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
        let mut late = Raw::new(1, 1, 0);
        put_h(&mut late.emif, 8, 10);
        let mut child = Raw::new(1, 3, 0);
        child.part[0x14] = 4;
        let mut fx = instance(vec![late.def(), child.def()]);
        // Only top-level records start.
        fx.pending.retain(|&i| fx.records[i].part.group == Part::TOP_GROUP);
        for _ in 0..10 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.emitters.len(), 0, "not started before frame 10");
        fx.step(&lib, 1.0, None);
        assert_eq!(fx.emitters.len(), 1);
        assert_eq!(fx.particle_count(), 1);
    }

    #[test]
    fn flipbook_dies_at_end() {
        let lib = lib();
        let mut r = Raw::new(1, 1, 0);
        // Flipbook on (MOVE 0x4000000), no fade; 4 frames, one per step.
        let flags = Move::FLAG_ACCEL | 0x0400_0000;
        r.mv[0..4].copy_from_slice(&flags.to_le_bytes());
        r.frames = 4;
        put_h(&mut r.tex, 0x1C, 100);
        let mut fx = instance(vec![r.def()]);
        for _ in 0..3 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 1);
        for _ in 0..4 {
            fx.step(&lib, 1.0, None);
        }
        assert_eq!(fx.particle_count(), 0, "no loop / hold: the object dies after its last frame");
        r.tex[0x20..0x24].copy_from_slice(&TexInfo::ANIM_LOOP.to_le_bytes());
        let mut fx = instance(vec![r.def()]);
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

    #[test]
    fn exe_rng() {
        // `0x00DDE300` / the inline symmetric form, from seed 1.
        let mut r = esp::EspRng(1);
        assert_eq!(r.step(), 0x3C6E_F35F + 0x0019_660D);
        let mut r = esp::EspRng(0);
        let s = r.sym();
        assert!((s - (1.0 - 2.0 * (0x3C6E_F35Fu32 >> 8) as f32 * 5.960_465e-8)).abs() < 1e-6);
    }
}

