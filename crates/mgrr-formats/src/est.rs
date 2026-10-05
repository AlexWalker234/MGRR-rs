//! Effect emitter tables: `.est` (and `.sst`, same layout) inside `.eff` DATs.
//!
//! An EST file is a list of **records**; each record is one emitter
//! ("particle generator") made of fixed-size typed **blocks**. The engine
//! names the block structs in a table at `0x018D7AB8` (tag, size, offset in
//! the runtime record, name): `PART` = `sEffectParticleGenerationData`,
//! `MOVE` = `sEffectMoveData`, `EMIF` = `sEffectEmitterData`, `TEX ` =
//! `sEffectTextureInfoData`, ... (`BLOCK_TYPES`). See `docs/formats/est.md`.
//!
//! ```text
//! 0x00 "EFF\0"
//! 0x04 u32 record count
//! 0x08 u32 offset of the record offset table (u32 per record, absolute)
//! 0x0C u32 offset of the block table (record count × type count entries)
//! 0x10 u32 end of the block table
//! 0x14 u32 block-table entry size (16)
//! 0x18 u32 type count (23)
//! block-table entry: u32 unknown (0), char[4] tag, u32 size, u32 offset
//!                    (relative to the record's start); size 0 = absent
//! ```

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// The 23 block types in table order (index = slot in the runtime record,
/// `0x018D7AB8`): tag, size in bytes, engine struct name. The tag `MJCM`
/// appears twice (colour map and cube map); blocks are identified by slot.
pub const BLOCK_TYPES: [(&[u8; 4], usize, &str); 23] = [
    (b"PART", 0x40, "sEffectParticleGenerationData"),
    (b"MOVE", 0x180, "sEffectMoveData"),
    (b"EMIF", 0x30, "sEffectEmitterData"),
    (b"TEX ", 0xB0, "sEffectTextureInfoData"),
    (b"SZSA", 0x60, "sEffectSizeSinAnimation"),
    (b"PSSA", 0x60, "sEffectPosSinAnimation"),
    (b"RTSA", 0x60, "sEffectRotSinAnimation"),
    (b"FVWK", 0x50, "sEffectFreeVecWork"),
    (b"FWK ", 0x20, "sEffectFreeWork"),
    (b"EMMV", 0x1B0, "EffectEmitterMoveData"),
    (b"EMSA", 0x60, "Emitter_EffectSizeSinAnimation"),
    (b"EMPA", 0x60, "Emitter_EffectPosSinAnimation"),
    (b"EMRA", 0x60, "Emitter_EffectRotSinAnimation"),
    (b"EMFV", 0x50, "Emitter_EffectFreeVecWork"),
    (b"EMFW", 0x20, "Emitter_EffectFreeWork"),
    (b"MJSG", 0x20, "ModelShaderJackSettingData"),
    (b"MJCM", 0x50, "ModelShaderColorMap"),
    (b"MJNM", 0x50, "ModelShaderNormalMap"),
    (b"MJMM", 0x50, "ModelShaderMaskMap"),
    (b"MJDT", 0x50, "ModelShaderJackDistortionData"),
    (b"MJFN", 0x40, "ModelShaderJackFresnelData"),
    (b"MJCM", 0x10, "ModelShaderJackCubeMapData"),
    (b"MJVA", 0x30, "ModelShaderJackVertexAnimation"),
];

/// Block slots (indices into `BLOCK_TYPES`).
pub mod slot {
    pub const PART: usize = 0;
    pub const MOVE: usize = 1;
    pub const EMIF: usize = 2;
    pub const TEX: usize = 3;
    pub const SZSA: usize = 4;
    pub const PSSA: usize = 5;
    pub const RTSA: usize = 6;
    pub const FVWK: usize = 7;
    pub const FWK: usize = 8;
    pub const EMMV: usize = 9;
}

#[derive(Debug, Clone)]
pub struct EstBlock<'a> {
    /// Index into `BLOCK_TYPES`.
    pub slot: usize,
    pub tag: [u8; 4],
    pub data: &'a [u8],
}

#[derive(Debug, Clone)]
pub struct EstRecord<'a> {
    pub blocks: Vec<EstBlock<'a>>,
}

#[derive(Debug, Clone)]
pub struct Est<'a> {
    pub records: Vec<EstRecord<'a>>,
}

impl<'a> Est<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        check_magic(data, b"EFF\0", "EST")?;
        let h = slice(data, 0, 0x1C)?;
        let count = LE::read_u32(&h[4..]) as usize;
        let rec_table = LE::read_u32(&h[8..]) as usize;
        let type_table = LE::read_u32(&h[0xC..]) as usize;
        let entry_size = LE::read_u32(&h[0x14..]) as usize;
        let type_count = LE::read_u32(&h[0x18..]) as usize;
        if count > 0x1000 || type_count > 64 || entry_size < 16 {
            return Err(Error::Invalid(format!("EST: implausible header ({count} records, {type_count} types)")));
        }
        let mut records = Vec::with_capacity(count);
        for r in 0..count {
            let base = LE::read_u32(slice(data, rec_table + r * 4, 4)?) as usize;
            let mut blocks = Vec::new();
            for t in 0..type_count {
                let e = slice(data, type_table + (r * type_count + t) * entry_size, 16)?;
                let size = LE::read_u32(&e[8..]) as usize;
                if size == 0 {
                    continue;
                }
                let off = LE::read_u32(&e[12..]) as usize;
                let tag = [e[4], e[5], e[6], e[7]];
                if let Some((want, len, _)) = BLOCK_TYPES.get(t) {
                    if *want != &tag || *len != size {
                        return Err(Error::Invalid(format!(
                            "EST record {r}: slot {t} is {:?}/{size:#x}, expected {:?}/{len:#x}",
                            String::from_utf8_lossy(&tag),
                            String::from_utf8_lossy(*want)
                        )));
                    }
                }
                blocks.push(EstBlock { slot: t, tag, data: slice(data, base + off, size)? });
            }
            records.push(EstRecord { blocks });
        }
        Ok(Est { records })
    }
}

fn f32_at(d: &[u8], off: usize) -> f32 {
    d.get(off..off + 4).map_or(0.0, LE::read_f32)
}
fn u32_at(d: &[u8], off: usize) -> u32 {
    d.get(off..off + 4).map_or(0, LE::read_u32)
}
fn u16_at(d: &[u8], off: usize) -> u16 {
    d.get(off..off + 2).map_or(0, LE::read_u16)
}
fn i16_at(d: &[u8], off: usize) -> i16 {
    u16_at(d, off) as i16
}
fn u8_at(d: &[u8], off: usize) -> u8 {
    d.get(off).copied().unwrap_or(0)
}
fn vec3(d: &[u8], word: usize) -> [f32; 3] {
    [f32_at(d, word * 4), f32_at(d, word * 4 + 4), f32_at(d, word * 4 + 8)]
}

impl<'a> EstRecord<'a> {
    pub fn block(&self, slot: usize) -> Option<&'a [u8]> {
        self.blocks.iter().find(|b| b.slot == slot).map(|b| b.data)
    }
    pub fn part(&self) -> Option<Part> {
        self.block(slot::PART).map(Part::from_bytes)
    }
    pub fn movement(&self) -> Option<Move> {
        self.block(slot::MOVE).map(Move::from_bytes)
    }
    /// `EMMV`: the emitter's own movement data. Its first 0x180 bytes have
    /// the `MOVE` layout (stage effects keep their world position in
    /// words 1–3); the 0x30 bytes after that are not decoded.
    pub fn emitter_movement(&self) -> Option<Move> {
        self.block(slot::EMMV).map(Move::from_bytes)
    }
    pub fn emitter(&self) -> Option<Emitter> {
        self.block(slot::EMIF).map(Emitter::from_bytes)
    }
    pub fn texture(&self) -> Option<TexInfo> {
        self.block(slot::TEX).map(TexInfo::from_bytes)
    }
    pub fn free_work(&self) -> Option<FreeWork> {
        self.block(slot::FWK).map(FreeWork::from_bytes)
    }
    /// A sine-animation block (`SZSA` / `PSSA` / `RTSA`, 0x60 bytes): three
    /// axes of 7 floats from word 2 (*inferred* layout from the data:
    /// `[?, period frames, amplitude, ?, ?, enabled = 1, ?]`).
    pub fn sine_anim(&self, slot: usize) -> Option<[[f32; 7]; 3]> {
        let d = self.block(slot)?;
        (d.len() >= 0x60).then(|| std::array::from_fn(|a| std::array::from_fn(|k| f32_at(d, (2 + 7 * a + k) * 4))))
    }

    /// `FVWK` (`sEffectFreeVecWork`) as 20 floats; strips use word 2 as
    /// the extra width of a glow layer beyond the blade.
    pub fn free_vec_work(&self) -> Option<[f32; 20]> {
        self.block(slot::FVWK).map(|d| std::array::from_fn(|i| f32_at(d, i * 4)))
    }
}

/// `PART` (`sEffectParticleGenerationData`, 0x40 bytes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// +0x00 primitive type = the factory id of the object class each
    /// emission creates (`esp<NN>`, factories `0x00ECB5E0` for 0..0x35 and
    /// `0x009F7260` for 60 and 100..170): 0 / 7 / 10 / 13 / 35 = billboards,
    /// 1 = group spawner (`esp01`), 2 = model / sub-effect spawner, 3 / 24 /
    /// 27 / 29 / 31 / 33 = particles with a trail strip (`cEspStrip`),
    /// 5 / 6 / 21 / 34 = two-point strips (`cEspStrip2p`), 8 = light,
    /// 12 / 60 = effect models, 18 = screen-space flare spawner, 25 = sound,
    /// 40..48 = GPU multi-particle bursts; see `docs/fx.md`.
    pub kind: i16,
    /// +0x02 particle lifetime in frames (0 = until the alpha fades out).
    pub lifetime: u16,
    /// +0x04 flags OR-ed into the object's `+0x38` (`0x08000000` = second
    /// "mask" texture `TexInfo::mask_texture`, `0x20000000` = record
    /// disabled, `0x20000` / `0x10000` = random U / V flip, `0x80` =
    /// flipbook frame blending, `0x4000000` = the mask animates with the
    /// colour texture).
    pub flags: u32,
    /// +0x08 more flags (the object's `+0x3C`: `0x00200000` = soft particle,
    /// `0x10000000` = alpha-multiplied mask).
    pub flags2: u32,
    /// +0x0C sub-id: an effect spawned with a sub-id other than 0xFF only
    /// starts the records with this value (`0x00F12490`).
    pub sub_id: u16,
    /// +0x0E bone the emitter follows (-2 = none / world space, -1 = root,
    /// -3 = screen space).
    pub bone: i16,
    /// +0x14 group: 0xFF = started with the effect; other values are
    /// started by spawner records (`esp01` FWK[2], `esp02` / `esp18`).
    pub group: u8,
    /// +0x15 random seed (0 = from the caller).
    pub seed: u8,
    /// +0x16 draw layer / sort priority.
    pub layer: i8,
    /// +0x20 variant flags (Raiden's trail: `0x02000000` blue layers,
    /// `0x04000000` red layers).
    pub variant: u32,
}

impl Part {
    pub const FLAG_MASK_TEXTURE: u32 = 0x0800_0000;
    pub const FLAG_DISABLED: u32 = 0x2000_0000;
    pub const FLAG_FLIP_U: u32 = 0x0002_0000;
    pub const FLAG_FLIP_V: u32 = 0x0001_0000;
    pub const FLAG_MASK_ANIMATES: u32 = 0x0400_0000;
    pub const FLAG2_SOFT: u32 = 0x0020_0000;
    pub const FLAG2_ALPHA_MASK: u32 = 0x1000_0000;
    /// Group of the records started with the effect itself.
    pub const TOP_GROUP: u8 = 0xFF;
    /// Bone value of screen-space (2D overlay) records.
    pub const BONE_SCREEN: i16 = -3;
    /// Bone value of free (world-space) records.
    pub const BONE_FREE: i16 = -2;

    pub fn from_bytes(d: &[u8]) -> Part {
        Part {
            kind: i16_at(d, 0),
            lifetime: u16_at(d, 2),
            flags: u32_at(d, 4),
            flags2: u32_at(d, 8),
            sub_id: u16_at(d, 0xC),
            bone: i16_at(d, 0xE),
            group: u8_at(d, 0x14),
            seed: u8_at(d, 0x15),
            layer: u8_at(d, 0x16) as i8,
            variant: u32_at(d, 0x20),
        }
    }
}

/// `MOVE` (`sEffectMoveData`, 0x180 bytes): spawn position, velocity,
/// rotation, size and colour of the particles and how they evolve.
/// Semantics from the particle init `0x00EDCEA0` and the per-frame updates
/// `0x00EF8770` (velocity), `0x00EF96E0` (spin), `0x00EDB7A0` /
/// `0x00ED4900` (size), `0x00EF9A10` / `0x00ED4600` (colour).
/// Word indices `wN` = byte offset `N * 4`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// w0 flags: `0x20000000` acceleration on, `0x10000000` spin on,
    /// `0x08000000` size animation on, `0x40000000` colour animation on,
    /// `0x00020000` polar velocity.
    pub flags: u32,
    /// w1–3 spawn offset.
    pub offset: [f32; 3],
    /// w4–6 spawn area half-extents (shape `spawn_shape`).
    pub spawn_extent: [f32; 3],
    /// w7–9 initial velocity (metres per frame), w10–12 ± random range.
    pub velocity: [f32; 3],
    pub velocity_random: [f32; 3],
    /// w13 velocity multiplier per frame (drag; 1 = none).
    pub drag: f32,
    /// w14–16 acceleration (metres per frame²), applied from frame
    /// `accel_delay` (w31) on.
    pub accel: [f32; 3],
    pub accel_delay: i32,
    /// w17–19 initial rotation (degrees), w20–22 ± random.
    pub rotation: [f32; 3],
    pub rotation_random: [f32; 3],
    /// w23–25 spin (degrees per frame), w26–28 ± random, w29 spin drag.
    pub spin: [f32; 3],
    pub spin_random: [f32; 3],
    pub spin_drag: f32,
    /// +0x78 size mode (0 = velocity + damping, 1 = 5-key curve).
    pub size_mode: u8,
    /// +0x79 colour mode (0 = hold, then alpha × decay per frame;
    /// 1 = 4-key colour curve).
    pub color_mode: u8,
    /// w33 / w32 size (x = width in metres, y = height factor), w35 / w34 ± random.
    pub size: [f32; 2],
    pub size_random: [f32; 2],
    /// Size mode 0: w36 / w37 size velocity (per frame), ± w45 / w46 × w42,
    /// damped by w38 / w39 per frame.
    pub size_velocity: [f32; 2],
    pub size_velocity_random: [f32; 2],
    pub size_damping: [f32; 2],
    /// Size mode 1: key times w36–40 (fractions of `size_curve_frames`,
    /// u16 at +0xB8, or the particle lifetime) and values w41–45.
    pub size_curve_times: [f32; 5],
    pub size_curve_values: [f32; 5],
    pub size_curve_frames: u16,
    /// w50–53 RGBA (may exceed 1), w54–57 ± random.
    pub color: [f32; 4],
    pub color_random: [f32; 4],
    /// +0xE8 frames the alpha holds after the fade-in, +0xEA fade-in frames.
    pub hold: i16,
    pub fade_in: i16,
    /// w59–61 RGB multiplier per frame after `rgb_decay_delay` (+0x17C).
    pub rgb_decay: [f32; 3],
    pub rgb_decay_delay: i16,
    /// w62 alpha multiplier per frame after hold, minus random × w63.
    pub alpha_decay: f32,
    pub alpha_decay_random: f32,
    /// Colour mode 1: key times w59–62 (fractions of `color_curve_frames`,
    /// u16 at +0x13C) and RGBA keys w63–78.
    pub color_curve_times: [f32; 4],
    pub color_curve: [[f32; 4]; 4],
    pub color_curve_frames: u16,
    /// +0x151 spawn shape: 0 box, 1–6 sphere/disc/cone variants.
    pub spawn_shape: u8,
}

impl Move {
    pub const FLAG_ACCEL: u32 = 0x2000_0000;
    pub const FLAG_SPIN: u32 = 0x1000_0000;
    pub const FLAG_SIZE_ANIM: u32 = 0x0800_0000;
    pub const FLAG_COLOR_ANIM: u32 = 0x4000_0000;
    pub const FLAG_POLAR_VELOCITY: u32 = 0x0002_0000;

    pub fn from_bytes(d: &[u8]) -> Move {
        let w = |i: usize| f32_at(d, i * 4);
        let arr5 = |s: usize| [w(s), w(s + 1), w(s + 2), w(s + 3), w(s + 4)];
        let mut color_curve = [[0.0; 4]; 4];
        for (k, c) in color_curve.iter_mut().enumerate() {
            *c = [w(63 + k * 4), w(64 + k * 4), w(65 + k * 4), w(66 + k * 4)];
        }
        Move {
            flags: u32_at(d, 0),
            offset: vec3(d, 1),
            spawn_extent: vec3(d, 4),
            velocity: vec3(d, 7),
            velocity_random: vec3(d, 10),
            drag: w(13),
            accel: vec3(d, 14),
            accel_delay: u32_at(d, 31 * 4) as i32,
            rotation: vec3(d, 17),
            rotation_random: vec3(d, 20),
            spin: vec3(d, 23),
            spin_random: vec3(d, 26),
            spin_drag: w(29),
            size_mode: u8_at(d, 0x78),
            color_mode: u8_at(d, 0x79),
            size: [w(33), w(32)],
            size_random: [w(35), w(34)],
            size_velocity: [w(36), w(37)],
            size_velocity_random: [w(45) * w(42), w(46) * w(42)],
            size_damping: [w(38), w(39)],
            size_curve_times: arr5(36),
            size_curve_values: arr5(41),
            size_curve_frames: u16_at(d, 0xB8),
            color: [w(50), w(51), w(52), w(53)],
            color_random: [w(54), w(55), w(56), w(57)],
            hold: i16_at(d, 0xE8),
            fade_in: i16_at(d, 0xEA),
            rgb_decay: vec3(d, 59),
            rgb_decay_delay: i16_at(d, 0x17C),
            alpha_decay: w(62),
            alpha_decay_random: w(63),
            color_curve_times: [w(59), w(60), w(61), w(62)],
            color_curve,
            color_curve_frames: u16_at(d, 0x13C),
            spawn_shape: u8_at(d, 0x151),
        }
    }
}

/// `EMIF` (`sEffectEmitterData`, 0x30 bytes): when and how many particles
/// spawn (`0x00F1E9A0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emitter {
    /// +0x00 particles per spawn event, + random 0..`count_random` (+0x0D).
    pub count: u16,
    pub count_random: i8,
    /// +0x02 frames between events (event every `interval + 1` frames),
    /// + random × `interval_random` (+0x0F), × `interval_scale` (+0x06) when non-zero.
    pub interval: u16,
    pub interval_random: u8,
    pub interval_scale: u16,
    /// +0x0A emission time in frames (0 = forever; 1 = a single burst).
    pub duration: u16,
    /// +0x10 sub-steps per event (spawn positions interpolated along the
    /// emitter's path); non-zero also frees the particles from the bone
    /// they were emitted on (`0x00EFCBB0`: bone = -2, world space).
    pub substeps: u8,
    /// +0x04 emitter class: the object created for the record is
    /// `espEmt<NN>` = factory `0x8000 + kind` (`0x00F43B00`; 0 = `espEmt00`,
    /// 10 = the multi-particle `espEmt10`).
    pub kind: u16,
    /// +0x08 start delay in frames: the effect instance starts the record
    /// once its age crosses this frame (`0x00F12490` / `0x00F39810`).
    pub delay: u16,
}

impl Emitter {
    pub fn from_bytes(d: &[u8]) -> Emitter {
        Emitter {
            count: u16_at(d, 0),
            count_random: u8_at(d, 0xD) as i8,
            interval: u16_at(d, 2),
            interval_random: u8_at(d, 0xF),
            interval_scale: u16_at(d, 6),
            duration: u16_at(d, 0xA),
            substeps: u8_at(d, 0x10),
            kind: u16_at(d, 4),
            delay: u16_at(d, 8),
        }
    }
}

/// `TEX ` (`sEffectTextureInfoData`, 0xB0 bytes). Flipbook fields from
/// `0x00ED4FF0` (setup) and `0x00EDFDA0` (per-frame advance), blend and
/// shader from `0x00F26850` / `0x00F5E080`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexInfo {
    /// +0x00 flipbook speed multiplier (not used by the flipbook code).
    pub speed: f32,
    /// +0x04 texture file id (`<id as 3 decimal digits>.wta` in the effect
    /// pack, else in `core/coreeff.dat`); 0xFE / 0xFF = the frame buffer
    /// (distortion), 0xFC.. = no texture file.
    pub texture: u16,
    /// +0x06 mask texture file id (used with `Part::FLAG_MASK_TEXTURE`).
    pub mask_texture: u16,
    /// +0x08 size adjustment (strips: -0.1 narrows the core layer).
    pub size: f32,
    /// +0x14 / +0x18 quad pivot (0.5, 0.5 = centred).
    pub pivot: [f32; 2],
    /// +0x1C flipbook speed: frames per 100 game frames (× 0.01 per frame).
    pub frame_rate: i16,
    /// +0x1E first texture (index into the WTA).
    pub frame: u8,
    /// +0x1F frame count of the flipbook (0 = to the last WTA entry;
    /// 1 = a single frame).
    pub frame_count: u8,
    /// +0x20 flipbook flags: bit 31 = loop, bit 30 = hold the last frame;
    /// neither = the object dies when the flipbook ends (`0x00EDFDA0`).
    pub anim_flags: u32,
    /// +0x24 random start-frame range (start + round((n + 1) · rand · 0.999)).
    pub frame_random: u8,
    /// +0x25 blend mode: index into the blend table `0x016DFCF0`
    /// (0 alpha, 1 additive, 2 subtractive, 3 destination-colour; see
    /// `docs/fx.md`).
    pub blend: u8,
    /// +0x26 frame of the mask texture.
    pub mask_frame: u8,
    /// +0x27 frames before the flipbook starts.
    pub frame_delay: u8,
    /// +0x28 shader rate: for the shimmer family the refraction strength
    /// (`0x00F45E40`: `g_Rate.xy` = (−0.1, +0.1) × this).
    pub rate: f32,
    /// +0x2E shader family (index of the selector table `0x016E1C18`;
    /// family 1 = shimmer / refraction, selector `0x00F5B790`).
    pub shader: u8,
    /// +0x2F variant within the family (`0x00F5B790` switches on it).
    pub shimmer: u8,
    /// +0x51 random extra flipbook speed (× 0.01 × rand).
    pub speed_random: u8,
    /// +0x54 soft-particle fade distance in metres (with `Part::FLAG2_SOFT`;
    /// the shader's `g_Rate` = 1 / this).
    pub soft_range: f32,
    /// +0x0C / +0x10 near fade: invisible closer than `near` metres to the
    /// camera, fading in over `near_len` (`0x00EDBF30`).
    pub near: f32,
    pub near_len: f32,
    /// +0x60 / +0x64 far fade: fully visible up to `far_start`, gone past
    /// `far_end` (`0x00EDC040`).
    pub far_start: f32,
    pub far_end: f32,
}

impl TexInfo {
    pub const ANIM_LOOP: u32 = 0x8000_0000;
    pub const ANIM_HOLD: u32 = 0x4000_0000;

    pub fn from_bytes(d: &[u8]) -> TexInfo {
        TexInfo {
            speed: f32_at(d, 0),
            texture: u16_at(d, 4),
            mask_texture: u16_at(d, 6),
            size: f32_at(d, 8),
            pivot: [f32_at(d, 0x14), f32_at(d, 0x18)],
            frame_rate: i16_at(d, 0x1C),
            frame: u8_at(d, 0x1E),
            frame_count: u8_at(d, 0x1F),
            anim_flags: u32_at(d, 0x20),
            frame_random: u8_at(d, 0x24),
            blend: u8_at(d, 0x25),
            mask_frame: u8_at(d, 0x26),
            frame_delay: u8_at(d, 0x27),
            rate: f32_at(d, 0x28),
            shader: u8_at(d, 0x2E),
            shimmer: u8_at(d, 0x2F),
            speed_random: u8_at(d, 0x51),
            soft_range: f32_at(d, 0x54),
            near: f32_at(d, 0x0C),
            near_len: f32_at(d, 0x10),
            far_start: f32_at(d, 0x60),
            far_end: f32_at(d, 0x64),
        }
    }
}

/// `FWK ` (`sEffectFreeWork`, 0x20 bytes): type-specific parameters; for
/// the two-point strip (`cEspStrip2p` init `0x00F2E1E0`): extra history
/// samples (+0x00, the strip keeps 4 + this many), extra subdivisions per
/// segment (+0x02, 1 + this), smoothing (+0x04), width scales (+0x08, +0x0A
/// in tenths), layer count (+0x0C, ≤ 5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeWork {
    pub shorts: [i16; 16],
}

impl FreeWork {
    pub fn from_bytes(d: &[u8]) -> FreeWork {
        let mut shorts = [0i16; 16];
        for (i, s) in shorts.iter_mut().enumerate() {
            *s = i16_at(d, i * 2);
        }
        FreeWork { shorts }
    }
    /// Byte `off` of the block (the record classes read single bytes too,
    /// e.g. `esp01` +0x11 / +0x13, `esp02` +0x13 / +0x14).
    pub fn byte(&self, off: usize) -> u8 {
        let s = self.shorts.get(off / 2).copied().unwrap_or(0) as u16;
        if off.is_multiple_of(2) {
            s as u8
        } else {
            (s >> 8) as u8
        }
    }
    /// The u32 made of shorts `i` (low) and `i + 1` (high).
    pub fn u32_at(&self, i: usize) -> u32 {
        let lo = self.shorts.get(i).copied().unwrap_or(0) as u16 as u32;
        let hi = self.shorts.get(i + 1).copied().unwrap_or(0) as u16 as u32;
        lo | hi << 16
    }
    pub fn strip_samples(&self) -> usize {
        (4 + self.shorts[0].max(0)) as usize
    }
    pub fn strip_subdivisions(&self) -> usize {
        (1 + self.shorts[1].max(0)) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> Vec<u8> {
        // 1 record with PART + MOVE.
        let mut d = vec![0u8; 0x400];
        d[..4].copy_from_slice(b"EFF\0");
        LE::write_u32(&mut d[4..], 1);
        LE::write_u32(&mut d[8..], 0x20);
        LE::write_u32(&mut d[0xC..], 0x40);
        LE::write_u32(&mut d[0x10..], 0x40 + 23 * 16);
        LE::write_u32(&mut d[0x14..], 16);
        LE::write_u32(&mut d[0x18..], 23);
        let base = 0x40 + 23 * 16;
        LE::write_u32(&mut d[0x20..], base as u32);
        for (t, (tag, size, _)) in BLOCK_TYPES.iter().enumerate() {
            let e = 0x40 + t * 16;
            d[e + 4..e + 8].copy_from_slice(*tag);
            if t == 0 {
                LE::write_u32(&mut d[e + 8..], *size as u32);
            }
        }
        d[base..base + 2].copy_from_slice(&5i16.to_le_bytes());
        d
    }

    #[test]
    fn parse_minimal() {
        let d = build();
        let est = Est::parse(&d).unwrap();
        assert_eq!(est.records.len(), 1);
        assert_eq!(est.records[0].part().unwrap().kind, 5);
        assert!(est.records[0].movement().is_none());
        assert!(Est::parse(b"XXXX").is_err());
    }
}
