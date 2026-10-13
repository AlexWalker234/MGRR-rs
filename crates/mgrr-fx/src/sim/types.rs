use super::*;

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
pub(super) fn premultiplies(index: u8) -> bool {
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
pub(super) fn sound_params(r: &RecordDef) -> Option<(u32, bool, bool)> {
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
pub(super) static SOUND_OBJECTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
pub(super) fn debug_skipped(kind: i16) -> bool {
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
pub(super) fn debug_record_ok(id: u32, record: usize) -> bool {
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

pub(super) fn variant_ok(r: &RecordDef, variant: u32) -> bool {
    let v = r.part.variant & VARIANT_MASK;
    v == 0 || v & variant != 0
}
