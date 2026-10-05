//! `esp12`, the effect model: an effect object that owns a game model
//! (`ef<id>.wmb` of the effect pack, else core) and drives its matrix, its
//! batches and the `ModelShaderJack` (the `MJ*` blocks: textures, UV
//! scrolls, fresnel / distortion curves, the shader constants and the
//! `Vfx*` shader the batches are drawn with).
//!
//! The model itself is drawn by the game's model renderer. This module is
//! the effect side: [`ModelProxy::draw`] returns a [`ModelDraw`] every step,
//! the interface the model renderer consumes (`docs/fx.md` "Effect models").
//!
//! * init `0x00F38E60`: `FWK` s0 the orientation mode (`+0x4F0`: 0 → 0,
//!   1 → 2 (face the motion), 2 → 1 (camera-facing), 3 → 4, 4 → 3);
//!   `PART+8` bit 0 → mode 5 (upright, facing the camera); s1 / s2 /
//!   byte 0x13 / 0x14 a child effect started on the model (never set in the
//!   data); byte 0x17 − 1 = the one batch drawn (else all); s3 → model flag
//!   `+0x364` 4. `0x00F38A30` → `0x00EF7EC0` (the motion of `MJSG` bytes
//!   0x10..0x12), `0x00F2CFB0` (the model id `MJSG+0x14`: 0xF000..0xF01F
//!   fixed slots, ≤ 0x1000 the pack's / core's models), `0x009F6260` (the
//!   batch range, the jack: `0x009DD0D0`, `0x009DD250`, `0x009F2A20`,
//!   `0x009E6AB0`, `0x009DD430`, `0x009DCF40` → `0x009D25B0` / `0x00FAE800`
//!   the shader).
//! * update `0x00F23160` → `0x00F15F30`: the shared step (`0x00F0B530`,
//!   `0x00EFB130`, `0x00EFBD40`), mode 2 `0x00ED8080`, the model matrix
//!   `0x00F0F590` (mode 5 `0x00F02FA0`), the visibility `0x00EFED20`, then
//!   `0x00EF7BD0` → `0x009F0FC0` (`0x009DCE10`, `0x009DD660` the jack step,
//!   `0x009ECCA0` → `0x009E6CC0` the batch parameters).

use crate::esp::{d3d_mul, euler_xyz, rate, Blk, Blocks, Camera, Esp, EspRng};
use glam::{Mat4, Vec3, Vec4};

/// A texture of the jack (`0x00EC90D0` / `0x00EC6E40`): an effect texture
/// file whose flipbook frame advances by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TexAnim {
    /// `+8`: texture file id (`0xFC..0x11F` = the frame-buffer textures).
    pub file: u16,
    /// `+0xA` first frame, `+0xB` last frame, `+0xC` frame, `+0xE` frames.
    pub first: u8,
    pub last: u8,
    pub frame: u16,
    pub count: u16,
    /// `+0x10` frame clock, `+0x14` frames before it moves, `+0x18` frames
    /// per step, `+0x1C` flags (bit 31 loop, bit 30 hold the last frame).
    pub clock: f32,
    pub delay: f32,
    pub speed: f32,
    pub flags: u32,
}

impl TexAnim {
    /// `0x00EC90D0` over a `MJCM` / `MJNM` / `MJMM` block; `frames` = the
    /// texture file's WTA entries (`None`: no such file).
    pub fn init(b: &Blk, rng: &mut EspRng, frames: impl Fn(u16) -> Option<u16>) -> Option<TexAnim> {
        let file = b.h(0);
        let count = if (0xFC..=0x11F).contains(&file) { 1 } else { frames(file)? };
        let first = b.b(0x10);
        let mut t = TexAnim { file, first, frame: first as u16, count, flags: b.u(3), delay: b.s(4) as f32, ..Default::default() };
        if b.h(6) != 0 {
            let r = rng.range(0.0, 1.0);
            t.frame = t.frame.wrapping_add(((b.s(6) as f32 + 1.0) * r * 0.999) as i32 as u16);
        }
        if t.count <= t.frame {
            t.frame = t.count.wrapping_sub(1);
        }
        let top = (t.count as u8).wrapping_sub(1);
        t.last = top;
        if b.h(2) != 0 {
            let l = (b.b(2)).wrapping_add(first).wrapping_sub(1);
            t.last = if top < l { top } else { l };
        }
        t.clock = t.frame as f32;
        let mut speed = b.s(8) as f32 * 0.01;
        if b.h(0xA) != 0 {
            speed = b.s(0xA) as f32 * 0.01 * rng.range(0.0, 1.0) + b.s(8) as f32 * 0.01;
        }
        t.speed = speed;
        Some(t)
    }

    /// `0x00EC6E40`: one step (`dt`) at the object's age `age`. Returns
    /// false when a flipbook without loop / hold ran out.
    pub fn step(&mut self, dt: f32, age: f32) -> bool {
        if self.first == self.last || age <= self.delay {
            return true;
        }
        self.clock += self.speed * dt;
        self.frame = self.clock as i32 as u16;
        if self.frame <= self.last as u16 && self.frame < self.count {
            return true;
        }
        let end = if self.last != 0 { self.last as f32 } else { self.count as f32 - 1.0 };
        let ok = if self.flags & 0x4000_0000 != 0 {
            self.clock = end;
            true
        } else if self.flags & 0x8000_0000 != 0 {
            self.clock = self.first as f32;
            if (self.count as f32) <= self.clock {
                self.clock = self.count as f32 - 1.0;
            }
            true
        } else {
            self.clock = end;
            self.frame = self.clock as i32 as u16;
            return false;
        };
        self.frame = self.clock as i32 as u16;
        ok
    }
}

/// A UV scroll of the jack (`0x00EC9270` / `0x00EC9530`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UvScroll {
    /// `+0` / `+4` UV scale, `+8` / `+0xC` scroll per frame, `+0x10` /
    /// `+0x14` offset, `+0x18` flags (1 scale set, 2 scrolling), `+0x1C`
    /// scroll decay per frame, `+0x20` frames before it decays, `+0x24`
    /// rotation in quarter turns (`fmod(deg / 90, 4)`).
    pub scale: [f32; 2],
    pub speed: [f32; 2],
    pub offset: [f32; 2],
    pub flags: u32,
    pub decay: f32,
    pub delay: f32,
    pub turns: f32,
}

impl UvScroll {
    /// `0x00EC9270` over the block's floats from `+0x14`.
    pub fn init(b: &Blk, rng: &mut EspRng) -> UvScroll {
        UvScroll::from_words(std::array::from_fn(|i| b.f(5 + i)), rng)
    }

    /// `0x00EC9270` over 13 floats (`0x00EC94A0` hands it the `FVWK`
    /// block of the model particles).
    pub fn from_words(w: [f32; 13], rng: &mut EspRng) -> UvScroll {
        let f = |i: usize| w[i];
        let mut s = UvScroll { scale: [f(0), f(1)], ..Default::default() };
        s.speed[0] = f(2) * 0.001 + f(8) * 0.001 * rng.sym();
        s.speed[1] = f(9) * 0.001 * rng.sym() + f(3) * 0.001;
        s.offset[0] = rng.sym() * f(6) + f(4);
        s.offset[1] = rng.sym() * f(7) + f(5);
        s.decay = if f(10) == 0.0 { 1.0 } else { f(10) };
        s.delay = f(11);
        s.turns = ((f(12) as f64 * (1.0 / 90.0) as f32 as f64) % 4.0) as f32;
        if s.scale != [0.0, 0.0] {
            s.flags |= 1;
        }
        if s.speed != [0.0, 0.0] {
            s.flags |= 2;
        }
        s
    }

    /// `0x00EC9530`.
    pub fn step(&mut self, dt: f32) {
        if self.flags & 2 == 0 {
            return;
        }
        if self.delay <= 0.0 {
            let k = rate(self.decay, dt);
            self.speed[0] *= k;
            self.speed[1] *= k;
        } else {
            self.delay -= dt;
        }
        for i in 0..2 {
            if self.speed[i] != 0.0 {
                self.offset[i] = (dt * self.speed[i] + self.offset[i]).fract();
            }
        }
    }

    /// The `(scale u, −scale v, offset u, offset v)` the batches get
    /// (`0x009E6CC0`).
    fn params(&self) -> [f32; 4] {
        let (u, v) = if self.flags & 1 != 0 { (self.scale[0], -self.scale[1]) } else { (1.0, -1.0) };
        [u, v, self.offset[0], self.offset[1]]
    }
}

/// A curve of the jack: the fresnel (`MJFN`, `0x00ECA5A0` / `0x00ECA680` /
/// `0x00EC8EA0`) or the distortion (`MJDT`, `0x00ECA3B0` / `0x00ECA490` /
/// `0x00EC8C70`; its fields sit 4 bytes later).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Curve {
    /// `+0` the value.
    pub value: f32,
    /// The distortion's `+4`: `MJDT` f2, the shader's start value.
    pub start: f32,
    /// The key phase (0..1) and its previous value.
    pub phase: f32,
    pub prev: f32,
    /// The keys' period when the block has none: the object's lifetime
    /// (`0x009F2A20` writes `+0x120` into the curve).
    pub life: f32,
    /// Byte offset of the block's fields (0 fresnel, 4 distortion).
    shift: usize,
}

impl Curve {
    /// `0x00ECA5A0` (`shift` 0) / `0x00ECA3B0` (`shift` 4). The spline keys
    /// (flag 0x40000000, `FixedSplineLoop`) are not used by any record.
    pub fn init(b: &Blk, shift: usize, life: f32, rng: &mut EspRng) -> Curve {
        let mut c = Curve { value: b.f(0), life, shift, prev: -1.0, ..Default::default() };
        if shift == 4 {
            c.start = b.f(2);
        }
        if b.b(if shift == 4 { 0x11 } else { 0xC }) == 1 {
            let h = b.h(0x3A + shift);
            if h != 0 {
                let f = h as f32 * 0.01 * rng.range(0.0, 1.0);
                c.phase = f;
                c.prev = f - 1.0;
            }
        }
        c
    }

    /// `0x00ECA680` / `0x00ECA490` at age `age`, step `dt`.
    pub fn step(&mut self, b: &Blk, age: f32, dt: f32) {
        let s = self.shift;
        let mode = b.b(if s == 4 { 0x11 } else { 0xC });
        if mode != 0 {
            self.keys(b, dt);
            return;
        }
        let t = (age + 1.0).max(0.0001);
        let n = b.s(0xA + s) as f32;
        if t <= n {
            self.value = t / n * b.f(0);
            return;
        }
        if ((b.s(0x8 + s) as i32 + b.s(0xA + s) as i32) as f32) < age {
            self.value *= rate(b.f(1), dt);
        }
    }

    /// `0x00EC8EA0` / `0x00EC8C70`: the linear keys (times at word 4 / 5,
    /// values at word 9 / 10), the phase looping with flag 0x80000000.
    fn keys(&mut self, b: &Blk, dt: f32) {
        let w = self.shift / 4;
        let mut period = b.h(0x38 + self.shift) as f32;
        if period == 0.0 {
            period = self.life;
            if period == 0.0 {
                return;
            }
        }
        self.prev = self.phase;
        self.phase += dt * (1.0 / period);
        if self.phase > 1.0 && b.u(0xF + w) & 0x8000_0000 != 0 {
            self.prev = self.phase;
            self.phase -= 1.0;
        }
        let p = self.phase;
        let time = |i: usize| b.f(4 + w + i);
        let val = |i: usize| b.f(9 + w + i);
        for i in 0..5 {
            if time(i) >= 1.0 {
                self.value = b.f(0) * val(i);
                return;
            }
            if time(i) <= p && p < time(i + 1) {
                let f = (p - time(i)) / (time(i + 1) - time(i));
                self.value = b.f(0) * ((1.0 - f) * val(i) + val(i + 1) * f);
                return;
            }
        }
        self.value = 0.0;
    }
}

/// The shader feature bits of a jack (`0x009D25B0` over `MJSG` word 0 and
/// `MJDT`), turned into the `Vfx*` shader name by `0x00FAE800` and the
/// table `0x018DAFA0` / `0x018DAFB0` (`0x00FAD470`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShaderKey(pub u32);

impl ShaderKey {
    pub fn new(mjsg0: u32, mjdt: &Blk) -> ShaderKey {
        let bit = |n: u32| mjsg0 >> n & 1 != 0;
        let (p0, p1, p2, p4, p5, p6, p7, p9) = (bit(29), bit(30), bit(24), bit(28), bit(23), bit(27), bit(31), bit(22));
        let (mut p10, mut p11) = (false, 0.0f32);
        if bit(26) && !mjdt.is_empty() {
            p11 = mjdt.f(0);
            p10 = mjdt.b(0x10) == 0;
        }
        let mut k = p6 as u32;
        if !p5 {
            k += 2;
        }
        if p4 {
            k += 4;
        }
        if p0 {
            k += 8;
        }
        if p7 {
            k += 0x10;
        }
        if p2 {
            k += 0x20;
        }
        if !p1 {
            k += 0x40;
        }
        if p10 {
            k += 0x80;
            if p9 {
                k += 0x100;
            }
        } else if p11 != 0.0 {
            k += 0x100;
        }
        ShaderKey(k)
    }

    /// The shader (material) name: `Vfx<00|10|20|30>_<5 letters>`.
    pub fn name(self) -> String {
        let j = self.0 & 0x7F;
        let prefix = ["00", "10", "20", "30"][(self.0 >> 7 & 3) as usize];
        let l1 = if j & 0x40 != 0 { 'S' } else { 'X' };
        let l3 = ['C', 'A', 'X', 'F'][(j & 3) as usize];
        let l4 = ['X', 'S', 'M', 'A'][(j >> 2 & 3) as usize];
        let l5 = ['X', 'A', 'L', 'W'][(j >> 4 & 3) as usize];
        format!("Vfx{prefix}_{l1}B{l3}{l4}{l5}")
    }
}

/// The model's render settings the jack writes into every batch material
/// (`0x009DD2E0` → `0x009DD430`), raw: their use is the model renderer's.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelRender {
    /// `MJSG` byte 0x16 (material `+0x514`).
    pub b514: u8,
    /// The draw layer (`PART+0x16`, material `+0x50C`) and the group (`+0x508`:
    /// 1 below 20, 2 from 20 with `PART+8` 0x2000000, else 0); 9999 /
    /// −9999 out of range.
    pub layer: i32,
    pub group: i32,
    /// Material flags `+0x51C`: 0x2000 (`PART+4` 0x400), 0x10000 (no
    /// `PART+4` 0x10), 0x800000 (`PART+8` 0x2000, textured materials only).
    pub flags: u32,
    /// `+0x518`: 2 − material flag 0x1000 when `PART+8` bit 31 (else 0 =
    /// unchanged).
    pub b518: bool,
    /// `+0x504`: 0 with `PART+8` 0x1000, else 1.
    pub f504: f32,
    /// `+0x488` / `+0x48C`: the UV rotations (quarter turns) of the colour
    /// map and of the normal (or mask) map.
    pub turns: [f32; 2],
}

/// One texture the batches get (`0x00A08DE0` kind 1 = colour map `MJCM`, 5
/// = normal map `MJNM`, 10 = mask map `MJMM`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelTexture {
    pub kind: u8,
    /// Effect texture file and its frame.
    pub file: u16,
    pub frame: u16,
    /// `(scale u, −scale v, offset u, offset v)`.
    pub uv: [f32; 4],
}

/// What the model renderer draws for one effect model this step (the
/// translated `0x00F15F30` / `0x009ECCA0` output).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelDraw {
    /// Effect model id (`ef<id>.wmb`) and the pack to look in first (then
    /// core).
    pub model: u16,
    /// The model's world matrix (`0x00F0F590`).
    pub world: Mat4,
    /// Batches drawn: `first..=last` (`0x009F6260`); the others hidden.
    pub first: u8,
    pub last: u8,
    /// The batches are drawn (alpha ≥ 0.01, `0x009E6CC0`); else hidden.
    pub visible: bool,
    /// The shader replacing the batches' materials (`ShaderKey::name`, a
    /// `shadersetting.bxm` shader name); `None` = the model's own materials
    /// (the model particles, `esp_debris`).
    pub shader: Option<String>,
    /// The material colour (`+0x20`): the object's RGB and alpha × visibility.
    pub color: Vec4,
    /// The jack's shader constants (0x50 bytes, `+0x20` of the batch
    /// materials onward): [0] `MJSG` w4 (flag 0x10000000), [1] distortion,
    /// [2] fresnel, [3] distortion start, [4] / [5] cube map (`MJCM` 0x10),
    /// [6] 1 with flag 0x2000000, [7..14] vertex animation (`MJVA`), [17] 1
    /// with flag 0x100000, [18] `FVWK` f0 (or 1).
    pub consts: [f32; 20],
    pub textures: Vec<ModelTexture>,
    pub render: ModelRender,
    /// Raw object bits handed to the model: `TEX+0x2C` (model `+0x44C`) and
    /// `PART+0x17` (model `+0x338`).
    pub tex_2c: u8,
    pub part_17: u8,
}

/// The type-12 state (`+0x450..+0x510` of the object and its jack module).
#[derive(Debug, Clone, Default)]
pub struct ModelProxy {
    /// `+0x4F0` orientation mode (1 camera-facing, 2 facing the motion, 5
    /// upright facing the camera).
    pub mode: u32,
    pub model: u16,
    pub first: u8,
    pub last: u8,
    /// `+0x4D0` the previous position (mode 2).
    pub prev: Vec4,
    /// Jack module flags `+0x3C` (1 / 2 / 4 UV scrolls, 0x40 no jack, 0x80 /
    /// 0x100 / 0x200 / 0x400 / 0x800 UV scale by the size).
    pub flags: u32,
    pub tex: [Option<TexAnim>; 3],
    pub scroll: [Option<UvScroll>; 3],
    pub fresnel: Option<Curve>,
    pub distortion: Option<Curve>,
    pub consts: [f32; 20],
    pub key: ShaderKey,
    pub render: ModelRender,
    pub tex_2c: u8,
    pub part_17: u8,
}

/// The raw blocks of a type-12 record the jack reads.
pub struct ModelBlocks<'a> {
    pub fwk: Blk<'a>,
    pub fvwk: Blk<'a>,
    /// Slots 15..22: `MJSG`, `MJCM`, `MJNM`, `MJMM`, `MJDT`, `MJFN`, `MJCM`
    /// (cube map), `MJVA`.
    pub mj: [Blk<'a>; 8],
}

impl<'a> ModelBlocks<'a> {
    pub fn of(r: &'a crate::RawRecord) -> ModelBlocks<'a> {
        let g = |s: usize| Blk(r.block(s).unwrap_or(&[]));
        ModelBlocks { fwk: g(8), fvwk: g(7), mj: std::array::from_fn(|i| g(15 + i)) }
    }
}

impl ModelProxy {
    /// `0x00F38E60` after the shared init. `batches` = the model's batch
    /// count (`0x009F6260`, capped at 100), `frames` = WTA entries of an
    /// effect texture file. `None` = the object fails (no model).
    pub fn init(o: &mut Esp, b: &Blocks, m: &ModelBlocks, batches: Option<usize>, frames: impl Fn(u16) -> Option<u16>) -> Option<ModelProxy> {
        let mjsg = &m.mj[0];
        if mjsg.is_empty() {
            return None;
        }
        let mut p = ModelProxy { model: mjsg.h(0x14), ..Default::default() };
        let mut range = (-1i32, -1i32);
        if !m.fwk.is_empty() {
            p.mode = match m.fwk.s(0) {
                0 => 0,
                1 => 2,
                2 => 1,
                3 => {
                    o.f30 |= 1;
                    4
                }
                4 => 3,
                _ => return None,
            };
            let n = m.fwk.c(0x17) as i32 - 1;
            range = (n, n);
        }
        if o.f3c & 1 != 0 {
            p.mode = 5;
        }
        // `0x00F2CFB0`: the model; `0x009F6260`: the batch range.
        let n = batches?.min(100);
        if n == 0 {
            return None;
        }
        p.first = 0;
        p.last = (n - 1) as u8;
        let whole = mjsg.h(0x14) == 0;
        if whole {
            // Model 0: one batch, no jack (`+0x3C` 0x40).
            p.flags |= 0x40;
            p.first = 0;
            p.last = 0;
        } else if range.0 != -1 {
            if range.0 == -2 {
                p.first = o.rng.int(0, p.last as u16) as u8;
            } else if range.0 < 0 || range.0 > p.last as i32 {
                return None;
            } else {
                p.first = range.0 as u8;
            }
            if range.1 == -2 {
                p.last = o.rng.int(p.first as u16, p.last as u16) as u8;
            } else if range.1 < p.first as i32 || range.1 > p.last as i32 {
                return None;
            } else {
                p.last = range.1 as u8;
            }
        }
        if !whole {
            p.jack(o, b, m, &frames)?;
        }
        p.key = ShaderKey::new(mjsg.u(0), &m.mj[4]);
        p.tex_2c = b.tex.b(0x2C);
        p.part_17 = b.part.b(0x17);
        o.f38 |= 0x10_0000;
        Some(p)
    }

    /// `0x009DD0D0` (which UV scrolls exist), `0x009F2A20` (the jack's
    /// textures, curves and constants), `0x009DD2E0` (render settings).
    fn jack(&mut self, o: &mut Esp, b: &Blocks, m: &ModelBlocks, frames: &impl Fn(u16) -> Option<u16>) -> Option<()> {
        let mjsg = &m.mj[0];
        let w0 = mjsg.u(0);
        // `0x00F8EE60`: a UV scroll exists when one of the 13 floats from
        // `+0x14` is non-zero.
        let has_scroll = |blk: &Blk| !blk.is_empty() && (0..13).any(|i| blk.f(5 + i) != 0.0);
        let mut c = [0.0f32; 20];
        c[1] = 1.0;
        c[18] = 1.0;
        let maps = [(31, 1usize, 0x80u32, 0x100u32), (30, 2, 0x200, 0x400), (29, 3, 0x800, 0x800)];
        for (i, &(bit, slot, fu, fv)) in maps.iter().enumerate() {
            if w0 >> bit & 1 == 0 {
                continue;
            }
            let blk = &m.mj[slot];
            if has_scroll(blk) {
                self.flags |= 1 << i;
            }
            self.tex[i] = Some(TexAnim::init(blk, &mut o.rng, frames)?);
            if self.flags & (1 << i) != 0 {
                self.scroll[i] = Some(UvScroll::init(blk, &mut o.rng));
            }
            let f = blk.u(0x12);
            if f & 0x8000_0000 != 0 {
                self.flags |= fu;
            }
            if f & 0x4000_0000 != 0 {
                self.flags |= fv;
            }
        }
        if w0 & 0x0800_0000 != 0 && !m.mj[5].is_empty() {
            self.fresnel = Some(Curve::init(&m.mj[5], 0, o.life as f32, &mut o.rng));
        }
        if w0 & 0x0400_0000 != 0 && !m.mj[4].is_empty() {
            let d = Curve::init(&m.mj[4], 4, o.life as f32, &mut o.rng);
            c[3] = d.start;
            self.distortion = Some(d);
        }
        if w0 & 0x20_0000 != 0 && !m.mj[7].is_empty() {
            let v = &m.mj[7];
            c[7] = v.f(4) * 0.1;
            c[8] = v.f(5) * 0.1;
            c[9] = v.f(6);
            c[10] = v.f(7);
            c[11] = o.rng.sym() * v.f(8);
            c[12] = v.f(0);
            c[13] = v.f(1);
            c[14] = v.f(2);
        }
        if w0 & 0x80_0000 != 0 && !m.mj[6].is_empty() {
            c[4] = m.mj[6].f(0);
            c[5] = m.mj[6].f(1);
        }
        if w0 & 0x2_0000 != 0 {
            c[4] = -c[4];
            c[5] = -c[5];
        }
        if w0 & 0x1000_0000 != 0 {
            c[0] = mjsg.f(4);
        }
        if w0 & 0x0200_0000 != 0 {
            c[6] = 1.0;
        }
        if w0 & 0x10_0000 != 0 {
            c[17] = 1.0;
        }
        if !m.fvwk.is_empty() && m.fvwk.f(0) != 0.0 {
            c[18] = m.fvwk.f(0);
        }
        self.consts = c;
        // `0x009DD2E0`.
        let mut r = ModelRender { f504: if o.f3c & 0x1000 != 0 { 0.0 } else { 1.0 }, b514: mjsg.b(0x16), ..Default::default() };
        r.turns[0] = self.scroll[0].map_or(0.0, |s| s.turns);
        r.turns[1] = self.scroll[1].map_or(0.0, |s| s.turns);
        if r.turns[1] == 0.0 {
            r.turns[1] = self.scroll[2].map_or(0.0, |s| s.turns);
        }
        let layer = b.part.c(0x16) as i32;
        if o.f3c & 0x0200_0000 == 0 {
            r.layer = if layer < -0x3F {
                9999
            } else if layer > 0x3E {
                -9999
            } else {
                layer
            };
        } else if layer < 0x14 {
            r.group = 1;
            r.layer = layer;
        } else {
            r.group = 2;
            r.layer = layer - 0x14;
        }
        if o.f38 & 0x400 != 0 {
            r.flags |= 0x2000;
        }
        if o.f38 & 0x10 == 0 {
            r.flags |= 0x10000;
        }
        if o.f3c & 0x2000 != 0 {
            r.flags |= 0x80_0000;
        }
        r.b518 = o.f3c & 0x8000_0000 != 0;
        self.render = r;
        Some(())
    }

    /// `0x00F15F30`: one update (the shared step, the orientation mode,
    /// the visibility, the jack). `bone` = the followed bone's matrix.
    pub fn step(&mut self, o: &mut Esp, b: &Blocks, m: &ModelBlocks, ctx: &crate::esp::StepCtx, eye: Vec3) {
        o.step_move(b, ctx);
        o.world(b, ctx.bone.as_ref());
        o.draw_size(b, ctx.bone.as_ref());
        if self.mode == 2 {
            // `0x00ED8080` / `0x00DDE510`: pitch and yaw of the motion since
            // the last step.
            let cur = o.pssa_off + o.pos;
            let d = cur - self.prev;
            let pitch = d.y.atan2((d.z * d.z + d.x * d.x).sqrt());
            let yaw = d.x.atan2(d.z);
            o.wrot.x -= pitch;
            o.wrot.y += yaw;
            self.prev = cur;
        }
        o.vis = o.visibility(&b.tex, eye);
        // `0x009DD660`: the jack (skipped while `dt == age`).
        if self.flags & 0x40 == 0 && o.dt != o.age {
            let (dt, age) = (o.dt, o.age);
            for t in self.tex.iter_mut().flatten() {
                t.step(dt, age);
            }
            for s in self.scroll.iter_mut().flatten() {
                s.step(dt);
            }
            if let Some(f) = self.fresnel.as_mut() {
                f.step(&m.mj[5], age, dt);
                self.consts[2] = f.value;
            }
            if let Some(d) = self.distortion.as_mut() {
                d.step(&m.mj[4], age, dt);
                self.consts[1] = d.value;
            }
        }
    }

    /// `0x00F0F590` (+ `0x00EE0200`, `0x00F02FA0`): the model's world
    /// matrix. `cam` = the camera (`0x00E9FE70` eye, `0x00E9FF30` axes).
    pub fn world(&self, o: &Esp, b: &Blocks, m: &ModelBlocks, cam: &Camera, bone: Option<&Mat4>) -> Mat4 {
        // The pivot (`MJSG` f1..f3, 0.5 = the model's origin).
        let mjsg = &m.mj[0];
        let pivot = Vec3::new(mjsg.f(1) - 0.5, mjsg.f(2) - 0.5, mjsg.f(3) - 0.5);
        model_world(o, b, cam, bone, self.mode, pivot)
    }
}

/// The effect objects' model matrix: `0x00F0F590` (type 12) and its copy
/// `0x00EFEE50` (the model particles 15 / 16 / 32 / 49, pivot from `TEX`).
/// `mode` 1 = camera-facing, 5 = upright facing the camera (`0x00F02FA0`).
pub fn model_world(o: &Esp, b: &Blocks, cam: &Camera, bone: Option<&Mat4>, mode: u32, pivot: Vec3) -> Mat4 {
    {
        let mut s = o.draw_size;
        if o.f30 & 0x400 != 0 {
            s.x = -s.x;
        }
        let p = (o.pssa_off + o.pos).truncate();
        // `0x00EE0200`: `TEX` f2 metres toward the camera.
        let k = b.tex.f(2);
        let mut off = Vec3::ZERO;
        if k != 0.0 {
            let d = cam.eye - o.wpos.truncate();
            if d != Vec3::ZERO {
                off = d.normalize() * k;
            }
        }
        let mut mtx = match (o.attached, bone) {
            (true, Some(bm)) => {
                let mut bm = *bm;
                if o.f3c & 0x4000_0000 != 0 {
                    let inv = |v: f32| if v != 0.0 { 1.0 / v } else { v };
                    let l = Vec3::new(bm.x_axis.truncate().length(), bm.y_axis.truncate().length(), bm.z_axis.truncate().length());
                    bm = d3d_mul(Mat4::from_scale(Vec3::new(inv(l.x), inv(l.y), inv(l.z))), bm);
                }
                let r = bm.transform_vector3(p);
                bm.w_axis += r.extend(0.0);
                d3d_mul(o.m200, bm)
            }
            _ => {
                let mut x = o.m200;
                x.w_axis += p.extend(0.0);
                x
            }
        };
        mtx.w_axis += off.extend(0.0);
        if mode == 1 {
            // Camera-facing: the axes' lengths on the camera's rotation.
            let t = mtx.w_axis;
            let l = Vec3::new(mtx.x_axis.truncate().length(), mtx.y_axis.truncate().length(), mtx.z_axis.truncate().length());
            let rot = Mat4::from_cols(cam.right.extend(0.0), cam.up.extend(0.0), cam.look.extend(0.0), Vec4::W);
            mtx = d3d_mul(Mat4::from_scale(l), rot);
            mtx.w_axis = t;
        }
        if mode == 5 {
            mtx = upright(o, mtx, cam, bone);
        } else {
            let r = o.wrot.truncate();
            if r != Vec3::ZERO {
                mtx = d3d_mul(euler_xyz(r), mtx);
            }
        }
        mtx = d3d_mul(Mat4::from_scale(s), mtx);
        let d = mtx.transform_vector3(pivot);
        mtx.w_axis += d.extend(0.0);
        mtx
    }
}

impl ModelProxy {

    /// `0x009E6CC0` / `0x009ECCA0`: what the batches get this step.
    pub fn draw(&self, o: &Esp, b: &Blocks, m: &ModelBlocks, cam: &Camera, bone: Option<&Mat4>, inst_alpha: f32) -> ModelDraw {
        let alpha = o.col.w * o.vis * inst_alpha;
        let (bx, by) = match bone {
            Some(bm) => (bm.x_axis.truncate().length(), bm.y_axis.truncate().length()),
            None => (1.0, 1.0),
        };
        let su = o.draw_size.x * bx;
        let sv = by * o.draw_size.y;
        let mut textures = Vec::new();
        if self.flags & 0x40 == 0 {
            let kinds = [(1u8, 0x80u32, 0x100u32), (5, 0x200, 0x400), (10, 0x800, 0x800)];
            for (i, t) in self.tex.iter().enumerate() {
                let Some(t) = t else { continue };
                let (ku, kv) = (kinds[i].1, kinds[i].2);
                let mut uv = [1.0, -1.0, 0.0, 0.0];
                let had = self.scroll[i].is_some();
                if let Some(s) = &self.scroll[i] {
                    uv = s.params();
                }
                if self.flags & ku != 0 {
                    uv[0] = if !had { su } else { uv[0] * su };
                }
                if self.flags & kv != 0 {
                    uv[1] = if !had { sv } else { uv[1] * sv };
                }
                textures.push(ModelTexture { kind: kinds[i].0, file: t.file, frame: t.frame, uv });
            }
        }
        ModelDraw {
            model: self.model,
            world: self.world(o, b, m, cam, bone),
            first: self.first,
            last: self.last,
            visible: alpha >= 0.01 && o.f30 & 0xC000_0000 == 0,
            shader: Some(self.key.name()),
            color: o.col.truncate().extend(alpha),
            consts: self.consts,
            textures,
            render: self.render,
            tex_2c: self.tex_2c,
            part_17: self.part_17,
        }
    }
}

/// What the owner's model draws for one `esp60` this step: an extra pass of
/// its own batches `first..=last` pushed out along the normals by
/// `thickness` (the `espmodelshadershellpolygon*` shaders), handed to the
/// owner by `0x009F23B0`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellDraw {
    /// Batches of the owner's model; `None` = all.
    pub batches: Option<(i32, i32)>,
    /// Packet `+0x50..+0x5C`: the object's RGB, alpha × visibility.
    pub color: Vec4,
    /// `+0x60`: `FWK` s4 · 0.001 + 0.01.
    pub thickness: f32,
    /// `+0x64` the fresnel curve, `+0x68` the distortion curve (packet flag
    /// 0x8000000), `+0x6C` `FVWK` f0 (or 1).
    pub fresnel: f32,
    pub distortion: Option<f32>,
    pub fvwk0: f32,
    /// `+0xA0` the shader mode: 4 fresnel (colour map), 5 distortion
    /// (normal map), else 0 / 2 (colour map; 2 with `FWK` s3) or 1 / 3
    /// (+ the mask map).
    pub mode: u32,
    /// `+0x90` / `+0x70` and `+0x94` / `+0x80`: up to two textures (frame,
    /// UV transform).
    pub textures: Vec<ModelTexture>,
    /// `+0x98`: `MJSG` byte 0x16; render slot `+0x490` (0x51, 0x4B, 0x4C)
    /// and layer `+0x494` (`0x009DB5D0`).
    pub b98: u8,
    pub slot: u32,
    pub layer: i32,
    /// `0x009D3450` bits 0..3: no `PART+4` 0x10, `PART+8` 0x10, `PART+8`
    /// 0x8000000, `PART+4` 0x400.
    pub bits: u8,
}

/// The type-60 state (`+0x450..+0x4A0`): a shell drawn over the model the
/// object is attached to.
///
/// * init `0x009F5C20`: attached, never let go (`PART+0x10` = −1); the
///   owner's model (`0x009DBA00`); `0x009DB5D0` the render slot / layer;
///   `0x009E5390` / `0x009F1D70` the jack (`MJCM` colour map, `MJNM`
///   normal map, `MJMM` mask map, their UV scrolls, the fresnel and
///   distortion curves); `0x009DB710` the batch range (`FWK` s0..s1, −1 all;
///   no `FWK` = batch 0); thickness `FWK` s4 · 0.001 + 0.01.
/// * update `0x009E5290` → `0x009DBA90`: the shared step (`0x00F0B530`,
///   `0x00EFD260`), the jack (`0x009D16E0`), the visibility (near fade, the
///   stop fade, × `+0x128` with `PART+8` 0x10000).
/// * draw `0x009F5DE0`: the packet (`ShellDraw`) when alpha ≥ 0.01.
#[derive(Debug, Clone, Default)]
pub struct ShellProxy {
    pub flags: u32,
    pub tex: [Option<TexAnim>; 3],
    pub scroll: [Option<UvScroll>; 3],
    pub fresnel: Option<Curve>,
    pub distortion: Option<Curve>,
    pub batches: Option<(i32, i32)>,
    pub thickness: f32,
    pub fvwk0: f32,
    pub b98: u8,
    pub slot: u32,
    pub layer: i32,
}

impl ShellProxy {
    /// `0x009F5C20` after the shared init (`o` must follow a bone of a
    /// model: `attached`).
    pub fn init(o: &mut Esp, b: &Blocks, m: &ModelBlocks, frames: impl Fn(u16) -> Option<u16>) -> Option<ShellProxy> {
        if !o.attached || o.detach_at != -1 {
            return None;
        }
        let mjsg = &m.mj[0];
        if mjsg.is_empty() {
            return None;
        }
        let mut p = ShellProxy::default();
        // `0x009DB5D0`.
        let layer = b.part.c(0x16) as i32;
        if o.f3c & 0x0200_0000 == 0 {
            p.slot = 0x51;
            p.layer = if layer > 0x3E { 99999 } else { layer };
        } else if layer < 0x14 {
            p.slot = 0x4B;
            p.layer = layer;
        } else if layer < 0x1E {
            p.slot = 0x4C;
            p.layer = layer - 0x14;
        } else {
            return None;
        }
        // `0x009E5390`: which UV scrolls exist (`0x00F8EE60`).
        let w0 = mjsg.u(0);
        let has_scroll = |blk: &Blk| !blk.is_empty() && (0..13).any(|i| blk.f(5 + i) != 0.0);
        for (i, bit) in [31u32, 30, 29].into_iter().enumerate() {
            if w0 >> bit & 1 != 0 && has_scroll(&m.mj[1 + i]) {
                p.flags |= 1 << i;
            }
        }
        // `0x009F1D70`.
        for (i, bit) in [31u32, 30, 29].into_iter().enumerate() {
            if w0 >> bit & 1 == 0 {
                continue;
            }
            let blk = &m.mj[1 + i];
            p.tex[i] = Some(TexAnim::init(blk, &mut o.rng, &frames)?);
            if p.flags & (1 << i) != 0 {
                p.scroll[i] = Some(UvScroll::init(blk, &mut o.rng));
            }
        }
        if w0 & 0x0800_0000 != 0 {
            p.fresnel = Some(if m.mj[5].is_empty() { Curve { prev: -1.0, ..Default::default() } } else { Curve::init(&m.mj[5], 0, o.life as f32, &mut o.rng) });
        }
        if w0 & 0x0400_0000 != 0 {
            p.distortion = Some(if m.mj[4].is_empty() { Curve { prev: -1.0, ..Default::default() } } else { Curve::init(&m.mj[4], 4, o.life as f32, &mut o.rng) });
        }
        // `0x009DB710`: the batch range.
        p.batches = if m.fwk.is_empty() {
            Some((0, 0))
        } else {
            let a = m.fwk.s(0) as i32;
            let z = (m.fwk.s(2) as i32).max(a);
            if a == -1 {
                None
            } else {
                Some((a, if z == -1 { i32::MAX } else { z }))
            }
        };
        if !m.fwk.is_empty() && m.fwk.h(6) != 0 {
            p.flags |= 0x10;
        }
        p.thickness = 0.01;
        if !m.fwk.is_empty() {
            p.thickness = m.fwk.s(8) as f32 * 0.001 + 0.01;
            if m.fwk.b(0x10) != 0 {
                p.flags |= 0x20;
            }
            if m.fwk.b(0x17) != 0 {
                p.flags |= 0x40;
            }
        }
        p.fvwk0 = if !m.fvwk.is_empty() && m.fvwk.f(0) != 0.0 { m.fvwk.f(0) } else { 1.0 };
        p.b98 = mjsg.b(0x16);
        o.bone_scale = 1.0;
        Some(p)
    }

    /// `0x009DBA90`: one update. `eye` = the camera.
    pub fn step(&mut self, o: &mut Esp, b: &Blocks, m: &ModelBlocks, ctx: &crate::esp::StepCtx, eye: Vec3) {
        o.step_move(b, ctx);
        o.world(b, ctx.bone.as_ref());
        o.draw_size(b, ctx.bone.as_ref());
        // `0x009D16E0`.
        if o.dt != o.age {
            let (dt, age) = (o.dt, o.age);
            for t in self.tex.iter_mut().flatten() {
                t.step(dt, age);
            }
            for s in self.scroll.iter_mut().flatten() {
                s.step(dt);
            }
            if let Some(f) = self.fresnel.as_mut() {
                f.step(&m.mj[5], age, dt);
            }
            if let Some(d) = self.distortion.as_mut() {
                d.step(&m.mj[4], age, dt);
            }
        }
        let mut v = crate::esp::near_fade(eye, o.wpos.truncate(), b.tex.f(3), b.tex.f(4));
        v *= o.stop_fade();
        if o.f3c & 0x1_0000 != 0 {
            v *= o.vis2;
        }
        o.vis = v;
    }

    /// `0x009F5DE0`: the packet, or `None` (alpha below 0.01, no texture).
    pub fn draw(&self, o: &Esp, inst_alpha: f32) -> Option<ShellDraw> {
        let alpha = o.vis * o.col.w * inst_alpha;
        if alpha < 0.01 || o.f30 & 0xC000_0000 != 0 {
            return None;
        }
        let uv = |i: usize| self.scroll[i].map_or([1.0, -1.0, 0.0, 0.0], |s| s.params());
        let tex = |i: usize, kind: u8| self.tex[i].map(|t| ModelTexture { kind, file: t.file, frame: t.frame, uv: uv(i) });
        let (textures, mode) = if self.fresnel.is_some() {
            (vec![tex(0, 1)?], 4)
        } else if self.distortion.is_some() {
            (vec![tex(1, 5)?], 5)
        } else {
            let c = tex(0, 1)?;
            match tex(2, 10) {
                Some(mk) => (vec![c, mk], ((self.flags & 0x10) | 8) >> 3),
                None => (vec![c], (self.flags >> 3) & 2),
            }
        };
        let mut bits = 0u8;
        if o.f38 & 0x10 == 0 {
            bits |= 1;
        }
        if o.f3c & 0x10 != 0 {
            bits |= 2;
        }
        if o.f3c & 0x0800_0000 != 0 {
            bits |= 4;
        }
        if o.f38 & 0x400 != 0 {
            bits |= 8;
        }
        Some(ShellDraw {
            batches: self.batches,
            color: o.col.truncate().extend(alpha),
            thickness: self.thickness,
            fresnel: self.fresnel.map_or(0.0, |f| f.value),
            distortion: self.distortion.map(|d| d.value),
            fvwk0: self.fvwk0,
            mode,
            textures,
            b98: self.b98,
            slot: self.slot,
            layer: self.layer,
            bits,
        })
    }
}

/// `0x00F02FA0` (mode 5): the bone's rotation (if any) under the
/// translation, Z / X rotations, then the X / Z axes turned to face the
/// camera around the Y axis, then the Y rotation. *Partial*: the order of
/// the first Z / X products is taken from the decompile's call order.
fn upright(o: &Esp, mut m: Mat4, cam: &Camera, bone: Option<&Mat4>) -> Mat4 {
    if let (true, Some(bm)) = (o.attached, bone) {
        let t = m.w_axis;
        m = *bm;
        m.w_axis = t;
    }
    let r = o.wrot;
    let mut rz = Mat4::IDENTITY;
    if r.z != 0.0 {
        rz = Mat4::from_rotation_z(r.z);
    }
    if r.x != 0.0 {
        rz = d3d_mul(rz, Mat4::from_rotation_x(r.x));
    }
    m = d3d_mul(rz, m);
    let y = m.y_axis.truncate().try_normalize().unwrap_or(Vec3::Y);
    let t = m.w_axis.truncate();
    let c = (cam.eye - t).try_normalize().or_else(|| (cam.eye - (cam.eye + cam.look)).try_normalize()).unwrap_or(Vec3::Y);
    let x = y.cross(c).try_normalize().unwrap_or(Vec3::Y);
    let z = x.cross(y).try_normalize().unwrap_or(Vec3::Y);
    m.x_axis = x.extend(0.0);
    m.y_axis = y.extend(0.0);
    m.z_axis = z.extend(0.0);
    if r.y != 0.0 {
        m = d3d_mul(Mat4::from_rotation_y(r.y), m);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_names_match_the_table() {
        // Rows of `0x018DAFB0` (`re/ca/vfxtab.py`).
        assert_eq!(ShaderKey(0x00).name(), "Vfx00_XBCXX");
        assert_eq!(ShaderKey(0x03).name(), "Vfx00_XBFXX");
        assert_eq!(ShaderKey(0x2E).name(), "Vfx00_XBXAL");
        assert_eq!(ShaderKey(0x7F).name(), "Vfx00_SBFAW");
        assert_eq!(ShaderKey(0x80 | 0x52).name(), "Vfx10_SBXXA");
        assert_eq!(ShaderKey(0x180 | 0x42).name(), "Vfx30_SBXXX");
        // `MJSG` 0x82000000 (colour map, flag 0x2000000): no normal map (S),
        // no cube map / fresnel (X), colour map (A).
        assert_eq!(ShaderKey::new(0x8200_0000, &Blk::empty()).name(), "Vfx00_SBXXA");
    }

    #[test]
    fn tex_anim_loops_and_holds() {
        let mut t = TexAnim { file: 1, first: 0, last: 3, frame: 0, count: 4, clock: 0.0, delay: 0.0, speed: 1.0, flags: 0x8000_0000 };
        for _ in 0..4 {
            t.step(1.0, 5.0);
        }
        assert_eq!(t.frame, 0);
        t.flags = 0x4000_0000;
        for _ in 0..6 {
            t.step(1.0, 5.0);
        }
        assert_eq!(t.frame, 3);
    }
}
