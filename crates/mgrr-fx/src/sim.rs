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

mod base;
mod step;
mod children;
mod draw;
mod types;
mod model;
mod helpers;
#[cfg(test)]
mod tests;

pub use types::*;
pub use model::MODEL_STAND_IN;
use helpers::*;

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
    /// The owner controller's per-axis size scale (`Esp::ctl_size`), set by
    /// the owner every step.
    pub size_scale: Option<Vec3>,
    /// The owner controller's hit point (`+0x14..+0x1C` while `+0x10` is 1,
    /// set by `0x00EA9E60`, read by `0x00EA9E80`): an `esp28` beam with FWK
    /// byte 0x11 ends there. Set by the owner every step.
    pub ctl_hit: Option<Vec3>,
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
    /// AR Mode is on (`DAT_01BEA090` bit 0x40), set by the owner: the
    /// objects' enable test (`esp_enable::enable_test`).
    pub ar: bool,
    /// The rest of the enable test's global state (`0x009D5B00`), set by
    /// the owner; `fx_flags`, `ar` and `paused` are filled from `flags`,
    /// `ar` and the pause test each step.
    pub enable: crate::esp_enable::EnableEnv,
    /// The pause test's engine inputs (`0x009D58F0`) other than the
    /// effect flags and the speed (filled each step).
    pub pause: crate::esp_enable::PauseIn,
    /// The `+0x34` bit 0x800000 objects the enable test counted this step
    /// (`0x00F40F40`: the manager's `+0x1E70` → `+0xCC`).
    pub enable_counted: u32,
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
