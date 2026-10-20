//! The effect object runtime, translated from the game's code (`cEsp` and
//! the record emitters `espEmt00`..`espEmt03`). Field names carry the
//! object offsets they model (`+0x180` = `pos`, ...); every function names
//! the address it follows. `docs/re/functions.md` lists the coverage.
//!
//! Conventions: the game composes D3DX row-vector matrices (`A * B` = apply
//! `A`, then `B`); here matrices are glam column-vector matrices of the
//! same transforms, so a D3DX product `A * B` is written `b * a`
//! (`d3d_mul`). A D3DX matrix row `i` is glam column `i`.

use glam::{Mat4, Vec2, Vec3, Vec4};

/// Little-endian field reader over a raw EST block (missing bytes read 0).
#[derive(Debug, Clone, Copy)]
pub struct Blk<'a>(pub &'a [u8]);

impl<'a> Blk<'a> {
    pub fn empty() -> Blk<'static> {
        Blk(&[])
    }
    fn get<const N: usize>(&self, off: usize) -> [u8; N] {
        let mut b = [0u8; N];
        if let Some(s) = self.0.get(off..off + N) {
            b.copy_from_slice(s);
        }
        b
    }
    /// Float word `w` (byte `w * 4`).
    pub fn f(&self, w: usize) -> f32 {
        f32::from_le_bytes(self.get(w * 4))
    }
    /// u32 word `w`.
    pub fn u(&self, w: usize) -> u32 {
        u32::from_le_bytes(self.get(w * 4))
    }
    /// Byte at `off`.
    pub fn b(&self, off: usize) -> u8 {
        self.get::<1>(off)[0]
    }
    /// Signed byte at `off`.
    pub fn c(&self, off: usize) -> i8 {
        self.b(off) as i8
    }
    /// u16 at `off`.
    pub fn h(&self, off: usize) -> u16 {
        u16::from_le_bytes(self.get(off))
    }
    /// i16 at `off`.
    pub fn s(&self, off: usize) -> i16 {
        self.h(off) as i16
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The per-object generator (`+0x114`): a 32-bit LCG.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EspRng(pub u32);

impl EspRng {
    pub fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        self.0
    }
    /// `1 − 2·(s >> 8)·2⁻²⁴` ∈ (−1, 1] (written inline in `0x00EDE4F0`).
    pub fn sym(&mut self) -> f32 {
        let f = (self.step() >> 8) as f32 * 5.960_465e-8;
        1.0 - (f + f)
    }
    /// `0x00DDE300`: `f = (s >> 8) / 16777215`, `(1 − f)·hi + lo·f`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let f = (self.step() >> 8) as f32 / 16_777_215.0;
        (1.0 - f) * hi + lo * f
    }
    /// `0x00DDE2A0`: an integer in `lo..=hi`.
    pub fn int(&mut self, lo: u16, hi: u16) -> u32 {
        let s = self.step();
        ((hi as u32 - lo as u32 + 1).wrapping_mul(s >> 16) >> 16) + lo as u32
    }
}

/// The per-frame factor `k` at step `dt`: `k / ((dt − k·dt) + k)` for
/// `k < 2` (a cheap stand-in for `k^dt`), `pow(k, dt)` (`0x00FDC1F0`) above,
/// `k` itself at `dt = 1` (the pattern repeated in `0x00EF8ED0`,
/// `0x00EF9850`, `0x00EDBA60`, `0x00EF9D70`, `0x00F3FD00`, ...).
pub fn rate(k: f32, dt: f32) -> f32 {
    if dt == 1.0 {
        k
    } else if k < 2.0 {
        k / ((dt - k * dt) + k)
    } else {
        k.powf(dt)
    }
}

/// D3DX `a * b` (apply `a`, then `b`).
pub fn d3d_mul(a: Mat4, b: Mat4) -> Mat4 {
    b * a
}

/// `0x00DDC1D0` / the inline X→Y→Z build of `0x00F0CCE0`, `0x00F1DAD0`:
/// the rotation applying X, then Y, then Z (D3DX `Rx·Ry·Rz`). Zero angles
/// are skipped like the game does (no effect on the result).
pub fn euler_xyz(r: Vec3) -> Mat4 {
    Mat4::from_rotation_z(r.z) * Mat4::from_rotation_y(r.y) * Mat4::from_rotation_x(r.x)
}

/// `0x00DDC1D0` mode 3: X, then Z, then Y (D3DX `Rx·Rz·Ry`).
pub fn euler_xzy(r: Vec3) -> Mat4 {
    Mat4::from_rotation_y(r.y) * Mat4::from_rotation_z(r.z) * Mat4::from_rotation_x(r.x)
}

/// Mean length of the three axes of a matrix (`0x00EDE4F0` end, `0x00EFBD40`).
pub fn axis_scale(m: &Mat4) -> f32 {
    (m.x_axis.truncate().length() + m.y_axis.truncate().length() + m.z_axis.truncate().length()) * 0.333_333_34
}

/// `0x00DDCAA0`: element-wise `a·(1 − t) + b·t`.
pub fn mat_lerp(a: &Mat4, b: &Mat4, t: f32) -> Mat4 {
    Mat4::from_cols_array(&std::array::from_fn(|i| b.to_cols_array()[i] * t + a.to_cols_array()[i] * (1.0 - t)))
}

/// One channel of a sine animation (`SZSA` / `PSSA` / `RTSA`, 7 floats per
/// channel in the object): phase, previous phase, frequency, frequency
/// change, amplitude, amplitude change, amplitude decay.
#[derive(Debug, Clone, Copy, Default)]
pub struct SinCh {
    pub phase: f32,
    pub prev: f32,
    pub freq: f32,
    pub freq_acc: f32,
    pub amp: f32,
    pub amp_vel: f32,
    pub amp_decay: f32,
}

impl SinCh {
    /// `0x00F3C060` (random phase) / `0x00F3C120` (given phase offset `r`):
    /// block channel `[phase, phase random, period, amplitude, freq change
    /// ×0.01, amplitude change ×0.01, amplitude decay]`.
    fn init(&mut self, b: &Blk, w: usize, r: f32) {
        let period = b.f(w + 2);
        self.freq = if period.abs() > 0.01 { std::f32::consts::TAU / period } else { 0.0 };
        self.prev = self.phase;
        self.phase += (r + b.f(w)) * self.freq;
        self.freq_acc = b.f(w + 4) * 0.01;
        self.amp = b.f(w + 3);
        self.amp_vel = b.f(w + 5) * 0.01;
        self.amp_decay = b.f(w + 6);
    }

    /// `0x00F3FD00`.
    fn step(&mut self, dt: f32) {
        const TAU: f32 = 6.283_185_5;
        self.prev = self.phase;
        self.phase += dt * self.freq;
        self.freq += self.freq_acc * dt;
        if TAU < self.phase {
            while TAU < self.phase {
                self.prev = self.phase;
                self.phase -= TAU;
            }
        }
        if self.phase < 0.0 {
            while self.phase < 0.0 {
                self.prev = self.phase;
                self.phase += TAU;
            }
        }
        self.amp += self.amp_vel * dt;
        self.amp *= rate(self.amp_decay, dt);
    }
}

/// A three-channel sine animation (`+0x278` size, `+0x2D0` position,
/// `+0x328` rotation).
#[derive(Debug, Clone, Copy, Default)]
pub struct SinAnim {
    pub ch: [SinCh; 3],
}

impl SinAnim {
    /// `0x00F3C2A0` / `0x00F3C4C0` (`0x00F3C1B0` for the size: always
    /// independent random phases). Block word 0 = flags: bit 31 = one shared
    /// random phase offset (word 2 range) and channel 0 a quarter turn ahead
    /// (circles), bit 30 = shared offset (word 9 range) and channel 1 ahead.
    fn init(b: &Blk, rng: &mut EspRng, shared: bool) -> SinAnim {
        let mut a = SinAnim::default();
        let flags = b.u(0);
        let ws = [1, 8, 15];
        if shared && flags & 0x8000_0000 != 0 {
            let r = rng.sym() * b.f(2);
            for (c, w) in a.ch.iter_mut().zip(ws) {
                c.init(b, w, r);
            }
            a.ch[0].prev = a.ch[0].phase;
            a.ch[0].phase += std::f32::consts::FRAC_PI_2;
        } else if shared && flags & 0x4000_0000 != 0 {
            let r = rng.sym() * b.f(9);
            for (c, w) in a.ch.iter_mut().zip(ws) {
                c.init(b, w, r);
            }
            a.ch[1].prev = a.ch[1].phase;
            a.ch[1].phase += std::f32::consts::FRAC_PI_2;
        } else {
            for (c, w) in a.ch.iter_mut().zip(ws) {
                let r = rng.sym() * b.f(w + 1);
                c.init(b, w, r);
            }
            if !shared {
                if flags & 0x8000_0000 != 0 {
                    a.ch[0].prev = a.ch[0].phase;
                    a.ch[0].phase += std::f32::consts::FRAC_PI_2;
                }
                if flags & 0x4000_0000 != 0 {
                    a.ch[1].prev = a.ch[1].phase;
                    a.ch[1].phase += std::f32::consts::FRAC_PI_2;
                }
            }
        }
        a
    }

    fn step(&mut self, dt: f32) {
        for c in &mut self.ch {
            c.step(dt);
        }
    }

    /// `sin(phase)·amp` per channel (`0x00EFB130`, `0x00EFBD40`).
    fn value(&self) -> Vec3 {
        Vec3::new(self.ch[0].phase.sin() * self.ch[0].amp, self.ch[1].phase.sin() * self.ch[1].amp, self.ch[2].phase.sin() * self.ch[2].amp)
    }
}

/// The blocks of one record, as the objects read them (`+0x54..+0x5C`:
/// the record's block table; `+0x24`: the movement block in use).
#[derive(Debug, Clone, Copy)]
pub struct Blocks<'a> {
    pub part: Blk<'a>,
    /// `MOVE` for objects, `EMMV` (or the default) for the emitter.
    pub mv: Blk<'a>,
    pub emif: Blk<'a>,
    pub tex: Blk<'a>,
    pub szsa: Blk<'a>,
    pub pssa: Blk<'a>,
    pub rtsa: Blk<'a>,
}

impl<'a> Blocks<'a> {
    /// The object view of a record (`MOVE` and its sine blocks 4..6).
    pub fn object(r: &'a crate::RawRecord) -> Blocks<'a> {
        let g = |s: usize| Blk(r.block(s).unwrap_or(&[]));
        Blocks { part: g(0), mv: g(1), emif: g(2), tex: g(3), szsa: g(4), pssa: g(5), rtsa: g(6) }
    }
    /// The emitter view (`EMMV` and its sine blocks 10..12; the manager's
    /// default movement when the record has no `EMMV`).
    pub fn emitter(r: &'a crate::RawRecord) -> Blocks<'a> {
        let g = |s: usize| Blk(r.block(s).unwrap_or(&[]));
        let mv = r.block(9).map_or(Blk(default_move()), Blk);
        Blocks { part: g(0), mv, emif: g(2), tex: g(3), szsa: g(10), pssa: g(11), rtsa: g(12) }
    }
}

/// The movement the emitter uses without an `EMMV` block (`0x00F09BA0`:
/// the manager's block at `+0xC0`). *Inferred* contents: unit size and
/// colour, no animation (the emitter scales its objects' sizes and colours
/// by its own).
fn default_move() -> &'static [u8] {
    static D: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut d = vec![0u8; 0x1B0];
        let mut put = |w: usize, v: f32| d[w * 4..w * 4 + 4].copy_from_slice(&v.to_le_bytes());
        for w in [13, 29, 32, 33, 38, 39, 41, 44, 50, 51, 52, 53, 59, 60, 61, 62, 88, 92] {
            put(w, 1.0);
        }
        d
    })
}

/// What a step of an object needs from outside (the `+0x3A0` work block,
/// `0x00EDFC20`).
#[derive(Debug, Clone, Copy)]
pub struct StepCtx {
    /// The world time scale (`0x009D59A0`; 1 at full speed).
    pub time_scale: f32,
    /// The bone the object follows (`+0x50` → its world matrix), if any.
    pub bone: Option<Mat4>,
}

/// The AR Mode pair of the object enable test: with AR Mode on
/// (`DAT_01BEA090` bit 0x40, `0x00416D50(0x19)`) objects whose `+0x40`
/// has `0x100000` fail, with it off those with `0x200000`. The group
/// update `0x00EF6600` and the manager's `0x00F415D4` skip a failing
/// object's update; the draws (`0x00F22BB0`) take `+0x20` instead of
/// `+0x1C`. The whole test is `esp_enable::enable_test` (what `sim::step`
/// runs); this is its AR pair alone.
/// Original: 0x009D5B00 (the AR bits)
pub fn ar_hides(f40: u32, ar: bool) -> bool {
    f40 & if ar { 0x10_0000 } else { 0x20_0000 } != 0
}

/// The camera for drawing (`+0x1E74` of the manager: a rotation whose rows
/// are the camera axes, and the eye at `+0x40`).
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub right: Vec3,
    pub up: Vec3,
    /// The view direction (D3D's camera +Z).
    pub look: Vec3,
    pub eye: Vec3,
}

/// One effect object (`cEsp`, the fields every `esp<NN>` shares).
#[derive(Debug, Clone)]
pub struct Esp {
    /// `+0x30` state flags (`0x80000000` dead, `0x4000` moves, `0x8000`
    /// faded in, `0x800` no RGB decay, `0x20` pre-multiplied blend,
    /// `0x2000000` instance scale, `0x4000000` emitter).
    pub f30: u32,
    /// `+0x34` more state (`0x1000000` skipped step, `0x200000`, ...).
    pub f34: u32,
    /// `+0x38` = `PART+4` flags.
    pub f38: u32,
    /// `+0x3C` = `PART+8` flags.
    pub f3c: u32,
    /// `+0x40` = `PART+0x20` (`0x200000` only in AR Mode, `0x100000`
    /// not in AR Mode: `ar_hides`).
    pub f40: u32,
    /// `+0x44` (bit 31: the enable test's once-latch of `+0x40` bit
    /// 0x400000, `esp_enable::enable_test`).
    pub f44: u32,
    /// The enable test (`0x009D5B00`) failed this step: not updated, not
    /// drawn.
    pub cond_hidden: bool,
    /// `+0x4C` the PART type.
    pub kind: i16,
    /// `+0x4E` the bone followed (−2 free, −3 screen).
    pub bone: i16,
    /// `+0x50 != 0`: attached to the bone (positions are bone-local).
    pub attached: bool,
    /// `+0x400` (`PART+0x10`): the frame the object lets go of its bone.
    pub detach_at: i16,
    /// `+0xA4` the instance's scale.
    pub inst_scale: f32,
    /// The size scale of the effect controller the object is linked to
    /// (`+0x84` → controller `+0x5C..+0x64` with flag `+0x68` 0x10; set by
    /// `0x005CA330`, `Et0006`'s): `None` without the flag.
    pub ctl_size: Option<Vec3>,
    /// `+0x100` drawn size (x, y, z).
    pub draw_size: Vec3,
    /// `+0x10C` the bone matrix's scale.
    pub bone_scale: f32,
    /// `+0x110` this step's time.
    pub dt: f32,
    pub rng: EspRng,
    /// `+0x118` age (frames), `+0x11C` the previous age, `+0x120` lifetime.
    pub age: f32,
    pub prev: f32,
    pub life: u32,
    /// `+0x124` visibility (camera fades), `+0x128` its extra factor.
    pub vis: f32,
    pub vis2: f32,
    /// `+0x12C` bounding radius.
    pub radius: f32,
    /// `+0x140` world-space acceleration (`MOVE` w85..87).
    pub wind: Vec4,
    /// `+0x150` velocity, `+0x160` acceleration.
    pub vel: Vec4,
    pub acc: Vec4,
    /// `+0x170` sine position offset, `+0x180` position, `+0x190` world
    /// position (drawn).
    pub pssa_off: Vec4,
    pub pos: Vec4,
    pub wpos: Vec4,
    /// `+0x1B0` rotation, `+0x1C0` drawn rotation, `+0x1D0` spin,
    /// `+0x1E0` sine rotation offset (radians).
    pub rot: Vec4,
    pub wrot: Vec4,
    pub spin: Vec4,
    pub rtsa_off: Vec4,
    /// `+0x1F0` size x, `+0x1F4` y, `+0x1F8` z, `+0x1FC` uniform scale.
    pub size: Vec4,
    /// `+0x200` orientation matrix (emitter rotation of oriented quads).
    pub m200: Mat4,
    /// `+0x240` base colour, `+0x250` colour.
    pub col_base: Vec4,
    pub col: Vec4,
    /// `+0x260` size velocity (mode 0) / curve clock and base size (mode 1).
    pub size_v: Vec4,
    /// `+0x270` alpha decay (mode 0) / curve clock (mode 1), `+0x274`
    /// curve duration.
    pub col_k: f32,
    pub col_dur: f32,
    pub szsa: Option<SinAnim>,
    pub pssa: Option<SinAnim>,
    pub rtsa: Option<SinAnim>,
    /// `+0x380` = `MOVE` w90.
    pub user: u32,
    /// `+0x428` draw type, `+0x42A` its fallback, `+0x42C` soft range.
    pub draw_type: u16,
    pub draw_fallback: u16,
    pub soft: f32,
    /// `+0x431` last frame, `+0x432` frame, `+0x434` frame count, `+0x438`
    /// frame clock, `+0x43C` frames per step, `+0x442` blend frame.
    pub frame_last: u8,
    pub frame: u16,
    pub frame_count: u32,
    pub frame_t: f32,
    pub frame_speed: f32,
    pub frame_next: u16,
    /// `+0x440` blend mode (`TEX+0x25`).
    pub blend: u8,
    /// `+0x40E` / `+0x40F` (`MOVE` bytes 0x152 / 0x153).
    pub b40e: u8,
    pub b40f: u8,
    /// The stop (`0x00EDBE30`, `+0x30` 0x10): `+0x90` fade length, `+0x94`
    /// / `+0x98` delay left (and its previous value), `+0x9C` / `+0xA0`
    /// fade left (and its previous value).
    pub stop: [f32; 5],
}

impl Default for Esp {
    fn default() -> Esp {
        Esp {
            f30: 0,
            f34: 0,
            f38: 0,
            f3c: 0,
            f40: 0,
            f44: 0,
            cond_hidden: false,
            kind: 0,
            bone: -2,
            attached: false,
            detach_at: -1,
            inst_scale: 1.0,
            ctl_size: None,
            draw_size: Vec3::ZERO,
            bone_scale: 1.0,
            dt: 1.0,
            rng: EspRng(0),
            age: 0.0,
            prev: -1.0,
            life: 0,
            vis: 1.0,
            vis2: 1.0,
            radius: 0.0,
            wind: Vec4::ZERO,
            vel: Vec4::ZERO,
            acc: Vec4::ZERO,
            pssa_off: Vec4::ZERO,
            pos: Vec4::ZERO,
            wpos: Vec4::ZERO,
            rot: Vec4::ZERO,
            wrot: Vec4::ZERO,
            spin: Vec4::ZERO,
            rtsa_off: Vec4::ZERO,
            size: Vec4::ZERO,
            m200: Mat4::IDENTITY,
            col_base: Vec4::ZERO,
            col: Vec4::ZERO,
            size_v: Vec4::ZERO,
            col_k: 0.0,
            col_dur: 0.0,
            szsa: None,
            pssa: None,
            rtsa: None,
            user: 0,
            draw_type: DRAW_NONE,
            draw_fallback: 0,
            soft: 0.0,
            frame_last: 0,
            frame: 0,
            frame_count: 1,
            frame_t: 0.0,
            frame_speed: 0.0,
            frame_next: 0,
            blend: 0,
            b40e: 0,
            b40f: 0,
            stop: [0.0; 5],
        }
    }
}

pub const F30_DEAD: u32 = 0x8000_0000;

/// Where a draw function takes a sampler's texture or a constant from
/// (the draw functions of the table `0x016E30A8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Src {
    /// Draw work `+0x18`: the flipbook frame.
    Tex,
    /// `+0x1C`: the mask texture.
    Mask,
    /// `+0x20`: the next flipbook frame (texture blend).
    BlendFrame,
    /// `0x01EE5420`: the scene's depth (read as `x * g_CameraParam.y + g_CameraParam.x`).
    Depth,
    /// The frame behind the effect (the shimmer's background table
    /// `0x016DFD38`, the point light's `0x01EE5418`).
    Frame,
    /// `+0x80`: the draw colour (`0x00F46F60`) × the colour table `0x018D7130`.
    Color,
    /// `+0x90` / `+0xA0` / `+0xC0` (`0x00F49230`, `0x00F26B40`).
    P90,
    Pa0,
    BlendRate,
}

/// Per draw type: the samplers (register, source) and the constants
/// (shader constant name, source) its draw function sets
/// (`re/ca/t7.py` over the draw functions and the shader setups of
/// `0x00EC4C90`; the point light 2 frame / depth pair resolved from its
/// shader). Every draw also sets `g_WorldViewProjMatrix`; the manager sets
/// `g_CameraParam` and `g_TargetUvParam` per frame. Types missing here
/// (multi-particle, projection, range light, false volume) are not
/// translated.
/// Sampler bindings (register, source) of a draw type.
pub type SamplerBindings = &'static [(u32, Src)];
/// Constant bindings (name, source) of a draw type.
pub type ConstBindings = &'static [(&'static str, Src)];

pub const DRAW_BINDINGS: &[(u16, SamplerBindings, ConstBindings)] = &[
    (0x00, &[(0, Src::Tex)], &[("g_MatrialColor", Src::Color)]),
    (0x01, &[(0, Src::Tex)], &[("g_MatrialColor", Src::Color)]),
    (0x02, &[(0, Src::Tex), (1, Src::BlendFrame)], &[("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x03, &[(0, Src::Tex), (1, Src::Mask)], &[("g_MatrialColor", Src::Color)]),
    (0x04, &[(0, Src::Tex), (1, Src::Mask), (2, Src::BlendFrame)], &[("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x05, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x06, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_SubFadeParameter", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x07, &[(0, Src::Tex), (1, Src::Frame)], &[("g_Rate", Src::P90), ("g_Blur", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x08, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_Blur", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x09, &[(0, Src::Tex)], &[]),
    (0x0a, &[(0, Src::Tex), (1, Src::Mask)], &[]),
    (0x0b, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask)], &[("g_Rate", Src::P90)]),
    (0x0c, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask), (3, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_BlendRate", Src::BlendRate)]),
    (0x0d, &[(0, Src::Tex), (1, Src::Mask)], &[]),
    (0x0e, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x0f, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_Color2", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x10, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_Color2", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x11, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_Color2", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x12, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_Color2", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    // `0x00F6E730` sets s0 / s1 only; the pixel shader's `g_Sampler2` (s13)
    // is decoded with `g_CameraParam` like the soft particles' depth
    // (*inferred*: the manager's scene depth).
    (0x13, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x14, &[(0, Src::Tex), (1, Src::Mask)], &[("g_MatrialColor", Src::Color)]),
    (0x15, &[(0, Src::Tex), (1, Src::Mask), (2, Src::BlendFrame)], &[("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x16, &[(0, Src::Tex), (1, Src::Mask), (2, Src::BlendFrame)], &[("g_BlendRate", Src::BlendRate)]),
    (0x17, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x18, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x19, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x1a, &[(0, Src::Tex), (1, Src::Depth), (2, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x1b, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x1c, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x1d, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x1e, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x1f, &[(0, Src::Tex), (1, Src::Mask), (2, Src::Depth), (3, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_BlendRate", Src::BlendRate)]),
    (0x21, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x22, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x23, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x24, &[(0, Src::Tex), (1, Src::Depth), (2, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_BlendRate", Src::BlendRate)]),
    (0x25, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x26, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x27, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x28, &[(0, Src::Tex)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x29, &[(0, Src::Tex)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x2a, &[(0, Src::Tex), (1, Src::Mask), (2, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    // `g_SamplerZmap` (s13 → slot 3): the scene depth (*inferred*, as 0x13).
    (0x2b, &[(0, Src::Tex), (1, Src::Mask), (2, Src::BlendFrame), (3, Src::Depth)], &[("g_Rate", Src::P90), ("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x2c, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x2e, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x2f, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x31, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Frame)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x32, &[(0, Src::Tex)], &[("g_MatrialColor", Src::Color), ("g_Rate", Src::P90)]),
    (0x33, &[(0, Src::Tex)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x34, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x35, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x36, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x37, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90)]),
    (0x38, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color)]),
    (0x39, &[(0, Src::Tex), (1, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_BlendRate", Src::BlendRate)]),
    (0x3b, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask), (3, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x3c, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask), (3, Src::BlendFrame)], &[("g_Rate", Src::P90), ("g_BlendRate", Src::BlendRate), ("g_MatrialColor", Src::Color)]),
    (0x3d, &[(0, Src::Tex)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x3e, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x3f, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x40, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x41, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x42, &[(0, Src::Tex), (1, Src::BlendFrame)], &[("g_Rate", Src::Pa0), ("g_MatrialColor", Src::Color), ("g_BlendRate", Src::BlendRate)]),
    (0x43, &[(0, Src::Tex)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x44, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x45, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x46, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x47, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x48, &[(0, Src::Tex), (1, Src::Depth), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_AlphaRate", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x60, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_SubFadeParameter", Src::Pa0)]),
    (0x61, &[(0, Src::Tex), (1, Src::Depth)], &[("g_Rate", Src::P90), ("g_MatrialColor", Src::Color), ("g_SubFadeParameter", Src::Pa0)]),
    (0x66, &[(1, Src::Frame)], &[("g_Rate", Src::P90), ("g_Blur", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    // `0x00F77AD0` (`ShaderSetUpBlurMask`) / `0x00F77CA0` (`...SoftPT3D`):
    // the screen blur's handles plus the mask `+0x1C` (`+0x70`) and the
    // scene depth `0x01EE5420` (`+0x7C`).
    (0x6b, &[(1, Src::Frame), (2, Src::Mask)], &[("g_Rate", Src::P90), ("g_Blur", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x6c, &[(1, Src::Frame), (2, Src::Mask), (3, Src::Depth)], &[("g_Rate", Src::P90), ("g_Blur", Src::Pa0), ("g_MatrialColor", Src::Color)]),
    (0x6e, &[(0, Src::Tex), (1, Src::Mask)], &[]),
    (0x6f, &[(0, Src::Tex), (1, Src::Mask)], &[]),
    (0x70, &[(0, Src::Tex)], &[("g_MatrialColor", Src::Color), ("g_Rate", Src::P90)]),
    (0x71, &[(0, Src::Tex), (1, Src::Mask)], &[("g_MatrialColor", Src::Color), ("g_Rate", Src::P90)]),
    (0x72, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90)]),
    (0x73, &[(0, Src::Tex), (1, Src::Mask)], &[("g_MatrialColor", Src::Color), ("g_Rate", Src::P90)]),
    (0x74, &[(0, Src::Tex), (1, Src::Mask)], &[("g_Rate", Src::P90)]),
    (0x75, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask)], &[("g_MatrialColor", Src::Color), ("g_Rate", Src::P90), ("g_LuminanceRate", Src::Pa0)]),

];

/// The bindings of draw type `t`.
pub fn draw_bindings(t: u16) -> Option<(SamplerBindings, ConstBindings)> {
    DRAW_BINDINGS.iter().find(|e| e.0 == t).map(|e| (e.1, e.2))
}
/// The draw type that draws nothing (`0x00F5C0D0`).
pub const DRAW_NONE: u16 = 0x79;

/// The shader of each draw type (draw table `0x016E30A8`: the draw
/// function's shader object, named by its setup in `0x00EC4C90`; files
/// `<name>.vso` / `.pso` in `shadereff.dat`). Empty = no shader (0x64,
/// 0x65 and 0x79 draw nothing; 0x6D's object is not named).
pub const DRAW_SHADERS: [&str; 0x7A] = [
    "EspShaderBase",
    "EspShaderPixelNoClip",
    "espshadertexblend",
    "EspShaderMask",
    "EspShaderMask_TexBlend",
    "EspShaderShimmer",
    "espshadershimmersubfade",
    "espshadershimmerblur",
    "EspShaderShimmerBlurSoftParticle",
    "EspShaderTile",
    "EspShaderMask2",
    "EspShaderShimmer2",
    "EspShaderShimmer_texblend",
    "EspShaderAlMaskVC",
    "EspShaderPsMask",
    "EspShaderPsMask_Edge",
    "EspShaderPsMask_Edge_Mul",
    "EspShaderPsMask_EdgeOnly",
    "EspShaderPsMask_EdgeMulOnly",
    "EspShaderPsMask_SP",
    "EspShaderAlMask",
    "EspShaderAlMask_TexBlend",
    "EspShaderAlMaskVC_TexBlend",
    "EspShaderSoftPT",
    "EspShaderSoftPT_CA",
    "EspShaderSoftPT3D",
    "EspShaderSoftPT3D_TexBlend",
    "EspShaderSoftPT3DMask",
    "EspShaderSoftPT3DMaskVC",
    "EspShaderSoftPT3DAlMask",
    "EspShaderSoftPT3DAlMaskVC",
    "EspShaderSoftPT3DAlMask_TexBlend",
    "EspShaderSoftPT3D_Fog",
    "EspShaderSoftPTToneCurve",
    "EspShaderSoftPTToneCurveAlpha",
    "EspShaderSoftPT3DToneCurve",
    "EspShaderSoftPT3DToneCurve_TexBlend",
    "EspShaderSoftPT3DToneCurveAlpha",
    "EspShaderSoftPTMono",
    "EspShaderSoftPT3DMono",
    "EspShaderMono",
    "EspShaderMonoBrightness",
    "EspShaderMonoBrightnessAlmaskTexblend",
    "EspShaderMonoBrightnessAlmaskTexblendSoftPT",
    "EspShaderMonoMask",
    "EspShaderBump",
    "EspShaderPointLight",
    "EspShaderPointLight3D",
    "EspShaderPointLight3D_Fog",
    "EspShaderPointLight2",
    "espshadersubfade",
    "EspShaderToneCurve",
    "EspShaderToneCurveMask",
    "EspShaderToneCurveMaskSp",
    "EspShaderToneCurveAlMask",
    "espshadertonecurvealmaskvc",
    "EspShaderToneCurveAlMaskSp",
    "EspShaderToneCurve_TexBlend",
    "EspShaderToneCurveRGB_MB",
    "EspShaderToneCurveMaskSp_TexBlend",
    "EspShaderToneCurveAlMaskSp_TexBlend",
    "espshadertonecurvealpha",
    "espshadertonecurvealphamask",
    "espshadertonecurvealphamasksp",
    "espshadertonecurvealphaalmask",
    "espshadertonecurvealphaalmasksp",
    "espshadertonecurvealpha_texblend",
    "espshadertonecurve_ta",
    "espshadertonecurvesp_ta",
    "EspShaderToneCurveMask_ta",
    "EspShaderToneCurveMaskSp_ta",
    "EspShaderToneCurveAlMask_ta",
    "EspShaderToneCurveAlMaskSp_ta",
    "EspShaderRangeLight",
    "EspShaderRangeLightTex",
    "espshaderfalsevolumeparticle",
    "espshaderfalsevolumeparticle",
    "espshaderfalsevolumeparticle",
    "espshaderfalsevolumeparticle",
    "espshadermultiparticle",
    "espshadermultiparticlewater",
    "espshadermultiparticle3d",
    "espshadermultimoveparticle",
    "espshadermultimoveparticlewater",
    "espshadermultimoveparticlecylinder",
    "espshadermultimoveparticlecb",
    "espshadermultimoveparticlebillbord",
    "espshadermultimoveparticlebillbordatl",
    "espshadermultimoveparticlebillbord_Shimmer",
    "espshadermultimoveparticleSSB",
    "espshadermultimoveparticleSSBAtl",
    "espshadermultiparticlebillbord",
    "espshadermultiparticlebillbordatl",
    "espshadermultimoveline",
    "espshaderpolyline",
    "espshaderMultiDirBillbord",
    "espshadersoftptsubfade",
    "espshadersoftpt3dsubfade",
    "espshadershimmersoftparticle",
    "espshadershimmersoftparticlevc",
    "",
    "",
    "EspShaderScreenBlur",
    "EspShaderProjection",
    "EspShaderProjectionTile",
    "EspShaderProjection_Fog",
    "EspShaderProjection_Fog_Mul",
    "EspShaderBlurMask",
    "espshaderblurmasksoftpt",
    "",
    "effectwaterfluidwavesimulate",
    "effectwaterfluidnormalmap",
    "espshaderluminance",
    "espshaderluminancemask",
    "espshaderluminancemaskvc",
    "espshaderluminancealmask",
    "espshaderluminancealmaskvc",
    "espshaderluminanceshimmer",
    "EspShaderScreenDirtDetection",
    "EspShaderScreenMaskDetection",
    "EspShaderBlockNoize",
    "",
];

/// Where an object starts (the caller's side of `0x00F2D190` /
/// `0x00EFCBB0`).
#[derive(Debug, Clone, Copy)]
pub struct Spawn {
    /// The matrix the emitter hands over (its own frame, `0x00F1DAD0`).
    pub matrix: Mat4,
    pub seed: u32,
    /// The bone resolved for the record (`PART+0x0E`, the caller's
    /// override, −2 when the emitter sub-steps).
    pub bone: i16,
    /// The bone's world matrix when the object follows it.
    pub bone_matrix: Option<Mat4>,
    /// Frames (WTA entries) of the colour texture.
    pub frames: u32,
    /// The instance scale (`+0xA4`).
    pub inst_scale: f32,
}

impl Esp {
    pub fn dead(&self) -> bool {
        self.f30 & F30_DEAD != 0
    }

    /// `0x00F2D190` (base init) with `0x00EDE4F0` (movement),
    /// `0x00F26850` / `0x00ED4FF0` (texture and flipbook).
    pub fn init(b: &Blocks, s: &Spawn) -> Esp {
        let mut o = Esp { f38: b.part.u(1), f3c: b.part.u(2), f40: b.part.u(8), kind: b.part.s(0), inst_scale: s.inst_scale, ..Esp::default() };
        o.bone_init(b, s);
        o.rng = EspRng(s.seed);
        o.life = b.part.h(2) as u32;
        o.move_init(&b.mv, b, s.bone_matrix.as_ref());
        // Random UV flips (PART+4 0x20000 → +0x38 0x80000, 0x10000 → 0x40000).
        if o.f38 & 0x2_0000 != 0 {
            if o.rng.sym() >= 0.0 {
                o.f38 &= !0x8_0000;
            } else {
                o.f38 |= 0x8_0000;
            }
        }
        if o.f38 & 0x1_0000 != 0 {
            if o.rng.sym() >= 0.0 {
                o.f38 &= !0x4_0000;
            } else {
                o.f38 |= 0x4_0000;
            }
        }
        if o.f38 & 0x0100_0000 != 0 {
            o.f34 |= 0x20_0000;
        }
        // Into the emitter's frame (`0x00EDC5C0`); screen objects take its
        // x scale for their size.
        if (o.bone != -3 || o.f38 & 0x200 != 0) && o.f38 & 0x8000 == 0 {
            o.transform(&s.matrix);
            if o.bone == -3 {
                let k = s.matrix.x_axis.x;
                o.size.x *= k;
                o.size.y *= k;
            }
        }
        o.tex_init(&b.tex, s.frames);
        o.f34 |= 0x0400_0000;
        if ((o.bone as i32 + 13) as u16) < 10 {
            o.f38 |= 0x400;
        }
        o
    }

    /// `0x00EFCBB0`: the bone, minus the manager lookups.
    fn bone_init(&mut self, b: &Blocks, s: &Spawn) {
        self.bone = s.bone;
        if self.f30 & 0x0400_0000 == 0 && b.emif.b(0x10) != 0 {
            self.bone = -2;
        }
        if self.bone > -2 && s.bone_matrix.is_some() {
            self.attached = true;
            self.detach_at = b.part.s(0x10);
        }
        if self.attached {
            self.f30 |= 4;
        }
    }

    /// `0x00EDC5C0`: position, velocity and acceleration into frame `m`;
    /// oriented objects take its rotation into `+0x200`.
    pub fn transform(&mut self, m: &Mat4) {
        let p = m.transform_point3(self.pos.truncate());
        self.pos = p.extend(self.pos.w);
        self.vel = m.transform_vector3(self.vel.truncate()).extend(self.vel.w);
        self.acc = m.transform_vector3(self.acc.truncate()).extend(self.acc.w);
        if self.f30 & 1 == 0 {
            if self.f38 & 0x10_0000 == 0 && self.f38 & 0x21 == 0 && self.f3c & 1 == 0 && self.f3c & 0x8_0000 == 0 {
                return;
            }
            let mut r = *m;
            r.w_axis = Vec4::W;
            if self.f3c & 0x4000_0000 != 0 {
                // Rotation only (axes normalised).
                r.x_axis = r.x_axis.truncate().normalize_or_zero().extend(0.0);
                r.y_axis = r.y_axis.truncate().normalize_or_zero().extend(0.0);
                r.z_axis = r.z_axis.truncate().normalize_or_zero().extend(0.0);
            }
            self.m200 = d3d_mul(self.m200, r);
        } else if self.f3c & 0x4000_0000 == 0 {
            let s = Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
            self.m200 = d3d_mul(self.m200, Mat4::from_scale(s));
        }
    }

    /// `0x00EDE4F0`: the movement block's initial state.
    fn move_init(&mut self, mv: &Blk, b: &Blocks, bone: Option<&Mat4>) {
        self.age = 0.0;
        self.prev = -1.0;
        if mv.is_empty() {
            return;
        }
        let flags = mv.u(0);
        if flags & 0x2000_0000 != 0 {
            self.f30 |= 0x4000;
        }
        self.pos = Vec4::new(mv.f(1), mv.f(2), mv.f(3), 1.0);
        let e = Vec3::new(mv.f(4), mv.f(5), mv.f(6));
        let tau = |r: f32| (r + r) * std::f32::consts::PI;
        let off = match mv.b(0x151) {
            1 => {
                let a = tau(self.rng.range(0.0, 1.0));
                let r = self.rng.range(0.0, 1.0).sqrt();
                let x = a.sin() * e.x * r;
                let z = a.cos() * e.z * r;
                let y = self.rng.sym() * e.y;
                Vec3::new(x, y, z)
            }
            2 => {
                let a = tau(self.rng.range(0.0, 1.0));
                let c = tau(self.rng.range(0.0, 1.0));
                let r = self.rng.range(0.0, 1.0).sqrt();
                let cc = c.cos();
                Vec3::new(a.sin() * e.x * cc * r, c.sin() * e.y * r, a.cos() * e.z * cc * r)
            }
            k @ (3 | 4 | 6) => {
                let a = tau(self.rng.range(0.0, 1.0));
                let r = self.rng.range(0.0, 1.0).sqrt();
                let u = self.rng.range(0.0, 1.0);
                let t = match k {
                    4 if e.y != 0.0 => 1.0 - ((e.z / e.y) * u + (e.y - e.z) / e.y),
                    4 => u,
                    _ => u * u,
                };
                let k1 = 1.0 - t;
                let y = (t - 0.5) * e.y * 2.0 + if k == 6 { -e.y } else { 0.0 };
                let zx = if k == 4 { e.x } else { e.z };
                Vec3::new(a.sin() * e.x * r * k1, y, a.cos() * zx * r * k1)
            }
            5 => {
                let a = tau(self.rng.range(0.0, 1.0));
                let c = tau(self.rng.range(0.0, 1.0));
                let cc = c.cos();
                Vec3::new(a.sin() * e.x * cc, c.sin() * e.y, a.cos() * e.z * cc)
            }
            _ => {
                let x = self.rng.sym() * e.x;
                let y = self.rng.sym() * e.y;
                let z = self.rng.sym() * e.z;
                Vec3::new(x, y, z)
            }
        };
        self.pos += off.extend(0.0);
        if flags & 0x0100_0000 != 0 && !b.pssa.is_empty() {
            self.pssa = Some(SinAnim::init(&b.pssa, &mut self.rng, true));
        }
        // Velocity: box ± range, or polar (flag 0x20000: speed along +X
        // turned by random and base angles, units of 1000°).
        const K: f32 = 17.453_293;
        if flags & 0x2_0000 == 0 {
            let vx = self.rng.sym() * mv.f(10) + mv.f(7);
            let vy = self.rng.sym() * mv.f(11) + mv.f(8);
            let vz = self.rng.sym() * mv.f(12) + mv.f(9);
            self.vel = Vec4::new(vx, vy, vz, 1.0);
        } else {
            let speed = self.rng.sym() * mv.f(10) + mv.f(7);
            let ay = self.rng.sym() * mv.f(11) * K;
            let az = self.rng.sym() * mv.f(12) * K;
            let v = euler_xzy(Vec3::new(0.0, ay, az)).transform_vector3(Vec3::new(speed, 0.0, 0.0));
            let v = euler_xzy(Vec3::new(0.0, mv.f(8) * K, mv.f(9) * K)).transform_vector3(v);
            self.vel = v.extend(0.0);
        }
        self.acc = Vec4::new(mv.f(14), mv.f(15), mv.f(16), 1.0);
        self.wind = Vec4::new(mv.f(0x55), mv.f(0x56), mv.f(0x57), 1.0);
        self.size = Vec4::new(mv.f(0x21), mv.f(0x20), mv.f(0x5C), mv.f(0x58));
        self.size.x += self.rng.sym() * mv.f(0x23);
        self.size.y += self.rng.sym() * mv.f(0x22);
        self.size.w += self.rng.sym() * mv.f(0x59);
        self.size.z += self.rng.sym() * mv.f(0x5D);
        match mv.b(0x78) {
            0 => {
                let k = mv.f(0x2A);
                let x = mv.f(0x2D) * self.rng.range(0.0, 1.0) * k + mv.f(0x24);
                let y = mv.f(0x2E) * self.rng.range(0.0, 1.0) * k + mv.f(0x25);
                let z = mv.f(0x2F) * self.rng.range(0.0, 1.0) * k + mv.f(0x2B);
                self.size_v = Vec4::new(x, y, z, mv.f(0x28));
            }
            1 => {
                self.size_v = Vec4::new(0.0, self.size.x, self.size.y, self.size_v.w);
                self.size.x *= mv.f(0x29);
                self.size.y *= mv.f(0x29);
            }
            _ => {}
        }
        if flags & 0x0200_0000 != 0 && !b.szsa.is_empty() {
            self.szsa = Some(SinAnim::init(&b.szsa, &mut self.rng, false));
        }
        let deg = 0.017_453_292;
        let rx = self.rng.sym() * mv.f(0x14) + mv.f(0x11);
        let ry = self.rng.sym() * mv.f(0x15) + mv.f(0x12);
        let rz = self.rng.sym() * mv.f(0x16) + mv.f(0x13);
        self.rot = Vec4::new(rx * deg, ry * deg, rz * deg, deg);
        let sx = self.rng.sym() * mv.f(0x1A) + mv.f(0x17);
        let sy = self.rng.sym() * mv.f(0x1B) + mv.f(0x18);
        let sz = self.rng.sym() * mv.f(0x1C) + mv.f(0x19);
        self.spin = Vec4::new(sx * deg, sy * deg, sz * deg, deg);
        if flags & 0x80_0000 != 0 && !b.rtsa.is_empty() {
            self.rtsa = Some(SinAnim::init(&b.rtsa, &mut self.rng, true));
        }
        let c = Vec4::new(mv.f(0x32), mv.f(0x33), mv.f(0x34), mv.f(0x35));
        let r0 = self.rng.sym() * mv.f(0x36);
        let r1 = self.rng.sym() * mv.f(0x37);
        let r2 = self.rng.sym() * mv.f(0x38);
        let r3 = self.rng.sym() * mv.f(0x39);
        self.col_base = c + Vec4::new(r0, r1, r2, r3);
        self.col = self.col_base;
        match mv.b(0x79) {
            0 => {
                let k = mv.f(0x3E);
                let r = self.rng.range(0.0, 1.0);
                self.col_k = k - r * mv.f(0x3F);
            }
            1 => {
                if mv.b(0x13E) != 0 {
                    let r = self.rng.range(0.0, 1.0);
                    self.col_k = mv.b(0x13E) as f32 * 0.01 * r;
                }
                let r = self.rng.range(0.0, 1.0);
                self.col_dur = mv.h(0x13C) as f32 + mv.b(0x13F) as f32 * r;
                if mv.b(0x13F) != 0 && mv.u(0x50) & 0x8000_0000 != 0 {
                    self.f34 |= 0x0800_0000;
                }
                self.col *= Vec4::new(mv.f(0x3F), mv.f(0x40), mv.f(0x41), mv.f(0x42));
            }
            _ => {}
        }
        if self.age < mv.s(0xEA) as f32 {
            self.col.w = 0.0;
        }
        self.vis = 1.0;
        self.vis2 = 1.0;
        self.bone_scale = 1.0;
        if let Some(m) = bone {
            if self.attached && self.f3c & 0x4000_0000 == 0 && self.f38 & 0x10_0000 == 0 && self.f38 & 1 == 0 && self.f30 & 0x0400_0000 == 0 {
                self.bone_scale = axis_scale(m);
            }
        }
        if self.inst_scale != 1.0 && self.f38 & 0x10_0000 == 0 && self.f38 & 1 == 0 && self.bone != -3 {
            self.f30 |= 0x0200_0000;
        }
        self.user = mv.u(0x5A);
        if mv.s(0xEA) == 0 {
            self.f30 |= 0x8000;
        }
        if mv.b(0x79) == 0 && mv.f(0x3B) == 1.0 && mv.f(0x3C) == 1.0 && mv.f(0x3D) == 1.0 {
            self.f30 |= 0x800;
        }
        self.b40e = mv.b(0x152);
        self.b40f = mv.b(0x153);
    }

    /// `0x00F5E080`: the draw type (`+0x428`, index of the draw table
    /// `0x016E30A8` = the shader, `DRAW_SHADERS`) from the shader family
    /// `TEX+0x2E`, its variant `TEX+0x2F` and a key of the object's options
    /// (selectors at `0x016E1C18`); `+0x42A` is the type drawn once the soft
    /// range has faded (`0x00EDFFC0`). 0x79 draws nothing.
    pub fn select_draw_type(&mut self, tex: &Blk) {
        self.draw_type = DRAW_NONE;
        if self.kind == 0x2C {
            return;
        }
        let mut key = 0u32;
        if self.f38 & 0x0800_0000 != 0 {
            key = if self.f3c & 0x1000_0000 != 0 { 3 } else { 1 };
        }
        if (0xFE..0x100).contains(&tex.h(4)) {
            key |= 1;
        }
        if self.f3c & 0x20_0000 != 0 && tex.f(0x15).abs() >= 0.01 {
            key |= 4;
            self.soft = tex.f(0x15);
        }
        if self.f3c & 0x0400_0000 != 0 {
            key |= 8;
        }
        if self.f38 & 0x40 != 0 {
            key |= 0x10;
        }
        if self.f38 & 0x80 != 0 {
            key |= 0x20;
        }
        self.draw_type = self.draw_type_for(tex.b(0x2E), tex.b(0x2F), key);
    }

    fn fallback(&mut self, t: u16) {
        self.draw_fallback = t;
        self.f34 |= 0x0200_0000;
    }

    /// The selectors of `0x016E1C18` (traced from their listings).
    fn draw_type_for(&mut self, family: u8, variant: u8, key: u32) -> u16 {
        const NONE: u16 = DRAW_NONE;
        // "Not a plain camera quad": oriented, `PART+4` 0x20, `PART+8` 1.
        let shaped = self.f38 & 0x10_0000 != 0 || self.f38 & 0x20 != 0 || self.f3c & 1 != 0;
        match family {
            // `0x00F5B4E0`: base / mask / alpha mask / soft / tex blend.
            0 if variant == 1 => match key {
                0 => 0x32,
                4 => {
                    self.fallback(0x32);
                    if shaped {
                        0x61
                    } else {
                        0x60
                    }
                }
                _ => NONE,
            },
            0 => match key {
                0 => 0,
                1 => 3,
                2 | 3 => 0x14,
                4 => {
                    self.fallback(0);
                    if !shaped && self.f30 & 0x20 != 0 {
                        0x18
                    } else {
                        0x19
                    }
                }
                5 => {
                    self.fallback(3);
                    0x1B
                }
                6 | 7 => {
                    self.fallback(0x14);
                    0x1D
                }
                12 => {
                    if shaped {
                        0x20
                    } else {
                        0x17
                    }
                }
                16 => 0x3D,
                17 => 0x3E,
                19 => 0x40,
                20 => {
                    self.fallback(0x3D);
                    if shaped {
                        0x22
                    } else {
                        0x25
                    }
                }
                21 => {
                    self.fallback(0x3E);
                    0x3F
                }
                23 => {
                    self.fallback(0x40);
                    0x41
                }
                32 => 2,
                33 => 4,
                35 => 0x15,
                36 => {
                    self.fallback(2);
                    0x1A
                }
                39 => 0x1F,
                48 => 0x42,
                _ => NONE,
            },
            // `0x00F5B790`: shimmer (refraction of the frame).
            1 => match variant {
                0 => {
                    if key & 0xA != 0 {
                        NONE
                    } else if key & 4 != 0 {
                        self.fallback(5);
                        self.f30 |= 0x1000 | 0x0100_0000;
                        0x62
                    } else {
                        self.f30 |= 0x1000 | 0x0100_0000;
                        if key & 0x20 != 0 {
                            0xC
                        } else {
                            5
                        }
                    }
                }
                1 => {
                    if key & 0xA != 0 {
                        0
                    } else if key & 0x20 != 0 {
                        self.f30 |= 0x1000 | 0x0100_0000;
                        0xC
                    } else if key & 4 != 0 {
                        self.fallback(5);
                        self.f30 |= 0x0100_0000;
                        0x62
                    } else {
                        self.f30 |= 0x0100_0000;
                        5
                    }
                }
                2..=5 => {
                    if key & 0xE != 0 {
                        NONE
                    } else {
                        self.f30 |= 0x0100_0000;
                        if variant != 3 {
                            self.f30 |= 0x1000;
                        }
                        if variant >= 4 {
                            self.f30 |= 0x80;
                        }
                        if variant == 5 {
                            5
                        } else {
                            6
                        }
                    }
                }
                6 | 7 => {
                    if key & 2 != 0 {
                        NONE
                    } else if key & 4 != 0 {
                        self.fallback(7);
                        self.f30 |= 0x0100_0000;
                        8
                    } else if key & 8 != 0 {
                        NONE
                    } else {
                        self.f30 |= 0x0100_0000;
                        if variant == 6 {
                            self.f30 |= 0x1000;
                        }
                        7
                    }
                }
                8 => {
                    self.f34 |= 0x80_0000;
                    if key & 0xA != 0 {
                        NONE
                    } else {
                        self.f34 |= 0x2000_0000;
                        self.f30 |= 0x0100_0000;
                        if key & 0x20 != 0 {
                            0xC
                        } else if key & 4 != 0 {
                            self.fallback(5);
                            0x62
                        } else {
                            5
                        }
                    }
                }
                _ => NONE,
            },
            // `0x00F5BAA0`: pixel masks.
            2 => match key {
                0 | 1 if variant <= 4 => 0xE + variant as u16,
                4 | 5 if variant == 0 => 0x13,
                _ => NONE,
            },
            // `0x00F5BB30`: bump.
            3 if key <= 1 => 0x2D,
            3 => NONE,
            // `0x00F5BB70`: mono.
            4 => match key {
                0 if variant == 1 => 0x29,
                0 => 0x28,
                1 => 0x2C,
                4 => {
                    self.fallback(0x28);
                    if shaped {
                        0x27
                    } else {
                        0x26
                    }
                }
                34 | 35 if variant == 1 => 0x2A,
                38 | 39 if variant == 1 => 0x2B,
                _ => NONE,
            },
            // `0x00F5BC50`: point lights.
            5 => match key {
                0 if variant == 0 => {
                    if self.f38 & 0x10_0000 != 0 {
                        0x2F
                    } else {
                        0x2E
                    }
                }
                0 if variant == 1 => 0x31,
                8..=11 if variant == 0 && self.f38 & 0x10_0000 != 0 => 0x30,
                _ => NONE,
            },
            // `0x00F5BFA0`: water.
            6 => match (key, variant) {
                (0 | 1, 0) => 0x6D,
                (0 | 1, 2) => 0x6E,
                (0 | 1, 3) => 0x6F,
                _ => NONE,
            },
            // `0x00F5C0B0`.
            9 if variant != 0 => 1,
            9 => 0x76,
            // `0x00F5C020`: luminance.
            10 => match key {
                0 if variant == 1 || variant == 2 => {
                    self.f30 |= 0x1000;
                    0x75
                }
                0 => 0x70,
                1 => 0x71,
                2 | 3 => 0x73,
                _ => NONE,
            },
            // `0x00F5BD20`: tone curve.
            12 => match key {
                0 => 0x33,
                1 => 0x34,
                2 | 3 => 0x36,
                4 => {
                    self.fallback(0x33);
                    if shaped {
                        0x23
                    } else {
                        0x21
                    }
                }
                5 => {
                    self.fallback(0x34);
                    if shaped {
                        NONE
                    } else {
                        0x35
                    }
                }
                6 | 7 if !shaped => {
                    self.fallback(0x36);
                    0x38
                }
                16 => 0x43,
                17 => 0x45,
                19 => 0x47,
                20 => {
                    self.fallback(0x43);
                    0x44
                }
                21 => {
                    self.fallback(0x45);
                    0x46
                }
                23 => {
                    self.fallback(0x47);
                    0x48
                }
                32 => 0x39,
                33 => 0x3A,
                36 => {
                    self.fallback(0x39);
                    0x24
                }
                37 => {
                    self.fallback(0x3A);
                    0x3B
                }
                39 => 0x3C,
                _ => NONE,
            },
            // `0x009CF5C0`.
            13 => 0,
            // `0x00F5BF40`: projection.
            14 => match key {
                0 => 0x67,
                8 if self.blend == 3 => 0x6A,
                8 => 0x69,
                _ => NONE,
            },
            15 => 0x78,
            f if f > 15 => 0,
            _ => NONE,
        }
    }

    /// `0x00F26850` + `0x00ED4FF0` (texture lookups are the caller's).
    fn tex_init(&mut self, tex: &Blk, frames: u32) {
        self.blend = tex.b(0x25);
        if matches!(self.blend, 3 | 6 | 10 | 12 | 15) {
            self.f30 |= 0x20;
        }
        if self.f38 & 1 == 0 {
            self.select_draw_type(tex);
        }
        let id = tex.h(4);
        if (0xFE..0x100).contains(&id) {
            self.f30 |= 0x0100_0000;
        }
        if id == 0xFE {
            self.f34 |= 0x80_0000;
        }
        if id.wrapping_sub(0xFC) < 0x24 {
            self.f38 |= 0x20_0000;
        }
        // `0x00ED4FF0`.
        self.frame_count = frames.max(1);
        self.frame = tex.b(0x1E) as u16;
        if tex.b(0x24) != 0 {
            let r = self.rng.range(0.0, 1.0);
            self.frame = self.frame.wrapping_add(((tex.b(0x24) as f32 + 1.0) * r * 0.999).round_ties_even() as i32 as u16);
        }
        if self.frame_count <= self.frame as u32 {
            self.frame = (self.frame_count - 1) as u16;
        }
        self.frame_last = if tex.b(0x1F) == 0 {
            (self.frame_count as u8).wrapping_sub(1)
        } else {
            let a = tex.b(0x1E).wrapping_add(tex.b(0x1F)).wrapping_sub(1);
            a.min((self.frame_count as u8).wrapping_sub(1))
        };
        self.frame_t = self.frame as f32;
        let mut speed = tex.s(0x1C) as f32 * 0.01;
        if tex.b(0x51) != 0 {
            speed += tex.b(0x51) as f32 * 0.01 * self.rng.range(0.0, 1.0);
        }
        self.frame_speed = speed;
    }

    /// `0x00F12A40`: one step of a plain object (type 0's update; the core
    /// of the others): `0x00F0B530`, `0x00EFB130`, `0x00EFBD40`.
    pub fn step(&mut self, b: &Blocks, ctx: &StepCtx) {
        self.step_move(b, ctx);
        self.world(b, ctx.bone.as_ref());
        self.draw_size(b, ctx.bone.as_ref());
    }

    /// `0x00F0B530`.
    pub fn step_move(&mut self, b: &Blocks, ctx: &StepCtx) {
        let speed = b.tex.f(0);
        self.dt = ctx.time_scale * speed;
        // Letting go of the bone (`+0x400`).
        if self.attached && self.detach_at != -1 && (self.detach_at as f32) < self.age {
            if let Some(m) = ctx.bone {
                self.transform(&m);
            }
            self.attached = false;
        }
        if !self.advance(ctx.time_scale) || self.prev == 0.0 {
            self.f34 |= 0x0100_0000;
        } else {
            let flags = b.mv.u(0);
            if flags & 0x0400_0000 != 0 {
                self.flipbook(&b.tex);
            }
            if flags & 0x4000_0000 != 0 {
                self.color(&b.mv);
            }
            self.soft_step(&b.tex);
            self.velocity(&b.mv, ctx.bone.as_ref());
            self.spin_step(&b.mv);
            self.size_step(&b.mv);
            self.f34 &= !0x0100_0000;
        }
    }

    /// `0x00EDB270`: lifetime and age.
    /// `rate` is the step context's time (`+0x24`).
    fn advance(&mut self, rate: f32) -> bool {
        if self.life != 0 && (self.life as f32) <= self.age {
            self.f30 |= F30_DEAD;
            return false;
        }
        self.prev = self.age;
        self.age += if self.f3c & 0x0100_0000 == 0 && self.f30 & 0x2000 == 0 { self.dt } else { rate };
        self.stop_countdown(rate)
    }

    /// The stop countdown (`0x00EDB270`, `0x00EF79A0`): the delay, then
    /// the fade; the object ends when the fade runs out.
    fn stop_countdown(&mut self, rate: f32) -> bool {
        if self.f30 & 0x10 == 0 {
            return true;
        }
        if self.stop[1] > 0.0 {
            self.stop[2] = self.stop[1];
            self.stop[1] -= rate;
            return true;
        }
        self.stop[4] = self.stop[3];
        self.stop[3] -= rate;
        if self.stop[3] <= 0.0 {
            self.f30 |= F30_DEAD;
            return false;
        }
        true
    }

    /// `0x00EDBE30`: stops the object: after `delay` frames it fades out
    /// over `fade` frames (`MOVE` bytes 0x152 / 0x153 override both).
    /// `instance_guard` is the owner's `+0x6C` 0x20 (emitters ignore stops
    /// then).
    pub fn stop(&mut self, delay: f32, fade: f32, instance_guard: bool) {
        if instance_guard && self.f30 & 0x0400_0000 != 0 {
            return;
        }
        self.f30 |= 0x10;
        let delay = if self.b40e != 0 { self.b40e as f32 } else { delay };
        let fade = if self.b40f != 0 { self.b40f as f32 } else { fade };
        if self.stop[0] == 0.0 || fade < self.stop[0] {
            self.stop[0] = fade;
            if self.stop[3] == 0.0 || fade < self.stop[3] {
                self.stop[3] = fade;
                self.stop[4] = fade - 1.0;
                self.stop[1] = delay;
                self.stop[2] = delay - 1.0;
            }
        }
    }

    /// The stop's share of the visibility (`0x00EFED20`).
    pub fn stop_fade(&self) -> f32 {
        if self.f30 & 0x10 == 0 {
            1.0
        } else if self.stop[0] == 0.0 {
            0.0
        } else {
            self.stop[3] / self.stop[0]
        }
    }

    /// `0x00EDFDA0`: the flipbook.
    fn flipbook(&mut self, tex: &Blk) {
        if self.f34 & 0x8000_0000 != 0 {
            return;
        }
        let last = self.frame_last;
        let anim = tex.u(8);
        if tex.b(0x1E) != last && self.age > tex.b(0x27) as f32 {
            self.frame_t += self.frame_speed * self.dt;
            let cur = self.frame_t.round_ties_even() as i32 as u16;
            self.frame = cur;
            if !(cur <= last as u16 && (cur as u32) < self.frame_count) {
                if anim & 0x4000_0000 == 0 {
                    if anim & 0x8000_0000 == 0 {
                        self.f30 |= F30_DEAD;
                        return;
                    }
                    self.frame_t = tex.b(0x1E) as f32;
                    if (self.frame_count as f32) <= self.frame_t {
                        self.frame_t = self.frame_count.wrapping_sub(1) as f32;
                    }
                } else {
                    self.frame_t = if last == 0 { self.frame_count.wrapping_sub(1) as f32 } else { last as f32 };
                }
                self.frame = self.frame_t.round_ties_even() as i32 as u16;
            }
        }
        if self.f38 & 0x80 != 0 {
            let next = self.frame.wrapping_add(1);
            self.frame_next = next;
            if (last as u16) < next || self.frame_count <= next as u32 {
                self.frame_next = if anim & 0x4000_0000 != 0 || anim & 0x8000_0000 == 0 { self.frame } else { tex.b(0x1E) as u16 };
            }
        }
    }

    /// `0x00F0AFE0`: fade-in, then the colour mode.
    fn color(&mut self, mv: &Blk) {
        if self.f34 & 0x1000_0000 != 0 {
            return;
        }
        let fade = mv.s(0xEA) as f32;
        let t = (self.age + 1.0).max(0.0001);
        if t <= fade {
            self.col.w = t / fade * self.col_base.w;
            return;
        }
        if self.f30 & 0x8000 == 0 {
            self.f30 |= 0x8000;
            self.col.w = self.col_base.w;
            return;
        }
        match mv.b(0x79) {
            0 => self.color_decay(mv),
            1 => self.color_curve(mv),
            _ => {}
        }
    }

    /// `0x00EF9D70`: colour mode 0 (hold, then decay).
    fn color_decay(&mut self, mv: &Blk) {
        let fade = mv.s(0xEA) as f32;
        let rgb_from = mv.s(0x17C) as f32 + fade;
        let a_from = mv.s(0xE8) as f32 + fade;
        let frozen = self.f3c & 0x0100_0000 != 0 || self.f30 & 0x2000 != 0;
        let k = |v: f32, dt: f32| if frozen { v } else { rate(v, dt) };
        if a_from < self.age {
            self.col.w *= k(self.col_k, self.dt);
        }
        if rgb_from < self.age && self.f30 & 0x800 == 0 {
            for i in 0..3 {
                let d = mv.f(0x3B + i);
                if frozen || d != 1.0 {
                    self.col[i] *= k(d, self.dt);
                }
            }
        }
        if self.col.w < 0.01 {
            self.f30 |= F30_DEAD;
        }
    }

    /// `0x00EDB410`: colour mode 1 (4-key curve, then decay).
    fn color_curve(&mut self, mv: &Blk) {
        let fade = mv.s(0xEA) as f32;
        let hold = mv.s(0xE8) as f32;
        if self.age <= fade + hold || hold == 0.0 {
            let dur = if self.col_dur == 0.0 { self.life as f32 } else { self.col_dur };
            if dur == 0.0 {
                return;
            }
            let t = self.dt + self.col_k;
            self.col_k = t;
            if mv.u(0x50) & 0x8000_0000 == 0 {
                self.col_k = t.min(dur);
            } else if dur <= t {
                self.col_dur = mv.h(0x13C) as f32 + mv.b(0x13F) as f32 * self.rng.range(0.0, 1.0);
                self.col_k = if self.f34 & 0x0800_0000 == 0 { self.col_k - dur } else { 0.0 };
            }
            let key = |i: usize| Vec4::new(mv.f(0x3F + i * 4), mv.f(0x40 + i * 4), mv.f(0x41 + i * 4), mv.f(0x42 + i * 4));
            let mut c = key(0);
            let mut prev = 0.0;
            for i in 0..4 {
                let kt = mv.f(0x3B + i) * dur;
                if self.col_k <= kt {
                    let f = if kt - prev == 0.0 { 0.0 } else { 1.0 / (kt - prev) } * (self.col_k - prev);
                    c = c * (1.0 - f) + key(i) * f;
                    break;
                }
                c = key(i);
                prev = kt;
            }
            self.col = self.col_base * c;
        } else if mv.f(0x51) != 1.0 {
            let d = mv.f(0x51);
            self.col.w *= d / ((self.dt - d * self.dt) + d);
            if self.col.w < 0.01 {
                self.f30 |= F30_DEAD;
            }
        }
    }

    /// `0x00EDFFC0`: the soft range fades (`TEX+0x5C`).
    fn soft_step(&mut self, tex: &Blk) {
        if self.f34 & 0x8000_0000 == 0 && self.f3c & 0x20_0000 != 0 && tex.f(0x17) != 0.0 {
            self.soft *= rate(tex.f(0x17), self.dt);
            if self.f34 & 0x0200_0000 != 0 && self.soft < 0.01 {
                self.draw_type = self.draw_fallback;
            }
        }
    }

    /// `0x00EF8ED0`: acceleration, world acceleration, drag, move.
    fn velocity(&mut self, mv: &Blk, bone: Option<&Mat4>) {
        if self.f30 & 0x4000 != 0 {
            let flags = mv.u(0);
            let t = (self.age + 1.0).max(0.0001);
            let from = mv.u(0x1F) as f32;
            let k94 = mv.f(0x5E);
            if from <= t {
                let a = self.acc * self.dt;
                let a = if k94 == 0.0 { a } else { a * rate(k94, self.dt) };
                self.vel += a.truncate().extend(0.0);
                self.vel.w += a.w;
            }
            let drag = mv.f(0x0D);
            if drag != 1.0 {
                if flags & 0x4000 == 0 {
                    self.vel *= rate(drag, self.dt);
                } else {
                    let len = self.vel.truncate().length();
                    let mut k = 0.0;
                    if len != 0.0 {
                        let min = mv.f(0x5B);
                        if min <= len {
                            k = (len * 10.0 - min).min(1.0);
                        } else {
                            k = 1.0;
                            let n = self.vel.truncate().normalize_or(Vec3::Y);
                            let s = mv.f(0x5B);
                            self.vel = (n * s).extend(self.vel.w * s);
                        }
                    }
                    let f = rate(drag, self.dt) * k + (1.0 - k);
                    self.vel *= f;
                }
            }
            if from <= t && flags & 0x4_0000 != 0 && self.f30 & 0x40 == 0 {
                let mut w = self.wind;
                if self.attached {
                    if let Some(m) = bone {
                        w = m.inverse().transform_vector3(w.truncate()).extend(w.w);
                    }
                }
                let w = w * self.dt;
                let w = if k94 == 0.0 { w } else { w * rate(k94, self.dt) };
                self.vel += w;
            }
            self.pos += self.vel * self.dt;
        }
        if let Some(a) = self.pssa.as_mut() {
            a.step(self.dt);
        }
    }

    /// `0x00EF9850`: spin.
    fn spin_step(&mut self, mv: &Blk) {
        if mv.u(0) & 0x1000_0000 != 0 {
            let d = mv.f(0x1D);
            if d != 1.0 {
                self.spin *= rate(d, self.dt);
            }
            self.rot += self.spin * self.dt;
        }
        if let Some(a) = self.rtsa.as_mut() {
            a.step(self.dt);
        }
    }

    /// `0x00EFA160` → `0x00EDBA60` (mode 0) / `0x00ED4A90` (mode 1).
    fn size_step(&mut self, mv: &Blk) {
        if mv.u(0) & 0x0800_0000 != 0 {
            match mv.b(0x78) {
                0 => {
                    for (i, w) in [0x26, 0x27, 0x2C, 0x29].into_iter().enumerate() {
                        let d = mv.f(w);
                        if d != 1.0 {
                            self.size_v[i] *= rate(d, self.dt);
                        }
                    }
                    self.size += self.size_v * self.dt;
                }
                1 => {
                    let frames = mv.h(0xB8);
                    let dur = if frames == 0 { self.life as i32 as f32 } else { frames as f32 };
                    if dur == 0.0 {
                        return;
                    }
                    let t = self.dt + self.size_v.x;
                    self.size_v.x = if mv.u(0x2F) & 0x8000_0000 == 0 {
                        t.min(dur)
                    } else if dur <= t {
                        t - dur
                    } else {
                        t
                    };
                    let mut v = mv.f(0x29);
                    let mut prev = 0.0;
                    for i in 0..5 {
                        let kt = mv.f(0x24 + i) * dur;
                        if self.size_v.x <= kt {
                            let f = if kt - prev == 0.0 { 0.0 } else { 1.0 / (kt - prev) } * (self.size_v.x - prev);
                            v = (1.0 - f) * v + f * mv.f(0x29 + i);
                            break;
                        }
                        v = mv.f(0x29 + i);
                        prev = kt;
                    }
                    self.size.x = v * self.size_v.y;
                    self.size.y = v * self.size_v.z;
                }
                _ => {}
            }
        }
        if let Some(a) = self.szsa.as_mut() {
            a.step(self.dt);
        }
    }

    /// `0x00EFB130`: the drawn position and rotation (sine offsets, the
    /// bone).
    pub fn world(&mut self, b: &Blocks, bone: Option<&Mat4>) {
        let _ = b;
        let mut p = self.pos;
        if let Some(a) = &self.pssa {
            let mut o = a.value();
            if !self.attached && self.f3c & 0x8_0000 != 0 {
                o = self.m200.transform_point3(o);
            }
            self.pssa_off = o.extend(self.pssa_off.w);
            p += o.extend(self.pssa_off.w);
        }
        self.wpos = p;
        let mut r = self.rot;
        if let Some(a) = &self.rtsa {
            let o = a.value() * 0.017_453_292;
            self.rtsa_off = o.extend(self.rtsa_off.w * 0.017_453_292);
            r += self.rtsa_off;
        }
        self.wrot = r;
        if self.attached {
            if let Some(m) = bone {
                let mut m = *m;
                if self.f3c & 0x4000_0000 != 0 {
                    let s = Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
                    m = d3d_mul(Mat4::from_scale(s.recip()), m);
                }
                self.wpos = m.transform_point3(self.wpos.truncate()).extend(self.wpos.w);
            }
        }
    }

    /// `0x00EFBD40`: the drawn size.
    pub fn draw_size(&mut self, b: &Blocks, bone: Option<&Mat4>) {
        if self.attached && self.f30 & 0x0400_0000 == 0 && self.f3c & 0x20 != 0 {
            if let Some(m) = bone {
                self.bone_scale = axis_scale(m);
            }
        }
        let flags = b.mv.u(0);
        let mut s = Vec3::new(self.size.x, self.size.y, self.size.z);
        if let (Some(a), true) = (&self.szsa, flags & 0x0200_0000 != 0) {
            let ch = &a.ch;
            s = Vec3::new(
                ch[0].phase.sin() * ch[0].amp * s.x + s.x,
                ch[1].phase.sin() * ch[1].amp * s.y + s.y,
                ch[2].phase.sin() * ch[2].amp * s.z + s.z,
            );
        }
        if self.bone_scale != 1.0 {
            s *= self.bone_scale;
        }
        if flags & 0x10_0000 == 0 {
            s.y = s.x;
            s.z = s.x;
        } else {
            s *= self.size.w;
        }
        if self.f30 & 0x0200_0000 != 0 {
            s *= self.inst_scale;
        }
        // The controller's size scale, per axis, unless `+0x30` 0x4000000 or
        // `PART+0x3C` 0x40000000.
        if self.f30 & 0x0400_0000 == 0 && self.f3c & 0x4000_0000 == 0 {
            if let Some(c) = self.ctl_size {
                s *= c;
            }
        }
        self.draw_size = s;
        if self.f30 & 0x80_0000 == 0 {
            self.radius = s.x.max(s.y).max(s.z) * 1.2;
        }
    }

    /// `0x00EFED20` with `0x00EDBF30` / `0x00EDC040`: the camera fades
    /// (× `+0x128` with `PART+8` 0x10000; the manager's pitch fade of
    /// `PART+8` 0x800 is the caller's).
    pub fn visibility(&self, tex: &Blk, eye: Vec3) -> f32 {
        let p = self.wpos.truncate();
        let mut v = 1.0;
        if self.f30 & 0x200 == 0 {
            v *= near_fade(eye, p, tex.f(3), tex.f(4));
            v *= far_fade(eye, p, tex.f(0x18), tex.f(0x19));
        }
        v *= self.stop_fade();
        if self.f3c & 0x1_0000 != 0 {
            v *= self.vis2;
        }
        v
    }

    /// The draw work (`cEspDrawWork`) of a plain quad: the flags
    /// (`0x00F46F60`), the draw type's constants (`0x00F49230`) and the
    /// texture-blend fraction (`0x00F26B40`).
    pub fn draw_work(&self, tex: &Blk) -> DrawWork {
        let mut f = 0u32;
        if self.bone == -3 || self.f30 & 0x100 != 0 {
            f |= 2;
        }
        if self.f38 & 0x8_0000 != 0 {
            f |= 4;
        }
        if self.f38 & 0x4_0000 != 0 {
            f |= 8;
        }
        if self.f30 & 0x0100_0000 != 0 {
            f |= 0x20;
        }
        if self.f3c & 0x10 != 0 {
            f |= 0x40;
        }
        if self.f3c & 0x0800_0000 != 0 {
            f |= 0x80;
        }
        if self.f30 & 0x20 != 0 {
            f |= 0x100;
        }
        if self.f3c & 0x0400_0000 != 0 {
            f |= 0x200;
        }
        if self.f3c & 0x8000_0000 != 0 {
            f |= 0x400;
        }
        let rate = tex.f(0xA);
        let inv_soft = if self.soft == 0.0 { f32::MAX } else { 1.0 / self.soft };
        let mut p90 = [0.0f32; 4];
        let mut pa0 = [0.0f32; 4];
        let shimmer = |p90: &mut [f32; 4]| {
            let o = if self.f38 & 0x100 == 0 { -0.5 } else { 0.0 };
            *p90 = [rate * -0.1, rate * 0.1, o, o];
        };
        match self.draw_type {
            3 | 4 | 0xA | 0xD..=0x16 => p90[0] = rate,
            5 | 0xB | 0xC => shimmer(&mut p90),
            6 => {
                shimmer(&mut p90);
                pa0[0] = self.vis;
                pa0[3] = self.col_base.w;
            }
            0x17..=0x20 => p90[0] = inv_soft,
            0x21..=0x25 | 0x33..=0x48 => {
                let a = rate - 1.0;
                let b = tex.f(0x16) - 1.0;
                p90 = [a, 1.0 - a, inv_soft, 0.0];
                pa0 = [b, 1.0 - b, inv_soft, 0.0];
            }
            0x26..=0x2C => {
                p90[0] = rate;
                p90[2] = inv_soft;
            }
            0x2E..=0x31 => p90[0] = rate,
            0x32 => {
                pa0 = self.col.to_array();
                p90[3] = self.col_base.w;
                p90[0] = self.vis;
            }
            0x60 | 0x61 => {
                p90[0] = inv_soft;
                pa0[3] = self.col_base.w;
                pa0[0] = self.vis;
            }
            0x62 | 0x63 => {
                shimmer(&mut p90);
                pa0[0] = inv_soft;
            }
            0x70..=0x74 => p90[0] = rate,
            // The screen blur (`0x00F49230`): the centre (`+0x18C` /
            // `+0x19C`), 1 / soft range, 1; the steps (1 − size) · ¼..1.
            0x66 | 0x6B | 0x6C => {
                p90 = [self.pos.w, self.wpos.w, inv_soft, 1.0];
                let k = 1.0 - self.draw_size.x;
                pa0 = [k * 0.25, k * 0.5, k * 0.75, k];
                f |= 0x2000;
            }
            _ => {}
        }
        let blend_rate = if self.f38 & 0x80 != 0 { self.frame_t - self.frame as f32 } else { 0.0 };
        DrawWork { draw_type: self.draw_type, flags: f, blend: self.blend, p90, pa0, blend_rate, blend_frame: (self.f38 & 0x80 != 0).then_some(self.frame_next) }
    }

    /// `0x00F46F60`: the draw colour (before the instance's) at visibility
    /// `vis`.
    pub fn draw_color(&self, mv: &Blk, vis: f32) -> Vec4 {
        let raw_alpha = matches!(self.draw_type, 6 | 0x60 | 0x61);
        let vis = vis.max(0.0);
        let mut c = self.col;
        if !raw_alpha {
            c.w *= vis;
        }
        if mv.u(0) & 0x1_0000 != 0 {
            let k = (1.0 / c.w) * 0.075 + 1.0;
            c.x *= k;
            c.y *= k;
            c.z *= k;
        }
        if self.f30 & 0x20 != 0 {
            c.x *= c.w;
            c.y *= c.w;
            c.z *= c.w;
            if self.blend == 15 {
                c.w = 1.0;
            }
        }
        c
    }

    /// `0x00F0CCE0`: the world matrix of a camera-facing quad (D3DX
    /// layout, glam form): returns the quad's centre and its two half-axes
    /// scaled by the size (corner = centre ± a ± b).
    pub fn billboard(&self, tex: &Blk, cam: &Camera) -> Quad {
        let p = self.wpos.truncate();
        let k = tex.f(2);
        let mut off = Vec3::ZERO;
        if k != 0.0 {
            let d = cam.eye - p;
            if d != Vec3::ZERO {
                off = d.normalize() * k;
            }
        }
        let t = p + off;
        let basis = Mat4::from_cols(cam.right.extend(0.0), cam.up.extend(0.0), cam.look.extend(0.0), Vec4::W);
        let r = if self.wrot.truncate() == Vec3::ZERO { Mat4::IDENTITY } else { euler_xyz(self.wrot.truncate()) };
        let z = if self.f3c & 0x40 == 0 { 1.0 } else { self.draw_size.z };
        let m = basis * r * Mat4::from_scale(Vec3::new(self.draw_size.x, self.draw_size.y, z));
        let ax = m.x_axis.truncate();
        let ay = m.y_axis.truncate();
        // Quad vertices span (−1..0)²; the pivot shifts the translation.
        let pivot = Vec2::new(tex.f(5), tex.f(6));
        let origin = t + ax * pivot.x + ay * pivot.y;
        Quad { origin, x: ax, y: ay }
    }

    /// `0x00EFD280`: a screen-space quad (bone −3, or `+0x30` 0x100), in
    /// pixels of the 1280×720 screen (top-left origin, y down; the draw's
    /// projection is `0x00A28070`'s pixel ortho). The position is pixels
    /// from the screen centre, the size hundreds of pixels; D3DX
    /// `S·R·RotX(π)·T`, then the pivot.
    ///
    /// DEVIATION (*inferred*): the screen is taken as 1280×720 (the
    /// resolution ratios `0x00A283A0` / `0x00A283D0` are 1) and the
    /// camera-ward offset `TEX+8` is not applied to screen quads.
    pub fn screen(&self, tex: &Blk) -> Quad {
        let t = Mat4::from_translation(self.wpos.truncate() + Vec3::new(640.0, 360.0, 0.0));
        let flip = Mat4::from_rotation_x(std::f32::consts::PI);
        let r = if self.wrot.truncate() == Vec3::ZERO { Mat4::IDENTITY } else { euler_xyz(self.wrot.truncate()) };
        let z = if self.f3c & 0x40 == 0 { 1.0 } else { self.draw_size.z * 100.0 };
        let m = t * flip * r * Mat4::from_scale(Vec3::new(self.draw_size.x * 100.0, self.draw_size.y * 100.0, z));
        let ax = m.x_axis.truncate();
        let ay = m.y_axis.truncate();
        let origin = m.w_axis.truncate() + ax * tex.f(5) + ay * tex.f(6);
        Quad { origin, x: ax, y: ay }
    }

    /// `0x00F0D230`: an oriented quad (`PART+4` 0x100000): rotation in the
    /// emitter's frame (`+0x200`) and the bone's.
    pub fn oriented(&self, tex: &Blk, cam: &Camera, bone: Option<&Mat4>) -> Quad {
        let m = self.oriented_matrix(tex, cam, bone);
        Quad { origin: m.w_axis.truncate(), x: m.x_axis.truncate(), y: m.y_axis.truncate() }
    }

    /// The full world matrix of `0x00F0D230` (axes scaled by the size,
    /// translation at the quad's origin: the position, the camera-ward
    /// offset `TEX+8` and the pivot).
    pub fn oriented_matrix(&self, tex: &Blk, cam: &Camera, bone: Option<&Mat4>) -> Mat4 {
        let local = (self.pos + self.pssa_off).truncate();
        let base = match (self.attached, bone) {
            (true, Some(m)) => {
                let mut m = *m;
                if self.f3c & 0x4000_0000 != 0 {
                    let s = Vec3::new(m.x_axis.truncate().length(), m.y_axis.truncate().length(), m.z_axis.truncate().length());
                    m = d3d_mul(Mat4::from_scale(s.recip()), m);
                }
                let t = m.transform_point3(local);
                m.w_axis = t.extend(1.0);
                m
            }
            _ => Mat4::from_translation(local),
        };
        let mut t = base.w_axis.truncate();
        let k = tex.f(2);
        if k != 0.0 {
            let d = cam.eye - t;
            if d != Vec3::ZERO {
                t += d.normalize() * k;
            }
        }
        let mut base = base;
        base.w_axis = Vec4::W;
        let r = euler_xyz(self.wrot.truncate());
        let z = if self.f3c & 0x40 == 0 { 1.0 } else { self.draw_size.z };
        let mut m = base * self.m200 * r * Mat4::from_scale(Vec3::new(self.draw_size.x, self.draw_size.y, z));
        let ax = m.x_axis.truncate();
        let ay = m.y_axis.truncate();
        let pivot = Vec2::new(tex.f(5), tex.f(6));
        m.w_axis = (t + ax * pivot.x + ay * pivot.y).extend(1.0);
        m
    }
}


/// What the draw function of a draw type reads (`cEspDrawWork`, filled by
/// `0x00F49500`): flags (`+0x08`: 4 / 8 U / V flip, 0x20 frame-buffer
/// colour table, 0x40 clamp, 0x80 filter, 0x100 pre-multiplied, 0x200 /
/// 0x400 per-sampler address modes), the blend (`+0x12`), the constants at
/// `+0x90` / `+0xA0`, the texture-blend fraction `+0xC0` and its second frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrawWork {
    pub draw_type: u16,
    pub flags: u32,
    pub blend: u8,
    pub p90: [f32; 4],
    pub pa0: [f32; 4],
    pub blend_rate: f32,
    pub blend_frame: Option<u16>,
}

/// A quad as the game builds it: vertices at `origin + x·u + y·v` for
/// `u, v ∈ {−1, 0}` (centre `origin − (x + y) / 2`).
#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}

impl Quad {
    pub fn centre(&self) -> Vec3 {
        self.origin - (self.x + self.y) * 0.5
    }
}

/// `0x00EDBF30`: 0 within `near` metres of the eye, 1 beyond `near + len`.
pub fn near_fade(eye: Vec3, p: Vec3, near: f32, len: f32) -> f32 {
    let s = near + len;
    if s == 0.0 {
        return 1.0;
    }
    let d2 = eye.distance_squared(p);
    if d2 < near * near {
        return 0.0;
    }
    if s * s <= d2 {
        return 1.0;
    }
    if len > 0.0 {
        return (d2.sqrt() - near) / len;
    }
    1.0
}

/// `0x00EDC040`: 1 up to `start`, fading to 0 at `end` (traced from the
/// listing: beyond `end` 0; `start ≤ d < start + end`: `1 − (d − start) /
/// (end − start)`; else 1).
pub fn far_fade(eye: Vec3, p: Vec3, start: f32, end: f32) -> f32 {
    let s = start + end;
    if s == 0.0 {
        return 1.0;
    }
    let d2 = eye.distance_squared(p);
    if end * end < d2 {
        return 0.0;
    }
    if d2 <= start * start {
        return 1.0;
    }
    if d2 < s * s {
        let d = d2.sqrt();
        let span = end - start;
        let f = if span == 0.0 { 0.0 } else { (d - start) / span };
        return 1.0 - f;
    }
    1.0
}

/// A record emitter (`espEmt00`..`espEmt03`, factory `0x8000 + EMIF+4`):
/// itself an object moved by `EMMV`, emitting objects (`0x00F1DAD0`).
#[derive(Debug, Clone)]
pub struct Emitter {
    pub obj: Esp,
    /// `+0x4E0` the frame handed over at start.
    pub base: Mat4,
    /// `+0x460` this event's frame, `+0x4A0` the previous one.
    pub mat: Mat4,
    pub prev_mat: Mat4,
    /// `+0x52C` the seed objects take (advanced per object).
    pub seed: u32,
    /// `+0x524` / `+0x528` frames to the next event and its previous value.
    pub timer: f32,
    pub timer_prev: f32,
    /// `+0x534` emitted time, `+0x53C` objects emitted.
    pub emitted: f32,
    pub spawned: u32,
    /// `+0x520` bit 0: done emitting.
    pub done: bool,
    /// `EMIF+4` class and its parameters (`+0x550` axis, `+0x554` span,
    /// `+0x558` offset).
    pub class: u16,
    pub axis: i32,
    pub span: f32,
    pub offset: f32,
}

/// One object an emitter event creates.
#[derive(Debug, Clone, Copy)]
pub struct Emission {
    pub matrix: Mat4,
    pub seed: u32,
    /// For class 3 (`0x00EDADA0`): added to the object's rotation axis.
    pub rot_add: Option<(usize, f32)>,
}

impl Emitter {
    /// `0x00F09BA0` (+ the class inits `0x00F0A320` / `0x00F0A410` /
    /// `0x00F0A4E0`).
    pub fn init(b: &Blocks, r: &crate::RawRecord, base: Mat4, seed: u32, bone: i16, bone_matrix: Option<Mat4>) -> Emitter {
        let mut o = Esp { f38: b.part.u(1), f3c: b.part.u(2), f40: b.part.u(8), kind: b.part.s(0), f30: 0x0400_0000, ..Esp::default() };
        o.bone_init(b, &Spawn { matrix: base, seed, bone, bone_matrix, frames: 1, inst_scale: 1.0 });
        let seed = if b.part.b(0x15) == 0 { seed } else { b.part.b(0x15) as u32 };
        o.rng = EspRng(seed);
        o.move_init(&b.mv, b, bone_matrix.as_ref());
        o.life = match b.emif.h(10) {
            0 => 0,
            n => n as u32 + 1,
        };
        o.prev = o.age;
        o.age += 2.0;
        o.world(b, bone_matrix.as_ref());
        let mut e = Emitter {
            obj: o,
            base,
            mat: Mat4::IDENTITY,
            prev_mat: Mat4::IDENTITY,
            seed,
            timer: -100.0,
            timer_prev: -101.0,
            emitted: 0.0,
            spawned: 0,
            done: false,
            class: b.emif.h(4),
            axis: 0,
            span: 0.0,
            offset: 0.0,
        };
        if b.emif.b(0x10) != 0 {
            e.mat = e.frame(bone_matrix.as_ref(), true);
            e.prev_mat = e.mat;
        }
        let emfw = Blk(r.block(14).unwrap_or(&[]));
        let deg = |v: i16| v as f32 * 2.0 * std::f32::consts::PI / 360.0;
        match e.class {
            1 | 3 => {
                e.span = std::f32::consts::TAU;
                if !emfw.is_empty() {
                    e.axis = emfw.s(0) as i32;
                    if emfw.s(2) != 0 {
                        e.span = deg(emfw.s(2));
                    }
                    e.offset = deg(emfw.s(4));
                    if e.class == 3 && emfw.s(6) != 0 {
                        let a = deg(emfw.s(6));
                        e.offset += e.obj.rng.range(-a, a);
                    }
                }
            }
            2 => {
                if !emfw.is_empty() {
                    e.axis = emfw.s(0) as i32;
                }
                if let Some(v) = r.block(13) {
                    e.span = Blk(v).f(0);
                }
            }
            _ => {}
        }
        e
    }

    /// The emitter's frame (`0x00F1DAD0`): its rotation (X→Y→Z) at its
    /// position (+ sine offset), × the start frame, × the bone when it
    /// sub-steps.
    fn frame(&self, bone: Option<&Mat4>, substeps: bool) -> Mat4 {
        let o = &self.obj;
        let mut m = euler_xyz(o.wrot.truncate());
        m.w_axis = (o.pos + o.pssa_off).truncate().extend(1.0);
        let mut m = d3d_mul(m, self.base);
        if substeps {
            if let (true, Some(b)) = (o.attached, bone) {
                m = d3d_mul(m, *b);
            }
        }
        m
    }

    /// `0x00F1DAD0`: one step; returns the objects to create.
    pub fn step(&mut self, b: &Blocks, ctx: &StepCtx, out: &mut Vec<Emission>) {
        if self.done {
            return;
        }
        let o = &mut self.obj;
        o.dt = ctx.time_scale * b.tex.f(0);
        // `0x00F0A1E0`.
        if o.life != 0 && (o.life as f32) <= o.age {
            self.done = true;
            o.f30 |= F30_DEAD;
        }
        o.prev = o.age;
        o.age += if o.f3c & 0x0100_0000 == 0 && o.f30 & 0x2000 == 0 { o.dt } else { ctx.time_scale };
        // The stop: delay, then fade (ends below 0, not at 0).
        if o.f30 & 0x10 != 0 {
            if o.stop[1] > 0.0 {
                o.stop[2] = o.stop[1];
                o.stop[1] -= ctx.time_scale;
            } else {
                o.stop[4] = o.stop[3];
                o.stop[3] -= ctx.time_scale;
                if o.stop[3] < 0.0 {
                    self.done = true;
                    o.f30 |= F30_DEAD;
                }
            }
        }
        let flags = b.mv.u(0);
        if flags & 0x4000_0000 != 0 {
            o.color(&b.mv);
        }
        if o.f30 & 0x4000 != 0 {
            o.velocity(&b.mv, ctx.bone.as_ref());
        }
        if flags & 0x1000_0000 != 0 {
            o.spin_step(&b.mv);
        }
        o.size_step(&b.mv);
        o.world(b, ctx.bone.as_ref());
        o.draw_size(b, ctx.bone.as_ref());
        // The step that ends the emitter still runs its events (`0x00F1DAD0`
        // goes on after `0x00F0A1E0`; the emitted-time test stops it).
        let em = &b.emif;
        self.timer_prev = self.timer;
        self.timer -= self.obj.age - self.obj.prev;
        let substeps = em.b(0x10);
        while self.timer <= 0.0 {
            let life = self.obj.life;
            if life != 0 && ((life as i32 - 1) as f32) < self.emitted {
                return;
            }
            let mut interval = em.h(2) as f32 + 0.999_999;
            let r = self.obj.rng.range(0.0, 1.0);
            interval += em.b(0xF) as f32 * r;
            if em.h(6) != 0 {
                interval *= em.h(6) as f32;
            }
            if life > 0 && em.c(0xE) != 0 {
                interval += (em.c(0xE) as f32 * self.obj.age) / life as f32;
                interval = interval.max(1.0);
            }
            if self.timer > -100.0 {
                self.timer_prev = self.timer;
                self.timer += interval;
                self.emitted += interval + 0.0001;
            } else {
                self.timer = interval;
                self.timer_prev = interval - 1.0;
                self.emitted += interval + 0.0001;
                if self.obj.f3c & 0x80_0000 != 0 && em.b(0xF) != 0 {
                    break;
                }
            }
            let n = if self.spawned == 0 { 1 } else { substeps as u32 + 1 };
            for i in 0..n {
                if self.obj.f38 & 0x2000 == 0 {
                    self.mat = self.frame(ctx.bone.as_ref(), substeps != 0);
                    if substeps != 0 {
                        let t = (1.0 / (substeps as f32 + 1.0)) * (i as f32 + 1.0);
                        if t < 0.99 {
                            self.mat = mat_lerp(&self.prev_mat, &self.mat, t);
                        }
                    }
                }
                self.spawned += 1;
                // Count: EMIF+0 + trunc(rand · EMIF+0xD) (+ the age ramp
                // of EMIF+0xC).
                let r = self.obj.rng.range(0.0, 1.0);
                let mut count = em.h(0) as i32 + (r * em.c(0xD) as f32) as i32;
                if life > 0 && em.c(0xC) != 0 {
                    count += ((em.c(0xC) as f32 * self.obj.age) / life as f32) as i32;
                    count = count.max(1);
                }
                for j in 0..count.max(0) as u32 {
                    let (matrix, rot_add) = self.place(j, count as u32);
                    self.seed = self.seed.wrapping_add(self.obj.rng.int(0, 0xFFFF) & 0xFFFF);
                    out.push(Emission { matrix, seed: self.seed, rot_add });
                }
            }
            if substeps != 0 {
                self.prev_mat = self.mat;
            }
        }
    }

    /// Slot 7 of the class (`0x00EF6850` / `0x00EF6870` / `0x00EDAD00`) and
    /// slot 8 (`0x00EDADA0`).
    fn place(&mut self, j: u32, count: u32) -> (Mat4, Option<(usize, f32)>) {
        let along = |e: &Emitter| (j as f32 * e.span) / count.max(1) as f32 + e.offset;
        match self.class {
            1 => {
                let a = along(self);
                let r = match self.axis {
                    0 => Mat4::from_rotation_y(a),
                    1 => Mat4::from_rotation_z(a),
                    2 => Mat4::from_rotation_x(a),
                    _ => {
                        let r1 = self.obj.rng.range(0.0, 1.0);
                        let r2 = self.obj.rng.range(0.0, 1.0);
                        let r3 = self.obj.rng.range(0.0, 1.0);
                        euler_xyz(Vec3::new(r3, r2, r1) * std::f32::consts::TAU)
                    }
                };
                (d3d_mul(r, self.mat), None)
            }
            2 => {
                let d = j as f32 * self.span;
                let t = match self.axis {
                    0 => Vec3::new(0.0, d, 0.0),
                    1 => Vec3::new(0.0, 0.0, d),
                    2 => Vec3::new(d, 0.0, 0.0),
                    _ => Vec3::ZERO,
                };
                (d3d_mul(Mat4::from_translation(t), self.mat), None)
            }
            3 => {
                let a = along(self);
                let axis = match self.axis {
                    0 => Some(0),
                    1 => Some(1),
                    2 => Some(2),
                    _ => None,
                };
                (self.mat, axis.map(|i| (i, a)))
            }
            _ => (self.mat, None),
        }
    }

    /// After an object's init (`0x00F1DAD0`): the emitter's drawn size and
    /// colour scale it.
    pub fn adopt(&self, o: &mut Esp, mv: &Blk, rot_add: Option<(usize, f32)>) {
        if let Some((i, a)) = rot_add {
            o.rot[i] += a;
        }
        if o.kind == 0 {
            o.f30 |= 0x3_0000;
        }
        if self.obj.f3c & 0x4000_0000 == 0 {
            o.size.x *= self.obj.draw_size.x;
            o.size.y *= self.obj.draw_size.y;
        }
        o.col *= self.obj.col;
        o.col_base *= self.obj.col;
        // A stopped emitter's objects are stopped too, as far into the
        // fade as the emitter is.
        let e = &self.obj;
        if mv.u(0) & 0x8000 == 0 && e.f30 & 0x10 != 0 {
            o.stop(e.b40e as f32, e.stop[0], false);
            if o.stop[0] < e.stop[0] {
                let gone = e.stop[0] - e.stop[3];
                if o.stop[0] <= gone {
                    o.stop[3] = 0.0;
                    o.stop[4] = -1.0;
                } else {
                    o.stop[3] = o.stop[0] - gone;
                    o.stop[4] = o.stop[3] - 1.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ar_bits() {
        // em0012 EST 380 (`0x200000`): only in AR Mode; ra00 EST 8 (`0x100000`): not in it.
        assert!(ar_hides(0x20_0000, false) && !ar_hides(0x20_0000, true));
        assert!(ar_hides(0x10_0000, true) && !ar_hides(0x10_0000, false));
        assert!(!ar_hides(0, true) && !ar_hides(0x80_0000, false));
    }

    /// `0x00EDBE30` + `0x00EDB270`: delay 2, fade 4 (frames of 1).
    #[test]
    fn stop_delays_then_fades() {
        let mut o = Esp::default();
        o.stop(2.0, 4.0, false);
        // A later, longer stop does not extend it.
        o.stop(0.0, 8.0, false);
        assert_eq!(o.stop, [4.0, 2.0, 1.0, 4.0, 3.0]);
        let mut seen = Vec::new();
        while o.stop_countdown(1.0) {
            seen.push(o.stop_fade());
        }
        assert_eq!(seen, vec![1.0, 1.0, 0.75, 0.5, 0.25]);
        assert!(o.dead());
    }
}
